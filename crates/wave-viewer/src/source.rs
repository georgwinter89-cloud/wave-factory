//! Where a run's raw data comes from: files on disk or the invented wave of the demo. Everything after this point is
//! the same for both.

use crate::changes::{self, Blob, Commit, Commits, Folder, Main, Patch, Side};
use crate::ctx::Ctx;
use crate::discover::{self, RunDir};
use crate::documents::{self, Text};
use crate::gates;
use crate::gitlog::{self, BranchLog};
use crate::launch::Launch;
use crate::lines::{is_relayed_request, line_time};
use crate::messages::Talk;
use crate::plan::Plan;
use crate::tail::Tail;
use crate::testfile::{self, State};
use crate::testlog::Log;
use serde_json::Value;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::{Arc, PoisonError};

pub trait Source {
    fn id(&self) -> &str;
    fn journal(&self) -> String;
    /// Each agent's id and its meta file.
    fn metas(&self) -> Vec<(String, Value)>;
    fn transcript(&self, agent: &str, each: &mut dyn FnMut(&str));
    /// When an agent's transcript last changed (ms).
    fn changed(&self, agent: &str) -> i64;
    fn desk(&self, each: &mut dyn FnMut(&str));
    /// The run's record, once it finished.
    fn record(&self) -> Option<Value>;
    /// When anything of the run last changed (ms).
    fn last_change(&self) -> i64;
    fn launch(&self) -> Option<Launch>;
    /// The arguments `wave-factory plan` stored for the wave.
    fn stored_plan(&self, wave: &str) -> Option<Value>;
    /// The logs of the wave's branches, or why git has none.
    fn branches(&self, plan: &Plan, since: i64, until: i64) -> Result<Vec<BranchLog>, String>;
    fn gates(&self, wave: &str) -> Vec<(String, Value)>;
    /// What the lanes and the desk wrote to each other.
    fn talk(&self, wave: &str) -> Talk;
    /// The wave's test runs.
    fn tests(&self, wave: &str) -> Arc<Log>;
    /// The project's files as the commit of a test run has them, or the main branch when that one is gone.
    fn state(&self, commit: &str) -> Option<State<'_>>;
    /// When an agent wrote its first and its last line (ms).
    fn span(&self, agent: &str) -> (i64, i64);
    /// The commits of the wave's branches and those the desk made meanwhile, with their files.
    fn commits(&self, plan: &Plan, main: &Main) -> Result<Commits, String>;
    fn patch(&self, commit: &Commit, path: &OsStr) -> Option<Patch>;
    /// What these lanes' folders hold that is not committed yet.
    fn folders(&self, plan: &Plan, lanes: &[&str]) -> Vec<Folder>;
    fn open_patch(&self, folder: &Folder, path: &OsStr) -> Option<Patch>;
    /// The first `most` bytes of a file as a commit has it, or as it was before; None where it is not there.
    fn blob(&self, commit: &Commit, side: Side, path: &OsStr, most: usize) -> Option<Blob>;
    /// The same for a file that is not committed yet.
    fn open_blob(&self, folder: &Folder, side: Side, path: &OsStr, most: usize) -> Option<Blob>;
    /// One of the project's knowledge files, named from its folder on.
    fn document(&self, file: &str) -> Option<Text>;
}

/// Where the time of an agent's last line is looked for.
const LAST_LINES: u64 = 256 << 10;

/// A run in Claude Code's folders and the project's state folder.
pub struct Files<'a> {
    pub ctx: &'a Ctx,
    pub rd: &'a RunDir,
}

impl Source for Files<'_> {
    fn id(&self) -> &str {
        &self.rd.id
    }

    fn journal(&self) -> String {
        // One that cannot be read shows as a run without agents.
        discover::journal(&self.rd.dir).unwrap_or_default()
    }

    fn metas(&self) -> Vec<(String, Value)> {
        let mut out: Vec<(String, Value)> = fs::read_dir(&self.rd.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let id = name
                    .strip_prefix("agent-")?
                    .strip_suffix(".meta.json")?
                    .to_string();
                Some((id, read_json(&e.path())?))
            })
            .filter(|(id, _)| discover::valid_agent(id))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    fn transcript(&self, agent: &str, each: &mut dyn FnMut(&str)) {
        for_lines(&self.rd.dir.join(format!("agent-{agent}.jsonl")), each);
    }

    fn changed(&self, agent: &str) -> i64 {
        discover::mtime_ms(&self.rd.dir.join(format!("agent-{agent}.jsonl")))
    }

    fn desk(&self, each: &mut dyn FnMut(&str)) {
        for_lines(&self.rd.session_file, each);
    }

    fn record(&self) -> Option<Value> {
        read_json(self.rd.record.as_ref()?)
    }

    fn last_change(&self) -> i64 {
        discover::last_change(&self.rd.dir)
    }

    fn launch(&self) -> Option<Launch> {
        self.ctx.launch(self.rd)
    }

    fn stored_plan(&self, wave: &str) -> Option<Value> {
        read_json(&self.ctx.project.results().join(wave).join("wave.json"))
    }

    fn branches(&self, plan: &Plan, since: i64, until: i64) -> Result<Vec<BranchLog>, String> {
        gitlog::logs(&self.ctx.project.checkout, plan, since, until)
    }

    fn gates(&self, wave: &str) -> Vec<(String, Value)> {
        gates::records(&self.ctx.project.results(), wave)
    }

    fn talk(&self, wave: &str) -> Talk {
        let project = &self.ctx.project;
        let inside = changes::inside(project);
        Talk::of(&self.ctx.rules.red, &inside, &project.results(), wave)
    }

    fn tests(&self, wave: &str) -> Arc<Log> {
        let mut logs = self
            .ctx
            .tests
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        logs.of(&self.ctx.rules.red, &self.ctx.project.results(), wave)
    }

    fn state(&self, commit: &str) -> Option<State<'_>> {
        let project = &self.ctx.project;
        testfile::of_git(&project.checkout, &project.main, commit)
    }

    fn span(&self, agent: &str) -> (i64, i64) {
        let file = self.rd.dir.join(format!("agent-{agent}.jsonl"));
        let start = first_time(&file).unwrap_or(0);
        let last = Tail::from_end(file, LAST_LINES).lines();
        let end = last.iter().rev().find_map(|l| line_time(l));
        // A last line longer than that hides its time; when the file changed is as good.
        (start, end.unwrap_or_else(|| self.changed(agent)))
    }

    fn commits(&self, plan: &Plan, main: &Main) -> Result<Commits, String> {
        changes::commits(&self.ctx.project.checkout, plan, main)
    }

    fn patch(&self, commit: &Commit, path: &OsStr) -> Option<Patch> {
        changes::patch_of(&self.ctx.project.checkout, commit, path)
    }

    fn folders(&self, plan: &Plan, lanes: &[&str]) -> Vec<Folder> {
        changes::folders(&self.ctx.project.checkout, plan, lanes)
    }

    fn open_patch(&self, folder: &Folder, path: &OsStr) -> Option<Patch> {
        changes::patch_in(folder, path)
    }

    fn blob(&self, commit: &Commit, side: Side, path: &OsStr, most: usize) -> Option<Blob> {
        changes::blob_of(&self.ctx.project.checkout, commit, side, path, most)
    }

    fn open_blob(&self, folder: &Folder, side: Side, path: &OsStr, most: usize) -> Option<Blob> {
        changes::blob_in(folder, side, path, most)
    }

    fn document(&self, file: &str) -> Option<Text> {
        documents::open(&self.ctx.project.root, file)
    }
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}

/// The time of the first line of the agent's own that has one.
pub fn first_time(path: &Path) -> Option<i64> {
    let file = BufReader::new(File::open(path).ok()?);
    let mut lines = file.split(b'\n').take(20).map_while(Result::ok);
    lines.find_map(|l| {
        let line = String::from_utf8_lossy(&l);
        (!is_relayed_request(&line))
            .then(|| line_time(&line))
            .flatten()
    })
}

/// Every line of a file. A last line without its newline counts only when it is whole already.
fn for_lines(path: &Path, each: &mut dyn FnMut(&str)) {
    let Ok(file) = File::open(path) else { return };
    let mut r = BufReader::with_capacity(1 << 20, file);
    let mut buf = Vec::new();
    while r.read_until(b'\n', &mut buf).unwrap_or(0) > 0 {
        if buf.ends_with(b"\n") || serde_json::from_slice::<serde::de::IgnoredAny>(&buf).is_ok() {
            each(&String::from_utf8_lossy(&buf));
        }
        buf.clear();
    }
}
