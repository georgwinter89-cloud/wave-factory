//! Finds the runs of a wave that is to go on, and says whether one still runs.

use crate::clock;
use crate::desk;
use crate::fail::{Fail, Res, broken, refused};
use crate::files;
use crate::processes;
use crate::project::Project;
use crate::transcripts::discover::{self, RunDir};
use crate::transcripts::json::text;
use crate::transcripts::launch::{self, Launches};
use crate::wavefile::args::Args;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

/// A command of an agent takes at most ten minutes, and its transcript is still while it runs.
const QUIET: u64 = 10 * 60 * 1000;
/// The record is written at the end of the run, and a few files beside it a moment later.
const CLOSING: i64 = 5 * 1000;

pub struct Last {
    pub at: RunDir,
    pub journal: String,
    pub record: Option<Value>,
    /// What the run was started with, the answers it took over from an earlier run included.
    pub args: Option<Value>,
    /// Whether it has started an agent, or may have: that cannot be read. One that has not may still be about to.
    pub has_begun: bool,
    /// Why nothing can be taken over from it.
    pub trouble: Option<Trouble>,
}

pub enum Trouble {
    /// Its journal or its record is there and cannot be read: nobody knows how it ended or what was answered.
    Unreadable(Fail),
    /// The script it went on with is gone, and with it the answers of the runs before it.
    NoScript(Fail),
}

impl Last {
    pub fn is_done(&self) -> bool {
        let done = |r: &Value| r.pointer("/result/done") == Some(&Value::Bool(true));
        self.record.as_ref().is_some_and(done)
    }

    /// Where its result can be read.
    pub fn result(&self) -> std::path::Display<'_> {
        self.at.record.as_deref().unwrap_or(&self.at.dir).display()
    }
}

/// Every run of the wave, the one that changed last first.
pub fn all(p: &Project, wave: &str, claude: &Path) -> Vec<Last> {
    let folders = discover::folders(claude, &p.root, &p.root);
    let mut all = discover::run_dirs(&folders);
    all.sort_by_cached_key(|r| std::cmp::Reverse(discover::last_change(&r.dir)));
    let mut launches = Launches::default();
    let of = |at| open(p, wave, at, &mut launches);
    all.into_iter().filter_map(of).collect()
}

/// The run with what is known of it, None when it is not one of this wave.
fn open(p: &Project, wave: &str, at: RunDir, launches: &mut Launches) -> Option<Last> {
    let mut trouble = None;
    let journal = discover::journal(&at.dir).unwrap_or_else(|e| {
        let what = at.dir.join("journal.jsonl");
        let why = broken(format!("cannot read {}: {e}", what.display()));
        trouble = Some(Trouble::Unreadable(why));
        String::new()
    });
    let record = at.record.as_deref().and_then(|file| {
        read_record(file).unwrap_or_else(|why| {
            trouble = Some(Trouble::Unreadable(why));
            None
        })
    });
    let launch = launches.find(&at.session_file, &at.id);
    let args = launch::args_of(record.as_ref(), launch.as_ref());
    let is_ours = match &args {
        Some(args) => {
            let root = args.pointer("/project/root").and_then(Value::as_str);
            text(args, "wave") == wave
                && root.is_some_and(|r| Path::new(r).canonicalize().is_ok_and(|r| r == p.root))
        }
        None => is_told(p, wave, &at.dir),
    };
    // Its own answers alone would let the agents of the runs before it start once more, and nobody would know why.
    if let (None, None, Some(file)) = (&args, &trouble, launch.and_then(|l| l.script)) {
        trouble = Some(Trouble::NoScript(refused(format!(
            "{} went on from an earlier run with the script {}, which cannot be read any more: nobody knows which \
             answers it held. Name the earlier run with --run",
            at.id,
            file.display()
        ))));
    }
    is_ours.then_some(Last {
        has_begun: args.is_none()
            || trouble.is_some()
            || discover::is_wave(&journal, args.as_ref()),
        at,
        journal,
        record,
        args,
        trouble,
    })
}

/// None when it is gone since. A record nobody can read must not pass for a run without one.
fn read_record(file: &Path) -> Res<Option<Value>> {
    let Some(text) = files::text(file)? else {
        return Ok(None);
    };
    serde_json::from_str(&text).map(Some).map_err(|e| {
        refused(format!(
            "the run's record {} cannot be read ({e}), so nobody knows how the run ended: look at it first",
            file.display()
        ))
    })
}

/// Whether an agent's task names the wave and the project, in the words the workflow begins it with.
fn is_told(p: &Project, wave: &str, run: &Path) -> bool {
    let wave = format!("in wave {wave} of the Rust project ");
    let root = format!("repository {} (", p.root.display());
    let files = std::fs::read_dir(run).into_iter().flatten().flatten();
    files
        .map(|e| e.path())
        .filter(|f| f.extension().is_some_and(|x| x == "jsonl"))
        .filter_map(|f| std::fs::File::open(f).ok())
        .any(|f| {
            let first = BufReader::new(f).lines().take(5).map_while(Result::ok);
            first
                .into_iter()
                .any(|l| l.contains(&wave) && l.contains(&root))
        })
}

/// Refuses while the run may still be at work: two runs would build in the same worktrees.
pub fn is_over(run: &Last) -> Res<()> {
    let changed = discover::last_change(&run.at.dir);
    // Only a record that can be read says that the run has ended.
    let ended = run.record.as_ref().and(run.at.record.as_deref());
    let ended = ended.map(discover::mtime_ms);
    let quiet = clock::now_ms().saturating_sub(changed.max(0) as u64);
    if ended.is_some_and(|t| changed <= t + CLOSING) || quiet >= QUIET {
        return Ok(());
    }
    Err(refused(format!(
        "the run {} still changes, {} seconds ago the last time. Stop the workflow if it runs; if its session is \
         gone, try again in {} minutes",
        run.at.id,
        quiet / 1000,
        (QUIET - quiet).div_ceil(60 * 1000)
    )))
}

#[cfg(target_os = "linux")]
fn labelled(pids: Vec<u32>) -> Vec<(u32, Option<String>)> {
    let label = |pid| processes::variable(pid, desk::AGENT);
    pids.into_iter().map(|pid| (pid, label(pid))).collect()
}

/// The kernel hides the environment of Apple's own programs (sh, bash, sleep), so such a command takes the label of
/// the nearest parent, or else of a process in its group, that shows one. A protected program that is left alone in
/// its group, with no parent that shows a label, stays unnamed.
#[cfg(target_os = "macos")]
fn labelled(pids: Vec<u32>) -> Vec<(u32, Option<String>)> {
    let own: Vec<(u32, Option<String>)> = pids
        .into_iter()
        .map(|pid| (pid, processes::variable(pid, desk::AGENT)))
        .collect();
    let in_group: BTreeMap<i32, String> = own
        .iter()
        .filter_map(|(pid, label)| Some((processes::group(*pid)?, label.clone()?)))
        .collect();
    let from_parents = |first: u32| {
        let mut parent = processes::parent(first);
        for _ in 0..32 {
            let up = parent.filter(|up| *up > 1)?;
            if let Some(label) = processes::variable(up, desk::AGENT) {
                return Some(label);
            }
            parent = processes::parent(up);
        }
        None
    };
    own.into_iter()
        .map(|(pid, label)| {
            let label = label
                .or_else(|| from_parents(pid))
                .or_else(|| in_group.get(&processes::group(pid)?).cloned());
            (pid, label)
        })
        .collect()
}

/// Refuses while commands of agents run in the wave's worktrees: they outlive the run that started them.
pub fn nobody_works(plan: &Args) -> Res<()> {
    let places = plan.places();
    let places: Vec<PathBuf> = places.iter().map(|w| files::real(w.worktree)).collect();
    let mut groups: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    let below = processes::all().filter(|pid| places.iter().any(|w| processes::is_below(*pid, w)));
    for (pid, who) in labelled(below.collect()) {
        let (Some(who), Some(group)) = (who, processes::group(pid)) else {
            continue;
        };
        let known = groups.entry(group).or_default();
        let one = format!("{} of {who}", processes::name(pid));
        if !known.contains(&one) {
            known.push(one);
        }
    }
    if groups.is_empty() {
        return Ok(());
    }
    let list = groups
        .iter()
        .map(|(group, all)| format!("\ngroup {group}: {}", all.join(", ")));
    Err(refused(format!(
        "agents' commands still run in the wave's worktrees:{}\nLet them end, or after the owner's yes stop each \
         group with `kill -- -<group>`, then repeat this",
        list.collect::<String>()
    )))
}
