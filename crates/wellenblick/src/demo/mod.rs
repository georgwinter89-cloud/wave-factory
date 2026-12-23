//! An invented wave for people who want to see the board before they have one of their own. Its transcripts have the
//! real shapes and go through the same parsers as a replay; nothing is written to disk.

mod actor;
mod lanes;
mod story;

use crate::changes::{Commit, Commits, Folder, Patch};
use crate::gitlog::BranchLog;
use crate::launch::Launch;
use crate::plan::Plan;
use crate::project::Project;
use crate::redact::Redactor;
use crate::rules::Rules;
use crate::runs;
use crate::source::Source;
use crate::testlog::Log;
use actor::Actor;
use serde_json::{Value, json};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const RUN: &str = "wf_de300000-001";
const HOME: &str = "/home/alice";
const ROOT: &str = "/home/alice/inkwell";

const CONFIG: &str = r#"
[project]
name = "inkwell"
[wave]
worktrees = "../inkwell-wt"
[[precheck]]
name = "format"
run = "cargo fmt --all --check"
[[gate.a]]
name = "tests"
run = "cargo test --workspace"
[[gate.b]]
name = "end to end"
run = "./tests/end-to-end.sh"
[[device]]
name = "pi"
note = "the small computer on the shelf"
[release]
"#;

pub fn project() -> (Project, Rules) {
    let config = CONFIG.parse().expect("the demo's config is fixed text");
    let root = PathBuf::from(ROOT);
    let state = Path::new(HOME).join(".local/state");
    let p = Project::from_config(&config, root.clone(), root, &state, Vec::new());
    let red = Redactor::new(&p, Path::new(HOME)).0;
    let rules = Rules::new(&p, red);
    (p, rules)
}

/// A file in the invented project's state folder.
fn in_state(file: &str) -> String {
    project().0.state.join(file).display().to_string()
}

pub fn snapshot(rules: Rules) -> runs::Snapshot {
    let demo = story::wave();
    let after = demo.after;
    runs::snapshot(&Arc::new(rules), &demo, after, i64::MAX / 2)
}

/// The whole wave in memory, in the shapes the files have.
pub struct Demo {
    agents: Vec<Actor>,
    desk: Actor,
    plan: Value,
    branches: Vec<BranchLog>,
    gates: Vec<(String, Value)>,
    start: i64,
    end: i64,
    /// How long the desk goes on after the wave (ms).
    after: i64,
}

impl Source for Demo {
    fn id(&self) -> &str {
        RUN
    }

    fn journal(&self) -> String {
        let mut lines = vec![json!({ "type": "launched" })];
        for a in &self.agents {
            lines.push(
                json!({ "type": "started", "agentId": a.id, "label": a.label, "phase": a.phase }),
            );
            lines.push(json!({ "type": "result", "agentId": a.id, "result": a.answer }));
        }
        lines.iter().map(|l| format!("{l}\n")).collect()
    }

    fn metas(&self) -> Vec<(String, Value)> {
        let meta = |a: &Actor| json!({ "description": a.label, "model": a.model });
        self.agents
            .iter()
            .map(|a| (a.id.clone(), meta(a)))
            .collect()
    }

    fn transcript(&self, agent: &str, each: &mut dyn FnMut(&str)) {
        let of = self.agents.iter().filter(|a| a.id == agent);
        of.flat_map(|a| &a.lines).for_each(|l| each(l));
    }

    fn changed(&self, _agent: &str) -> i64 {
        self.end
    }

    fn desk(&self, each: &mut dyn FnMut(&str)) {
        self.desk.lines.iter().for_each(|l| each(l));
    }

    fn record(&self) -> Option<Value> {
        Some(json!({
            "status": "completed", "startTime": self.start, "durationMs": self.end - self.start,
        }))
    }

    fn last_change(&self) -> i64 {
        self.end
    }

    fn launch(&self) -> Option<Launch> {
        Some(Launch {
            t: self.start,
            args: Some(self.plan.clone()),
            script: None,
        })
    }

    fn stored_plan(&self, _wave: &str) -> Option<Value> {
        Some(self.plan.clone())
    }

    fn branches(&self, _: &Plan, _since: i64, _until: i64) -> Result<Vec<BranchLog>, String> {
        Ok(self.branches.clone())
    }

    fn tests(&self, _: &str) -> Arc<Log> {
        Arc::default()
    }

    fn span(&self, _agent: &str) -> (i64, i64) {
        (0, 0)
    }

    fn commits(&self, _: &Plan, _: i64) -> Result<Commits, String> {
        Ok(Commits::default())
    }

    fn patch(&self, _: &Commit, _: &OsStr) -> Option<Patch> {
        None
    }

    fn folders(&self, _: &Plan, _: &[&str]) -> Vec<Folder> {
        Vec::new()
    }

    fn open_patch(&self, _: &Folder, _: &OsStr) -> Option<Patch> {
        None
    }

    fn gates(&self, _wave: &str) -> Vec<(String, Value)> {
        self.gates.clone()
    }
}
