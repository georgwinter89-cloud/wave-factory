//! Whether a fixer takes over what a cut agent left: only where one starts.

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
    s.journal(RUN, &journal(steps));
    write(&lane.join(HALF), "// half\n");
    (s, lane)
}

fn journal(steps: &[(&str, Option<Value>)]) -> Vec<Value> {
    let mut lines = Vec::new();
    for (n, (label, answer)) in steps.iter().enumerate() {
        let id = format!("a{n}");
        lines.push(started(&id, label));
        lines.extend(answer.clone().map(|answer| answered(&id, answer)));
    }
    lines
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

fn nothing() -> Option<Value> {
    Some(json!({ "findings": [] }))
}

/// Wave 007: a builder had answered and its checker found nothing, and then the builder was started once more. The first fixer
/// never starts, so a note for it would reach nobody.
#[test]
fn where_no_checker_found_anything_nobody_takes_over_from_the_builder() {
    const FOUR: [&str; 4] = [
        "check PA correctness",
        "check PA safety",
        "check PA tests",
        "check PA upkeep",
    ];
    let quiet = |labels: &[&'static str]| -> Vec<(&'static str, Option<Value>)> {
        labels.iter().map(|label| (*label, nothing())).collect()
    };
    let failed = |mut answer: Value| {
        answer["done"] = json!(false);
        Some(answer)
    };
    let cases = [
        ("small", Some(built()), quiet(&["check PA all"])),
        ("lean", Some(built()), quiet(&["check PA all"])),
        ("full", Some(built()), quiet(&FOUR)),
        ("lean", failed(built()), vec![]),
    ];
    for (size, first, checks) in cases {
        let steps = [vec![("build PA", first)], checks, vec![("build PA", None)]].concat();
        let (s, lane) = cut(size, &steps);
        let said = s.resume(
            0,
            &[
                "committed what build PA left",
                "nobody takes over what build PA left",
                "look at it yourself",
            ],
        );
        let head = s.w.git(&lane, &["rev-parse", "HEAD"]);
        assert!(
            said.contains(&format!(
                "in {}, the commit {}:",
                lane.display(),
                &head[..12]
            )),
            "{size}: {said}"
        );
        assert_eq!(noted(&s), [""; 0], "{size}");
    }
}

#[test]
fn while_a_check_is_to_come_the_first_fixer_and_the_desk_are_told() {
    let steps = [
        ("build PA", Some(built())),
        ("check PA correctness", nothing()),
        ("check PA safety", nothing()),
        ("check PA tests", nothing()),
        ("check PA upkeep", None),
        ("build PA", None),
    ];
    let (s, lane) = cut("full", &steps);
    let said = s.resume(0, &["committed what build PA left"]);
    let head = s.w.git(&lane, &["rev-parse", "HEAD"]);
    let told = format!(
        "fix PA takes over what build PA left in {}, the commit {}, but starts only when a checker finds something: \
         else look at it yourself",
        lane.display(),
        &head[..12]
    );
    assert!(said.contains(&told), "{said}");
    assert_eq!(noted(&s), ["fix PA"]);
}

/// A lean wave has no fixer between the integrator and the check of the whole, a full one only for a finding.
#[test]
fn what_the_integrator_left_goes_to_a_fixer_that_may_start() {
    let quiet = [
        ("check IN correctness", nothing()),
        ("check IN safety", nothing()),
        ("check IN tests", nothing()),
        ("check IN upkeep", nothing()),
    ];
    let branch = |commit: &str| Some(json!({ "commit": commit, "files": [], "error": "" }));
    let known = ("branch int/001-parser", branch(&"a".repeat(40)));
    let whole = [
        ("check IN post wiring", nothing()),
        ("check IN post integration", nothing()),
    ];
    let perhaps = "fix IN post takes over what build IN left";
    let nobody = "nobody takes over what build IN left";
    let cases = [
        ("lean", vec![], perhaps),
        ("full", quiet.to_vec(), perhaps),
        ("full", [&quiet[..], &[known], &whole].concat(), nobody),
        ("full", vec![], "fix IN takes over what build IN left"),
    ];
    for (size, checks, told) in cases {
        let s = Stopped::new(size, &[("PA", "src/"), ("FE", "docs/")]);
        s.w.run(&["worktree", "add", "IN", WAVE, "main", "--integrator"])
            .expect(0, &[]);
        s.launched(RUN, json!({ "args": s.args }));
        let steps = [
            vec![("build IN", Some(built()))],
            checks,
            vec![("build IN", None)],
        ];
        s.journal(RUN, &journal(&steps.concat()));
        write(&s.w.worktree(WAVE, "IN").join(HALF), "// half\n");
        s.resume(0, &[told, "look at it yourself"]);
        let label: Vec<&str> = told.split(" takes over").take(1).collect();
        let want = if told == nobody { &[][..] } else { &label };
        assert_eq!(noted(&s), want, "{size}: {told}");
    }
}

/// A lane was built anew after the integrator had joined it, so the integrator starts again, before the fixer that was cut.
#[test]
fn a_builder_that_starts_again_hears_of_it_before_the_fixer_behind_it() {
    let s = Stopped::new("lean", &[("PA", "src/"), ("FE", "docs/")]);
    s.w.run(&["worktree", "add", "IN", WAVE, "main", "--integrator"])
        .expect(0, &[]);
    s.launched(RUN, json!({ "args": s.args }));
    let mut lines = journal(&[
        ("build PA", Some(built())),
        ("build IN", Some(built())),
        ("check IN post post", Some(a_finding())),
        ("fix IN post", None),
    ]);
    lines.extend([started("b1", "build PA"), answered("b1", built())]);
    s.journal(RUN, &lines);
    write(&s.w.worktree(WAVE, "IN").join(HALF), "// half\n");
    let said = s.resume(0, &["committed what fix IN post left"]);
    assert!(!said.contains("look at it yourself"), "{said}");
    assert_eq!(noted(&s), ["build IN"]);
}
