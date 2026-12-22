//! The script of the run that goes on: the plugin's own workflow with the arguments inside, because the answers are too
//! much for the desk to pass on.

use super::journal::Answer;
use super::keep::Kept;
use crate::transcripts::script;
use crate::wavefile::args::Args;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const WORKFLOW: &str = include_str!("../../../../plugin/workflows/wave.js");

/// The Workflow tool takes scripts of up to 512 KB, whichever way it counts them.
pub const LIMIT: usize = 512 * 1000;

const NO_MAP: &str = "Left out for its size: the builder it was for has answered.";

pub struct Script {
    pub text: String,
    /// Scouts whose map was left out; nobody reads it any more.
    pub emptied: Vec<String>,
    /// Scouts that start again.
    pub dropped: Vec<String>,
}

/// The script for `plan`, the arguments the wave began with; the error is the size of one that stays too large.
pub fn write(plan: &Args, kept: &Kept, notes: &BTreeMap<String, String>) -> Result<Script, usize> {
    write_within(LIMIT, plan, kept, notes)
}

fn write_within(
    limit: usize,
    plan: &Args,
    kept: &Kept,
    notes: &BTreeMap<String, String>,
) -> Result<Script, usize> {
    let mut have: BTreeMap<&str, Value> = BTreeMap::new();
    for (label, answer) in &kept.have {
        have.insert(label, answer.value.clone());
    }
    let mut out = Script {
        text: String::new(),
        emptied: Vec::new(),
        dropped: Vec::new(),
    };
    let mut scouts = scouts(kept).into_iter();
    let mut args = json!(plan);
    args["lost"] = json!(kept.lost);
    args["notes"] = json!(notes);
    loop {
        args["have"] = json!(have);
        out.text = script::with_args(WORKFLOW, &args).expect("the line of wave.js");
        if out.text.len() <= limit {
            return Ok(out);
        }
        let Some((label, has_built)) = scouts.next() else {
            return Err(out.text.len());
        };
        if has_built {
            have.insert(label, json!({ "map": NO_MAP }));
            out.emptied.push(label.into());
        } else {
            have.remove(label);
            out.dropped.push(label.into());
        }
    }
}

/// The scouts, those whose builder has answered first, each part from the oldest on; and whether it has.
fn scouts(kept: &Kept) -> Vec<(&str, bool)> {
    let mut all: Vec<(&str, &Answer, bool)> = Vec::new();
    for (label, answer) in &kept.have {
        if let Some(id) = label.strip_prefix("scout ") {
            let id = id.split(' ').next().unwrap_or(id);
            let has_built = kept.have.contains_key(&format!("build {id}"));
            all.push((label, answer, has_built));
        }
    }
    all.sort_by_key(|(_, a, has_built)| (!has_built, a.came));
    all.into_iter().map(|(l, _, b)| (l, b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn plan() -> Args {
        serde_json::from_str(include_str!("../../../../plugin/tests/args-sample.json")).unwrap()
    }

    fn kept(answers: &[(&str, usize, usize)]) -> Kept {
        let answer = |size: usize, came| Answer {
            value: json!({ "map": "m".repeat(size) }),
            began: 0,
            came,
        };
        let have = answers
            .iter()
            .map(|(label, came, size)| (label.to_string(), answer(*size, *came)));
        Kept {
            have: have.collect(),
            ..Kept::default()
        }
    }

    #[test]
    fn it_is_the_plugins_own_file_with_the_arguments_inside() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin/workflows/wave.js");
        assert_eq!(std::fs::read_to_string(file).unwrap(), WORKFLOW);
        let notes = BTreeMap::from([("fix PA".to_string(), "Read it.".to_string())]);
        let made = write(&plan(), &kept(&[("build PA", 1, 3)]), &notes).unwrap();
        let mut want = json!(plan());
        want["have"] = json!({ "build PA": { "map": "mmm" } });
        want["lost"] = json!([]);
        want["notes"] = json!({ "fix PA": "Read it." });
        assert_eq!(script::args_in(&made.text).unwrap(), want);
        let same = |text: &str| -> Vec<String> {
            let lines = text
                .lines()
                .filter(|l| !l.starts_with("const A = checkArgs("));
            lines.map(String::from).collect()
        };
        assert_eq!(same(&made.text), same(WORKFLOW));
    }

    #[test]
    fn a_script_that_is_too_large_loses_maps_first_the_ones_nobody_needs() {
        let all = kept(&[
            ("scout PA", 1, 50_000),
            ("scout FE", 2, 50_000),
            ("scout RE retry", 3, 50_000),
            ("scout IN", 9, 50_000),
            ("build PA", 4, 10),
            ("build RE", 5, 10),
        ]);
        let plan = plan();
        let args = json!(plan).to_string().len();
        let room = |maps: usize| WORKFLOW.len() + args + maps * 50_000 + 2_000;
        let made = |maps| {
            write_within(room(maps), &plan, &all, &BTreeMap::new()).map(|s| {
                let have = script::args_in(&s.text).unwrap()["have"].clone();
                (s.emptied, s.dropped, have.as_object().unwrap().len())
            })
        };
        let named = |list: &[&str]| list.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        assert_eq!(made(4).unwrap(), (vec![], vec![], 6));
        assert_eq!(made(3).unwrap(), (named(&["scout PA"]), vec![], 6));
        assert_eq!(
            made(1).unwrap(),
            (
                named(&["scout PA", "scout RE retry"]),
                named(&["scout FE"]),
                5
            )
        );
        assert_eq!(
            made(0).unwrap(),
            (
                named(&["scout PA", "scout RE retry"]),
                named(&["scout FE", "scout IN"]),
                4
            )
        );
        let size = write_within(WORKFLOW.len(), &plan, &all, &BTreeMap::new()).err();
        assert!(size.is_some_and(|size| size > WORKFLOW.len()), "{size:?}");
    }
}
