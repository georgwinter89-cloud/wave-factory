//! The records of test runs that `wave-factory` leaves in the state folder.

use super::computer::{Test, Trouble};
use super::server::of_ctx;
use super::{Agent, CONFIG, Disk, RUN, T0, agent, append, args, changed_at, rules};
use crate::changes::Writer;
use crate::computer::Computer;
use crate::live::{Shared, Watch};
use crate::redact::Redactor;
use crate::runs;
use crate::secrets::HIDDEN;
use crate::source::{Files, Source};
use crate::testlog::Logs;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

/// A record as `wave-factory slot` writes it, `t` seconds after `T0`; the tests as (name, outcome, message).
pub fn record(t: i64, agent: &str, tests: &[(&str, &str, &str)]) -> Value {
    let count = |o: &str| tests.iter().filter(|t| t.1 == o).count();
    let red = count("failed");
    json!({
        "format": "wave-factory/tests/1", "wave": "002-search", "agent": agent, "commit": "abc1234", "dirty": true,
        "crate": "store", "target": "lib", "args": ["--test-threads=1"], "start": T0 + t * 1000, "end": T0 + t * 1000 + 500,
        "exit": if red > 0 { 101 } else { 0 }, "passed": count("ok"), "failed": red, "ignored": count("ignored"),
        "names": true,
        "tests": tests.iter().map(|(n, o, m)| json!({ "name": n, "outcome": o, "message": m })).collect::<Vec<_>>(),
    })
}

struct Folder {
    d: Disk,
    logs: Logs,
}

impl Folder {
    fn new() -> Folder {
        Folder {
            d: Disk::new(),
            logs: Logs::default(),
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.d.base().join("results/002-search/tests").join(name)
    }

    fn write(&self, name: &str, text: &str) {
        self.d.write(&self.file(name), text);
    }

    fn look(&mut self, red: &Redactor, writers: &[Writer]) -> (Value, u32) {
        let log = self
            .logs
            .of(red, &self.d.base().join("results"), "002-search");
        (
            serde_json::to_value(log.answer(None, writers)).unwrap(),
            log.broken(),
        )
    }
}

#[test]
fn each_test_is_there_once_with_its_latest_outcome() {
    let (r, mut f) = (rules(), Folder::new());
    // Read in any order.
    f.write(
        "3.json",
        &record(
            30,
            "fix PA",
            &[("finds", "ok", ""), ("slow", "ignored", "")],
        )
        .to_string(),
    );
    f.write(
        "1.json",
        &record(10, "build PA", &[("finds", "failed", "left: 1\nright: 2")]).to_string(),
    );
    f.write(
        "2.json",
        &record(20, "", &[("finds", "ok", ""), ("old", "failed", "boom")]).to_string(),
    );
    let (v, broken) = f.look(&r.red, &[]);
    assert_eq!(broken, 0);
    let runs: Vec<&Value> = v["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["who"])
        .collect();
    assert_eq!(runs, ["build PA", "", "fix PA"]);
    assert_eq!(
        v["runs"][0],
        json!({ "agent": null, "who": "build PA", "start": T0 + 10_000, "end": T0 + 10_500, "commit": "abc1234",
                "dirty": true, "crate": "store", "target": "lib", "exit": 101, "passed": 0, "failed": 1, "ignored": 0,
                "total": null, "complete": null, "running": [], "names": true, "whole": false })
    );
    let tests = v["tests"].as_array().unwrap();
    assert_eq!(tests.len(), 3);
    assert_eq!(
        tests[0],
        json!({ "crate": "store", "target": "lib", "name": "finds", "outcome": "ok", "message": null, "agent": null, "who": "fix PA",
                "time": T0 + 30_000, "runs": 3, "reds": 1,
                "last": [[T0 + 30_000, "ok", "fix PA", null], [T0 + 20_000, "ok", "", null], [T0 + 10_000, "failed", "build PA", null]] })
    );
    assert_eq!(
        (&tests[1]["name"], &tests[1]["message"]),
        (&json!("old"), &json!("boom"))
    );
    // A file is read once, and only its sum stays.
    fs::remove_file(f.file("1.json")).unwrap();
    for n in 4..20 {
        f.write(
            &format!("{n}.json"),
            &record(n * 10, "fix PA", &[("finds", "ok", "")]).to_string(),
        );
    }
    let (v, _) = f.look(&r.red, &[]);
    assert_eq!(
        (&v["tests"][0]["runs"], &v["tests"][0]["reds"]),
        (&json!(19), &json!(1))
    );
    assert_eq!(v["tests"][0]["last"].as_array().unwrap().len(), 10);
    assert_eq!(v["tests"][0]["last"][0][0], T0 + 190_000);
}

#[test]
fn a_record_that_is_none_is_counted_until_it_is_whole() {
    let (r, mut f) = (rules(), Folder::new());
    let whole = record(1, "build PA", &[("a", "ok", "")]).to_string();
    let (start, end) = whole.split_at(whole.len() / 2);
    let mut other = record(2, "build PA", &[]);
    other["format"] = json!("wave-factory/tests/2");
    let mut odd = record(3, "build PA", &[("a", "maybe", "")]);
    f.write("1.json", start);
    f.write("2.json", &other.to_string());
    f.write("3.json", &odd.to_string());
    f.write("4.json", "[]");
    f.write("5.json.tmp", "half");
    fs::create_dir_all(f.file("6.json")).unwrap();
    std::os::unix::fs::symlink(f.file("1.json"), f.file("7.json")).unwrap();
    let (v, broken) = f.look(&r.red, &[]);
    assert_eq!((v["runs"].as_array().unwrap().len(), broken), (0, 4));
    append(&f.file("1.json"), end);
    let (v, broken) = f.look(&r.red, &[]);
    assert_eq!((v["runs"].as_array().unwrap().len(), broken), (1, 3));
    // A test program of its own has no names and no numbers.
    odd = json!({ "format": "wave-factory/tests/1", "start": T0, "names": false, "exit": 1, "commit": "",
                  "passed": null, "crate": "x", "target": "own" });
    f.write("8.json", &odd.to_string());
    let (v, broken) = f.look(&r.red, &[]);
    assert_eq!(
        (&v["runs"][0]["passed"], &v["runs"][0]["commit"], broken),
        (&Value::Null, &Value::Null, 3)
    );
}

#[test]
fn a_wave_without_test_runs_has_none() {
    let (r, mut f) = (rules(), Folder::new());
    assert_eq!(
        f.look(&r.red, &[]),
        (json!({ "protected": null, "runs": [], "tests": [] }), 0)
    );
}

#[test]
fn a_run_belongs_to_the_agent_that_worked_then() {
    let writer = |id: &str, label: &str, start: i64, end: i64| Writer {
        id: id.into(),
        label: label.into(),
        lane: String::new(),
        start: T0 + start * 1000,
        end: T0 + end * 1000,
    };
    let all = [
        writer("a1", "build PA", 0, 10),
        writer("a2", "build PA", 20, 90),
        writer("a3", "check PA safety retry", 0, 50),
    ];
    let (r, mut f) = (rules(), Folder::new());
    for (n, who) in [
        (5, "build PA"),
        (15, "build PA"),
        (30, "build PA"),
        (31, "check PA safety"),
        (32, "gate a"),
        (33, ""),
    ] {
        f.write(
            &format!("{n}.json"),
            &record(n, who, &[("finds", "ok", "")]).to_string(),
        );
    }
    let mut alone = record(40, "build PA", &[("only_here", "ok", "")]);
    alone["args"] = json!([]);
    f.write("40.json", &alone.to_string());
    let (mut v, _) = f.look(&r.red, &all);
    // A test names the agent of its own latest run.
    let test = v["tests"].as_array_mut().unwrap().pop().unwrap();
    let run = v["runs"].as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&test["name"], &test["agent"], &run["whole"]),
        (&json!("only_here"), &json!("a2"), &json!(true))
    );
    let ids: Vec<&Value> = v["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["agent"])
        .collect();
    assert_eq!(
        ids,
        [
            &json!("a1"),
            &json!("a1"),
            &json!("a2"),
            &json!("a3"),
            &Value::Null,
            &Value::Null
        ]
    );
    // The same for each run of a test, the newest first.
    let test = &v["tests"][0];
    let last = test["last"].as_array().unwrap().iter();
    let of_test: Vec<&Value> = last.map(|l| &l[3]).rev().collect();
    assert_eq!((&test["agent"], of_test), (&Value::Null, ids));
}

#[test]
fn a_secret_in_a_test_s_words_is_hidden() {
    let (r, mut f) = (rules(), Folder::new());
    let token = ["ghp", "_", "A1b2C3d4E5f6G7h8I9j0K1l2"].concat();
    let said = format!("at /home/alice/notes/src/a.rs\nleft: \"{token}\"\nright: internal-9");
    f.write(
        "1.json",
        &record(1, &token, &[("finds_internal-7", "failed", &said)]).to_string(),
    );
    let (v, _) = f.look(&r.red, &[]);
    let all = v.to_string();
    assert!(!all.contains(&token) && !all.contains("internal-"), "{all}");
    assert_eq!(
        v["tests"][0]["message"],
        format!("at src/a.rs\nleft: \"{HIDDEN}\"\nright: {HIDDEN}")
    );
}

#[test]
fn two_tests_are_never_taken_for_one() {
    let (r, mut f) = (rules(), Folder::new());
    let said = "thread 'token::tests::b' panicked at src/token.rs:12:5:\nboom";
    let tests = [
        ("token::tests::a", "ok", ""),
        ("token::tests::b", "failed", said),
        ("token::tests::c", "ok", ""),
        // Their names are hidden, and look the same then.
        ("internal-1", "failed", "one"),
        ("internal-2", "ok", ""),
    ];
    f.write("1.json", &record(1, "build PA", &tests).to_string());
    let (v, _) = f.look(&r.red, &[]);
    let all: Vec<[&str; 3]> = (v["tests"].as_array().unwrap().iter())
        .map(|t| ["name", "outcome", "message"].map(|k| t[k].as_str().unwrap_or("")))
        .collect();
    assert_eq!(
        all,
        [
            [HIDDEN, "failed", "one"],
            [HIDDEN, "ok", ""],
            ["token::tests::a", "ok", ""],
            ["token::tests::b", "failed", said],
            ["token::tests::c", "ok", ""],
        ]
    );
}

#[test]
fn a_broken_record_counts_like_a_broken_line() {
    let d = Disk::configured();
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let agents: [Agent; 1] = [agent(1, "build PA", "Build", 0, 60)];
    d.run(&d.root(), RUN, &agents);
    d.finished(&d.root(), RUN, 5);
    let ctx = d.ctx();
    d.write(&ctx.project.results().join("002-search/tests/1.json"), "{");
    let rd = ctx.runs().remove(0);
    let src = Files { ctx: &ctx, rd: &rd };
    assert_eq!(src.tests("002-search").broken(), 1);
    assert_eq!(
        runs::snapshot(&ctx.rules, &src, 0, T0 + 3_600_000).skipped,
        1
    );
}

#[test]
fn the_live_board_counts_a_broken_record_too() {
    let d = Disk::configured();
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let dir = d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    changed_at(&dir, crate::live::now_ms());
    let ctx = d.ctx();
    d.write(&ctx.project.results().join("002-search/tests/1.json"), "{");
    let (tx, mut rx) = broadcast::channel(256);
    let shared = Mutex::new(Shared::default());
    let mut watch = Watch::new(d.standing(ctx), None);
    (0..12).for_each(|_| watch.step(&shared, &tx));
    assert_eq!(shared.lock().unwrap().skipped, 1);
    let told = std::iter::from_fn(|| rx.try_recv().ok()).filter(|m| m.0 == "skipped");
    assert_eq!(told.count(), 1);
}

/// A crash leaves fewer results than the program had announced.
#[test]
fn a_run_says_whether_every_announced_test_has_its_result() {
    let (r, mut f) = (rules(), Folder::new());
    let crashed = |with: Value| {
        let mut run = record(1, "build PA", &[("a", "ok", ""), ("b", "ignored", "")]);
        for (key, value) in with.as_object().unwrap() {
            run[key] = value.clone();
        }
        run
    };
    let table = [
        (json!({}), Value::Null),
        (json!({ "total": null }), Value::Null),
        (json!({ "total": 2 }), json!(true)),
        (json!({ "total": 3, "exit": 134 }), json!(false)),
        // A test can end its program as if nothing had been.
        (json!({ "total": 3, "exit": 0 }), json!(false)),
        // With dots for names nobody counted before the end.
        (
            json!({ "total": 3, "exit": 139, "passed": null, "failed": null, "ignored": null }),
            json!(false),
        ),
        // Benchmarks are in no sum.
        (
            json!({ "total": 3, "exit": 0, "args": ["--bench"] }),
            json!(true),
        ),
        (
            json!({ "total": 3, "exit": 134, "args": ["--bench"] }),
            json!(false),
        ),
        (
            json!({ "total": 0, "passed": 0, "ignored": 0 }),
            json!(true),
        ),
    ];
    for (n, (with, _)) in table.iter().enumerate() {
        let mut run = crashed(with.clone());
        run["start"] = json!(T0 + n as i64);
        f.write(&format!("{n}.json"), &run.to_string());
    }
    let (v, broken) = f.look(&r.red, &[]);
    assert_eq!(broken, 0);
    for (n, (with, want)) in table.iter().enumerate() {
        let run = &v["runs"][n];
        assert_eq!(&run["complete"], want, "{with}");
        assert_eq!(run["total"], with["total"], "{with}");
    }

    let names: Vec<String> = (0..200).map(|n| format!("t{n}_of_internal-9")).collect();
    let run = crashed(json!({ "total": 300, "exit": 134, "running": names }));
    f.write("last.json", &run.to_string());
    let (v, _) = f.look(&r.red, &[]);
    let run = v["runs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["total"] == 300);
    let running = run.unwrap()["running"].as_array().unwrap();
    assert_eq!((running.len(), &running[0]), (100, &json!("t0_of_•••")));
}

/// Without protection nobody writes the tests down, and an empty list has to say why.
#[test]
fn the_page_hears_whether_the_project_is_protected() {
    let asked = |trouble: Trouble, is_on: bool| {
        let d = Disk::configured();
        d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
        d.run(&d.root(), RUN, &[agent(1, "build PA", "", 0, 60)]);
        let computer = Test::new(&d.root(), CONFIG, trouble);
        if !is_on {
            computer.unprotect(&d.root()).unwrap();
        }
        let ctx = d.ctx_on(Arc::new(computer));
        of_ctx(&d, ctx).json(&format!("/api/tests?run={RUN}"))["protected"].clone()
    };
    assert_eq!(asked(Trouble::default(), true), json!(true));
    assert_eq!(asked(Trouble::default(), false), json!(false));
    let broken = Trouble {
        broken: true,
        ..Trouble::default()
    };
    assert_eq!(asked(broken, true), json!(null));
}
