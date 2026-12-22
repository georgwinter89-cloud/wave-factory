use super::*;
use crate::resume::journal;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

/// Three lanes, RE after PA, FE by itself, and the integrator: the wave of the workflow's own tests.
fn plan() -> Args {
    let text = include_str!("../../../../../plugin/tests/args-sample.json");
    serde_json::from_str(text).unwrap()
}

fn sorted(journal: &str) -> Kept {
    sort(&journal::read(journal, None), &plan())
}

/// A journal in short: `+` a start, `=` an answer, `-` an end without one.
fn story(steps: &[&str]) -> String {
    let mut ids: BTreeMap<&str, usize> = BTreeMap::new();
    let mut lines = String::new();
    for (n, step) in steps.iter().enumerate() {
        let (what, label) = step.split_at(1);
        if what == "+" {
            ids.insert(label, n);
        }
        let id = format!("a{}", ids[label]);
        let line = match what {
            "+" => json!({ "type": "started", "agentId": id, "label": label }),
            "=" => json!({ "type": "result", "agentId": id, "result": { "n": n } }),
            _ => json!({ "type": "failed", "agentId": id }),
        };
        lines += &format!("{line}\n");
    }
    lines
}

fn have(kept: &Kept) -> Vec<&str> {
    kept.have.keys().map(String::as_str).collect()
}

fn again(kept: &Kept) -> Vec<&str> {
    kept.again.iter().map(|(label, _)| label.as_str()).collect()
}

#[test]
fn a_run_that_was_cut_anywhere_keeps_every_answer_it_had() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin/tests/journal.mjs");
    let out = Command::new("node").arg(script).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let whole = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = whole.lines().collect();
    assert!(lines.len() > 60);
    for cut in 0..=lines.len() {
        let kept = sorted(&lines[..cut].join("\n"));
        let read: Vec<Value> = lines[..cut]
            .iter()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let label = |v: &Value| {
            let start = read.iter().find(|s| s["agentId"] == v["agentId"]);
            start.unwrap()["label"].as_str().unwrap().to_string()
        };
        let mut answered: Vec<String> = read
            .iter()
            .filter(|v| v["type"] == "result")
            .map(label)
            .collect();
        answered.sort();
        assert_eq!(have(&kept), answered, "cut after {cut} lines");
        // In this wave whoever was lost was repeated, so nobody stays lost.
        assert!(
            kept.lost.is_empty(),
            "cut after {cut} lines: {:?}",
            kept.lost
        );
        let open = read.iter().filter(|v| v["type"] == "started").map(label);
        let mut open: Vec<String> = open
            .map(|l| labels::base(&l).to_string())
            .filter(|l| !answered.iter().any(|a| labels::base(a) == l))
            .collect();
        open.sort();
        open.dedup();
        let mut starts = again(&kept);
        starts.sort();
        assert_eq!(starts, open, "cut after {cut} lines");
    }
}

#[test]
fn who_was_lost_stays_lost_once_others_built_on_without_it() {
    let mut steps = vec![
        "+build PA",
        "=build PA",
        "+check PA safety",
        "-check PA safety",
    ];
    let kept = sorted(&story(&steps));
    assert_eq!(
        (again(&kept), kept.lost.len()),
        (vec!["check PA safety"], 0)
    );
    steps.extend(["+check PA safety retry", "-check PA safety retry"]);
    let kept = sorted(&story(&steps));
    assert_eq!(
        (again(&kept), kept.lost.len()),
        (vec!["check PA safety"], 0)
    );
    assert_eq!(kept.again[0].1, "it gave no answer");
    steps.extend(["+fix PA", "=fix PA", "+scout RE"]);
    let kept = sorted(&story(&steps));
    assert_eq!(have(&kept), ["build PA", "fix PA"]);
    assert_eq!(kept.lost, ["check PA safety", "check PA safety retry"]);
    assert_eq!(
        kept.again,
        [("scout RE".to_string(), "it was cut off".to_string())]
    );
}

#[test]
fn a_lost_fixer_is_not_repeated_under_an_integrator_that_went_on() {
    let steps = [
        "+build PA",
        "=build PA",
        "+fix PA",
        "-fix PA",
        "+scope IN",
        "=scope IN",
    ];
    assert_eq!(sorted(&story(&steps)).lost, ["fix PA"]);
    // The lane RE comes after PA, FE does not.
    let of = |id: &str| {
        let build = [format!("+build {id}"), format!("=build {id}")];
        let steps = [
            &["+build PA", "-build PA"],
            &build.each_ref().map(|s| &**s)[..],
        ]
        .concat();
        sorted(&story(&steps)).lost
    };
    assert_eq!(of("RE"), ["build PA"]);
    assert!(of("FE").is_empty());
}

#[test]
fn an_answer_older_than_what_it_was_built_upon_does_not_count() {
    // As the tool's own resume leaves it: the builder ran again, and what stands behind it has not yet.
    let steps = [
        "+build PA",
        "=build PA",
        "+check PA tests",
        "=check PA tests",
        "+build FE",
        "=build FE",
        "+scope IN",
        "=scope IN",
        "+build PA",
        "=build PA",
    ];
    let kept = sorted(&story(&steps));
    assert_eq!(have(&kept), ["build FE", "build PA"]);
    assert_eq!(
        kept.have["build PA"].value,
        json!({ "n": 9 }),
        "the newest answer"
    );
    assert_eq!(again(&kept), ["check PA tests", "scope IN"]);
    assert!(kept.again[0].1.contains("build PA"), "{}", kept.again[0].1);
    // What stands behind it may have run again since, on an answer that does not count any more.
    let steps = [
        "+build PA",
        "=build PA",
        "+check PA all",
        "=check PA all",
        "+build PA",
        "=build PA",
        "+fix PA",
        "=fix PA",
    ];
    let twice = sorted(&story(&steps));
    assert_eq!(have(&twice), ["build PA"]);
    assert_eq!(again(&twice), ["check PA all", "fix PA"]);
}

#[test]
fn a_new_start_alone_takes_no_answer_away() {
    let steps = [
        "+build PA",
        "=build PA",
        "+check PA tests",
        "=check PA tests",
        "+scope IN",
        "=scope IN",
        "+build PA",
    ];
    let kept = sorted(&story(&steps));
    assert_eq!(have(&kept), ["build PA", "check PA tests", "scope IN"]);
}

#[test]
fn a_new_map_changes_nothing_that_was_built() {
    let steps = [
        "+scout PA",
        "=scout PA",
        "+build PA",
        "=build PA",
        "+scout PA",
        "=scout PA",
    ];
    assert_eq!(have(&sorted(&story(&steps))), ["build PA", "scout PA"]);
}
