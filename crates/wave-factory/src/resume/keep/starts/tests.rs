use super::*;
use crate::resume::{journal, keep};
use serde_json::json;
use std::path::Path;
use std::process::Command;

const BRANCH: &str = "branch int/001-parser";

/// The wave of the workflow's own tests, in one of the sizes. A lens of its own looks at the lanes of a full one.
fn plan(size: Size) -> Args {
    let text = include_str!("../../../../../../plugin/tests/args-sample.json");
    let mut plan: Args = serde_json::from_str(text).unwrap();
    plan.size = size;
    if size == Size::Small {
        plan.integrator = None;
    }
    plan
}

/// What a run left, by label.
type Left = Vec<(String, After)>;

#[derive(Clone)]
enum After {
    Answer(Value),
    Lost,
}

fn done() -> After {
    After::Answer(json!({ "done": true, "head": "0a1b2c3" }))
}

fn findings(count: usize) -> After {
    After::Answer(json!({ "findings": vec![json!({ "problem": "a case was cut" }); count] }))
}

fn branch(commit: &str) -> After {
    After::Answer(json!({ "commit": commit, "files": [], "error": "" }))
}

fn kept(left: &[(String, After)]) -> Kept {
    let mut kept = Kept::default();
    for (label, after) in left {
        match after.clone() {
            After::Lost => kept.lost.push(label.clone()),
            After::Answer(value) => {
                let answer = Answer {
                    value,
                    began: 0,
                    came: 0,
                };
                kept.have.insert(label.clone(), answer);
            }
        }
    }
    kept
}

/// A fixer, what is over before its checks begin, and all the checks that decide about it.
struct Case {
    size: Size,
    fixer: &'static str,
    before: Left,
    looks: Vec<&'static str>,
}

fn cases() -> Vec<Case> {
    let left = |all: &[(&str, After)]| -> Left {
        let all = all.iter();
        all.map(|(label, a)| (label.to_string(), a.clone()))
            .collect()
    };
    let case = |size, fixer, before: &[(&str, After)], looks: &[&'static str]| Case {
        size,
        fixer,
        before: left(before),
        looks: looks.to_vec(),
    };
    let built = [("build PA", done())];
    let joined = [("build IN", done()), (BRANCH, branch("0a1b2c3d\n"))];
    // In a full wave the integrator's work has checkers of its own, and its fixer may have been at work before the last check.
    let mended = [&joined[..], &[("fix IN", done())]].concat();
    let quiet = [
        ("check IN correctness", findings(0)),
        ("check IN safety", findings(0)),
        ("check IN tests retry", findings(0)),
        ("check IN upkeep", After::Lost),
    ];
    let quiet = [&joined[..], &quiet].concat();
    let repaired = [
        ("build PA", done()),
        ("check PA safety", findings(1)),
        ("check PA tests retry", findings(2)),
        ("check PA upkeep", findings(0)),
        ("fix PA", done()),
    ];
    let whole = ["check IN post wiring", "check IN post integration"];
    vec![
        case(Size::Small, "fix PA", &built, &["check PA all"]),
        case(Size::Lean, "fix PA", &built, &["check PA all"]),
        case(
            Size::Full,
            "fix PA",
            &built,
            &[
                "check PA correctness",
                "check PA safety",
                "check PA tests",
                "check PA upkeep",
                "check PA commonmark",
            ],
        ),
        case(
            Size::Full,
            "fix PA last",
            &repaired,
            &["second PA safety", "second PA tests"],
        ),
        case(
            Size::Full,
            "fix IN",
            &joined[..1],
            &[
                "check IN correctness",
                "check IN safety",
                "check IN tests",
                "check IN upkeep",
            ],
        ),
        case(Size::Lean, "fix IN post", &joined, &["check IN post post"]),
        case(Size::Full, "fix IN post", &mended, &whole),
        case(Size::Full, "fix IN post", &quiet, &whole),
    ]
}

impl Case {
    /// Whether the fixer starts when its checks ended like this, in their order; one without an end is still to come.
    fn starts(&self, looks: &[(String, After)]) -> Starts {
        self.starts_after(&self.before, looks)
    }

    fn starts_after(&self, before: &[(String, After)], looks: &[(String, After)]) -> Starts {
        kept(&[before, looks].concat()).starts(&plan(self.size), self.fixer)
    }

    fn all(&self, after: &After) -> Left {
        let looks = self.looks.iter();
        looks.map(|l| (l.to_string(), after.clone())).collect()
    }

    fn name(&self) -> String {
        format!("{} in a {:?} wave", self.fixer, self.size)
    }
}

#[test]
fn a_fixer_starts_for_a_finding_and_not_when_every_check_is_over_without_one() {
    for case in cases() {
        let name = case.name();
        let quiet = case.all(&findings(0));
        assert_eq!(case.starts(&[]), Starts::Perhaps, "{name}: none yet");
        assert_eq!(case.starts(&quiet), Starts::No, "{name}: all quiet");
        assert_eq!(
            case.starts(&case.all(&After::Lost)),
            Starts::No,
            "{name}: all lost"
        );
        for at in 0..quiet.len() {
            let but_one = |after: Option<After>| {
                let mut looks = quiet.clone();
                let (label, _) = looks.remove(at);
                looks.extend(after.map(|after| (label, after)));
                looks
            };
            let look = &quiet[at].0;
            let to_come = case.starts(&but_one(None));
            assert_eq!(to_come, Starts::Perhaps, "{name}: {look} is to come");
            let lost = case.starts(&but_one(Some(After::Lost)));
            assert_eq!(lost, Starts::No, "{name}: {look} is lost");
            let found = case.starts(&but_one(Some(findings(1))));
            assert_eq!(found, Starts::Yes, "{name}: {look} found something");
            let mut again = but_one(None);
            again.push((labels::retry(look), findings(1)));
            assert_eq!(case.starts(&again), Starts::Yes, "{name}: its repeat did");
            // The others need not be over for that.
            assert_eq!(case.starts(&again[quiet.len() - 1..]), Starts::Yes);
        }
    }
}

#[test]
fn a_fixer_that_has_answered_or_stays_lost_does_not_start_again() {
    for case in cases() {
        let found = case.all(&findings(1));
        for end in [done(), After::Lost] {
            let own = (case.fixer.to_string(), end);
            let looks = [&found[..], &[own]].concat();
            assert_eq!(case.starts(&looks), Starts::No, "{}", case.name());
        }
    }
}

/// The workflow goes no further behind a writer that is not done, and checks no branch that git does not know.
#[test]
fn a_fixer_does_not_start_when_the_work_before_it_failed() {
    let not_done = || After::Answer(json!({ "done": false, "head": "0a1b2c3" }));
    let named = |head: &str| After::Answer(json!({ "done": true, "head": head }));
    for case in cases() {
        // Only the writer right before the last fixer decides: it would not have begun behind one that failed.
        let writers = ["build", "fix", "branch"];
        let is_asked = |label: &str| {
            let role = labels::parse(label).unwrap().role;
            writers.contains(&role) && !(case.fixer == "fix PA last" && role == "build")
        };
        for at in 0..case.before.len() {
            let label = &case.before[at].0;
            if !is_asked(label) {
                continue;
            }
            let ends = if label == BRANCH {
                vec![branch(""), After::Lost]
            } else {
                vec![not_done(), named("none"), After::Lost]
            };
            for end in ends {
                let mut before = case.before.clone();
                before[at].1 = end;
                let starts = case.starts_after(&before, &[]);
                assert_eq!(starts, Starts::No, "{} behind {label}", case.name());
            }
            // One that starts again has everything behind it still to come.
            let mut before = case.before.clone();
            before.remove(at);
            let starts = case.starts_after(&before, &[]);
            assert_eq!(starts, Starts::Perhaps, "{} before {label}", case.name());
        }
    }
}

/// The workflow trims the commit before it looks at it, a writer's as well as the branch's.
#[test]
fn a_line_end_behind_a_commit_does_not_make_the_work_failed() {
    let head = After::Answer(json!({ "done": true, "head": "0a1b2c3\n" }));
    for case in cases() {
        let mut before = case.before.clone();
        for (label, after) in &mut before {
            match labels::parse(label).unwrap().role {
                "build" | "fix" => *after = head.clone(),
                "branch" => *after = branch("0a1b2c3\n"),
                _ => {}
            }
        }
        let name = case.name();
        let starts = case.starts_after(&before, &[]);
        assert_eq!(starts, Starts::Perhaps, "{name}: no check yet");
        let starts = case.starts_after(&before, &case.all(&findings(1)));
        assert_eq!(starts, Starts::Yes, "{name}: with findings");
    }
}

#[test]
fn a_size_without_that_fixer_never_starts_it() {
    let nothing = Kept::default();
    let of = |size, label| nothing.starts(&plan(size), label);
    for size in [Size::Small, Size::Lean] {
        assert_eq!(of(size, "fix PA last"), Starts::No);
        assert_eq!(of(size, "fix IN"), Starts::No);
    }
    assert_eq!(of(Size::Small, "fix IN post"), Starts::No);
    // A builder waits for no finding.
    for size in [Size::Small, Size::Lean, Size::Full] {
        assert_eq!(of(size, "build PA"), Starts::Yes);
    }
}

/// The measure from outside: a whole run of the workflow itself, cut at every point. What it says of a fixer has to agree with
/// what that fixer did in the rest of the run.
#[test]
fn it_agrees_with_what_the_workflow_does_after_every_cut() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin/tests/journal.mjs");
    let out = Command::new("node").arg(script).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let whole = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = whole.lines().collect();
    let plan = plan(Size::Full);
    let mut seen = [0; 3];
    for fixer in [
        "fix PA",
        "fix PA last",
        "fix RE",
        "fix RE last",
        "fix FE",
        "fix FE last",
        "fix IN",
        "fix IN post",
    ] {
        let start = json!({ "label": fixer })["label"].to_string();
        let start = lines
            .iter()
            .position(|l| l.contains(&format!("\"label\":{start}")));
        for cut in 0..=lines.len() {
            let works = journal::read(&lines[..cut].join("\n"), None);
            let kept = keep::sort(&works, &plan);
            if kept.have.contains_key(fixer) {
                break;
            }
            let says = kept.starts(&plan, fixer);
            seen[says as usize] += 1;
            let wrong = match start {
                Some(at) if at < cut => says != Starts::Yes,
                Some(_) => says == Starts::No,
                None => says == Starts::Yes || (cut == lines.len() && says != Starts::No),
            };
            assert!(!wrong, "{fixer} after {cut} lines: {says:?}");
        }
    }
    assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
}
