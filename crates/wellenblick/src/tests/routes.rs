//! The paths that tell what a wave left behind: for a wave that has everything, for an old one that has nothing of it,
//! for the demo, and for whoever asks for something else.

use super::changes::commit;
use super::server::{Server, of_demo, of_project};
use super::testlog::record;
use super::{Agent, CONFIG, Disk, RUN, T0, agent, args, git};
use crate::secrets::HIDDEN;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Matches the project's own `forbid`.
const MARK: &str = "internal-4711";
const NAMED: &str = "src/ein Name/größe.rs";

/// A wave that has everything, with a word to hide in every part of it.
fn whole() -> Disk {
    let d = Disk::configured();
    let root = d.root();
    d.write(&root.join("SPEC.md"), &format!("# Spec\n\nFor {MARK}.\n"));
    d.write(
        &root.join("factory/waves/002-search.json"),
        &json!({ "goal": MARK }).to_string(),
    );
    commit(&root, -100, "Start", "");
    let base = git(&root, &["rev-parse", "HEAD"]);
    git(&root, &["checkout", "-q", "-b", "lane/PA-002-search"]);
    d.write(&root.join(NAMED), &format!("// {MARK}\nfn a() {{}}\n"));
    commit(&root, 30, &format!("Find {MARK}"), "build PA");
    git(&root, &["checkout", "-q", "main"]);

    let build = Agent {
        answer: Some(
            json!({ "summary": format!("built for {MARK}"), "files": [NAMED], "tests": [], "test_count": "0",
            "warnings": 0, "reds": [], "for_owner": [], "for_lanes": [], "shared_files": [], "later": [], "head": "a",
            "done": true }),
        ),
        ..agent(1, "build PA", "Build", 0, 600)
    };
    let open = Agent {
        answer: None,
        ..agent(2, "check PA all", "Check", 610, 700)
    };
    d.run(&root, RUN, &[build, open]);
    let mut plan = args("small", &root, &[("PA", "")]);
    plan["base"] = json!(base);
    d.launched(&root, RUN, plan);
    d.finished(&root, RUN, 12);
    let tests = d.project().results().join("002-search/tests");
    let red = [("finds", "failed", MARK), ("keeps größe", "failed", MARK)];
    d.write(
        &tests.join("1.json"),
        &record(20, "build PA", &red).to_string(),
    );
    d.write(
        &tests.join("2.json"),
        &record(40, "build PA", &[("finds", "ok", "")]).to_string(),
    );
    d
}

#[test]
fn a_whole_wave_tells_everything_and_hides_what_is_hidden() {
    let d = whole();
    let s = of_project(&d);
    let hidden = |path: &str| -> Value {
        let v = s.json(path);
        let text = v.to_string();
        assert!(
            !text.contains(MARK) && text.contains(HIDDEN),
            "{path}: {text}"
        );
        v
    };
    let r = hidden(&format!("/api/report?run={RUN}&id=a0000001"));
    assert_eq!(
        (&r["kind"], &r["data"]["files"][0], &r["findings_for"]),
        (&json!("build"), &json!(NAMED), &Value::Null)
    );
    assert_eq!(
        s.get(&format!("/api/report?run={RUN}&id=a0000002")).0,
        404,
        "no answer yet"
    );

    let list = s.json(&format!("/api/changes?run={RUN}"));
    assert_eq!(
        list["files"],
        json!([{ "path": NAMED, "added": 2, "removed": 0, "by": ["a0000001"], "open": false,
            "time": T0 + 30_000 }])
    );
    let file = "src%2Fein%20Name%2Fgr%C3%B6%C3%9Fe.rs";
    for asked in [
        format!("file={file}"),
        "id=a0000001".into(),
        format!("file={file}&id=a0000001"),
    ] {
        let v = hidden(&format!("/api/changes?run={RUN}&{asked}"));
        let c = &v["changes"][0];
        assert_eq!(
            (&c["who"], &c["path"]),
            (&json!("build PA"), &json!(NAMED)),
            "{asked}"
        );
        assert!(c["patch"].as_str().unwrap().contains("+fn a() {}"));
    }
    assert_eq!(
        s.json(&format!("/api/changes?run={RUN}&id=a0000002"))["changes"],
        json!([])
    );

    let t = hidden(&format!("/api/tests?run={RUN}"));
    assert_eq!(t["runs"].as_array().unwrap().len(), 2);
    let finds = t["tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "finds")
        .unwrap();
    assert_eq!(
        (&finds["outcome"], &finds["runs"], &finds["reds"]),
        (&json!("ok"), &json!(2), &json!(1))
    );

    assert_eq!(
        hidden(&format!("/api/document?run={RUN}&key=spec"))["file"],
        "SPEC.md"
    );
    assert_eq!(
        hidden(&format!("/api/document?run={RUN}&key=wave"))["missing"],
        false
    );
    assert_eq!(
        s.json("/api/settings")["project"]["values"]["devices"][0]["name"],
        "pi"
    );
}

#[test]
fn a_wave_from_before_opens_as_it_did() {
    let d = Disk::configured();
    d.run(
        &d.root(),
        RUN,
        &[Agent {
            answer: None,
            ..agent(1, "build PA", "Build", 0, 60)
        }],
    );
    d.finished(&d.root(), RUN, 12);
    let s = of_project(&d);
    let shot = s.json(&format!("/api/replay?run={RUN}"));
    // Its transcript has always said how full the context was.
    assert_eq!(shot["agents"][0]["context"], 15);
    assert_eq!(shot["agents"][0]["compacted"], json!([]));
    assert_eq!(shot["run"]["context_full"], Value::Null);
    assert_eq!(shot["skipped"], 0);
    let nothing =
        |path: &str, want: Value| assert_eq!(s.json(&format!("/api/{path}?run={RUN}")), want);
    nothing("changes", json!({ "files": [], "cut": false }));
    nothing(
        "tests",
        json!({ "protected": true, "runs": [], "tests": [] }),
    );
    let doc = s.json(&format!("/api/document?run={RUN}&key=decisions"));
    assert_eq!((&doc["missing"], &doc["text"]), (&json!(true), &json!("")));
    assert_eq!(s.get(&format!("/api/report?run={RUN}&id=a0000001")).0, 404);
}

#[test]
fn a_path_from_the_page_opens_nothing() {
    let d = whole();
    d.write(&d.base().join("alice/x"), "not to be told");
    let s = of_project(&d);
    for path in [
        "..%2Fx",
        "%2Fetc%2Fpasswd",
        "src%2F..%2F..%2Fx",
        "",
        "--output%3Dx",
        "gr%C3%B6%C3%9Fe%20x",
        "%00",
    ] {
        let v = s.json(&format!("/api/changes?run={RUN}&file={path}"));
        assert_eq!(v["changes"], json!([]), "{path}");
        let v = s.json(&format!("/api/changes?run={RUN}&id={path}"));
        assert_eq!(v["changes"], json!([]), "{path}");
        assert_eq!(
            s.get(&format!("/api/document?run={RUN}&key={path}")).0,
            404,
            "{path}"
        );
        assert_eq!(
            s.get(&format!("/api/report?run={RUN}&id={path}")).0,
            400,
            "{path}"
        );
        for asked in [
            "changes?",
            "tests?",
            "document?key=spec&",
            "report?id=a0000001&",
        ] {
            assert_eq!(
                s.get(&format!("/api/{asked}run={path}")).0,
                404,
                "{asked} {path}"
            );
        }
    }
    assert_eq!(s.get("/api/changes").0, 400);
}

fn ids(shot: &Value) -> Vec<(String, String)> {
    let word = |v: &Value| v.as_str().unwrap().to_string();
    let agents = shot["agents"].as_array().unwrap();
    agents
        .iter()
        .map(|a| (word(&a["id"]), word(&a["label"])))
        .collect()
}

fn demo() -> (Server, String, Value) {
    let s = of_demo();
    let run = s.json("/api/runs")[0]["id"].as_str().unwrap().to_string();
    let shot = s.json(&format!("/api/replay?run={run}"));
    (s, run, shot)
}

#[test]
fn the_demo_has_a_report_of_each_kind_and_its_agents_fill_their_context() {
    let (s, run, shot) = demo();
    let mut kinds = HashSet::new();
    for (id, label) in ids(&shot) {
        let r = s.json(&format!("/api/report?run={run}&id={id}"));
        let kind = r["kind"].as_str().unwrap().to_string();
        assert_ne!(kind, "other", "{label}: {r}");
        if kind == "fix" {
            let given = r["findings_for"].as_array().unwrap().len();
            assert_eq!(
                given,
                r["data"]["verdicts"].as_array().unwrap().len(),
                "{label}"
            );
            assert!(given > 0);
        }
        kinds.insert(kind);
    }
    assert_eq!(kinds.len(), 6, "{kinds:?}");
    let agents = shot["agents"].as_array().unwrap();
    assert!(agents.iter().all(|a| a["context"].as_u64() > Some(0)));
    let summed: Vec<_> = agents
        .iter()
        .filter(|a| a["compacted"] != json!([]))
        .collect();
    assert_eq!(summed.len(), 1, "one context is summed up, once");
    assert_eq!(summed[0]["compacted"].as_array().unwrap().len(), 1);
    assert!(shot["run"]["context_full"].as_u64() > Some(100_000));
}

#[test]
fn the_demo_has_changes_tests_documents_and_a_busy_computer() {
    let (s, run, shot) = demo();
    let known: HashSet<String> = ids(&shot).into_iter().map(|(id, _)| id).collect();
    let list = s.json(&format!("/api/changes?run={run}"));
    let files = list["files"].as_array().unwrap();
    assert!(files.len() >= 10);
    let lists = files
        .iter()
        .find(|f| f["path"] == "crates/inkwell-core/src/lists.rs")
        .unwrap();
    assert_eq!(lists["by"].as_array().unwrap().len(), 2, "built and mended");
    assert!(files.iter().any(|f| f["by"][0] == "desk"));
    for f in files {
        let path = f["path"].as_str().unwrap();
        for by in f["by"].as_array().unwrap() {
            assert!(by == "desk" || known.contains(by.as_str().unwrap()), "{f}");
        }
        let v = s.json(&format!(
            "/api/changes?run={run}&file={}",
            path.replace('/', "%2F")
        ));
        for c in v["changes"].as_array().unwrap() {
            whole_patch(c["patch"].as_str().unwrap());
        }
    }

    let t = s.json(&format!("/api/tests?run={run}"));
    let tests = t["tests"].as_array().unwrap();
    assert!(tests.iter().all(|t| t["outcome"] == "ok"));
    assert!(
        tests.iter().any(|t| t["reds"].as_u64() > Some(0)),
        "one was red and turned green"
    );

    for key in [
        "spec",
        "agents",
        "decisions",
        "contracts",
        "open",
        "reds",
        "rules",
        "upkeep",
        "wave",
    ] {
        let doc = s.json(&format!("/api/document?run={run}&key={key}"));
        assert_eq!(doc["missing"], false, "{key}");
        assert!(!doc["text"].as_str().unwrap().is_empty(), "{key}");
    }
    let first = s.live().wait_for(&["\"machine\":{"]);
    let line = first
        .lines()
        .find_map(|l| l.strip_prefix("data: "))
        .unwrap();
    let m = &serde_json::from_str::<Value>(line).unwrap()["machine"];
    let others: HashSet<_> = m["holding"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["project"].to_string())
        .collect();
    assert_eq!(
        (others.len(), m["waiting"].as_array().unwrap().len()),
        (2, 1)
    );
    assert_eq!(m["waiting"][0]["mine"], true);
    assert_eq!(s.get("/api/changes?run=wf_99").0, 404);
}

/// The numbers above each part of a patch have to be those of its lines, or no reader can place them.
fn whole_patch(patch: &str) {
    let mut left = (0, 0);
    for l in patch.lines().skip(3) {
        if let Some(head) = l.strip_prefix("@@ -") {
            assert_eq!(left, (0, 0), "{patch}");
            let count = |s: &str| -> i64 {
                let s = s.split(' ').next().unwrap();
                s.split_once(',').map_or(1, |(_, n)| n.parse().unwrap())
            };
            let (old, new) = head.split_once(" +").unwrap();
            left = (count(old), count(new));
            continue;
        }
        match l.as_bytes().first() {
            Some(b'+') => left.1 -= 1,
            Some(b'-') => left.0 -= 1,
            _ => left = (left.0 - 1, left.1 - 1),
        }
    }
    assert_eq!(left, (0, 0), "{patch}");
}

#[test]
fn the_settings_are_told_without_the_hidden_word() {
    let d = Disk::configured();
    let config = CONFIG.replace("./load.sh", MARK);
    d.write(&d.root().join("wave-factory.toml"), &config);
    let v = of_project(&d).json("/api/settings");
    assert_eq!(v["project"]["locked"], json!(["gate_b"]));
    assert!(!v.to_string().contains(MARK));
}
