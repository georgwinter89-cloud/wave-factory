//! What an agent answered, in the form the page draws.

use super::{Agent, Disk, RUN, T0, agent, append, args, lines, rules, started};
use crate::report;
use crate::runs;
use crate::secrets::HIDDEN;
use crate::source::Files;
use serde_json::{Value, json};

/// The report of agent `n` of a run with these agents, as the page gets it.
fn told(args: Value, agents: &[Agent], id: &str) -> Option<Value> {
    let d = Disk::configured();
    d.launched(&d.root(), RUN, args.clone());
    d.run(&d.root(), RUN, agents);
    let ctx = d.ctx();
    let rd = ctx.runs().remove(0);
    let src = Files { ctx: &ctx, rd: &rd };
    let found = runs::describe(&ctx.rules.red, &src, T0);
    assert_eq!(found.args, Some(args));
    let r = report::of(&ctx.rules.red, &src, &found, id)?;
    Some(serde_json::to_value(r).unwrap())
}

fn said(n: usize, label: &str, answer: Value) -> Agent {
    Agent {
        answer: (!answer.is_null()).then_some(answer),
        ..agent(n, label, "", n as i64 * 10, n as i64 * 10 + 5)
    }
}

fn wave() -> Value {
    args("full", "/home/alice/notes".as_ref(), &[("PA", "")])
}

fn found(problem: &str) -> Value {
    json!({ "severity": "high", "file": "src/a.rs", "problem": problem, "fix": "mend it" })
}

fn work() -> Value {
    json!({ "summary": "built", "files": ["src/a.rs"], "tests": [{ "run": "cargo test", "result": "ok" }],
            "test_count": "1 to 2", "warnings": 0, "reds": [], "for_owner": [], "for_lanes": [], "shared_files": [],
            "later": [], "head": "abc1234", "done": true })
}

#[test]
fn every_role_has_its_form() {
    let mut fix = work();
    fix["verdicts"] = json!([{ "n": 1, "verdict": "fixed", "reason": "" }]);
    for (label, answer, kind) in [
        ("scout PA", json!({ "map": "# Where\nhere" }), "map"),
        ("build PA", work(), "build"),
        ("build IN", work(), "build"),
        ("fix PA", fix, "fix"),
        (
            "check PA safety",
            json!({ "findings": [found("x")] }),
            "find",
        ),
        ("second PA safety", json!({ "findings": [] }), "find"),
        (
            "scope IN",
            json!({ "lanes": [{ "id": "PA", "files": ["a"], "error": "" }] }),
            "scope",
        ),
        (
            "branch int/002-search",
            json!({ "commit": "abc", "files": ["a"], "error": "" }),
            "branch",
        ),
        // As a text that holds JSON.
        ("scout PA", json!("{\"map\":\"x\"}"), "map"),
        // Shapes nobody knows.
        ("scout PA", json!("only words"), "other"),
        ("scout PA", json!([1, 2]), "other"),
        ("build PA", json!({ "done": true }), "other"),
        (
            "build PA",
            json!({ "summary": "x", "files": "src" }),
            "other",
        ),
        ("check PA safety", json!({ "findings": ["loose"] }), "other"),
    ] {
        let r = told(wave(), &[said(1, label, answer.clone())], "a0000001").unwrap();
        assert_eq!(r["kind"], kind, "{label} {answer}");
        assert_eq!(r["earlier"], false);
        if !answer.is_string() {
            assert_eq!(r["data"], answer, "{label}");
        }
        assert!(r["findings_for"].is_null(), "{label}: no checker answered");
    }
}

/// The page draws what a kind promises without looking again, so what an earlier version did not have is there as null.
#[test]
fn a_kind_promises_every_field_of_its_form() {
    let mut old = work();
    for field in ["later", "head"] {
        old.as_object_mut().unwrap().remove(field);
    }
    old["warnings"] = Value::Null;
    old["tests"] = json!([{ "run": "cargo test" }]);
    let r = told(wave(), &[said(1, "build PA", old)], "a0000001").unwrap();
    let mut want = work();
    want["tests"] = json!([{ "run": "cargo test", "result": null }]);
    for field in ["later", "head", "warnings"] {
        want[field] = Value::Null;
    }
    assert_eq!((&r["kind"], &r["data"]), (&json!("build"), &want));

    let mut fix = work();
    fix["verdicts"] = json!([]);
    let odd = json!({ "problem": ["a", 1], "file": "src/a.rs" });
    let agents = [
        said(1, "check PA safety", json!({ "findings": [odd] })),
        said(2, "fix PA", fix),
    ];
    let r = told(wave(), &agents, "a0000002").unwrap();
    assert_eq!(
        r["findings_for"],
        json!([{ "n": 1, "lens": "safety", "severity": null, "file": "src/a.rs", "problem": "[\"a\",1]", "fix": null }])
    );
}

/// docs/formats.md is held to the workflow's schemas by `plugin/tests/files.mjs`. Here its examples hold this reader:
/// a field that gets another kind there would else turn every report into raw JSON on the page.
#[test]
fn the_documented_answers_have_their_form() {
    let text = include_str!("../../../../docs/formats.md");
    for (heading, label, kind) in [
        ("The map of a scout", "scout PA", "map"),
        ("The report of a builder", "build PA", "build"),
        ("The report of a fixer", "fix PA", "fix"),
        ("The findings of a checker", "check PA safety", "find"),
    ] {
        let (_, section) = text.split_once(&format!("### {heading}\n")).unwrap();
        let (_, example) = section.split_once("```json\n").unwrap();
        let (example, _) = example.split_once("```").unwrap();
        let example: Value = serde_json::from_str(example).unwrap();
        let kind_of = |v: &Value| {
            let r = told(wave(), &[said(1, label, v.clone())], "a0000001").unwrap();
            r["kind"].as_str().unwrap().to_string()
        };
        assert_eq!(kind_of(&example), kind, "{heading}");
        // The reader knows each field: none may hold an object, and one that it did not look at could.
        for field in example.as_object().unwrap().keys() {
            let mut other = example.clone();
            other[field] = json!({ "a": 1 });
            assert_eq!(kind_of(&other), "other", "{heading}: {field}");
            // So it does of what stands in a list.
            let Some(first) = example[field].get(0).and_then(Value::as_object) else {
                continue;
            };
            for inner in first.keys() {
                let mut other = example.clone();
                other[field][0][inner] = json!({ "a": 1 });
                assert_eq!(kind_of(&other), "other", "{heading}: {field}.{inner}");
            }
        }
    }
}

#[test]
fn a_fixer_s_findings_have_the_numbers_it_was_given() {
    let mut fix = work();
    fix["verdicts"] = json!([]);
    let find =
        |all: &[&str]| json!({ "findings": all.iter().map(|p| found(p)).collect::<Vec<_>>() });
    let agents = [
        said(1, "check PA own", find(&["five"])),
        said(2, "check PA tests", Value::Null),
        said(3, "check PA safety", find(&["three"])),
        said(4, "check PA correctness", find(&["one", "two"])),
        said(5, "check PA tests retry", find(&["four"])),
        said(6, "check PA safety retry", find(&["late"])),
        said(7, "check IN correctness", find(&["not this lane"])),
        said(8, "fix PA", fix.clone()),
        said(9, "fix IN post", fix),
    ];
    let r = told(wave(), &agents, "a0000008").unwrap();
    let given: Vec<String> = r["findings_for"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            format!(
                "{} {} {}",
                f["n"],
                f["lens"].as_str().unwrap(),
                f["problem"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        given,
        [
            "1 correctness one",
            "2 correctness two",
            "3 safety three",
            "4 tests four",
            "5 own five"
        ]
    );
    let r = told(wave(), &agents, "a0000009").unwrap();
    assert!(r["findings_for"].is_null(), "no checker's answer is there");
}

/// It answers the second looks, whatever the checkers had found before.
#[test]
fn the_last_fixer_s_findings_are_those_of_the_second_looks() {
    let mut fix = work();
    fix["verdicts"] = json!([]);
    let find = |problem: &str| json!({ "findings": [found(problem)] });
    let mut agents = vec![
        said(1, "check PA safety", find("of a checker")),
        said(2, "fix PA", fix.clone()),
        said(3, "second PA tests", Value::Null),
        said(4, "second PA own", find("three")),
        said(5, "second PA safety", find("one")),
        said(6, "second PA tests retry", find("two")),
        said(7, "second FE safety", find("not this lane")),
        said(8, "fix PA last", fix),
    ];
    let given = |agents: &[Agent], id: &str| {
        let r = told(wave(), agents, id).unwrap();
        let all = r["findings_for"].as_array().cloned();
        all.map(|all| {
            let one = |f: &Value| format!("{} {} {}", f["n"], f["lens"], f["problem"]);
            all.iter().map(one).collect::<Vec<_>>().join(", ")
        })
    };
    assert_eq!(
        given(&agents, "a0000008").unwrap().replace('"', ""),
        "1 safety one, 2 tests two, 3 own three"
    );
    assert_eq!(
        given(&agents, "a0000002").unwrap().replace('"', ""),
        "1 safety of a checker"
    );
    agents.drain(2..7);
    assert_eq!(given(&agents, "a0000008"), None);
}

#[test]
fn what_an_earlier_run_answered_is_told_too() {
    let mut with = wave();
    with["have"] = json!({
        "check PA safety": { "findings": [found("x")] }, "build PA": work(), "scout PA": null,
    });
    with["lost"] = json!(["check PA tests"]);
    let all = [said(1, "build PA", work())];
    let get = |id: &str| told(with.clone(), &all, id);
    let ids: Vec<(String, String)> = (0..5)
        .filter_map(|n| {
            let r = get(&format!("earlier{n}"))?;
            Some((format!("earlier{n}"), r["kind"].as_str()?.to_string()))
        })
        .collect();
    assert_eq!(
        ids.len(),
        1,
        "the builder worked again, one has no answer, one was lost: {ids:?}"
    );
    assert_eq!(ids[0].1, "find");
    assert_eq!(get(&ids[0].0).unwrap()["earlier"], true);
}

#[test]
fn without_an_answer_there_is_no_report() {
    let all = [said(1, "build PA", Value::Null)];
    assert!(told(wave(), &all, "a0000001").is_none());
    assert!(told(wave(), &all, "a0000009").is_none());
    assert!(told(wave(), &[], "../../etc").is_none());
}

#[test]
fn a_secret_in_an_answer_is_hidden() {
    let token = ["ghp", "_", "A1b2C3d4E5f6G7h8I9j0K1l2"].concat();
    let mut v = work();
    v["summary"] = json!(format!("line one\nuses {token} and internal-77"));
    v["tests"][0]["run"] = json!(format!("PASSWORD={token} /home/alice/notes/run.sh"));
    let r = told(wave(), &[said(1, "build PA", v)], "a0000001").unwrap();
    let all = r.to_string();
    assert!(
        !all.contains(&token) && !all.contains("internal-77"),
        "{all}"
    );
    assert_eq!(
        r["data"]["summary"],
        format!("line one\nuses {HIDDEN} and {HIDDEN}")
    );
    assert!(rules().red.value(json!(T0)).is_number());
}

#[test]
fn an_agent_that_was_started_again_has_not_answered_yet() {
    let d = Disk::configured();
    let args = wave();
    d.launched(&d.root(), RUN, args);
    let dir = d.run(
        &d.root(),
        RUN,
        &[said(1, "scout PA", json!({ "map": "old" }))],
    );
    let ctx = d.ctx();
    let report = || {
        let rd = ctx.runs().remove(0);
        let src = Files { ctx: &ctx, rd: &rd };
        let found = runs::describe(&ctx.rules.red, &src, T0);
        let r = report::of(&ctx.rules.red, &src, &found, "a0000001")?;
        Some(serde_json::to_value(r).unwrap()["data"]["map"].clone())
    };
    assert_eq!(report(), Some(json!("old")));
    let journal = dir.join("journal.jsonl");
    append(&journal, &lines(&[started("a0000001", "scout PA")]));
    assert_eq!(report(), None);
    let new = json!({ "type": "result", "agentId": "a0000001", "result": { "map": "new" } });
    append(&journal, &lines(&[new]));
    assert_eq!(report(), Some(json!("new")));
}

#[test]
fn the_board_and_the_report_agree_on_what_an_answer_is() {
    // A text that holds JSON is that; one that holds nothing is no answer.
    let r = told(wave(), &[said(1, "scout PA", json!("null"))], "a0000001");
    assert!(r.is_none());
    let r = told(wave(), &[said(1, "scout PA", json!("[1, 2]"))], "a0000001").unwrap();
    assert_eq!((&r["kind"], &r["data"]), (&json!("other"), &json!([1, 2])));
}
