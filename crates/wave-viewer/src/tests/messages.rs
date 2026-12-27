//! The record of the messages, from the file to the answers for the page.

mod files;

use super::live::{Page, shown_runs};
use super::server::of_project;
use super::{Disk, RUN, T0, agent, append, args, call, result, rules};
use crate::messages::{Kind, Talk};
use crate::secrets::HIDDEN;
use serde_json::{Value, json};
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// Matches the project's own `forbid`.
const MARK: &str = "internal-4711";

/// A line of the record; `seconds` after the wave began.
fn line(n: u64, seconds: i64, kind: &str, from: &str, to: &str, re: Option<u64>) -> Value {
    json!({ "n": n, "at": T0 + seconds * 1000, "kind": kind, "from": from, "to": to, "re": re, "text": "Something." })
}

pub fn allow(n: u64, seconds: i64, to: &str, re: Option<u64>, files: &[&str]) -> Value {
    let mut line = line(n, seconds, "allow", "desk", to, re);
    line["files"] = json!(files);
    line
}

fn read(text: &str) -> Talk {
    Talk::parse(&rules().red, "", text.as_bytes())
}

fn numbers(talk: &Talk) -> Vec<u64> {
    talk.messages.iter().map(|m| m.n).collect()
}

pub fn record(d: &Disk) -> PathBuf {
    d.project().results().join("002-search/talk.jsonl")
}

/// A wave of one lane that is over, with these lines in its record.
fn wave(lines: &[Value]) -> Disk {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 600)]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    d.finished(&d.root(), RUN, 12);
    d.write(&record(&d), &super::lines(lines));
    d
}

/// The messages of a replay's events.
fn sent(shot: &Value) -> Vec<Value> {
    let events = shot["events"].as_array().unwrap().iter();
    events
        .filter(|e| e["who"] == "talk")
        .map(|e| e["msg"].clone())
        .collect()
}

#[test]
fn each_kind_of_line_is_read() {
    let all = [
        line(1, 1, "ask", "build PA", "CL", None),
        line(2, 2, "answer", "fix CL retry", "PA", Some(1)),
        line(3, 3, "tell", "fix IN post", "all", None),
        allow(5, 4, "PA", Some(1), &["src/a.rs", "tests/mod.rs"]),
    ];
    let talk = read(&super::lines(&all));
    let shown: Vec<_> = talk
        .messages
        .iter()
        .map(|m| (m.kind, &*m.lane, &*m.to, m.re, m.files.len()))
        .collect();
    assert_eq!(
        shown,
        [
            (Kind::Ask, "PA", "CL", None, 0),
            (Kind::Answer, "CL", "PA", Some(1), 0),
            (Kind::Tell, "IN", "all", None, 0),
            (Kind::Allow, "desk", "PA", Some(1), 2),
        ]
    );
    assert_eq!((talk.skipped, talk.more), (0, false));
}

#[test]
fn what_cannot_be_read_is_counted_and_the_rest_is_shown() {
    let good = |n| line(n, 1, "ask", "build PA", "CL", None);
    let mut without_reason = allow(3, 1, "PA", None, &["src/a.rs"]);
    without_reason["text"] = json!("");
    let mut long = good(4);
    long["text"] = json!("x".repeat(2001));
    let mut empty = good(4);
    empty["text"] = json!("");
    let mut files = good(4);
    files["files"] = json!(["src/a.rs"]);
    let mut far = good(4);
    far["at"] = json!(i64::MAX);
    let mut high = good(4);
    high["n"] = json!(1_000_001);
    let mut lane = allow(4, 1, "PA", None, &["src/a.rs"]);
    lane["from"] = json!("build CL");
    let mut control = line(4, 1, "tell", "build PA", "CL", None);
    control["text"] = json!("\u{1b}[2J");
    // `wave-factory` would let nobody edit these, so the page may show no such leave.
    let pages: Vec<String> = (0..100).map(|n| format!("docs/page-{n:03}.md")).collect();
    let pages: Vec<&str> = pages.iter().map(String::as_str).collect();
    let wrong = [
        line(4, 1, "shout", "build PA", "CL", None),
        line(4, 1, "ask", "build PA", "all", None),
        line(4, 1, "ask", "somebody", "CL", None),
        line(4, 1, "ask", "check PA safety", "CL", None),
        line(4, 1, "ask", "branch int/002-search", "CL", None),
        line(4, 1, "answer", "build PA", "CL", None),
        line(4, 1, "tell", "build PA", "../x", None),
        line(3, 1, "tell", "build PA", "CL", None),
        allow(4, 1, "IN", None, &["src/a.rs"]),
        allow(4, 1, "all", None, &["src/a.rs"]),
        allow(4, 1, "PA", None, &[]),
        allow(4, 1, "PA", None, &["../a.rs"]),
        allow(4, 1, "PA", None, &["/etc/a"]),
        allow(4, 1, "PA", None, &["a`b"]),
        allow(4, 1, "PA", None, &[".git/config"]),
        allow(4, 1, "PA", None, &pages),
        control,
        lane,
        long,
        empty,
        files,
        far,
        high,
        allow(4, 1, "PA", None, &["src/a.rs"; 501]),
    ];
    let mut text = super::lines(&[good(1), good(2), without_reason]);
    text += "a broken line\n\n{\"n\":4}\n";
    text += &super::lines(&wrong);
    text += &super::lines(&[good(9)]);
    let talk = read(&text);
    assert_eq!(numbers(&talk), [1, 2, 3, 9]);
    assert_eq!(talk.skipped as usize, 2 + wrong.len());
}

#[test]
fn half_a_last_line_waits_for_its_rest() {
    let all = super::lines(&[
        line(1, 1, "ask", "build PA", "CL", None),
        line(2, 2, "answer", "build CL", "PA", Some(1)),
    ]);
    let talk = read(&all[..all.len() - 20]);
    assert_eq!((numbers(&talk), talk.skipped), (vec![1], 0));
    let talk = read(all.trim_end());
    assert_eq!((numbers(&talk), talk.skipped), (vec![1, 2], 0));
    // Not even a letter that is cut in half stops the reader.
    let talk = Talk::parse(&rules().red, "", b"{\"n\":1,\"text\":\"\xc3");
    assert_eq!((numbers(&talk), talk.skipped), (vec![], 0));
}

#[test]
fn a_record_that_is_too_long_ends_at_its_bounds() {
    let many: Vec<Value> = (1..=501)
        .map(|n| line(n, 1, "tell", "build PA", "CL", None))
        .collect();
    let talk = read(&super::lines(&many[..500]));
    assert_eq!((talk.messages.len(), talk.more), (500, false));
    let talk = read(&super::lines(&many));
    assert_eq!((talk.messages.len(), talk.more), (500, true));

    let d = wave(&many[..1]);
    append(&record(&d), &" ".repeat(16 << 20));
    let answer = of_project(&d).json(&format!("/api/messages?run={RUN}"));
    assert_eq!(answer["more"], true);
}

#[test]
fn a_text_keeps_its_lines_and_hides_its_secrets() {
    // Put together here, so that no scan takes this file for one that holds a secret.
    let token = ["ghp", "_", &"a1B2".repeat(9)].concat();
    let mut first = line(1, 1, "ask", "build PA", "desk", None);
    first["text"] = json!(format!("One line.\nWhat is {token} for?\n<b>{MARK}</b>"));
    let second = allow(2, 2, "PA", Some(1), &[&format!("src/{MARK}.rs")]);
    let d = wave(&[first, second]);
    let shot = of_project(&d).json(&format!("/api/replay?run={RUN}"));
    let sent = sent(&shot);
    let whole = shot.to_string();
    assert!(!whole.contains(&token) && !whole.contains(MARK), "{whole}");
    assert_eq!(
        sent[0]["text"],
        format!("One line.\nWhat is {HIDDEN} for?\n<b>{HIDDEN}</b>")
    );
    assert_eq!(sent[1]["files"], json!([format!("src/{HIDDEN}.rs")]));
    assert!(sent[1].get("paths").is_none());
}

/// What was said before a wave went on after a stop is there from its beginning.
#[test]
fn a_replay_has_each_message_at_its_time() {
    let d = wave(&[
        line(1, -7200, "ask", "build PA", "desk", None),
        line(2, 60, "answer", "desk", "PA", Some(1)),
        line(3, 90_000, "tell", "desk", "PA", None),
    ]);
    let s = of_project(&d);
    let shot = s.json(&format!("/api/replay?run={RUN}"));
    let events = shot["events"].as_array().unwrap().iter();
    let events: Vec<&Value> = events.filter(|e| e["who"] == "talk").collect();
    let times: Vec<&Value> = events.iter().map(|e| &e["t"]).collect();
    assert_eq!(times, [&shot["from"], &json!(T0 + 60_000)]);
    assert_eq!(events[0]["msg"]["at"], T0 - 7_200_000);
    assert_eq!(
        (&events[1]["call"], &events[1]["msg"]["lane"]),
        (&json!("talk/2"), &json!("desk"))
    );
    let answer = s.json(&format!("/api/messages?run={RUN}"));
    assert_eq!(
        (
            &answer["missing"],
            &answer["skipped"],
            &answer["unreadable"]
        ),
        (&json!(false), &json!(0), &json!(false))
    );
}

#[test]
fn a_wave_without_a_record_says_so() {
    let d = wave(&[]);
    std::fs::remove_file(record(&d)).unwrap();
    let ask = || of_project(&d).json(&format!("/api/messages?run={RUN}"));
    assert_eq!(ask()["missing"], true);
    // What is no file is not opened, and a link leads nowhere.
    d.write(&d.base().join("elsewhere"), "a broken line\n");
    std::os::unix::fs::symlink(d.base().join("elsewhere"), record(&d)).unwrap();
    let answer = ask();
    assert_eq!(
        (
            &answer["unreadable"],
            &answer["missing"],
            &answer["skipped"]
        ),
        (&json!(true), &json!(false), &json!(0))
    );
}

/// The board has only the events: that something of the record is missing it learns from the count of what was not read.
#[test]
fn the_board_is_told_what_of_the_record_cannot_be_read() {
    let d = wave(&[line(1, 5, "ask", "build PA", "desk", None)]);
    append(&record(&d), "a broken line\n");
    let told = |p: &Page| (p.state().skipped, messages_of(p));
    let replay = || of_project(&d).json(&format!("/api/replay?run={RUN}"))["skipped"].clone();
    let mut p = fresh(&d);
    assert_eq!((told(&p), replay()), ((1, vec![1]), json!(1)));
    p.look(3);
    assert_eq!(told(&p), (1, vec![1]), "counted once");

    std::fs::remove_file(record(&d)).unwrap();
    std::fs::create_dir(record(&d)).unwrap();
    let mut p = fresh(&d);
    assert_eq!((told(&p), replay()), ((1, vec![]), json!(1)));
    std::fs::remove_dir(record(&d)).unwrap();
    d.write(
        &record(&d),
        &super::lines(&[line(1, 5, "tell", "build PA", "desk", None)]),
    );
    p.look(1);
    assert_eq!(told(&p), (0, vec![1]), "it can be read again");

    // Putting its rights right changes neither its size nor its time.
    let may = |mode| std::fs::set_permissions(record(&d), Permissions::from_mode(mode)).unwrap();
    may(0o000);
    let mut p = fresh(&d);
    assert_eq!(told(&p), (1, vec![]));
    may(0o600);
    p.look(1);
    assert_eq!(told(&p), (0, vec![1]), "it is tried again");
}

#[test]
fn a_running_wave_shows_each_message_once() {
    let d = Disk::configured();
    let mut a = agent(1, "build PA", "Build", 0, 60);
    a.answer = None;
    d.run(&d.root(), RUN, &[a]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let mut p = Page::new(&d, None);
    p.look(1);
    let sent = messages_of;
    assert!(sent(&p).is_empty());
    let one = |n| super::lines(&[line(n, 5, "tell", "build PA", "desk", None)]);
    d.write(&record(&d), &one(1));
    p.look(1);
    assert_eq!(sent(&p), [1]);
    let next = one(2);
    let (half, rest) = next.split_at(30);
    append(&record(&d), half);
    p.look(1);
    assert_eq!(sent(&p), [1]);
    append(&record(&d), rest);
    p.look(5);
    assert_eq!(sent(&p), [1, 2], "each once");
    assert_eq!(sent(&fresh(&d)), [1, 2], "a page that opens late has all");
}

/// After `resume` a new run goes on with the same wave, whose record nobody has touched since.
#[test]
fn a_run_that_goes_on_with_the_wave_has_its_messages() {
    let d = Disk::configured();
    let worker = |n| {
        let mut a = agent(n, "build PA", "Build", 0, 60);
        a.answer = None;
        [a]
    };
    let small = || args("small", &d.root(), &[("PA", "")]);
    d.run(&d.root(), RUN, &worker(1));
    d.launched(&d.root(), RUN, small());
    d.write(
        &record(&d),
        &super::lines(&[line(1, 5, "tell", "build PA", "desk", None)]),
    );
    let mut p = fresh(&d);
    assert_eq!(messages_of(&p), [1]);

    d.finished(&d.root(), RUN, 12);
    let next = "wf_0a1b2c3d-4e6";
    let again = [
        call(
            800,
            "toolu_again",
            "Workflow",
            json!({ "name": "wave", "args": small() }),
        ),
        result(
            801,
            "toolu_again",
            &format!("Started.\nRun ID: {next}\nMore."),
            false,
        ),
    ];
    append(&d.desk(&d.root()), &super::lines(&again));
    d.run(&d.root(), next, &worker(2));
    p.look(41);
    assert_eq!(shown_runs(&p).as_deref(), Some(next));
    assert_eq!(messages_of(&p), [1]);
}

/// The numbers of the messages that a live page has.
fn messages_of(p: &Page) -> Vec<u64> {
    let events = p.state().events;
    let numbers = events.iter().filter_map(|e| Some(e.msg.as_ref()?.n));
    numbers.collect()
}

fn fresh(d: &Disk) -> Page {
    let mut p = Page::new(d, None);
    p.look(1);
    p
}

#[test]
fn a_run_that_is_none_has_no_messages() {
    let s = of_project(&wave(&[]));
    for run in ["wf_ffffffff-000", "../../x", ""] {
        let (status, _, _) = s.get(&format!("/api/messages?run={run}"));
        assert_eq!(status, 404, "{run}");
    }
}
