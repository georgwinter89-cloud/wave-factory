//! One actor of the invented wave: what it does, written down as transcript lines.

use super::ROOT;
use serde_json::{Value, json};

/// 2026-01-05T08:00:00Z, when the demo's day begins.
const DAY: i64 = 1_767_600_000_000;

/// Milliseconds since the epoch, this many minutes into the demo's day.
pub fn at(minutes: f64) -> i64 {
    DAY + (minutes * 60_000.0) as i64
}

fn iso(t: i64) -> String {
    let ms = t - DAY + 8 * 3_600_000;
    let (h, m, s) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
    format!("2026-01-05T{h:02}:{m:02}:{s:02}.{:03}Z", ms % 1000)
}

/// A test run of an actor, as `wave-factory` would write it down.
pub struct TestRun {
    pub who: String,
    pub krate: String,
    /// In milliseconds.
    pub start: i64,
    pub end: i64,
    pub pass: u32,
    pub fail: u32,
    /// How many tests the program had announced when it crashed.
    pub crashed: Option<u32>,
}

/// The context at which this story's Claude Code sums up, and what is left of it then.
const FULL: u64 = 168_000;
const SUMMARY: u64 = 21_000;

pub struct Actor {
    pub id: String,
    pub label: String,
    pub phase: String,
    pub model: String,
    pub lines: Vec<String>,
    pub answer: Value,
    /// Minutes into the day: where the actor's work has got to.
    pub t: f64,
    pub runs: Vec<TestRun>,
    calls: u32,
    /// How many tokens the context holds.
    context: u64,
}

impl Actor {
    pub fn new(n: usize, label: &str, phase: &str, start: f64) -> Self {
        let model = if phase == "Scout" { "haiku" } else { "opus" };
        Actor {
            id: format!("a{n:015x}"),
            label: label.into(),
            phase: phase.into(),
            model: model.into(),
            lines: Vec::new(),
            answer: Value::Null,
            t: start,
            runs: Vec::new(),
            calls: 0,
            context: 24_000,
        }
    }

    fn line(&mut self, v: Value) {
        self.lines.push(v.to_string());
    }

    /// The agent's task, or a message to the desk: `origin` is `human` or `task-notification`.
    pub fn told(&mut self, origin: Option<&str>, text: &str) -> &mut Self {
        let origin = origin.map(|kind| json!({ "kind": kind }));
        let t = iso(at(self.t));
        self.line(json!({
            "type": "user", "timestamp": t, "origin": origin, "message": { "role": "user", "content": text },
        }));
        self
    }

    /// Time that passes without a visible step.
    pub fn think(&mut self, minutes: f64) -> &mut Self {
        self.t += minutes;
        self
    }

    /// One tool call that takes `minutes`.
    fn call(
        &mut self,
        name: &str,
        input: &Value,
        minutes: f64,
        answer: &str,
        red: bool,
    ) -> &mut Self {
        self.calls += 1;
        let id = format!("toolu_{}{:04}", &self.id[9..], self.calls);
        let asked = iso(at(self.t));
        // What a tool says fills the context the more the longer it is.
        let seen = 6_800 + (answer.len() as u64 * 3) % 5_000 + (minutes * 900.0) as u64;
        if self.context + seen > FULL {
            self.sum_up();
        }
        let before = self.context;
        self.context += seen;
        self.line(json!({
            "type": "assistant", "timestamp": asked,
            "message": {
                "role": "assistant",
                "content": [{ "type": "tool_use", "id": id, "name": name, "input": input }],
                "id": format!("msg_{id}"),
                "usage": { "input_tokens": 1800, "output_tokens": 420, "cache_creation_input_tokens": 2600,
                           "cache_read_input_tokens": before },
            },
        }));
        self.t += minutes;
        let answered = iso(at(self.t));
        self.line(json!({
            "type": "user", "timestamp": answered,
            "message": { "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": id, "content": answer, "is_error": red },
            ] },
        }));
        self.think(0.12)
    }

    /// Claude Code replaces the context by its summary.
    fn sum_up(&mut self) {
        let t = iso(at(self.t));
        self.line(json!({
            "type": "system", "subtype": "compact_boundary", "timestamp": t,
            "compactMetadata": { "trigger": "auto", "preTokens": self.context },
        }));
        self.context = SUMMARY;
    }

    /// A long look at something large.
    pub fn study(&mut self, minutes: f64, tokens: u64) -> &mut Self {
        self.context += tokens;
        self.think(minutes)
    }

    pub fn read(&mut self, path: &str) -> &mut Self {
        let answer = format!("# {path}\n{}", "text ".repeat(300));
        self.call(
            "Read",
            &json!({ "file_path": format!("{ROOT}/{path}") }),
            0.05,
            &answer,
            false,
        )
    }

    pub fn search(&mut self, pattern: &str, path: &str) -> &mut Self {
        let input = json!({ "pattern": pattern, "path": format!("{ROOT}/{path}") });
        self.call("Grep", &input, 0.05, &format!("{path}/lib.rs:42"), false)
    }

    pub fn edit(&mut self, path: &str) -> &mut Self {
        let input =
            json!({ "file_path": format!("{ROOT}/{path}"), "old_string": "a", "new_string": "b" });
        self.call("Edit", &input, 0.08, "The file has been updated.", false)
    }

    pub fn write(&mut self, path: &str) -> &mut Self {
        let input =
            json!({ "file_path": format!("{ROOT}/{path}"), "content": "text ".repeat(200) });
        self.call("Write", &input, 0.08, "The file has been created.", false)
    }

    pub fn sh(&mut self, minutes: f64, cmd: &str, answer: &str) -> &mut Self {
        self.call("Bash", &json!({ "command": cmd }), minutes, answer, false)
    }

    /// A command that fails.
    pub fn red(&mut self, minutes: f64, cmd: &str, answer: &str) -> &mut Self {
        self.call(
            "Bash",
            &json!({ "command": cmd }),
            minutes,
            &format!("Exit code 101\n{answer}"),
            true,
        )
    }

    /// Runs tests, and leaves their record.
    pub fn test(&mut self, minutes: f64, cmd: &str, pass: u32, fail: u32) -> &mut Self {
        self.ran(minutes, cmd, pass, fail, None);
        if fail > 0 {
            self.red(minutes, cmd, &tests(pass, fail))
        } else {
            self.sh(minutes, cmd, &tests(pass, fail))
        }
    }

    /// Runs `all` tests one after the other; the one after `pass` ends the program.
    pub fn crash(&mut self, minutes: f64, cmd: &str, pass: u32, all: u32) -> &mut Self {
        self.ran(minutes, cmd, pass, 0, Some(all));
        let answer = "has overflowed its stack\nfatal runtime error: stack overflow, aborting";
        self.red(minutes, &format!("{cmd} -- --test-threads=1"), answer)
    }

    fn ran(&mut self, minutes: f64, cmd: &str, pass: u32, fail: u32, crashed: Option<u32>) {
        let start = at(self.t);
        let krate = cmd.split_once("-p ").map_or("inkwell", |(_, rest)| {
            rest.split_whitespace().next().unwrap_or("inkwell")
        });
        self.runs.push(TestRun {
            who: self.label.clone(),
            krate: krate.into(),
            start,
            end: start + (minutes * 60_000.0) as i64,
            pass,
            fail,
            crashed,
        });
    }

    /// Any other tool.
    pub fn tool(&mut self, minutes: f64, name: &str, input: &Value, answer: &str) -> &mut Self {
        self.call(name, input, minutes, answer, false)
    }

    /// The agent's answer; it ends its work.
    pub fn done(&mut self, answer: Value) -> f64 {
        self.call("StructuredOutput", &answer, 0.02, "ok", false);
        self.answer = answer;
        self.t
    }
}

/// What cargo prints of a test run.
fn tests(pass: u32, fail: u32) -> String {
    let word = if fail == 0 { "ok" } else { "FAILED" };
    let count = pass + fail;
    format!(
        "running {count} tests\n\ntest result: {word}. {pass} passed; {fail} failed; 0 ignored; finished in 0.41s"
    )
}
