//! A wave whose run stopped, with invented transcripts of Claude Code.

use crate::harness::{PLAIN, World, plugin_test, write};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime};
use wave_factory::transcripts::discover::slug;
use wave_factory::transcripts::script::args_in;

pub const WAVE: &str = "001-parser";
pub const RUN: &str = "wf_0a1b2c3d-4e5";

/// A planned wave and Claude Code's folder beside it.
pub struct Stopped {
    pub w: World,
    pub args: Value,
}

impl Stopped {
    pub fn new(size: &str, lanes: &[(&str, &str)]) -> Stopped {
        let w = World::new(PLAIN);
        let args = w.plan(WAVE, size, lanes).expect(0, &[]).out;
        let args = serde_json::from_str(&args).unwrap();
        std::fs::create_dir(w.dir.path().join("claude")).unwrap();
        Stopped { w, args }
    }

    /// A small wave whose builder has a worktree.
    pub fn small() -> Stopped {
        let s = Stopped::new("small", &[("PA", "src/")]);
        s.w.run(&["worktree", "add", "PA", WAVE, "main"])
            .expect(0, &[]);
        s
    }

    pub fn claude(&self) -> PathBuf {
        self.w.dir.path().join("claude")
    }

    pub fn sessions(&self) -> PathBuf {
        self.claude().join("projects").join(slug(&self.w.root))
    }

    pub fn run_dir(&self, run: &str) -> PathBuf {
        self.sessions().join("s1/subagents/workflows").join(run)
    }

    /// The run's journal, last changed an hour ago.
    pub fn journal(&self, run: &str, lines: &[Value]) {
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        write(&self.run_dir(run).join("journal.jsonl"), &text);
        self.age(run, 60);
    }

    pub fn age(&self, run: &str, minutes: u64) {
        let then = SystemTime::now() - Duration::from_secs(minutes * 60);
        for file in std::fs::read_dir(self.run_dir(run)).unwrap() {
            let file = std::fs::File::open(file.unwrap().path()).unwrap();
            file.set_modified(then).unwrap();
        }
    }

    /// Tells in the desk's session that it started `run` with this input of the Workflow tool, long ago: whatever a test
    /// writes is newer. Told again of the same run, the new input counts.
    pub fn launched(&self, run: &str, input: Value) {
        let at = "2020-03-02T10:00:00.000Z";
        let id = format!("toolu_{run}");
        let call = json!({ "type": "assistant", "timestamp": at, "message": { "role": "assistant", "content": [
            { "type": "tool_use", "id": id, "name": "Workflow", "input": input }] } });
        let answer = json!({ "type": "user", "timestamp": at, "toolUseResult": { "runId": run }, "message": { "role": "user",
            "content": [{ "type": "tool_result", "tool_use_id": id, "content": "Started." }] } });
        let file = self.sessions().join("s1.jsonl");
        let mut lines = std::fs::read_to_string(&file).unwrap_or_default();
        lines += &format!("{call}\n{answer}\n");
        write(&file, &lines);
    }

    pub fn record(&self, run: &str, record: Value) {
        let file = self.sessions().join(format!("s1/workflows/{run}.json"));
        write(&file, &record.to_string());
    }

    pub fn args<'a>(&self, claude: &'a str, more: &[&'a str]) -> Vec<&'a str> {
        [&["resume", WAVE, "--claude-dir", claude], more].concat()
    }

    #[track_caller]
    pub fn resume(&self, code: i32, words: &[&str]) -> String {
        self.resume_with(&[], code, words)
    }

    #[track_caller]
    pub fn resume_with(&self, more: &[&str], code: i32, words: &[&str]) -> String {
        let claude = self.claude().display().to_string();
        let ran = self.w.run(&self.args(&claude, more)).expect(code, words);
        format!("{}{}", ran.out, ran.err)
    }

    /// Where the script that goes on from [`RUN`] is written.
    pub fn script(&self) -> PathBuf {
        self.script_of(RUN)
    }

    pub fn script_of(&self, run: &str) -> PathBuf {
        let name = format!("factory/waves/{WAVE}.{run}.resume.js");
        self.w.root.join(name)
    }

    /// The arguments in the script that was written.
    pub fn written(&self) -> Value {
        self.written_of(RUN)
    }

    pub fn written_of(&self, run: &str) -> Value {
        args_in(&std::fs::read_to_string(self.script_of(run)).unwrap()).unwrap()
    }

    /// The agents the written script starts.
    pub fn starts(&self) -> Vec<String> {
        self.starts_of(RUN)
    }

    pub fn starts_of(&self, run: &str) -> Vec<String> {
        let accepts = plugin_test("accepts.mjs");
        let out = Command::new("node")
            .arg(accepts)
            .arg(self.script_of(run))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let said = String::from_utf8(out.stdout).unwrap();
        let labels = said.trim().splitn(3, ": ").nth(2).unwrap_or("");
        labels
            .split(", ")
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect()
    }
}

pub fn started(id: &str, label: &str) -> Value {
    json!({ "type": "started", "agentId": id, "label": label })
}

pub fn answered(id: &str, answer: Value) -> Value {
    json!({ "type": "result", "agentId": id, "result": answer })
}

pub fn built() -> Value {
    json!({ "summary": "Built.", "files": [], "tests": [], "test_count": "unchanged", "warnings": 0, "reds": [], "for_owner": [],
            "for_lanes": [], "shared_files": [], "later": [], "head": "a".repeat(40), "done": true })
}

pub fn a_finding() -> Value {
    json!({ "findings": [{ "severity": "low", "file": "src/lib.rs", "problem": "Wrong.", "fix": "Right." }] })
}
