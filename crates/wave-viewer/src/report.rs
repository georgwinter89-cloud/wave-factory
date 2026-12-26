//! What an agent answered, whole: the page shows each kind in a form of its own.

use crate::agents::answer_of;
use crate::discover::entries;
use crate::json::list;
use crate::labels::{self, LENSES};
use crate::model::Agent;
use crate::redact::Redactor;
use crate::runs::Found;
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
pub fn of(red: &Redactor, src: &dyn Source, found: &Found, id: &str) -> Option<Report> {
    let all = &found.agents;
    let entries: Vec<Value> = entries(&src.journal()).collect();
    let answer = |a: &Agent| answer_of(&entries, found.args.as_ref(), a);
    let agent = all.iter().find(|a| a.id == id)?;
    let mut data = answer(agent)?;
    let kind = form(&agent.role, &mut data);
    let given = (kind == Form::Fix).then(|| findings_for(agent, all, &answer));
    Some(Report {
        kind,
        earlier: agent.earlier,
        data: red.value(data),
        findings_for: given.flatten().map(|f| red.value(f)),
    })
}

#[derive(Clone, Copy)]
enum Is {
    Text,
    Yes,
    Number,
    Texts,
    /// A list of things with these fields.
    Things(Fields),
}

/// A field that must be there. Any other one may be missing or null, because earlier versions did not have all of them.
const MUST: bool = true;
const MAY: bool = false;

type Fields = &'static [(&'static str, Is, bool)];

const FINDING: Fields = &[
    ("severity", Is::Text, MAY),
    ("file", Is::Text, MAY),
    ("problem", Is::Text, MUST),
    ("fix", Is::Text, MAY),
];
const VERDICT: Fields = &[
    ("n", Is::Number, MUST),
    ("verdict", Is::Text, MUST),
    ("reason", Is::Text, MAY),
];
const TEST: Fields = &[("run", Is::Text, MUST), ("result", Is::Text, MAY)];
const RED: Fields = &[
    ("test", Is::Text, MUST),
    ("message", Is::Text, MAY),
    ("cause", Is::Text, MAY),
];
const REQUEST: Fields = &[
    ("lane", Is::Text, MAY),
    ("file", Is::Text, MAY),
    ("need", Is::Text, MUST),
];
const LANE: Fields = &[
    ("id", Is::Text, MUST),
    ("files", Is::Texts, MUST),
    ("error", Is::Text, MAY),
];
const WORK: Fields = &[
    ("files", Is::Texts, MAY),
    ("tests", Is::Things(TEST), MAY),
    ("test_count", Is::Text, MAY),
    ("warnings", Is::Number, MAY),
    ("reds", Is::Things(RED), MAY),
    ("for_owner", Is::Texts, MAY),
    ("for_lanes", Is::Things(REQUEST), MAY),
    ("shared_files", Is::Texts, MAY),
    ("later", Is::Texts, MAY),
    ("head", Is::Text, MAY),
    ("done", Is::Yes, MAY),
];

/// The fields of each schema of `plugin/workflows/wave.js`, in one or two parts. The page takes apart no other ones.
fn shape(kind: Form) -> [Fields; 2] {
    match kind {
        Form::Map => [&[("map", Is::Text, MUST)], &[]],
        Form::Build => [&[("summary", Is::Text, MUST)], WORK],
        Form::Fix => [
            &[
                ("summary", Is::Text, MUST),
                ("verdicts", Is::Things(VERDICT), MUST),
            ],
            WORK,
        ],
        Form::Find => [&[("findings", Is::Things(FINDING), MUST)], &[]],
        Form::Scope => [&[("lanes", Is::Things(LANE), MUST)], &[]],
        Form::Branch => [
            &[
                ("commit", Is::Text, MUST),
                ("files", Is::Texts, MUST),
                ("error", Is::Text, MAY),
            ],
            &[],
        ],
        Form::Other => [&[], &[]],
    }
}

/// The kind of an answer. Of every kind but `Other` each field of its form is there afterwards, with its type or null.
fn form(role: &str, v: &mut Value) -> Form {
    let kind = match role {
        "scout" => Form::Map,
        "build" | "integrate" => Form::Build,
        "fix" => Form::Fix,
        "check" | "second" => Form::Find,
        "scope" => Form::Scope,
        "branch" => Form::Branch,
        _ => Form::Other,
    };
    let parts = shape(kind);
    // An answer of another form goes to the page as it came.
    if !v.is_object() || !parts.iter().all(|fields| fits(v, fields)) {
        return Form::Other;
    }
    for fields in parts {
        complete(v, fields);
    }
    kind
}

fn fits(v: &Value, fields: Fields) -> bool {
    let field = |(name, is, must): &(&str, Is, bool)| match v.get(name) {
        None | Some(Value::Null) => !must,
        Some(v) => holds(v, *is),
    };
    v.is_object() && fields.iter().all(field)
}

fn holds(v: &Value, is: Is) -> bool {
    let all = |good: &dyn Fn(&Value) -> bool| v.as_array().is_some_and(|a| a.iter().all(good));
    match is {
        Is::Text => v.is_string(),
        Is::Yes => v.is_boolean(),
        Is::Number => v.is_number(),
        Is::Texts => all(&Value::is_string),
        Is::Things(fields) => all(&|v| fits(v, fields)),
    }
}

/// Puts null where a field is missing.
fn complete(v: &mut Value, fields: Fields) {
    let Some(thing) = v.as_object_mut() else {
        return;
    };
    for (name, is, _) in fields {
        let v = thing.entry(*name).or_insert(Value::Null);
        if let (Is::Things(fields), Some(all)) = (is, v.as_array_mut()) {
            all.iter_mut().for_each(|v| complete(v, fields));
        }
    }
}

/// The findings of the checkers before this fixer, for the last one of a lane those of the second looks, numbered as the
/// workflow numbered them for it: lens by lens.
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
    let is_last = labels::parse(&fixer.label).is_some_and(|l| l.last);
    let role = if is_last { "second" } else { "check" };
    let mut checkers: Vec<&Agent> = all
        .iter()
        .filter(|a| a.role == role && a.lane == fixer.lane && a.post == fixer.post)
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
            let mut one = Value::Object(one);
            complete(&mut one, FINDING);
            // The checker's own report is shown as it came when a field has another form; here it is one among good ones.
            for (name, is, _) in FINDING {
                if !one[*name].is_null() && !holds(&one[*name], *is) {
                    one[*name] = one[*name].to_string().into();
                }
            }
            out.push(one);
        }
    }
    (!heard.is_empty()).then_some(Value::Array(out))
}
