//! What Wellenblick and `wave-factory machine` show: read from the kernel and from the queue's files, without a lock and
//! without a program, so that it can be asked every second.

use super::memory;
use super::owner::Owner;
use super::projects::{Listed, projects};
use super::queue;
use super::settings::Settings;
use super::slice::{Share, Slice};
use crate::locks::Holder;

/// What cannot be read is None and never 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// The limit of the slice in bytes. None until the first command of a protected project since the login: only then the
    /// slice is there, and it stays. What the limit will be says [`Settings::limit`].
    pub limit: Option<u64>,
    /// What programs in the slice need, in bytes, without the files that the kernel only keeps for them.
    pub used: Option<u64>,
    /// The same for each project, the greatest first.
    pub shares: Vec<Share>,
    /// How often the kernel has ended a program in the slice since the slice is there.
    pub killed: Option<u64>,
    /// The computer's memory in bytes, and what of it is free.
    pub total: Option<u64>,
    pub available: Option<u64>,
    /// None when there can be no queue here, or its files cannot be read.
    pub slots: Option<usize>,
    /// Those that came first in front.
    pub holding: Vec<Work>,
    pub waiting: Vec<Work>,
}

/// A compiler or a test program that has a slot or waits for one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    /// None when it was started outside of any project.
    pub project: Option<Owner>,
    /// The label of the wave's agent that started it, None for the desk or a person.
    pub agent: Option<String>,
    /// `crate serde`, `test lexer`.
    pub what: String,
    /// The process that holds the slot or waits; the program itself is its child.
    pub pid: u32,
    /// Unix seconds.
    pub since: u64,
}

impl Work {
    fn of(holder: Holder) -> Option<Work> {
        let task = holder.task?;
        let project = Owner {
            name: task.project,
            root: task.root,
        };
        Some(Work {
            project: Some(project).filter(|p| !p.name.is_empty()),
            agent: Some(holder.who).filter(|who| !who.is_empty()),
            what: task.what,
            pid: holder.pid,
            since: holder.since,
        })
    }
}

/// The projects that memory can belong to. When their list cannot be read, the numbers are still worth showing without the
/// folders; what is wrong with the list says [`projects`] to whoever asks for it.
fn owners() -> Vec<Owner> {
    let listed = projects().unwrap_or_default().into_iter();
    let owner = |project: Listed| Owner {
        name: project.name,
        root: project.path,
    };
    listed.map(owner).collect()
}

/// How it is now. A machine.toml that cannot be read counts as the defaults, as it does for the commands.
pub fn state() -> State {
    let slice = Slice::shared().ok();
    let slice = slice.as_ref();
    let line = queue::line();
    let slots = || Settings::in_force().settings.slot_count();
    let slots = line.is_ok().then(slots);
    let line = line.unwrap_or_default();
    let works = |holders: Vec<Holder>| holders.into_iter().filter_map(Work::of).collect();
    State {
        limit: slice.and_then(Slice::limit),
        used: slice.and_then(Slice::used),
        shares: slice.map(|s| s.shares(owners)).unwrap_or_default(),
        killed: slice.and_then(Slice::killed),
        total: memory::total(),
        available: memory::available(),
        slots,
        holding: works(line.holding),
        waiting: works(line.waiting),
    }
}
