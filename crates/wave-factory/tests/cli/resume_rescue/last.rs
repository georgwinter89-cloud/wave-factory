//! Whether a lane's last fixer takes over what a cut agent left: only where one starts.

use crate::harness::write;
use crate::stopped::{RUN, Stopped, WAVE, a_finding, answered, built, started};
use serde_json::{Value, json};
use std::path::PathBuf;

const HALF: &str = "src/new.rs";

/// A wave of that size whose lane PA has half done, uncommitted work, after these agents of it.
fn cut(size: &str, steps: &[(&str, Option<Value>)]) -> (Stopped, PathBuf) {
    let lanes = [("PA", "src/"), ("FE", "docs/")];
    let lanes = if size == "small" { &lanes[..1] } else { &lanes };
    let s = Stopped::new(size, lanes);
    s.w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
    let lane = s.w.worktree(WAVE, "PA");
    s.launched(RUN, json!({ "args": s.args }));
    let mut lines = Vec::new();
    for (n, (label, answer)) in steps.iter().enumerate() {
        let id = format!("a{n}");
        lines.push(started(&id, label));
        lines.extend(answer.clone().map(|answer| answered(&id, answer)));
    }
    s.journal(RUN, &lines);
    write(&lane.join(HALF), "// half\n");
    (s, lane)
}

fn fixed() -> Value {
    let mut fixed = built();
    fixed["head"] = json!("b".repeat(40));
    fixed["verdicts"] = json!([{ "n": 1, "verdict": "fixed", "reason": "" }]);
    fixed
}

/// The builder, one checker with a finding, and the fixer, all answered.
fn repaired(lens: &'static str) -> Vec<(&'static str, Option<Value>)> {
    vec![
        ("build PA", Some(built())),
        (lens, Some(a_finding())),
        ("fix PA", Some(fixed())),
    ]
}

fn noted(s: &Stopped) -> Vec<String> {
    let notes = s.written()["notes"].clone();
    notes.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn the_last_fixer_of_a_lane_is_told_of_its_own_half_done_work() {
    let more = [
        ("second PA tests", Some(a_finding())),
        ("fix PA last", None),
    ];
    let (s, lane) = cut("full", &[repaired("check PA tests"), more.into()].concat());
    let said = s.resume(
        0,
        &[
            "starts again: fix PA last (it was cut off)",
            "committed what fix PA last left",
        ],
    );
    assert!(!said.contains("look at it yourself"), "{said}");
    assert_eq!(noted(&s), ["fix PA last"]);
    assert_eq!(s.w.agent_of_head(&lane), "fix PA last");
    assert!(s.starts().contains(&"fix PA last".to_string()));
}

/// As the tool's own resume leaves it: the fixer had answered, and was started once more.
#[test]
fn where_no_last_fixer_starts_nobody_takes_over_from_the_first() {
    let nothing = || Some(json!({ "findings": [] }));
    let again = ("fix PA", None);
    let joined = ("scope IN", Some(json!({ "lanes": [] })));
    let cases = [
        ("small", "check PA all", vec![again.clone()]),
        ("lean", "check PA all", vec![again.clone()]),
        // The second look found nothing.
        (
            "full",
            "check PA tests",
            vec![("second PA tests", nothing()), again.clone()],
        ),
        // A run of a version that knew no last fixer went on without one.
        (
            "full",
            "check PA tests",
            vec![("second PA tests", Some(a_finding())), joined, again],
        ),
    ];
    for (size, lens, more) in cases {
        let (s, lane) = cut(size, &[repaired(lens), more].concat());
        let said = s.resume(
            0,
            &[
                "committed what fix PA left",
                "nobody takes over what fix PA left",
                "look at it yourself",
            ],
        );
        let head = s.w.git(&lane, &["rev-parse", "HEAD"]);
        assert!(
            said.contains(&format!("the commit {}:", &head[..12])),
            "{size}: {said}"
        );
        assert_eq!(noted(&s), [""; 0], "{size}");
        assert!(!s.starts().contains(&"fix PA last".to_string()), "{size}");
    }
}

#[test]
fn a_last_fixer_that_starts_takes_over_from_the_first() {
    let more = [("second PA tests", Some(a_finding())), ("fix PA", None)];
    let (s, _) = cut("full", &[repaired("check PA tests"), more.into()].concat());
    let said = s.resume(0, &["committed what fix PA left"]);
    assert!(!said.contains("look at it yourself"), "{said}");
    assert_eq!(noted(&s), ["fix PA last"]);
    assert!(s.starts().contains(&"fix PA last".to_string()));
}

#[test]
fn where_the_second_looks_are_still_to_come_both_the_last_fixer_and_the_desk_are_told() {
    let steps = [repaired("check PA tests"), vec![("fix PA", None)]].concat();
    let (s, _) = cut("full", &steps);
    s.resume(
        0,
        &[
            "fix PA last takes over what fix PA left in",
            "only when a second look finds something: else look at it yourself",
        ],
    );
    assert_eq!(noted(&s), ["fix PA last"]);
}
