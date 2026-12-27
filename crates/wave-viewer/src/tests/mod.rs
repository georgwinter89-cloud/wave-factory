//! Tests with invented transcripts in the shapes Claude Code writes. The project is always a small notes server of a
//! user called alice.

mod agents;
mod args;
mod bench;
mod changes;
mod changes_desk;
mod changes_git;
mod changes_limits;
mod commands;
mod computer;
mod config_change;
mod context;
mod demo;
mod discover;
mod documents;
mod gates;
mod gitlog;
mod knowledge;
mod launch;
mod live;
mod live_trouble;
mod locks;
mod long;
mod machine;
mod messages;
mod notes;
mod outcome;
mod page;
mod peer;
mod picture_addresses;
mod pictures;
mod pictures_limits;
mod post;
mod privacy;
mod programs;
mod programs_called;
mod project;
mod protected;
mod redact;
mod report;
mod routes;
mod server;
mod settings;
mod settings_disk;
mod settings_file;
mod settings_projects;
mod snapshot;
mod testfile;
mod testlog;
mod tokens;
mod transcript;
mod waits;
mod web;

use crate::computer::Computer;
use crate::ctx::Ctx;
use crate::project::Project;
use crate::redact::Redactor;
use crate::rules::Rules;
use crate::standing::Standing;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::TempDir;
use wave_factory::config::FILE;

pub const RUN: &str = "wf_0a1b2c3d-4e5";
pub const SESSION: &str = "11111111-2222-4333-8444-555555555555";

pub const CONFIG: &str = r#"
[project]
name = "notes"
[wave]
worktrees = "../notes-wt"
[[precheck]]
name = "format"
run = "cargo fmt --all --check"
[[gate.a]]
name = "tests"
run = "cargo test --workspace"
[[gate.b]]
name = "load"
run = "./load.sh"
[[device]]
name = "pi"
note = "the small computer on the shelf"
[release]
forbid = ["internal-[0-9]+"]
"#;

/// The rules of a project at /home/alice/notes that is not on the disk.
pub fn rules() -> Arc<Rules> {
    let p = Project::from_config(
        &CONFIG.parse().unwrap(),
        "/home/alice/notes".into(),
        "/home/alice/notes".into(),
        Path::new("/home/alice/.local/state"),
        Vec::new(),
    );
    let (red, notes) = Redactor::new(&p, Path::new("/home/alice"));
    assert!(notes.is_empty());
    Arc::new(Rules::new(&p, red))
}

/// 2026-03-02T10:00:00Z.
pub const T0: i64 = 1_772_445_600_000;

/// The time `seconds` after `T0` as a transcript writes it.
pub fn iso(seconds: i64) -> String {
    let (h, m, s) = (10 + seconds / 3600, seconds / 60 % 60, seconds % 60);
    format!("2026-03-02T{h:02}:{m:02}:{s:02}.000Z")
}

pub fn told(t: i64, origin: &str, text: &str) -> Value {
    json!({ "type": "user", "timestamp": iso(t), "origin": { "kind": origin },
            "message": { "role": "user", "content": text } })
}

pub fn call(t: i64, id: &str, tool: &str, input: Value) -> Value {
    json!({ "type": "assistant", "timestamp": iso(t), "message": { "role": "assistant",
            "content": [{ "type": "tool_use", "id": id, "name": tool, "input": input }],
            "usage": { "input_tokens": 10, "output_tokens": 5 } } })
}

pub fn result(t: i64, id: &str, text: &str, is_error: bool) -> Value {
    json!({ "type": "user", "timestamp": iso(t), "message": { "role": "user",
            "content": [{ "type": "tool_result", "tool_use_id": id, "content": text, "is_error": is_error }] } })
}

pub fn lines(v: &[Value]) -> String {
    v.iter().map(|l| format!("{l}\n")).collect()
}

/// Runs git as alice, whatever the computer's own git settings and environment say.
pub fn git(folder: &Path, args: &[&str]) -> String {
    let out = wave_factory::git::command(folder)
        .args([
            "-c",
            "user.name=alice",
            "-c",
            "user.email=alice@example.org",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git {args:?}: {said}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A project, its state and Claude Code's folder on the disk.
pub struct Disk {
    pub tmp: TempDir,
}

impl Disk {
    pub fn new() -> Self {
        let d = Disk {
            tmp: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(d.root()).unwrap();
        // A repository of its own: the temporary folder may lie inside another one.
        git(&d.root(), &["init", "-q", "-b", "main"]);
        fs::create_dir_all(d.claude().join("projects")).unwrap();
        d
    }

    pub fn configured() -> Self {
        let d = Disk::new();
        d.write(&d.root().join(FILE), CONFIG);
        d
    }

    /// A folder git finds no repository for, even when a folder above it is one.
    pub fn without_git() -> Self {
        let d = Disk::new();
        fs::remove_dir_all(d.root().join(".git")).unwrap();
        d.write(&d.root().join(".git"), "gitdir: /nowhere\n");
        d
    }

    pub fn base(&self) -> PathBuf {
        self.tmp.path().canonicalize().unwrap()
    }

    pub fn root(&self) -> PathBuf {
        self.base().join("alice/notes")
    }

    pub fn claude(&self) -> PathBuf {
        self.base().join("claude")
    }

    pub fn write(&self, path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn project(&self) -> Project {
        self.found().0
    }

    /// The project with the text of its config.
    fn found(&self) -> (Project, Option<String>) {
        Project::find(&self.root(), &self.base().join("state")).unwrap()
    }

    pub fn ctx(&self) -> Ctx {
        self.ctx_in(&self.root())
    }

    /// The same for a project in a folder of the checkout.
    pub fn ctx_in(&self, folder: &Path) -> Ctx {
        let config = fs::read_to_string(folder.join(FILE)).unwrap_or_default();
        let computer = Arc::new(crate::demo::Invented::new(folder, &config));
        self.ctx_of(folder, computer)
    }

    pub fn ctx_on(&self, computer: Arc<dyn Computer>) -> Ctx {
        self.ctx_of(&self.root(), computer)
    }

    fn ctx_of(&self, folder: &Path, computer: Arc<dyn Computer>) -> Ctx {
        let (p, _) = Project::find(folder, &self.base().join("state")).unwrap();
        let (rules, _) = crate::setup(&p, &self.base());
        Ctx::new(p, rules, self.claude(), self.base(), computer)
    }

    pub fn standing(&self, ctx: Ctx) -> Arc<Standing> {
        let (_, notes) = crate::setup(&ctx.project, &self.base());
        Arc::new(Standing::new(ctx, self.found().1, notes, "", false))
    }

    /// The desk's session.
    pub fn desk(&self, folder: &Path) -> PathBuf {
        self.sessions(folder).join(format!("{SESSION}.jsonl"))
    }

    /// The record of a run that finished.
    pub fn record(&self, folder: &Path, run: &str) -> PathBuf {
        let session = self.sessions(folder).join(SESSION);
        session.join("workflows").join(format!("{run}.json"))
    }

    /// The transcripts folder of a project folder.
    pub fn sessions(&self, folder: &Path) -> PathBuf {
        self.claude()
            .join("projects")
            .join(crate::discover::slug(folder))
    }

    /// A run started from `folder`, its agents as (id, label, phase, transcript, answer).
    pub fn run(&self, folder: &Path, run: &str, agents: &[Agent]) -> PathBuf {
        let dir = self
            .sessions(folder)
            .join(SESSION)
            .join("subagents/workflows")
            .join(run);
        let mut journal = vec![json!({ "type": "launched" })];
        for a in agents {
            journal.push(
                json!({ "type": "started", "agentId": a.id, "label": a.label, "phase": a.phase }),
            );
            if let Some(r) = &a.answer {
                journal.push(json!({ "type": "result", "agentId": a.id, "result": r }));
            }
            self.write(&dir.join(format!("agent-{}.jsonl", a.id)), &lines(&a.lines));
            self.write(
                &dir.join(format!("agent-{}.meta.json", a.id)),
                &json!({ "description": a.label, "model": "opus" }).to_string(),
            );
        }
        self.write(&dir.join("journal.jsonl"), &lines(&journal));
        dir
    }

    /// The desk's session that started the run with these arguments.
    pub fn launched(&self, folder: &Path, run: &str, args: Value) {
        let text = lines(&[
            told(-60, "human", "Please start the wave."),
            call(
                -5,
                "toolu_launch",
                "Workflow",
                json!({ "name": "wave", "args": args }),
            ),
            result(
                -4,
                "toolu_launch",
                &format!("Started.\nRun ID: {run}\nMore."),
                false,
            ),
        ]);
        self.write(&self.desk(folder), &text);
    }

    pub fn finished(&self, folder: &Path, run: &str, minutes: i64) {
        let record = json!({ "status": "completed", "startTime": T0, "durationMs": minutes * 60_000,
                             "agentCount": 1, "totalTokens": 1234 });
        self.write(&self.record(folder, run), &record.to_string());
    }
}

/// Makes a file, or every file of a folder, look as if it last changed at this time (ms).
pub fn changed_at(path: &Path, ms: i64) {
    let files: Vec<PathBuf> = match fs::read_dir(path) {
        Ok(dir) => dir.flatten().map(|e| e.path()).collect(),
        Err(_) => vec![path.to_path_buf()],
    };
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms as u64);
    for f in files {
        let file = fs::File::options().append(true).open(f).unwrap();
        file.set_modified(time).unwrap();
    }
}

pub fn append(file: &Path, text: &str) {
    use std::io::Write;
    let mut f = fs::File::options().append(true).open(file).unwrap();
    f.write_all(text.as_bytes()).unwrap();
}

pub struct Agent {
    pub id: String,
    pub label: String,
    pub phase: String,
    pub lines: Vec<Value>,
    pub answer: Option<Value>,
}

/// An agent that works from `from` to `to` (seconds after T0), runs one test, and answers.
pub fn agent(n: usize, label: &str, phase: &str, from: i64, to: i64) -> Agent {
    Agent {
        id: format!("a{n:07x}"),
        label: label.into(),
        phase: phase.into(),
        lines: vec![
            told(from, "none", &format!("You work here.\nITEM {label}")),
            call(
                from + 1,
                "toolu_1",
                "Bash",
                json!({ "command": "cargo test -p store" }),
            ),
            result(
                to,
                "toolu_1",
                "running 7 tests\ntest result: ok. 7 passed; 0 failed; 0 ignored",
                false,
            ),
        ],
        answer: Some(json!({ "done": true })),
    }
}

/// The arguments `wave-factory plan` prints, as far as the viewer reads them.
pub fn args(size: &str, root: &Path, lanes: &[(&str, &str)]) -> Value {
    let lanes: Vec<Value> = lanes
        .iter()
        .map(|(id, after)| {
            let after = (!after.is_empty()).then_some(after);
            json!({ "id": id, "title": format!("Work of {id}"), "after": after, "text": "…" })
        })
        .collect();
    let integrator = (size != "small").then(|| json!({ "id": "IN", "branch": "int/002-search" }));
    json!({ "wave": "002-search", "size": size, "goal": "Find notes", "base": "0".repeat(40), "lanes": lanes,
            "project": { "name": "notes", "root": root }, "integrator": integrator, "lenses": [] })
}

/// The journal's line of an agent that starts.
fn started(id: &str, label: &str) -> Value {
    json!({ "type": "started", "agentId": id, "label": label, "phase": "Build" })
}
