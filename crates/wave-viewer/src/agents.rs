//! The agents of a run, as its journal and their meta files name them.

use crate::discover::{entries, valid_agent};
use crate::json::{self, text};
use crate::labels::{self, INTEGRATOR, PHASES};
use crate::model::{Agent, State};
use crate::redact::Redactor;
use crate::say::{Key, Say};
use serde_json::Value;

/// The agents as the journal and their meta files name them; times and states come from their transcripts.
pub fn agents(red: &Redactor, journal: &str, metas: &[(String, Value)]) -> Vec<Agent> {
    let mut list: Vec<Agent> = Vec::new();
    for v in entries(journal) {
        let id = text(&v, "agentId");
        match text(&v, "type") {
            "started" if valid_agent(id) => {
                list.retain(|a| a.id != id);
                list.extend(agent(red, id, text(&v, "label"), text(&v, "phase")));
            }
            "result" => {
                if let Some(a) = list.iter_mut().find(|a| a.id == id) {
                    a.state = State::Done;
                    a.outcome = outcome(v.get("result").unwrap_or(&Value::Null));
                }
            }
            "failed" => {
                if let Some(a) = list.iter_mut().find(|a| a.id == id) {
                    a.state = State::Lost;
                    a.outcome = Key::CutOff.into();
                }
            }
            _ => {}
        }
    }
    for (id, v) in metas {
        if !list.iter().any(|a| a.id == *id) {
            list.extend(agent(
                red,
                id,
                text(v, "description"),
                text(v, "workflowPhase"),
            ));
        }
        if let Some(a) = list.iter_mut().find(|a| a.id == *id) {
            a.model = red.line(text(v, "model"), 40);
        }
    }
    list
}

fn agent(red: &Redactor, id: &str, label: &str, phase: &str) -> Option<Agent> {
    let l = labels::parse(label)?;
    let joining = l.role == "branch" || l.id == INTEGRATOR;
    let phase = phase.trim().to_ascii_lowercase();
    // A phase this program does not know is told by the role.
    let phase = match (PHASES.contains(&phase.as_str()), joining) {
        (true, _) => phase,
        (false, true) if l.post => "post".into(),
        (false, true) => "integrate".into(),
        (false, false) if l.role == "second" => "fix".into(),
        (false, false) => l.role.into(),
    };
    Some(Agent {
        id: id.to_string(),
        label: red.line(label, 80),
        role: if l.role == "build" && joining {
            "integrate"
        } else {
            l.role
        }
        .into(),
        lens: l.lens,
        lane: if joining { INTEGRATOR.into() } else { l.id },
        post: l.post,
        retry: l.retry,
        last_fixer: l.last,
        phase,
        model: String::new(),
        start: 0,
        end: 0,
        state: State::Running,
        outcome: Key::Working.into(),
        tools: 0,
        earlier: false,
        context: None,
        context_at: Vec::new(),
        compacted: Vec::new(),
    })
}

/// The ids of agents from the run before: this word and their place in the arguments' `have`, then `lost`.
const EARLIER: &str = "earlier";

/// The agents that a wave which goes on after a stop does not start again: their answers came with its arguments. Those
/// it started all the same are in `list` already.
pub fn earlier(red: &Redactor, args: &Value, list: &[Agent]) -> Vec<Agent> {
    let have = args.get("have").and_then(Value::as_object);
    let answered = have
        .into_iter()
        .flatten()
        .map(|(label, answer)| (label.as_str(), State::Done, outcome(answer)));
    let lost = json::list(args, "lost")
        .filter_map(Value::as_str)
        .filter(|label| labels::base(label) == *label)
        .map(|label| (label, State::Lost, Key::NoAnswer.into()));
    let mut out: Vec<Agent> = Vec::new();
    for (n, (label, state, said)) in answered.chain(lost).enumerate() {
        let is_label = |a: &Agent| labels::base(&a.label) == labels::base(label);
        if list.iter().chain(&out).any(is_label) {
            continue;
        }
        out.extend(
            agent(red, &format!("{EARLIER}{n}"), label, "").map(|a| Agent {
                state,
                outcome: Say::new(Key::Earlier).with("what", said),
                earlier: true,
                ..a
            }),
        );
    }
    out
}

/// What an agent answered, as the journal has it or the arguments of a wave that goes on; nothing without an answer.
pub fn answer_of(journal: &[Value], args: Option<&Value>, a: &Agent) -> Option<Value> {
    let answer = if a.earlier {
        let n: usize = a.id.strip_prefix(EARLIER)?.parse().ok()?;
        args?.get("have")?.as_object()?.values().nth(n)?.clone()
    } else {
        // An agent that was started once more has not answered yet, whatever it said before.
        let last = journal.iter().rev().find(|v| {
            text(v, "agentId") == a.id && matches!(text(v, "type"), "started" | "result")
        });
        last?.get("result")?.clone()
    };
    Some(unpacked(&answer)).filter(|v| !v.is_null())
}

/// An answer as it was meant: it may be a text that holds JSON. Any other text is an answer too.
fn unpacked(v: &Value) -> Value {
    let parsed = v.as_str().and_then(|t| serde_json::from_str(t).ok());
    parsed.unwrap_or_else(|| v.clone())
}

/// What an agent's answer says, in one phrase.
pub fn outcome(v: &Value) -> Say {
    let v = &unpacked(v);
    let list = |k: &str| v.get(k).and_then(Value::as_array).map(|a| a.len() as i64);
    let flag = |k: &str| v.get(k).and_then(Value::as_bool);
    if v.is_null() {
        return Key::NoAnswer.into();
    }
    match list("findings") {
        Some(0) => return Key::NoFindings.into(),
        Some(n) => return Say::new(Key::Findings).with("n", n),
        None => {}
    }
    if let Some(n) = list("verdicts").filter(|n| *n > 0) {
        let key = if flag("done") == Some(false) {
            Key::VerdictsOpen
        } else {
            Key::Verdicts
        };
        return Say::new(key).with("n", n);
    }
    let commit = v.get("commit").and_then(Value::as_str);
    match (flag("done"), commit) {
        (Some(false), _) => Key::NotDone,
        (Some(true), _) => Key::Done,
        (None, Some("")) => Key::NoBranch,
        (None, Some(_)) => Key::Branch,
        _ if v.get("map").is_some() => Key::Map,
        _ if v.get("lanes").is_some() => Key::Table,
        _ => Key::Done,
    }
    .into()
}
