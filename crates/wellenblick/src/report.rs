//! What an agent answered, whole: the page shows each kind in a form of its own.

use crate::agents::{self, answer_of};
use crate::discover::entries;
use crate::json::list;
use crate::labels::{self, LENSES};
use crate::model::Agent;
use crate::redact::Redactor;
use crate::source::Source;
use serde::Serialize;
use serde_json::{Map, Value};

/// The form of an answer, as the workflow's schemas have it. `Other` is every answer of a shape this program does not
/// know: a later workflow may have one.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Map,
    Build,
    Fix,
    Find,
    Scope,
    Branch,
    Other,
}

#[derive(Serialize)]
pub struct Report {
    kind: Form,
    /// The answer was given in the run this one goes on from.
    earlier: bool,
    data: Value,
    /// The findings a fixer was given.
    findings_for: Option<Value>,
}

/// The report of one agent of a run; nothing while it has not answered.
pub fn of(red: &Redactor, src: &dyn Source, args: Option<&Value>, id: &str) -> Option<Report> {
    let journal = src.journal();
    let mut all = agents::agents(red, &journal, &src.metas());
    if let Some(args) = args {
        all.extend(agents::earlier(red, args, &all));
    }
    let entries: Vec<Value> = entries(&journal).collect();
    let answer = |a: &Agent| answer_of(&entries, args, a).map(as_value);
    let agent = all.iter().find(|a| a.id == id)?;
    let data = answer(agent)?;
    let kind = form(&agent.role, &data);
    let given = (kind == Form::Fix).then(|| findings_for(agent, &all, &answer));
    Some(Report {
        kind,
        earlier: agent.earlier,
        data: red.value(data),
        findings_for: given.flatten().map(|f| red.value(f)),
    })
}

/// An answer may be a JSON text; any other text is an answer too.
fn as_value(v: Value) -> Value {
    match v.as_str().map(serde_json::from_str::<Value>) {
        Some(Ok(parsed)) if parsed.is_object() => parsed,
        _ => v,
    }
}

#[derive(Clone, Copy)]
enum Is {
    Text,
    Yes,
    Texts,
    Things,
    /// A number, or nothing.
    Number,
}

/// The fields of each schema of `plugin/workflows/wave.js`. Those before `then` must be there; the others may be missing,
/// because earlier versions did not have all of them, but may not be anything else.
type Shape = (&'static [(&'static str, Is)], &'static [(&'static str, Is)]);

const WORK: &[(&str, Is)] = &[
    ("files", Is::Texts),
    ("tests", Is::Things),
    ("test_count", Is::Text),
    ("warnings", Is::Number),
    ("reds", Is::Things),
    ("for_owner", Is::Texts),
    ("for_lanes", Is::Things),
    ("shared_files", Is::Texts),
    ("later", Is::Texts),
    ("head", Is::Text),
    ("done", Is::Yes),
];

fn shape(kind: Form) -> Shape {
    match kind {
        Form::Map => (&[("map", Is::Text)], &[]),
        Form::Build => (&[("summary", Is::Text)], WORK),
        Form::Fix => (&[("summary", Is::Text), ("verdicts", Is::Things)], WORK),
        Form::Find => (&[("findings", Is::Things)], &[]),
        Form::Scope => (&[("lanes", Is::Things)], &[]),
        Form::Branch => (
            &[("commit", Is::Text), ("files", Is::Texts)],
            &[("error", Is::Text)],
        ),
        Form::Other => (&[], &[]),
    }
}

fn form(role: &str, v: &Value) -> Form {
    let kind = match role {
        "scout" => Form::Map,
        "build" | "integrate" => Form::Build,
        "fix" => Form::Fix,
        "check" | "second" => Form::Find,
        "scope" => Form::Scope,
        "branch" => Form::Branch,
        _ => Form::Other,
    };
    let (must, may) = shape(kind);
    let fits = v.is_object()
        && must
            .iter()
            .all(|(k, is)| v.get(k).is_some_and(|v| holds(v, *is)))
        && may
            .iter()
            .all(|(k, is)| v.get(k).is_none_or(|v| v.is_null() || holds(v, *is)));
    if fits { kind } else { Form::Other }
}

fn holds(v: &Value, is: Is) -> bool {
    let all = |good: fn(&Value) -> bool| v.as_array().is_some_and(|a| a.iter().all(good));
    match is {
        Is::Text => v.is_string(),
        Is::Yes => v.is_boolean(),
        Is::Number => v.is_number(),
        Is::Texts => all(Value::is_string),
        Is::Things => all(Value::is_object),
    }
}

/// The findings of the checkers before this fixer, numbered as the workflow numbered them for it: lens by lens.
fn findings_for(
    fixer: &Agent,
    all: &[Agent],
    answer: &dyn Fn(&Agent) -> Option<Value>,
) -> Option<Value> {
    // A whole wave's own lenses come after the four of each; those of the last look have an order too.
    const LAST: [&str; 2] = ["wiring", "integration"];
    let rank = |a: &Agent| {
        let known = LENSES.iter().chain(&LAST).position(|l| *l == a.lens);
        known.unwrap_or(LENSES.len() + LAST.len())
    };
    let mut checkers: Vec<&Agent> = all
        .iter()
        .filter(|a| a.role == "check" && a.lane == fixer.lane && a.post == fixer.post)
        .collect();
    // The repeat counts only where the first gave no answer, so it stands behind it.
    checkers.sort_by_key(|a| (rank(a), a.retry));
    let mut heard: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for a in checkers {
        let label = labels::base(&a.label);
        let Some(v) = answer(a).filter(|_| !heard.contains(&label)) else {
            continue;
        };
        heard.push(label);
        for f in list(&v, "findings") {
            let mut one = Map::new();
            one.insert("n".into(), (out.len() + 1).into());
            one.insert("lens".into(), a.lens.clone().into());
            one.extend(f.as_object().cloned().unwrap_or_default());
            out.push(Value::Object(one));
        }
    }
    (!heard.is_empty()).then_some(Value::Array(out))
}
