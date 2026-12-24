//! What the server answers, to whom, and that it leaves the project alone.

use super::server::{of_demo, of_project};
use super::{Agent, Disk, RUN, agent, append, args, call, changed_at, lines};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

fn small() -> Vec<Agent> {
    vec![
        agent(1, "build PA", "Build", 0, 600),
        agent(2, "check PA all", "Check", 610, 700),
    ]
}

/// Every file below a folder with its length and time of change.
fn tree(dir: &Path, out: &mut BTreeMap<String, (u64, std::time::SystemTime)>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let m = e.metadata().unwrap();
        out.insert(
            e.path().display().to_string(),
            (m.len(), m.modified().unwrap()),
        );
        if m.is_dir() {
            tree(&e.path(), out);
        }
    }
}

#[test]
fn a_project_is_served_and_nothing_is_written() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &small());
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    d.finished(&d.root(), RUN, 12);
    d.run(&d.root(), "wf_0f", &[agent(1, "write a poem", "", 0, 9)]);
    let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
    tree(&d.base(), &mut before);

    let s = of_project(&d);
    assert!(s.get("/").2.contains("<canvas id=\"board\">"));
    let info = s.json("/api/info");
    assert_eq!(
        (&info["project"], &info["devices"][0]["name"], &info["demo"]),
        (&json!("notes"), &json!("pi"), &json!(false))
    );
    let runs = s.json("/api/runs");
    assert_eq!(
        (runs.as_array().unwrap().len(), &runs[0]["wave"]),
        (1, &json!("002-search"))
    );
    let shot = s.json(&format!("/api/replay?run={RUN}&after=6"));
    assert_eq!(shot["agents"].as_array().unwrap().len(), 2);
    let events = s.json(&format!("/api/agent?run={RUN}&id=a0000001"));
    assert_eq!(events.as_array().unwrap().len(), 3);

    tree(&d.base(), &mut after);
    assert_eq!(before, after, "Wellenblick only reads");
}

#[test]
fn the_newest_wave_comes_first_even_without_a_known_start() {
    let d = Disk::configured();
    d.run(&d.root(), "wf_01", &small());
    d.launched(&d.root(), "wf_01", args("small", &d.root(), &[("PA", "")]));
    d.finished(&d.root(), "wf_01", 12);
    d.run(&d.root(), "wf_02", &small());
    let runs = of_project(&d).json("/api/runs");
    let shown: Vec<(&Value, bool)> = (runs.as_array().unwrap().iter())
        .map(|r| (&r["id"], r["start"] == 0))
        .collect();
    assert_eq!(shown, [(&json!("wf_02"), true), (&json!("wf_01"), false)]);
}

#[test]
fn wrong_ids_find_nothing() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &small());
    d.run(&d.root(), "wf_0f", &[agent(1, "write a poem", "", 0, 9)]);
    let s = of_project(&d);
    for (path, status) in [
        ("/api/replay?run=wf_99".to_string(), 404),
        ("/api/replay?run=wf_0f".into(), 404),
        ("/api/replay?run=..%2F..%2Fetc".into(), 404),
        ("/api/replay".into(), 400),
        (format!("/api/agent?run={RUN}&id=..%2Fjournal"), 400),
        ("/api/agent?run=wf_99&id=a1".into(), 404),
        ("/app/../Cargo.toml".into(), 404),
        ("/app/nothing.js".into(), 404),
        ("/etc/passwd".into(), 404),
    ] {
        assert_eq!(s.get(&path).0, status, "{path}");
    }
}

#[test]
fn only_this_computers_own_name_is_answered() {
    let s = of_demo();
    let port = s.port();
    for (host, status) in [
        (format!("Host: 127.0.0.1:{port}\r\n"), 200),
        (format!("Host: localhost:{port}\r\n"), 200),
        (format!("Host: example.org:{port}\r\n"), 403),
        (format!("Host: 127.0.0.1.example.org:{port}\r\n"), 403),
        ("Host: 127.0.0.1:1\r\n".into(), 403),
        ("Host: 127.0.0.1\r\n".into(), 403),
        (
            format!("Host: 127.0.0.1:{port}\r\nHost: example.org\r\n"),
            403,
        ),
    ] {
        assert_eq!(s.ask("/api/info", &host).0, status, "{host:?}");
    }
}

#[test]
fn every_answer_forbids_foreign_scripts() {
    let s = of_demo();
    for path in ["/", "/app/app.js", "/api/info", "/api/nothing"] {
        let (_, head, _) = s.get(path);
        for want in [
            "content-security-policy: default-src 'none'; script-src 'self'; style-src 'self';",
            "x-content-type-options: nosniff",
            "referrer-policy: no-referrer",
            "x-frame-options: deny",
            "cross-origin-resource-policy: same-origin",
        ] {
            assert!(head.contains(want), "{path} lacks {want}");
        }
    }
    assert!(
        s.get("/app/app.js")
            .1
            .contains("content-type: text/javascript")
    );
}

#[test]
fn a_project_without_transcripts_is_served_too() {
    let d = Disk::new();
    let s = of_project(&d);
    assert_eq!(s.json("/api/runs"), json!([]));
    assert_eq!(
        s.json("/api/info")["notes"][0]["key"],
        json!("note.no_config")
    );
    std::fs::remove_dir_all(d.claude()).unwrap();
    assert_eq!(s.json("/api/runs"), json!([]));
}

#[test]
fn the_live_stream_begins_with_a_snapshot_and_follows_the_files() {
    let d = Disk::configured();
    let mut list = small();
    list[1].answer = None;
    let dir = d.run(&d.root(), RUN, &list);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let s = of_project(&d);
    let mut stream = s.live();
    stream.wait_for(&["event: snapshot", "\"002-search\""]);
    let build = json!({ "command": "cargo build -p fresh" });
    let line = call(720, "toolu_new", "Bash", build);
    append(&dir.join("agent-a0000002.jsonl"), &lines(&[line]));
    stream.wait_for(&["cargo build -p fresh"]);
}

#[test]
fn what_is_kept_in_memory_is_given_out_only_while_it_holds() {
    let d = Disk::configured();
    let dir = d.run(&d.root(), RUN, &small());
    let s = of_project(&d);
    let replay = format!("/api/replay?run={RUN}");
    let events = || s.json(&replay)["events"].as_array().unwrap().len();
    let before = events();
    let more = call(
        720,
        "toolu_new",
        "Bash",
        json!({ "command": "cargo build" }),
    );
    append(&dir.join("agent-a0000002.jsonl"), &lines(&[more]));
    assert_eq!(events(), before + 1, "the wave still runs");

    let record = d.record(&d.root(), RUN);
    let just_over = json!({ "status": "completed", "startTime": crate::live::now_ms() - 60_000, "durationMs": 1000 });
    d.write(&record, &just_over.to_string());
    let after_it = format!("{replay}&after=6");
    let later = || s.json(&after_it)["events"].as_array().unwrap().len();
    let before = later();
    let more = call(
        730,
        "toolu_later",
        "Bash",
        json!({ "command": "cargo doc" }),
    );
    append(&dir.join("agent-a0000002.jsonl"), &lines(&[more]));
    assert_eq!(later(), before + 1, "its next hours are not over yet");

    let status = || s.json("/api/runs")[0]["status"].clone();
    d.finished(&d.root(), RUN, 12);
    changed_at(&record, 1_772_450_000_000);
    assert_eq!(status(), "completed");
    let text = std::fs::read_to_string(&record).unwrap();
    d.write(&record, &text.replace("completed", "failed"));
    changed_at(&record, 1_772_450_000_000);
    assert_eq!(
        status(),
        "completed",
        "an unchanged record is not read again"
    );
    changed_at(&record, 1_772_450_001_000);
    assert_eq!(status(), "failed");

    // A finished wave cannot change any more: its replay is not built again.
    let kept = events();
    std::fs::remove_file(dir.join("agent-a0000002.jsonl")).unwrap();
    assert_eq!(events(), kept);
}

#[test]
fn another_site_cannot_make_the_server_work() {
    let s = of_demo();
    let port = s.port();
    for (header, status) in [
        (String::new(), 200),
        ("Sec-Fetch-Site: same-origin\r\n".into(), 200),
        ("Sec-Fetch-Site: none\r\n".into(), 200),
        ("Sec-Fetch-Site: cross-site\r\n".into(), 403),
        ("Sec-Fetch-Site: same-site\r\n".into(), 403),
        (format!("Origin: http://127.0.0.1:{port}\r\n"), 200),
        (format!("Origin: http://localhost:{port}\r\n"), 200),
        ("Origin: https://example.org\r\n".into(), 403),
        ("Origin: http://127.0.0.1:1\r\n".into(), 403),
        ("Origin: null\r\n".into(), 403),
    ] {
        let asked = s.ask("/api/runs", &format!("{}{header}", s.host())).0;
        assert_eq!(asked, status, "{header:?}");
    }
    let link = format!("{}Sec-Fetch-Site: cross-site\r\n", s.host());
    assert_eq!(s.ask("/", &link).0, 200, "a link to the page itself works");
}

#[test]
fn the_demo_needs_no_project() {
    let s = of_demo();
    assert_eq!(s.json("/api/info")["demo"], json!(true));
    let runs = s.json("/api/runs");
    let id = runs[0]["id"].as_str().unwrap();
    assert!(
        !s.json(&format!("/api/replay?run={id}"))["events"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(s.get("/api/replay?run=wf_99").0, 404);
    // The wave is over, but the computer beside it is told as it is now.
    let first = s.live().wait_for(&["event: snapshot", "\"machine\":{"]);
    assert!(first.contains("\"run\":null"), "{first}");
    assert!(first.contains("tidepool"));
}
