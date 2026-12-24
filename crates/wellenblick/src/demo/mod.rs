//! An invented wave for people who want to see the board before they have one of their own. Its transcripts have the
//! real shapes and go through the same parsers as a replay; nothing is written to disk.

mod actor;
mod answers;
mod changes;
mod commits;
mod computer;
mod documents;
mod lanes;
mod notes;
mod pictures;
mod reports;
mod story;
mod tests;

pub use computer::Invented;

use crate::changes::{Blob, Commit, Commits, Folder, Main, Patch, Side};
use crate::computer::Computer;
use crate::documents::Text;
use crate::gitlog::BranchLog;
use crate::launch::Launch;
use crate::lines::line_time;
use crate::locks::{Hold, Lock};
use crate::notes::Note;
use crate::plan::Plan;
use crate::project::Project;
use crate::redact::Redactor;
use crate::rules::Rules;
use crate::runs::{self, Ctx, Snapshot};
use crate::source::Source;
use crate::testfile::State;
use crate::testlog::Log;
use actor::Actor;
use changes::Made;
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
[areas.cli]
paths = ["crates/inkwell"]
[areas.core]
paths = ["crates/inkwell-core"]
[areas.html]
paths = ["crates/inkwell-html"]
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
[[program]]
name = "Pandoc"
note = "makes the pages that ours are compared with"
[release]
"#;

pub fn project() -> (Project, Rules) {
    let config = CONFIG.parse().expect("the demo's config is fixed text");
    let root = PathBuf::from(ROOT);
    let state = Path::new(HOME).join(".local/state");
    let p = Project {
        config: Some(CONFIG.into()),
        ..Project::from_config(&config, root.clone(), root, &state, Vec::new())
    };
    let red = Redactor::new(&p, Path::new(HOME)).0;
    let rules = Rules::new(&p, red);
    (p, rules)
}

/// A file in the invented project's state folder.
fn in_state(file: &str) -> String {
    project().0.state.join(file).display().to_string()
}

/// The invented project with its computer. Its folders are nowhere: what it needs comes from [`Demo`].
pub fn ctx() -> Ctx {
    let (p, rules) = project();
    let computer = Arc::new(
        Invented::new(&p.root, CONFIG)
            .with_notes(&notes::NOTES)
            .building(story::WAVE),
    );
    Ctx::new(
        p,
        rules,
        Path::new(HOME).join(".claude"),
        HOME.into(),
        computer,
    )
}

/// The whole wave. What the owner switches is on the computer of the invented project, and the documents show it.
pub fn wave(computer: Arc<dyn Computer>) -> Demo {
    story::wave(computer)
}

impl Demo {
    pub fn snapshot(&self, rules: &Arc<Rules>) -> Snapshot {
        runs::snapshot(rules, self, self.after, i64::MAX / 2)
    }

    /// The locks at this moment: beside the wave of the replay somebody works with the device.
    pub fn locks(&self) -> Vec<Lock> {
        let lock = |id: &str, who: &str| Lock {
            id: id.into(),
            state: if who.is_empty() {
                Hold::Free
            } else {
                Hold::Held
            },
            who: who.into(),
            since: (!who.is_empty()).then_some(self.taken),
        };
        vec![lock("gate", ""), lock("dev-pi", "alice")]
    }
}

/// The whole wave in memory, in the shapes the files have.
pub struct Demo {
    computer: Arc<dyn Computer>,
    agents: Vec<Actor>,
    desk: Actor,
    plan: Value,
    commits: Vec<Made>,
    gates: Vec<(String, Value)>,
    start: i64,
    end: i64,
    /// How long the desk goes on after the wave (ms).
    after: i64,
    /// When somebody took the device (ms): a little before the demo was opened.
    taken: i64,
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
        Ok(changes::logs(&self.commits, story::WAVE))
    }

    fn document(&self, file: &str) -> Option<Text> {
        let of_the_owner = [Note::Spec, Note::Open, Note::Rules];
        let text = match of_the_owner.iter().find(|note| note.path() == file) {
            Some(note) => self.computer.note(note).ok()??,
            None if file == Note::Wave(story::WAVE.into()).path() => notes::LISTS.to_string(),
            None => documents::text(file)?.to_string(),
        };
        Some((text.into_bytes(), self.start))
    }

    fn tests(&self, _: &str) -> Arc<Log> {
        let (red, mut log) = (project().1.red, Log::default());
        for record in tests::records(&self.agents, &self.gates) {
            log.add(&red, record.to_string().as_bytes());
        }
        Arc::new(log)
    }

    fn state(&self, commit: &str) -> Option<State<'_>> {
        Some(tests::state(commit))
    }

    fn span(&self, agent: &str) -> (i64, i64) {
        let mut times = Vec::new();
        self.transcript(agent, &mut |l| times.extend(line_time(l)));
        let first = times.first().copied().unwrap_or(0);
        (first, times.last().copied().unwrap_or(first))
    }

    fn commits(&self, _: &Plan, _: &Main) -> Result<Commits, String> {
        Ok(Commits {
            list: self.commits.iter().map(|m| m.commit.clone()).collect(),
            cut: false,
        })
    }

    fn patch(&self, commit: &Commit, path: &OsStr) -> Option<Patch> {
        let text = changes::patch(&self.commits, &commit.hash, path.to_str()?)?;
        Some((text, false))
    }

    /// The invented wave is over: everything is committed.
    fn folders(&self, _: &Plan, _: &[&str]) -> Vec<Folder> {
        Vec::new()
    }

    fn open_patch(&self, _: &Folder, _: &OsStr) -> Option<Patch> {
        None
    }

    fn blob(&self, _: &Commit, side: Side, path: &OsStr, most: usize) -> Option<Blob> {
        (path == pictures::FILE).then(|| pictures::blob(side, most))
    }

    fn open_blob(&self, _: &Folder, _: Side, _: &OsStr, _: usize) -> Option<Blob> {
        None
    }

    fn gates(&self, _wave: &str) -> Vec<(String, Value)> {
        self.gates.clone()
    }
}
