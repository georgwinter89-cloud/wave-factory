//! Where a run's raw data comes from: files on disk or the invented wave of the demo. Everything after this point is
//! the same for both.

use crate::discover::{self, RunDir};
use crate::gates;
use crate::gitlog::{self, BranchLog};
use crate::launch::Launch;
use crate::plan::Plan;
use crate::runs::Ctx;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::Path;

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
}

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
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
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
