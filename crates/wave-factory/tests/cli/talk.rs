//! The messages of a wave: `talk ask`, `answer`, `tell` and `show`. Whoever waits is in `wait`; what the hook delivers is in
//! `deliver`, through the plugin's script in `hook`, and when it says nothing in `silent`. What the desk lets a lane edit is in
//! `allow`.

mod allow;
mod deliver;
mod earlier;
mod hook;
mod silent;
mod two_ask;
mod wait;

use crate::harness::{PLAIN, Ran, World, finish, spawn, wait_for, write};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;

pub const WAVE: &str = "001-parser";

/// A project whose wave with the lanes PA and PB is planned.
pub fn world() -> World {
    let w = World::new(PLAIN);
    w.plan(WAVE, "lean", &[("PA", "src/a.rs"), ("PB", "src/b.rs")])
        .expect(0, &[]);
    w
}

/// `talk`, called by the agent with this label, or by the desk.
pub fn command(w: &World, who: &str, args: &[&str]) -> Command {
    let mut command = w.program(&w.root, &["talk"]);
    command.args(args).env("WAVE_FACTORY_WAVE", WAVE);
    if who != "desk" {
        command.env("WAVE_FACTORY_AGENT", who);
    }
    command
}

pub fn talk(w: &World, who: &str, args: &[&str]) -> Ran {
    Ran::of(command(w, who, args).output().unwrap())
}

fn file(w: &World) -> PathBuf {
    w.state().join("results").join(WAVE).join("talk.jsonl")
}

fn record(w: &World) -> Vec<Value> {
    let text = std::fs::read_to_string(file(w)).unwrap_or_default();
    let lines = text.lines().map(|l| serde_json::from_str(l).unwrap());
    lines.collect()
}

/// Waits until the record has so many messages.
fn until_said(w: &World, count: usize) {
    let file = file(w);
    wait_for("the message", || {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        (text.matches('\n').count() >= count).then_some(())
    });
}

#[test]
fn a_question_and_its_answers_are_in_the_record_and_shown() {
    let w = world();
    talk(&w, "desk", &["show"]).expect(0, &["has no message"]);
    talk(&w, "build PA", &["ask", "--to", "PB", "What is it called?"])
        .expect(0, &["question 1 to lane PB"]);
    talk(&w, "fix PB", &["answer", "1", "parse\nIt takes a &str"])
        .expect(0, &["the answer to question 1, to lane PA"]);
    talk(&w, "desk", &["answer", "1", "Yes, parse"]).expect(0, &[]);
    talk(&w, "build IN", &["tell", "--to", "all", "- PA is in"]).expect(0, &["message 4 to all"]);
    let mut lines = record(&w);
    for line in &mut lines {
        assert!(line["at"].as_u64().unwrap() > 1_700_000_000_000);
        line.as_object_mut().unwrap().remove("at");
    }
    let line = |n, kind, from, to, re: Option<u64>, text| json!({ "n": n, "kind": kind, "from": from, "to": to, "re": re, "text": text });
    let want = [
        line(1, "ask", "build PA", "PB", None, "What is it called?"),
        line(
            2,
            "answer",
            "fix PB",
            "PA",
            Some(1),
            "parse\nIt takes a &str",
        ),
        line(3, "answer", "desk", "PA", Some(1), "Yes, parse"),
        line(4, "tell", "build IN", "all", None, "- PA is in"),
    ];
    assert_eq!(lines, want);
    let shown = talk(&w, "check PA safety", &["show"]).expect(0, &[]).out;
    let places = [
        "1  question from build PA to lane PB",
        "\n> What is it called?",
        "2  answer to question 1, from fix PB to lane PA",
        "\n> It takes a &str",
        "3  answer to question 1, from the desk to lane PA",
        "4  information from build IN to all",
    ]
    .map(|words| {
        shown
            .find(words)
            .unwrap_or_else(|| panic!("{words} in {shown}"))
    });
    assert!(places.is_sorted(), "{shown}");
}

#[test]
fn show_can_leave_out_what_is_answered_and_what_concerns_others() {
    let w = world();
    for (who, args) in [
        ("build PA", &["ask", "--to", "PB", "first"][..]),
        ("build PA", &["ask", "--to", "desk", "second"]),
        ("desk", &["answer", "1", "third"]),
        ("desk", &["tell", "--to", "IN", "fourth"]),
        ("desk", &["ask", "--to", "PB", "fifth"]),
        ("desk", &["tell", "--to", "all", "sixth"]),
    ] {
        talk(&w, who, args).expect(0, &[]);
    }
    let shown = |args: &[&str]| -> Vec<&str> {
        let out = talk(&w, "desk", args).expect(0, &[]).out;
        let all = ["first", "second", "third", "fourth", "fifth", "sixth"];
        all.into_iter().filter(|word| out.contains(word)).collect()
    };
    assert_eq!(shown(&["show", "--open"]), ["second", "fifth"]);
    // The desk's answer went to PA, but to a question that PB was asked.
    assert_eq!(
        shown(&["show", "--to", "PB"]),
        ["first", "third", "fifth", "sixth"]
    );
    assert_eq!(
        shown(&["show", "--to", "PA"]),
        ["first", "second", "third", "sixth"]
    );
    assert_eq!(shown(&["show", "--to", "IN"]), ["fourth", "sixth"]);
    assert_eq!(shown(&["show", "--open", "--to", "PB"]), ["fifth"]);
    talk(&w, "desk", &["show", "--open", "--to", "IN"])
        .expect(0, &["no question without an answer that concerns lane IN"]);
}

/// Both have the file open before either can read it: without the lock they would take the same number.
#[test]
fn two_askers_at_the_same_moment_get_a_number_and_a_whole_line_each() {
    let w = world();
    let file = file(&w);
    write(&file, "");
    let held = std::fs::File::open(&file).unwrap();
    held.lock().unwrap();
    let long = "x".repeat(1900);
    let ask = |who: &str| spawn(&mut command(&w, who, &["ask", "--to", "desk", &long]));
    let both = ["build PA", "build PB"].map(ask);
    let real = file.canonicalize().unwrap();
    for asker in &both {
        let fds = format!("/proc/{}/fd", asker.id());
        wait_for("the asker at the record", || {
            let mut open = std::fs::read_dir(&fds).ok()?.flatten();
            let is_it = |target| target == real;
            open.any(|fd| std::fs::read_link(fd.path()).is_ok_and(is_it))
                .then_some(())
        });
    }
    assert_eq!(record(&w).len(), 0, "nobody writes without the lock");
    drop(held);
    let mut said = both.map(|child| finish(child).expect(0, &[]).out);
    said.sort();
    assert_eq!(
        said,
        [1, 2].map(|n| format!("factory: question {n} to the desk\n"))
    );
    let lines = record(&w);
    assert_eq!([&lines[0]["n"], &lines[1]["n"]], [1, 2]);
    assert!(lines.iter().all(|line| line["text"] == *long));
}

#[test]
fn the_help_leaves_out_what_only_the_hook_calls() {
    let ran = World::empty().run(&["talk", "--help"]);
    let ran = ran.expect(
        0,
        &[
            "ask", "answer", "await", "tell", "allow ", "allowed", "show", "wait",
        ],
    );
    assert!(!ran.out.contains("deliver"), "{}", ran.out);
}

#[test]
fn a_wrong_use_is_refused_and_leaves_no_message() {
    let w = world();
    talk(&w, "build PA", &["ask", "--to", "PB", "x"]).expect(0, &[]);
    talk(&w, "build PA", &["tell", "--to", "PB", "x"]).expect(0, &[]);
    let long = "ü".repeat(2001);
    let known = "PA, PB, IN, desk";
    for (who, args, code, words) in [
        ("build PA", &["ask", "--to", "XX", "x"][..], 2, known),
        ("build PA", &["ask", "--to", "all", "x"], 2, known),
        ("build PA", &["tell", "--to", "pb", "x"], 2, "desk, all"),
        (
            "build PA",
            &["ask", "--to", "PA", "x"],
            2,
            "you are lane PA yourself",
        ),
        (
            "desk",
            &["tell", "--to", "desk", "x"],
            2,
            "you are the desk yourself",
        ),
        ("build XX", &["tell", "--to", "PA", "x"], 2, known),
        ("build PA", &["ask", "--to", "PB", " \n "], 2, "empty"),
        (
            "build PA",
            &["ask", "--to", "PB", &long],
            2,
            "more than 2000",
        ),
        (
            "build PA",
            &["ask", "--to", "PB", "a\u{1b}[2J"],
            2,
            "control character",
        ),
        ("build PA", &["ask", "--to", "PB"], 2, "required"),
        (
            "build PB",
            &["answer", "7", "x"],
            2,
            "message 7 is not there",
        ),
        (
            "build PB",
            &["answer", "2", "x"],
            2,
            "message 2 is no question",
        ),
        (
            "build PA",
            &["answer", "1", "x"],
            1,
            "question 1 is for lane PB",
        ),
        ("build IN", &["answer", "1", "x"], 1, "only it or the desk"),
        ("scout PA", &["ask", "--to", "PB", "x"], 1, "only builders"),
        (
            "check PA safety",
            &["tell", "--to", "PA", "x"],
            1,
            "judges alone",
        ),
        ("second PB tests", &["answer", "1", "x"], 1, "only builders"),
        (
            "scope IN",
            &["tell", "--to", "all", "x"],
            1,
            "only builders",
        ),
        (
            "alice",
            &["tell", "--to", "all", "x"],
            1,
            "no agent of a wave",
        ),
        ("build PA", &["wait"], 1, "the desk's alone"),
        ("desk", &["wait", "--after=-1"], 2, "want minutes"),
    ] {
        talk(&w, who, args).expect(code, &[words]);
    }
    assert_eq!(record(&w).len(), 2);
}

#[test]
fn the_wave_is_named_by_the_option_or_the_variable() {
    let w = world();
    let tell = ["talk", "tell", "--to", "PA", "x"];
    w.run(&tell)
        .expect(2, &["--wave <wave>", "WAVE_FACTORY_WAVE"]);
    w.run(&["talk", "tell", "--wave", WAVE, "--to", "PA", "x"])
        .expect(0, &[]);
    w.run(&["talk", "--wave", WAVE, "show"]).expect(0, &["1  "]);
    talk(&w, "desk", &["show", "--wave", "002-other"]).expect(2, &["never planned"]);
    talk(&w, "desk", &["show", "--wave", "../001-parser"]).expect(2, &["the wave name"]);
}

#[test]
fn a_text_can_come_from_a_file() {
    let w = world();
    let path = w.dir.path().join("question.txt");
    let path = path.to_str().unwrap();
    let text = "Is it \"parse\" or 'read'?\n\n- $HOME stays as it is";
    write(path.as_ref(), &format!("{text}\n"));
    talk(&w, "build PA", &["ask", "--to", "PB", "--file", path]).expect(0, &[]);
    assert_eq!(record(&w)[0]["text"], text);
    talk(&w, "build PB", &["answer", "1", "--file", path]).expect(0, &[]);
    let ask = |file: &str| talk(&w, "build PA", &["ask", "--to", "PB", "--file", file]);
    ask("/dev/zero").expect(2, &["more than 2000"]);
    ask(&format!("{path}.gone")).expect(2, &["cannot read"]);
    let both = ["ask", "--to", "PB", "--file", path, "x"];
    talk(&w, "build PA", &both).expect(2, &["cannot be used with"]);
    assert_eq!(record(&w).len(), 2);
}

/// What the project forbids a text to hold, and what it lets through.
const RELEASE: &str = "[release]\nversion_file = \"Cargo.toml\"\nnotes = \"CHANGELOG.md\"\nforbid = [\"alice's\"]\n\
                       allow = [\"made up\", \"MADE UP\"]\n";

/// The message goes to other agents and lies on the disk: the pattern is named, never the value.
#[test]
fn a_text_with_a_secret_is_refused() {
    let w = World::new(&format!("{PLAIN}{RELEASE}"));
    w.plan(WAVE, "lean", &[("PA", "src/a.rs"), ("PB", "src/b.rs")])
        .expect(0, &[]);
    let token = format!("ghp_{}", "a1B2".repeat(10));
    // A key without its first line shows only in all of its lines together.
    let line = "Ab1/".repeat(16);
    let key = format!("{line}\n{line}\n{line}\n-----END PRIVATE {}-----", "KEY");
    for (text, name) in [
        (format!("Take {token}"), "GitHub token"),
        (key.clone(), "private key"),
        ("Look at alice's notes".into(), "[release] forbid, entry 1"),
    ] {
        let ran = talk(&w, "build PA", &["ask", "--to", "PB", &text]).expect(1, &[name]);
        let said = ran.out + &ran.err;
        assert!(!said.contains(&token) && !said.contains(&line), "{said}");
        assert!(!said.contains("alice"), "{said}");
    }
    assert!(!file(&w).exists());
    // The project allows a whole key by its last line.
    let allowed_key = key.replace("END ", "END MADE UP ");
    for text in [format!("made up: {token}"), allowed_key] {
        talk(&w, "build PA", &["ask", "--to", "PB", &text]).expect(0, &[]);
    }
}

/// Agents call it in their lane's worktree, whose config the lane may have changed.
#[test]
fn what_a_text_may_hold_is_up_to_the_config_of_main() {
    let w = World::new(&format!("{PLAIN}{RELEASE}"));
    w.plan(WAVE, "lean", &[("PA", "src/a.rs"), ("PB", "src/b.rs")])
        .expect(0, &[]);
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
    let lane = w.worktree(WAVE, "PA");
    let config = lane.join("wave-factory.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    let changed = text.replace("alice's", "bob's").replace("made up", "notes");
    assert_ne!(changed, text);
    write(&config, &changed);
    let ask = |text: &str| {
        let mut ask = command(&w, "build PA", &["ask", "--to", "PB", text]);
        Ran::of(ask.current_dir(&lane).output().unwrap())
    };
    ask("Look at alice's notes").expect(1, &["[release] forbid, entry 1"]);
    assert!(!file(&w).exists());
    ask("Look at bob's list").expect(0, &[]);
}

#[test]
fn a_wave_has_room_for_so_many_messages() {
    let w = world();
    let line = |n: u64| {
        json!({ "n": n, "at": 1, "kind": "tell", "from": "desk", "to": "all", "re": null, "text": "x" })
            .to_string()
            + "\n"
    };
    write(&file(&w), &(1..=499).map(line).collect::<String>());
    let tell = || talk(&w, "build PA", &["tell", "--to", "PB", "x"]);
    tell().expect(0, &["message 500"]);
    tell().expect(1, &["500 messages", "your report"]);
    assert_eq!(record(&w).len(), 500);
}

#[test]
fn a_broken_line_is_named_and_stops_nothing() {
    let w = world();
    talk(&w, "build PA", &["ask", "--to", "PB", "first"]).expect(0, &[]);
    let text = std::fs::read_to_string(file(&w)).unwrap();
    write(&file(&w), &format!("{text}{{\"n\": 2, \"at"));
    let ran = talk(&w, "desk", &["show"]).expect(0, &["line 2 of", "cannot be read"]);
    assert!(ran.out.contains("first") && !ran.out.contains("line 2"));
    talk(&w, "build PB", &["answer", "1", "second"]).expect(0, &["message 3"]);
    talk(&w, "desk", &["show"]).expect(0, &["first", "second", "line 2 of"]);
}
