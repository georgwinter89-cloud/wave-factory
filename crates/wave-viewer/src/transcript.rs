//! Transcript lines (one JSON object each) become events: a tool call is an `Out` event, its result a `Back` event
//! with the same `call` id. The parser keeps the open calls, so it can be fed a growing file line by line.

use crate::classify::{Call, classify, judge};
use crate::context::Context;
use crate::json;
use crate::lines::{is_message_line, is_relayed_request, parse_time, result_text};
use crate::model::{Dir, Event, Kind};
use crate::rules::Rules;
use crate::say::{Key, Say};
use crate::scripts::Scripts;
use crate::secrets::{self, HIDDEN};
use crate::waits::{Runs, Wait, over, pid, wait_of};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    ty: Option<String>,
    timestamp: Option<String>,
    message: Option<Msg>,
    origin: Option<Origin>,
    #[serde(rename = "isMeta")]
    meta: Option<bool>,
}

#[derive(Deserialize)]
struct Origin {
    kind: Option<String>,
}

#[derive(Deserialize)]
struct Msg {
    id: Option<String>,
    content: Content,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
}

impl Usage {
    /// What the answer cost. What was read from the cache is left out: every answer reads the same text again.
    fn sum(&self) -> u64 {
        self.input_tokens
            .saturating_add(self.output_tokens)
            .saturating_add(self.cache_creation_input_tokens)
    }

    /// What the model saw and wrote.
    fn context(&self) -> u64 {
        self.sum().saturating_add(self.cache_read_input_tokens)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Blocks(Vec<Block>),
}

#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type", default)]
    ty: String,
    id: Option<String>,
    name: Option<String>,
    input: Option<Value>,
    tool_use_id: Option<String>,
    content: Option<Value>,
    is_error: Option<bool>,
    text: Option<String>,
}

/// A call without its result yet.
struct Open {
    call: Call,
    since: i64,
    wait: Option<Wait>,
    /// How many background runs had begun before it.
    runs: usize,
}

/// Parses one actor's transcript.
pub struct Parser {
    who: String,
    desk: bool,
    /// Those of now: they change while a wave is watched.
    pub rules: Arc<Rules>,
    open: HashMap<String, Open>,
    scripts: Scripts,
    runs: Runs,
    last_result: i64,
    prompted: bool,
    pub first: Option<i64>,
    pub last: Option<i64>,
    pub tokens: u64,
    /// What each answer of the model has added to `tokens`.
    counted: HashMap<String, u64>,
    pub context: Context,
    pub tools: u32,
    /// Lines that are broken, or a message in a shape this program does not know.
    pub skipped: u32,
}

impl Parser {
    pub fn new(who: &str, desk: bool, rules: Arc<Rules>) -> Self {
        Parser {
            who: who.to_string(),
            desk,
            rules,
            open: HashMap::new(),
            scripts: Scripts::default(),
            runs: Runs::default(),
            last_result: 0,
            prompted: false,
            first: None,
            last: None,
            tokens: 0,
            counted: HashMap::new(),
            context: Context::default(),
            tools: 0,
            skipped: 0,
        }
    }

    /// Feeds one line; events go to `out`. Records that are no message are passed over without parsing.
    pub fn feed(&mut self, raw: &str, out: &mut Vec<Event>) {
        let raw = raw.trim();
        if raw.is_empty() {
            return;
        }
        if !self.desk {
            self.context.sum_up(raw);
        }
        if !self.desk && is_relayed_request(raw) {
            return;
        }
        if !is_message_line(raw) {
            self.skipped += u32::from(!(raw.starts_with('{') && raw.ends_with('}')));
            return;
        }
        match serde_json::from_str::<Line>(raw) {
            Ok(l) if matches!(l.ty.as_deref(), Some("user" | "assistant")) => {
                self.skipped += u32::from(self.message(l, out).is_none());
            }
            // Another record that only mentions a message.
            Ok(_) => {}
            // Records of other kinds may have any shape; only a broken line or an unknown message counts.
            Err(_) => self.skipped += u32::from(is_broken_or_message(raw)),
        }
    }

    /// Nothing when the message lacks its time or its content.
    fn message(&mut self, l: Line, out: &mut Vec<Event>) -> Option<()> {
        let t = l.timestamp.as_deref().and_then(parse_time)?;
        let msg = l.message?;
        self.first = Some(self.first.map_or(t, |f| f.min(t)));
        self.last = Some(self.last.map_or(t, |x| x.max(t)));
        if let Some(u) = &msg.usage {
            if l.ty.as_deref() == Some("assistant") && !self.desk {
                self.context.note(t, msg.id.as_deref(), u.context());
            }
            // One answer comes as a line for each of its blocks, and every one of them names the whole usage.
            let before = msg
                .id
                .and_then(|id| self.counted.insert(id, u.sum()))
                .unwrap_or(0);
            self.tokens = self.tokens.saturating_sub(before).saturating_add(u.sum());
        }
        let user = l.ty.as_deref() == Some("user");
        let origin = l.origin.as_ref().and_then(|o| o.kind.as_deref());
        let meta = l.meta.unwrap_or(false);
        match msg.content {
            Content::Text(s) if user => self.user_text(t, &s, origin, meta, out),
            Content::Text(_) => {}
            Content::Blocks(blocks) => {
                for b in &blocks {
                    match b.ty.as_str() {
                        "tool_result" if user => self.result(t, b, out),
                        "tool_use" if !user => self.call(t, b, out),
                        "text" if user => {
                            self.user_text(t, b.text.as_deref().unwrap_or(""), origin, meta, out);
                        }
                        _ => {}
                    }
                }
            }
        }
        Some(())
    }

    fn user_text(
        &mut self,
        t: i64,
        s: &str,
        origin: Option<&str>,
        meta: bool,
        out: &mut Vec<Event>,
    ) {
        let (from, say, detail) = if self.desk {
            match origin {
                Some("task-notification") => ("script", Key::Notice, String::new()),
                Some("human") => ("owner", Key::OwnerWrites, self.rules.red.line(s, 120)),
                // Without an origin only plain text is the owner's; the rest are the program's own notes.
                None if !meta && !s.trim_start().starts_with('<') => {
                    ("owner", Key::OwnerWrites, self.rules.red.line(s, 120))
                }
                _ => return,
            }
        } else if std::mem::replace(&mut self.prompted, true) {
            return;
        } else {
            ("script", Key::Item, self.item_line(s))
        };
        let mut e = Event::new(t, &self.who, Kind::Msg, Dir::Back, from, say);
        e.detail = detail;
        e.size = s.len() as u64;
        e.call = "prompt".into();
        out.push(e);
    }

    /// The title in an agent's prompt (its line `ITEM PA: the title`), else the prompt's first line.
    fn item_line(&self, prompt: &str) -> String {
        let item = prompt.lines().find_map(|l| l.trim().strip_prefix("ITEM "));
        item.map_or_else(
            || self.rules.red.first_line(prompt, 160),
            |l| {
                let title = l.split_once(": ").map_or(l, |(_, title)| title);
                self.rules.red.line(title, 160)
            },
        )
    }

    fn call(&mut self, t: i64, b: &Block, out: &mut Vec<Event>) {
        let name = b.name.as_deref().unwrap_or("");
        let input = b.input.as_ref().unwrap_or(&Value::Null);
        let cmd = json::text(input, "command");
        let mut c = classify(&self.rules, name, input, self.desk);
        self.scripts.note(&self.rules, name, input);
        if name == "Bash" {
            c = self.scripts.resolve(&self.rules, cmd, c);
            c.bg |= input
                .get("run_in_background")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        }
        let id = b.id.clone().unwrap_or_default();
        self.tools += 1;
        let (wait, runs) = (wait_of(cmd), self.runs.count());
        let awaits = self.awaits(&mut c, runs, wait);
        // A wait that itself runs in the background is no run to wait for.
        if c.bg && c.kind != Kind::Wait {
            let is_shown = targets(&c).next().is_some();
            self.runs.begin(short_id(&id), c.say.clone(), is_shown);
        }
        for (kind, target) in targets(&c) {
            let mut e = Event::new(t, &self.who, kind, Dir::Out, target, c.say.clone());
            e.detail = c.detail.clone();
            e.size = c.size;
            e.call = short_id(&id);
            e.bg = c.bg;
            e.awaits = awaits.clone().filter(|_| kind == Kind::Wait);
            out.push(e);
        }
        self.open.insert(
            id,
            Open {
                call: c,
                since: t,
                wait,
                runs,
            },
        );
    }

    /// The call of the run that this one waits for, if it is a wait; its words then name that run.
    fn awaits(&self, c: &mut Call, runs: usize, wait: Option<Wait>) -> Option<String> {
        if c.kind != Kind::Wait {
            return None;
        }
        let (call, say) = self.runs.awaited(runs, wait)?;
        c.say = Say::new(Key::WaitsFor).with("job", say.clone());
        Some(call.into())
    }

    /// The runs that the waits still open are for, by the calls of the waits: of several sent together, one may have ended the
    /// run that the others named.
    fn still_awaits(&self) -> BTreeMap<String, String> {
        let waits = self.open.iter().filter(|(_, o)| o.call.kind == Kind::Wait);
        let named = waits.filter_map(|(id, o)| {
            let (run, _) = self.runs.awaited(o.runs, o.wait)?;
            Some((short_id(id), run.into()))
        });
        named.collect()
    }

    fn result(&mut self, t: i64, b: &Block, out: &mut Vec<Event>) {
        let id = b.tool_use_id.clone().unwrap_or_default();
        // Calls sent together run one after the other: this one began when the one before it ended.
        let before = std::mem::replace(&mut self.last_result, t);
        let Some(Open {
            call: mut c,
            since,
            wait,
            runs,
        }) = self.open.remove(&id)
        else {
            return;
        };
        let error = b.is_error.unwrap_or(false);
        let began = since.max(before);
        let over = over(wait, t - began, error);
        // Of waits that were sent together, one may have ended the run that the next one named.
        let awaits = self.awaits(&mut c, runs, wait);
        let text = result_text(b.content.as_ref());
        let call = short_id(&id);
        self.runs.answered(&call, pid(&text));
        let mut still_awaits = BTreeMap::new();
        if over {
            self.runs.end(awaits.as_ref().unwrap_or(&call));
            still_awaits = self.still_awaits();
        }
        // An own script judges its runs itself; what it prints is no verdict.
        let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        let o = if c.script {
            judge(Kind::Other, first, error)
        } else {
            judge(c.kind, &text, error)
        };
        // A search over many files names the file it found something in at the start of the line.
        let shown = match c.kind {
            Kind::Msg => String::new(),
            _ if c.secret || secrets::touches(first) => HIDDEN.to_string(),
            _ => self.rules.red.first_line(&text, 140),
        };
        for (kind, target) in targets(&c) {
            let mut e = Event::new(t, &self.who, kind, Dir::Back, target, c.say.clone());
            e.detail = shown.clone();
            e.size = text.len() as u64;
            e.call = call.clone();
            e.ok = Some(o.ok);
            (e.pass, e.fail) = if c.script {
                (None, None)
            } else {
                (o.pass, o.fail)
            };
            e.bg = c.bg;
            e.over = over;
            e.awaits = awaits.clone().filter(|_| kind == Kind::Wait);
            e.still_awaits = still_awaits.clone();
            e.began = began;
            out.push(e);
        }
    }
}

/// Every part a call talks to, and what it does there; none for a call that talks to nothing, except a wait, which shows
/// at the agent.
fn targets(c: &Call) -> impl Iterator<Item = (Kind, &str)> {
    let main =
        (!c.target.is_empty() || c.kind == Kind::Wait).then_some((c.kind, c.target.as_str()));
    let also = c.also.iter().map(|(kind, target)| (*kind, target.as_str()));
    main.into_iter().chain(also)
}

/// The end of a call's id is enough to pair it with its result.
fn short_id(id: &str) -> String {
    id.chars().rev().take(10).collect()
}

fn is_broken_or_message(raw: &str) -> bool {
    serde_json::from_str::<Value>(raw).map_or(true, |v| {
        matches!(json::text(&v, "type"), "user" | "assistant")
    })
}
