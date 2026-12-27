//! Who changed which file: the commits of a wave's branches, and what its working agents have not committed yet. Every
//! word of it comes from git.

mod addresses;
mod commits;
mod desk;
mod folder;
mod pictures;
mod who;

pub use addresses::{Address, Addresses, picture, remembered};
pub use commits::{Commit, Commits, commits, patch_of};
pub use desk::Main;
pub use folder::{Folder, folders, patch_in};
pub use pictures::{Blob, Side, blob, blob_in, blob_of};
pub use who::{Writer, writers};

use self::pictures::{Given, Picture, TooMany};
use crate::long::{self, LONG};
use crate::messages::{LaneFiles, Talk, lane_files};
use crate::plan::Plan;
use crate::project::Project;
use crate::redact::Redactor;
use crate::runs::Found;
use crate::secrets;
use crate::source::Source;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use wave_factory::secrets::writing;

/// All patches of one answer together have at most this many bytes, and it lists this many changes.
const ANSWER: usize = 2 << 20;
const CHANGES: usize = 1000;
/// The most files a wave's list shows.
const FILES: usize = 5000;

/// A file that a commit or a worktree changed. Binary files have no numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Touched {
    /// As git names it, from the checkout on.
    pub path: std::ffi::OsString,
    pub added: Option<u64>,
    pub removed: Option<u64>,
}

/// Part of a patch, and whether something of it is missing.
pub type Patch = (String, bool);

#[derive(Serialize, Debug)]
pub struct FileList {
    files: Vec<FileInfo>,
    cut: bool,
}

#[derive(Serialize, Debug)]
struct FileInfo {
    path: String,
    added: Option<u64>,
    removed: Option<u64>,
    /// Who changed it, in their order, as [`Change::by`] calls them.
    by: Vec<String>,
    /// Also changed and not committed yet.
    open: bool,
    /// Its latest change (ms); nothing when nobody knows one.
    time: Option<i64>,
}

#[derive(Serialize, Debug)]
pub struct ChangeList {
    changes: Vec<ChangeInfo>,
    cut: bool,
    /// Where the addresses of its pictures lead. No word of that goes to the page.
    #[serde(skip)]
    pub addresses: Vec<(String, Address)>,
}

#[derive(Serialize, Debug)]
struct ChangeInfo {
    agent: Option<String>,
    who: String,
    commit: Option<String>,
    time: Option<i64>,
    subject: String,
    path: String,
    patch: Option<String>,
    cut: bool,
    picture: Option<Picture>,
}

/// Where a change can be read again.
enum At<'a> {
    Commit(&'a Commit),
    Folder(&'a Folder),
}

/// One change of one file.
struct Change<'a> {
    agent: Option<String>,
    who: String,
    time: Option<i64>,
    file: &'a Touched,
    /// The file as the page knows it.
    path: String,
    at: At<'a>,
}

impl Change<'_> {
    /// Who the page asks for to get this change: the agent's id, or for one without an agent what stands in `who`: the desk, a
    /// name that no agent of the wave has, or nothing where nobody can say it.
    fn by(&self) -> &str {
        self.agent.as_deref().unwrap_or(&self.who)
    }
}

/// What git has about a wave, and who may have done it.
pub struct Wave {
    commits: Commits,
    folders: Vec<Folder>,
    writers: Vec<Writer>,
    /// As [`inside`] gives it.
    inside: String,
}

/// The project's folder inside the checkout, with a slash behind it, or empty.
pub fn inside(project: &Project) -> String {
    let inside = project.root.strip_prefix(&project.checkout);
    match inside {
        Ok(p) if !p.as_os_str().is_empty() => format!("{}/", p.to_string_lossy()),
        _ => String::new(),
    }
}

/// A path as the page knows it: from the project's folder on, like every other one. The page's own words are only ever
/// compared with this.
pub fn shown(red: &Redactor, inside: &str, path: &str) -> String {
    match path.strip_prefix(inside) {
        Some(own) => red.redact(own),
        None => {
            let up = "../".repeat(Path::new(inside).components().count());
            red.redact(&format!("{up}{path}"))
        }
    }
}

impl Wave {
    pub fn read(project: &Project, src: &dyn Source, found: &Found) -> Wave {
        let (run, plan) = (&found.run, &found.plan);
        let writers = writers(src, &found.agents, run.live);
        // A run that nothing names the start of began with its first agent.
        let first = writers.iter().map(|w| w.start).filter(|t| *t > 0).min();
        let start = Some(run.start).filter(|t| *t > 0).or(first).unwrap_or(0);
        let main = Main {
            branch: &project.main,
            start,
            end: (!run.live).then_some(run.end),
        };
        let at_work: Vec<&str> = writers
            .iter()
            .filter(|w| w.end == i64::MAX)
            .map(|w| w.lane.as_str())
            .collect();
        Wave {
            // Git may fail here although it told the board its commits. The list is empty then, and says that something is
            // missing.
            commits: src.commits(plan, &main).unwrap_or_else(|_| Commits {
                cut: true,
                ..Commits::default()
            }),
            folders: src.folders(plan, &at_work),
            writers,
            inside: inside(project),
        }
    }

    /// Which files belong to which lane, and which of them the lanes' commits changed.
    pub fn lane_files(&self, red: &Redactor, plan: &Plan, talk: &Talk) -> LaneFiles {
        lane_files(red, &self.inside, plan, talk, &self.commits)
    }

    /// Every change in the order of the time; what is not committed yet comes last.
    fn changes(&self, red: &Redactor) -> Vec<Change<'_>> {
        let mut out = Vec::new();
        // Before the agents named themselves in their commits, one that nobody's time covers can be anybody's.
        let mut own = self.commits.list.iter().filter(|c| !c.on_main());
        let is_named = own.any(|c| !c.agent.is_empty());
        for c in &self.commits.list {
            let (agent, who) = who::of_commit(red, &self.writers, c, is_named);
            out.extend(c.files.iter().map(|file| Change {
                agent: agent.clone(),
                who: who.clone(),
                time: c.time.checked_mul(1000),
                path: shown(red, &self.inside, &file.path.to_string_lossy()),
                file,
                at: At::Commit(c),
            }));
        }
        // Two commits of one second stay in the order git gave them.
        out.sort_by_key(|c| c.time);
        for f in &self.folders {
            let (agent, who) = who::at_work(&self.writers, &f.lane);
            out.extend(f.files.iter().map(|(file, time)| Change {
                agent: agent.clone(),
                who: who.clone(),
                time: *time,
                path: shown(red, &self.inside, &file.path.to_string_lossy()),
                file,
                at: At::Folder(f),
            }));
        }
        out
    }

    /// Whether git had more to tell than was read.
    fn is_cut(&self) -> bool {
        self.commits.cut || self.folders.iter().any(|f| f.cut)
    }

    pub fn files(&self, red: &Redactor) -> FileList {
        let mut all: BTreeMap<String, FileInfo> = BTreeMap::new();
        let mut cut = self.is_cut();
        for c in self.changes(red) {
            if all.len() >= FILES && !all.contains_key(&c.path) {
                cut = true;
                continue;
            }
            let info = all.entry(c.path.clone()).or_insert_with(|| FileInfo {
                path: c.path.clone(),
                added: None,
                removed: None,
                by: Vec::new(),
                open: false,
                time: None,
            });
            let add = |sum: &mut Option<u64>, n: Option<u64>| {
                if let Some(n) = n {
                    *sum = Some(sum.unwrap_or(0).saturating_add(n));
                }
            };
            add(&mut info.added, c.file.added);
            add(&mut info.removed, c.file.removed);
            info.open |= matches!(c.at, At::Folder(_));
            info.time = info.time.max(c.time);
            if !info.by.iter().any(|by| by == c.by()) {
                info.by.push(c.by().to_string());
            }
        }
        FileList {
            files: all.into_values().collect(),
            cut,
        }
    }

    /// The changes of one file, of one agent, or of one agent to one file. `by` is what a file's `by` names, and also empty.
    pub fn patches(
        &self,
        red: &Redactor,
        src: &dyn Source,
        file: Option<&str>,
        by: Option<&str>,
    ) -> ChangeList {
        let wanted =
            |c: &Change| file.is_none_or(|f| c.path == f) && by.is_none_or(|by| c.by() == by);
        let (mut out, mut size, mut cut) = (Vec::new(), 0, self.is_cut());
        let mut given = Given::default();
        for c in self.changes(red).into_iter().filter(wanted) {
            if out.len() >= CHANGES || size >= ANSWER {
                cut = true;
                break;
            }
            let name = c.file.path.to_string_lossy();
            let is_binary = c.file.added.is_none();
            let patch = (!is_binary && !secrets::is_secret_file(&name))
                .then(|| match c.at {
                    At::Commit(commit) => src.patch(commit, &c.file.path),
                    At::Folder(folder) => src.open_patch(folder, &c.file.path),
                })
                .flatten();
            let (patch, short) = match patch {
                Some((text, short)) => {
                    let (head, shorter) = long::cut(&text, LONG);
                    (Some(red.patch(head, writing(&name))), short || shorter)
                }
                None => (None, false),
            };
            let picture = c.picture(red, src, &mut given).unwrap_or_else(|TooMany| {
                cut = true;
                None
            });
            size += patch.as_ref().map_or(0, String::len);
            let (commit, subject) = match c.at {
                At::Commit(commit) => (Some(red.line(&commit.short, 16)), &*commit.subject),
                At::Folder(_) => (None, ""),
            };
            out.push(ChangeInfo {
                agent: c.agent,
                who: c.who,
                commit,
                time: c.time,
                subject: red.line(subject, 200),
                path: c.path,
                patch,
                cut: short,
                picture,
            });
        }
        ChangeList {
            changes: out,
            cut,
            addresses: given.addresses,
        }
    }
}
