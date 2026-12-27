//! When `talk deliver` has nothing to do or cannot do it: it says nothing, and costs next to nothing.

use super::WAVE;
use super::deliver::{RUN, Session, deliver_in};
use crate::harness::{PLAIN, World, write};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Everything below the folder of all states, with its bytes.
fn files_in(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            all.extend(files_in(&path));
        } else {
            all.push((path.clone(), std::fs::read(&path).unwrap()));
        }
    }
    all.sort();
    all
}

/// A git that leaves a mark each time it is started.
fn marking_git(w: &World) -> PathBuf {
    let mark = w.dir.path().join("git-ran");
    w.fake_git(&format!("touch '{}'", mark.display()));
    mark
}

/// Whoever sends no messages gets none either: checkers judge alone. And nothing is asked or written for them.
#[test]
fn whoever_is_no_writer_of_a_wave_costs_nothing() {
    let s = Session::new();
    for (id, label) in [
        ("b1", "check PA safety"),
        ("b2", "scout PA"),
        ("b3", "second PA tests"),
        ("b4", "scope IN"),
        ("b5", "branch int/001-parser"),
        ("b6", "Look for the parser"),
        ("b7", ""),
    ] {
        s.agent(id, label);
    }
    s.say("desk", &["tell", "--to", "all", "x"]);
    s.say("desk", &["ask", "--to", "PA", "x"]);
    let mark = marking_git(&s.w);
    let state = s.w.dir.path().join("state");
    let before = files_in(&state);
    for id in [
        "b1", "b2", "b3", "b4", "b5", "b6", "b7", "unknown", "../../x",
    ] {
        assert_eq!(s.news(id), "", "{id}");
        assert_eq!(s.held(id), "", "{id}");
    }
    let mut own = s.call("a1", "PostToolUse", "Bash");
    own.as_object_mut().unwrap().remove("agent_id");
    assert_eq!(s.deliver(&own).out, "", "the desk's own call");
    assert_eq!(files_in(&state), before);
    assert!(!mark.exists(), "git was started");
}

#[test]
fn the_wave_of_a_run_is_looked_for_once() {
    let s = Session::new();
    s.agent("a1", "build PA");
    s.agent("a2", "fix PA");
    s.say("desk", &["tell", "--to", "all", "first"]);
    assert!(s.news("a1").contains("first"));
    let mark = marking_git(&s.w);
    // Neither git nor the large transcript is asked again, also for the run's other agents.
    std::fs::remove_file(s.transcript()).unwrap();
    s.w.git(&s.w.root, &["--version"]);
    assert!(mark.exists());
    std::fs::remove_file(&mark).unwrap();
    assert!(s.news("a2").contains("first"));
    assert!(!mark.exists(), "git was started");
}

/// The first agent may be quicker than the transcript, and nobody reads that again with each of its calls.
#[test]
fn a_run_that_was_no_wave_is_looked_at_again_later() {
    let s = Session::new();
    s.agent("a1", "build PA");
    s.say("desk", &["tell", "--to", "all", "x"]);
    let transcript = std::fs::read(s.transcript()).unwrap();
    std::fs::remove_file(s.transcript()).unwrap();
    assert_eq!(s.news("a1"), "");
    std::fs::write(s.transcript(), transcript).unwrap();
    assert_eq!(s.news("a1"), "", "it was looked at just now");
    let known = format!("state/wave-factory/talk-runs/{RUN}.json");
    write(&s.w.dir.path().join(known), "{\"looked\":1}");
    assert!(s.news("a1").contains("> x"));
}

/// The label alone makes no wave: somebody else's workflow may use the same words, in any folder.
#[test]
fn a_run_that_is_no_wave_starts_no_git_outside_of_a_project() {
    let w = World::empty();
    let mark = marking_git(&w);
    let s = Session::of(w);
    s.agent("a1", "build PA");
    assert_eq!(s.news("a1"), "", "there is no transcript");
    let gone = s.w.dir.path().join("gone");
    for args in [
        json!({ "wave": WAVE, "lanes": [], "project": { "root": s.w.root } }),
        json!({ "wave": WAVE, "lanes": [], "project": { "root": gone } }),
        json!({ "wave": WAVE, "lanes": [], "project": { "root": "." } }),
        json!({ "wave": "../x", "lanes": [], "project": { "root": s.w.root } }),
        json!("no wave"),
        Value::Null,
    ] {
        // What was found is remembered for a minute.
        let _ = std::fs::remove_dir_all(s.w.dir.path().join("state"));
        s.starts(args.clone());
        assert_eq!(s.news("a1"), "", "{args}");
        assert_eq!(s.held("a1"), "", "{args}");
    }
    assert!(!mark.exists(), "git was started");
}

/// A project that has never planned this wave has no messages of it.
#[test]
fn a_wave_that_was_never_planned_has_no_messages() {
    let s = Session::of(World::new(PLAIN));
    s.agent("a1", "build PA");
    s.starts(json!({ "wave": WAVE, "lanes": [], "project": { "root": s.w.root } }));
    assert_eq!(s.news("a1"), "");
    assert!(!s.w.state().join("results").exists());
}

#[test]
fn broken_and_huge_input_does_no_harm() {
    let s = Session::new();
    s.agent("a1", "build PA");
    s.say("desk", &["tell", "--to", "all", "x"]);
    let good = s.call("a1", "PostToolUse", "Bash");
    let with = |key: &str, value: Value| {
        let mut call = good.clone();
        call[key] = value;
        call.to_string().into_bytes()
    };
    let cut = good.to_string();
    for input in [
        Vec::new(),
        b"\xff\xfe\0".to_vec(),
        b"null".to_vec(),
        b"{}".to_vec(),
        cut.as_bytes()[..cut.len() / 2].to_vec(),
        "[".repeat(1 << 20).into_bytes(),
        with("agent_id", json!(7)),
        with("agent_id", json!(["a1"])),
        with("agent_id", json!("a/../a1")),
        with("agent_id", json!("x".repeat(1 << 20))),
        with("transcript_path", json!("")),
        with("transcript_path", json!("/")),
        with("transcript_path", json!(s.folder)),
        with("transcript_path", json!("a\0b.jsonl")),
        with("hook_event_name", json!("Stop")),
        with("hook_event_name", Value::Null),
    ] {
        let shown = String::from_utf8_lossy(&input[..input.len().min(200)]).into_owned();
        assert_eq!(deliver_in(&s.w, &s.w.root, &input).out, "", "{shown}");
    }
    // What a tool has answered can be large, and the message comes all the same.
    let large = with("tool_response", json!({ "stdout": "x\n".repeat(5 << 20) }));
    let ran = deliver_in(&s.w, &s.w.root, &large);
    assert!(ran.out.contains("WAVE FACTORY MESSAGE"));
}

/// Nothing of what lies on the disk can hold an agent up.
#[test]
fn broken_files_beside_the_messages_are_no_reason_to_speak() {
    let s = Session::new();
    s.agent("a1", "build PA");
    s.say("desk", &["tell", "--to", "all", "x"]);
    let folder = s.w.state().join("results").join(WAVE).join("talk");
    // A file where the folder shall be: nothing can be noted, so nothing is said, or it would come with every call.
    write(&folder, "");
    assert_eq!(s.news("a1"), "");
    std::fs::remove_file(&folder).unwrap();
    let record = folder.with_extension("jsonl");
    let good = std::fs::read(&record).unwrap();
    let mixed = [b"\xff\n{\n".as_slice(), &good].concat();
    std::fs::write(&record, mixed).unwrap();
    assert!(s.news("a1").contains("> x"));
    std::fs::write(&record, b"\0\0\0").unwrap();
    s.agent("a2", "fix PA");
    assert_eq!(s.news("a2"), "");
    write(&s.meta("a3"), "{");
    assert_eq!(s.news("a3"), "");
}
