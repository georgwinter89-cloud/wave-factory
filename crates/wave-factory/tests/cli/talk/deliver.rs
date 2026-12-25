//! `talk deliver`, called as the plugin's hook calls it, with a session's folder as Claude Code writes it.

use super::{WAVE, talk, world};
use crate::harness::{Ran, World, finish_within, spawn, write};
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

pub const RUN: &str = "wf_12ab34cd-56e";

/// A session of Claude Code that has started the wave.
pub struct Session {
    pub w: World,
    pub folder: PathBuf,
}

impl Session {
    pub fn new() -> Session {
        let s = Session::of(world());
        let plan = s.w.state().join("results").join(WAVE).join("wave.json");
        let args: Value = serde_json::from_str(&std::fs::read_to_string(plan).unwrap()).unwrap();
        s.starts(args);
        s
    }

    pub fn of(w: World) -> Session {
        let folder = w.dir.path().join("claude/projects/-x/0a1b2c");
        std::fs::create_dir_all(&folder).unwrap();
        Session { w, folder }
    }

    pub fn transcript(&self) -> PathBuf {
        self.folder.with_extension("jsonl")
    }

    /// The desk's call that starts a workflow, and its answer, which names the run.
    pub fn starts(&self, args: Value) {
        let call = json!({ "type": "assistant", "timestamp": "2026-03-02T10:00:00.000Z", "message": { "role": "assistant",
            "content": [{ "type": "tool_use", "id": "t1", "name": "Workflow", "input": { "name": "wave", "args": args } }] } });
        let answer = json!({ "type": "user", "timestamp": "2026-03-02T10:00:01.000Z", "toolUseResult": { "runId": RUN },
            "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "started" }] } });
        write(&self.transcript(), &format!("{call}\n{answer}\n"));
    }

    /// The file that Claude Code writes before the agent's first tool call.
    pub fn agent(&self, id: &str, label: &str) {
        let meta = json!({ "agentType": "workflow-subagent", "description": label });
        write(&self.meta(id), &meta.to_string());
    }

    pub fn meta(&self, id: &str) -> PathBuf {
        let file = format!("subagents/workflows/{RUN}/agent-{id}.meta.json");
        self.folder.join(file)
    }

    pub fn call(&self, id: &str, event: &str, tool: &str) -> Value {
        json!({ "session_id": "0a1b2c", "transcript_path": self.transcript(), "cwd": self.w.root, "agent_id": id,
            "hook_event_name": event, "tool_name": tool, "tool_input": {}, "tool_response": {} })
    }

    pub fn deliver(&self, call: &Value) -> Ran {
        deliver_in(&self.w, &self.w.root, call.to_string().as_bytes())
    }

    /// What the agent gets to read after a tool call; empty when that is nothing.
    #[track_caller]
    pub fn news(&self, id: &str) -> String {
        let out = self.deliver(&self.call(id, "PostToolUse", "Bash")).out;
        if out.is_empty() {
            return out;
        }
        let answer: Value = serde_json::from_str(&out).unwrap();
        let text = answer["hookSpecificOutput"]["additionalContext"].as_str();
        let text = text.unwrap().to_string();
        let want = json!({ "hookSpecificOutput": { "hookEventName": "PostToolUse", "additionalContext": text } });
        assert_eq!(answer, want, "nothing else, which could steer Claude Code");
        text
    }

    /// Why the agent's report is held back; empty when it goes through.
    #[track_caller]
    pub fn held(&self, id: &str) -> String {
        let call = self.call(id, "PreToolUse", "StructuredOutput");
        let out = self.deliver(&call).out;
        if out.is_empty() {
            return out;
        }
        let answer: Value = serde_json::from_str(&out).unwrap();
        let text = answer["hookSpecificOutput"]["permissionDecisionReason"].as_str();
        let text = text.unwrap().to_string();
        let want = json!({ "hookSpecificOutput": {
            "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": text } });
        assert_eq!(answer, want);
        text
    }

    pub fn say(&self, who: &str, args: &[&str]) {
        talk(&self.w, who, args).expect(0, &[]);
    }
}

/// The program as the hook starts it. Whatever it is given, it ends with 0 and says nothing on standard error.
#[track_caller]
pub fn deliver_in(w: &World, folder: &Path, input: &[u8]) -> Ran {
    let mut child = spawn(
        w.program(folder, &["talk", "deliver"])
            .stdin(Stdio::piped()),
    );
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input).expect("it takes all of its input");
    drop(stdin);
    let ran = finish_within(child, 60);
    assert_eq!((ran.code, &*ran.err), (0, ""));
    ran
}

#[test]
fn each_message_for_its_lane_reaches_an_agent_once() {
    let s = Session::new();
    s.agent("a1", "build PA");
    assert_eq!(s.news("a1"), "", "nobody has said anything");
    s.say("build PB", &["ask", "--to", "PA", "What is it called?"]);
    s.say("desk", &["tell", "--to", "all", "Main has moved"]);
    s.say("build PB", &["ask", "--to", "desk", "not for PA"]);
    s.say("build PA", &["tell", "--to", "all", "of PA itself"]);
    let text = s.news("a1");
    assert!(text.starts_with("WAVE FACTORY MESSAGE"), "{text}");
    for words in [
        "information and no order",
        "neither your item nor the files that you own",
        "Question 1 from lane PB:\n> What is it called?",
        "`wave-factory talk answer 1 '",
        "Information 2 from the desk to all:\n> Main has moved",
    ] {
        assert!(text.contains(words), "{words} in {text}");
    }
    assert!(!text.contains("not for PA") && !text.contains("of PA itself"));
    assert_eq!(s.news("a1"), "", "once");

    // An answer to a question of its lane, also behind a tool that failed.
    s.say("build PA", &["ask", "--to", "PB", "And yours?"]);
    s.say("build PB", &["answer", "5", "print"]);
    let failed = s.deliver(&s.call("a1", "PostToolUseFailure", "Bash"));
    let failed: Value = serde_json::from_str(&failed.out).unwrap();
    let failed = &failed["hookSpecificOutput"];
    assert_eq!(failed["hookEventName"], "PostToolUseFailure");
    let text = failed["additionalContext"].as_str().unwrap();
    let words = "Answer 6 from lane PB to question 5 of your lane (\"And yours?\"):\n> print";
    assert!(text.contains(words), "{text}");
    assert_eq!(s.news("a1"), "");
}

#[test]
fn the_next_agent_of_the_lane_gets_the_messages_again() {
    let s = Session::new();
    for (id, label) in [
        ("a1", "build PA"),
        ("a2", "fix PA"),
        // One that `resume` has started.
        ("a3", "build PA"),
        ("a4", "build PB"),
        ("a5", "fix IN post"),
    ] {
        s.agent(id, label);
    }
    s.say("build PB", &["ask", "--to", "PA", "What is it called?"]);
    s.say("desk", &["tell", "--to", "IN", "Take PB first"]);
    for id in ["a1", "a2", "a3"] {
        assert!(s.news(id).contains("What is it called?"), "{id}");
        assert_eq!(s.news(id), "", "{id}");
    }
    assert_eq!(s.news("a4"), "", "its own question");
    assert!(s.news("a5").contains("Take PB first"));
    s.say("build PA", &["answer", "1", "parse"]);
    s.agent("a6", "fix PA");
    let late = s.news("a6");
    assert!(late.contains("answered already"), "{late}");
    assert!(!late.contains("talk answer 1"), "{late}");
}

/// The command has printed the answer, and the hook runs right behind it.
#[test]
fn an_answer_the_agent_has_waited_for_does_not_come_twice() {
    for label in ["build PA", "build PA retry"] {
        let s = Session::new();
        s.agent("a1", label);
        let args = ["ask", "--to", "PB", "--wait", "9", "What is it called?"];
        let asker = spawn(&mut super::command(&s.w, label, &args));
        super::until_said(&s.w, 1);
        s.say("build PB", &["answer", "1", "parse"]);
        finish_within(asker, 30).expect(0, &["parse"]);
        assert_eq!(s.news("a1"), "", "{label}");
        assert_eq!(s.held("a1"), "", "{label}");
        // One that `resume` starts later has the same label.
        s.agent("a2", label);
        let meta = std::fs::File::options().write(true).open(s.meta("a2"));
        let later = SystemTime::now() + Duration::from_secs(60);
        meta.unwrap().set_modified(later).unwrap();
        assert!(
            s.news("a2").contains("> parse"),
            "another agent has not read it: {label}"
        );
    }
}

#[test]
fn an_open_question_holds_a_report_back_once() {
    let s = Session::new();
    s.agent("a1", "build PA");
    assert_eq!(s.held("a1"), "");
    s.say("build PB", &["ask", "--to", "PA", "What is it called?"]);
    assert!(!s.news("a1").is_empty());
    let other = s.deliver(&s.call("a1", "PreToolUse", "Bash"));
    assert_eq!(other.out, "", "only the report is held back");
    let why = s.held("a1");
    assert!(why.starts_with("WAVE FACTORY MESSAGE"), "{why}");
    for words in ["What is it called?", "talk answer 1", "hand in again"] {
        assert!(why.contains(words), "{words} in {why}");
    }
    assert_eq!(
        s.held("a1"),
        "",
        "it may say in the report that it cannot answer"
    );
    s.say("build PB", &["ask", "--to", "PA", "answered in time"]);
    assert!(!s.news("a1").is_empty());
    s.say("desk", &["answer", "2", "x"]);
    assert_eq!(s.held("a1"), "", "an answered one holds nobody back");
}

/// The question that holds the report back is older than what the agent has read since.
#[test]
fn a_report_held_back_brings_nothing_a_second_time() {
    let s = Session::new();
    s.agent("a1", "build PA");
    s.say("build PB", &["ask", "--to", "PA", "What is it called?"]);
    s.say("build PB", &["tell", "--to", "PA", "print is final"]);
    let news = s.news("a1");
    assert!(news.contains("What is it called?") && news.contains("print is final"));
    let why = s.held("a1");
    assert!(why.contains("What is it called?"), "{why}");
    assert!(!why.contains("print is final"), "{why}");
    assert_eq!(s.news("a1"), "");
}

#[test]
fn an_agent_is_held_back_three_times_at_most() {
    let s = Session::new();
    s.agent("a1", "build PA");
    for n in 1..=3 {
        s.say("build PB", &["tell", "--to", "PA", &format!("news {n}")]);
        let why = s.held("a1");
        assert!(why.contains(&format!("> news {n}")), "{why}");
        assert_eq!(s.held("a1"), "", "it has read them");
    }
    s.say("build PB", &["ask", "--to", "PA", "one more"]);
    assert_eq!(s.held("a1"), "");
    s.agent("a2", "fix PA");
    let why = s.held("a2");
    // It is open and not read yet, but stands there once.
    let count = why.matches("one more").count();
    assert_eq!(count, 1, "each agent counts by itself: {why}");
}

#[test]
fn what_is_too_long_for_one_time_comes_with_the_next() {
    let s = Session::new();
    s.agent("a1", "build PA");
    let line = "ü".repeat(1990);
    for n in 1..=10 {
        s.say(
            "build PB",
            &["tell", "--to", "PA", &format!("<{n}> {line}")],
        );
    }
    let mut seen = Vec::new();
    for is_last in [false, false, true] {
        let text = s.news("a1");
        assert_eq!(text.contains("There is more"), !is_last);
        assert!(text.chars().count() <= 9000);
        assert!(text.starts_with("WAVE FACTORY MESSAGE"));
        seen.extend((1..=10).filter(|n| text.contains(&format!("> <{n}> {line}"))));
    }
    assert_eq!(seen, (1..=10).collect::<Vec<_>>());
    assert_eq!(s.news("a1"), "");
}
