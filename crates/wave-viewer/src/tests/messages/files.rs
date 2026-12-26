//! Which files belong to which lane, and which the lanes' commits changed.

use super::super::changes::{WAVE, commit};
use super::super::server::{Server, of_demo, of_project};
use super::super::{CONFIG, Disk, RUN, agent, append, args, git, lines};
use super::{MARK, allow, record};
use crate::changes::Wave;
use crate::ctx::Ctx;
use crate::demo;
use crate::live::now_ms;
use crate::notes::Note;
use crate::project::Project;
use crate::runs;
use crate::secrets::HIDDEN;
use crate::source::{Files, Source};
use serde_json::{Value, json};
use std::sync::Arc;
use wave_factory::config::FILE;
use wave_factory::wavefile::WaveFile;

/// Two lanes with a commit each; `give` fills in what the plan says of them.
fn wave(give: impl FnOnce(&mut Value), talk: &[Value]) -> Disk {
    let hidden = format!("src/core/{MARK}.rs");
    let pa = ["src/core/a.rs", &hidden, "src/shared.rs", "Cargo.lock"];
    let cl = [
        "src/cor.rs",
        "tests/common/mod.rs",
        "fuzz/Cargo.lock",
        "Makefile",
    ];
    let of = |files: [&str; 4]| files.map(String::from).to_vec();
    changed(&[("PA", of(pa)), ("CL", of(cl))], give, talk)
}

/// The same with these files in the commit of each lane.
fn changed(lanes: &[(&str, Vec<String>)], give: impl FnOnce(&mut Value), talk: &[Value]) -> Disk {
    let d = Disk::configured();
    let root = d.root();
    d.write(&root.join("README.md"), "Notes\n");
    commit(&root, -100, "Start", "");
    let base = git(&root, &["rev-parse", "HEAD"]);
    for (lane, files) in lanes {
        let branch = format!("lane/{lane}-{WAVE}");
        git(&root, &["checkout", "-q", "-b", &branch, "main"]);
        for file in files {
            d.write(&root.join(file), lane);
        }
        commit(&root, 30, "Work", &format!("build {lane}"));
    }
    git(&root, &["checkout", "-q", "main"]);
    let agents = [
        agent(1, "build PA", "Build", 0, 60),
        agent(2, "build CL", "Build", 0, 60),
    ];
    d.run(&root, RUN, &agents);
    let mut plan = args("lean", &root, &[("PA", ""), ("CL", "")]);
    plan["base"] = json!(base);
    give(&mut plan["lanes"]);
    d.launched(&root, RUN, plan);
    d.finished(&root, RUN, 12);
    d.write(&record(&d), &lines(talk));
    d
}

fn ask(d: &Disk) -> Value {
    of_project(d).json(&format!("/api/messages?run={RUN}"))
}

#[test]
fn each_lane_has_its_files_and_the_others_are_named() {
    let give = |lanes: &mut Value| {
        lanes[0]["owned"] = json!(["src/core", "src/shared.rs", "docs/"]);
        lanes[0]["shared"] = json!(["src/shared.rs"]);
        lanes[1]["owned"] = json!(["./src/cli/"]);
        lanes[1]["shared"] = json!(["src/shared.rs"]);
    };
    let leave = allow(4, 20, "CL", None, &["tests/common/mod.rs", "build.rs"]);
    let v = ask(&wave(give, &[leave]));
    assert_eq!(
        v["lanes"],
        json!([
            {
                "id": "PA",
                "owned": [
                    { "path": "src/core", "changed": true },
                    { "path": "docs/", "changed": false },
                ],
                "shared": [{ "path": "src/shared.rs", "changed": true, "with": ["CL"] }],
                "allowed": [],
            },
            {
                "id": "CL",
                "owned": [{ "path": "./src/cli/", "changed": false }],
                "shared": [{ "path": "src/shared.rs", "changed": false, "with": ["PA"] }],
                "allowed": [
                    { "path": "tests/common/mod.rs", "changed": true, "n": 4 },
                    { "path": "build.rs", "changed": false, "n": 4 },
                ],
            },
        ])
    );
    // `src/cor` does not hold `src/core`, and every lock file of cargo belongs to everybody.
    assert_eq!(
        v["foreign"],
        json!([{ "lane": "CL", "path": "Makefile" }, { "lane": "CL", "path": "src/cor.rs" }])
    );
    assert_eq!(v["cut"], false);
}

#[test]
fn a_hidden_word_in_a_file_s_name_stays_hidden() {
    let give = |lanes: &mut Value| {
        lanes[0]["owned"] = json!([format!("src/{MARK}/")]);
        lanes[1]["owned"] = json!([]);
    };
    let v = ask(&wave(give, &[]));
    let text = v.to_string();
    assert!(!text.contains(MARK), "{text}");
    assert_eq!(v["lanes"][0]["owned"][0]["path"], format!("src/{HIDDEN}/"));
    let foreign = v["foreign"].as_array().unwrap();
    let path = json!(format!("src/core/{HIDDEN}.rs"));
    assert!(foreign.iter().any(|f| f["path"] == path), "{text}");
}

#[test]
fn what_no_plan_tells_is_not_known() {
    let v = ask(&wave(|_| {}, &[allow(1, 5, "PA", None, &["build.rs"])]));
    let lane = json!({
        "id": "PA", "owned": null, "shared": null,
        "allowed": [{ "path": "build.rs", "changed": false, "n": 1 }],
    });
    assert_eq!((&v["lanes"][0], &v["foreign"]), (&lane, &Value::Null));

    // One lane that the plan does not know says nothing about the others.
    let v = ask(&wave(|lanes| lanes[1]["owned"] = json!(["."]), &[]));
    assert_eq!(v["lanes"][0]["owned"], Value::Null);
    assert_eq!(v["lanes"][1]["owned"][0]["changed"], true);
    assert_eq!(v["foreign"], json!([]));

    let labels = Disk::configured();
    labels.run(&labels.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    let v = ask(&labels);
    assert_eq!(
        (&v["missing"], &v["lanes"][0]["owned"], &v["foreign"]),
        (&json!(true), &Value::Null, &Value::Null)
    );
}

/// What the desk allowed is not known then, so nobody can say that a file was not allowed.
#[test]
fn without_the_record_no_lane_is_accused() {
    let give = |lanes: &mut Value| {
        lanes[0]["owned"] = json!(["src"]);
        lanes[1]["owned"] = json!(["src", "fuzz"]);
    };
    let d = wave(give, &[allow(1, 5, "CL", None, &["tests", "Makefile"])]);
    assert_eq!(ask(&d)["foreign"], json!([]));
    append(&record(&d), "a broken line\n");
    let v = ask(&d);
    assert_eq!((&v["foreign"], &v["skipped"]), (&json!([]), &json!(1)));

    std::fs::remove_file(record(&d)).unwrap();
    std::fs::create_dir(record(&d)).unwrap();
    let v = ask(&d);
    assert_eq!(
        (&v["unreadable"], &v["foreign"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(v["lanes"][1]["owned"][0]["changed"], true);
}

#[test]
fn each_list_ends_at_its_bound_and_the_answer_says_so() {
    let many = |folder: &str, n: usize| -> Vec<String> {
        (0..n).map(|i| format!("{folder}/f{i:03}.rs")).collect()
    };
    let lists = |v: &Value| {
        let lane = &v["lanes"][0];
        let all = [
            &lane["owned"],
            &lane["shared"],
            &lane["allowed"],
            &v["foreign"],
        ];
        all.map(|list| list.as_array().unwrap().len())
    };
    // One of the four lists is too long at a time, so that each has to tell it by itself.
    for long in 0..4 {
        let n = |list: usize| if list == long { 501 } else { 1 };
        let give = |lanes: &mut Value| {
            lanes[0]["owned"] = json!(many("own", n(0)));
            lanes[0]["shared"] = json!(many("both", n(1)));
        };
        let leaves = many("free", n(2));
        let talk: Vec<Value> = leaves
            .chunks(500)
            .zip(1..)
            .map(|(files, i)| {
                let files: Vec<&str> = files.iter().map(String::as_str).collect();
                allow(i, 5, "PA", None, &files)
            })
            .collect();
        let d = changed(
            &[("PA", many("foreign", n(3))), ("CL", vec![])],
            give,
            &talk,
        );
        let v = ask(&d);
        assert_eq!(lists(&v), [0, 1, 2, 3].map(|list| n(list).min(500)));
        assert_eq!(v["cut"], true, "list {long}");
    }
}

/// Git names files from the root of the checkout on, the plan from the project's folder on, and so does the page.
#[test]
fn a_project_in_a_folder_of_its_checkout_has_its_own_paths() {
    let d = Disk::new();
    let inner = d.root().join("tools/notes");
    d.write(&inner.join(FILE), CONFIG);
    commit(&d.root(), -1000, "Start", "");
    let base = git(&d.root(), &["rev-parse", "HEAD"]);
    git(
        &d.root(),
        &["checkout", "-q", "-b", &format!("lane/PA-{WAVE}")],
    );
    for file in ["src/a.rs", "build.rs", "Makefile"] {
        d.write(&inner.join(file), "own\n");
    }
    d.write(&d.root().join("README.md"), "all\n");
    commit(&d.root(), 100, "Write", "build PA");
    let mut plan = args("small", &inner, &[("PA", "")]);
    plan["base"] = json!(base);
    plan["lanes"][0]["owned"] = json!(["src/", "docs"]);
    d.launched(&inner, RUN, plan);
    d.run(&inner, RUN, &[agent(1, "build PA", "Build", 0, 150)]);
    d.finished(&inner, RUN, 60);
    let project = Project::find(&inner, &d.base().join("state")).unwrap().0;
    let leave = allow(1, 5, "PA", None, &["tools/notes/build.rs"]);
    let place = project.results().join(WAVE).join("talk.jsonl");
    d.write(&place, &lines(&[leave]));

    let (rules, _) = crate::setup(&project, &d.base());
    let computer = Arc::new(demo::Invented::new(&project.root, CONFIG));
    let ctx = Ctx::new(project, rules, d.claude(), d.base(), computer);
    let rd = ctx.runs().remove(0);
    let (src, red) = (Files { ctx: &ctx, rd: &rd }, &ctx.rules.red);
    let found = runs::describe(red, &src, now_ms());
    let talk = src.talk(&found.plan.wave);
    let files = Wave::read(&ctx.project, &src, &found).lane_files(red, &found.plan, &talk);
    let v = serde_json::to_value(files).unwrap();
    assert_eq!(
        v["lanes"][0],
        json!({
            "id": "PA",
            "owned": [{ "path": "src/", "changed": true }, { "path": "docs", "changed": false }],
            "shared": [],
            "allowed": [{ "path": "build.rs", "changed": true, "n": 1 }],
        })
    );
    assert_eq!(
        v["foreign"],
        json!([{ "lane": "PA", "path": "../../README.md" }, { "lane": "PA", "path": "Makefile" }])
    );
}

#[test]
fn without_git_the_answer_says_that_something_is_missing() {
    let d = Disk::without_git();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    d.finished(&d.root(), RUN, 12);
    assert_eq!(ask(&d)["cut"], true);
}

fn replay(s: &Server) -> (String, Value) {
    let run = s.json("/api/runs")[0]["id"].as_str().unwrap().to_string();
    let shot = s.json(&format!("/api/replay?run={run}"));
    (run, shot)
}

/// The demo has one of everything, and each of its messages comes from an agent that was at work.
#[test]
fn the_demo_has_messages_of_every_kind_and_no_open_question() {
    let s = of_demo();
    let (run, shot) = replay(&s);
    let sent = super::sent(&shot);
    let kinds = |kind: &str| sent.iter().filter(|m| m["kind"] == kind).count();
    assert!(kinds("ask") >= 3 && kinds("answer") >= 2 && kinds("tell") >= 2 && kinds("allow") == 1);
    assert!(sent.iter().any(|m| m["to"] == "all") && sent.iter().any(|m| m["to"] == "IN"));
    let mut longest = 0;
    for m in &sent {
        let at = m["at"].as_i64().unwrap();
        if m["kind"] == "ask" {
            let answers = sent.iter().filter(|a| a["re"] == m["n"]);
            let first = answers.map(|a| a["at"].as_i64().unwrap()).min();
            longest = longest.max(first.expect("no question is open") - at);
        }
        let mut agents = shot["agents"].as_array().unwrap().iter();
        let is_at_work = agents.any(|a| {
            let span = a["start"].as_i64().unwrap()..a["end"].as_i64().unwrap();
            a["label"] == m["from"] && span.contains(&at)
        });
        assert!(m["from"] == "desk" || is_at_work, "{m}");
    }
    assert!(longest >= 3 * 60_000, "one waits for a while: {longest}");

    let v = s.json(&format!("/api/messages?run={run}"));
    assert_eq!(
        (&v["skipped"], &v["missing"], &v["cut"], &v["foreign"]),
        (&json!(0), &json!(false), &json!(false), &json!([]))
    );
    let leave = &v["lanes"][1]["allowed"][0];
    assert_eq!(
        (&leave["path"], &leave["changed"]),
        (&json!("docs/list.svg"), &json!(true))
    );
}

/// The demo's wave file is a text of its own beside the arguments that the workflow got.
#[test]
fn the_demo_s_lanes_have_the_files_of_its_wave_file() {
    let ctx: Ctx = demo::ctx();
    let text = ctx.computer.note(&Note::Wave("001-lists".into()));
    let file = WaveFile::parse(&text.unwrap().unwrap()).unwrap();
    let s = of_demo();
    let v = s.json(&format!("/api/messages?run={}", replay(&s).0));
    let paths = |list: &Value| -> Vec<String> {
        let all = list.as_array().unwrap().iter();
        all.map(|f| f["path"].as_str().unwrap().into()).collect()
    };
    for (i, lane) in file.lanes.iter().enumerate() {
        let shown = &v["lanes"][i];
        assert_eq!(shown["id"], lane.id);
        assert_eq!(paths(&shown["owned"]), lane.owned);
        assert_eq!(paths(&shown["shared"]), lane.shared);
    }
}
