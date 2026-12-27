//! The worktrees of a repository. For most of what git does with one it reads the entries of all of them, in the folder
//! `worktrees` of the shared one, and it fails while another git is making one: `git worktree add` creates the entry's file
//! `commondir` and writes its line only afterwards, and it takes the file `locked` away at the end. Lanes start at the same
//! moment, so this happens. A lock of ours cannot help: checkers call git themselves, and the hooks of a project run inside of
//! `git worktree add`.

use super::{common_dir, failed, read, run, text};
use crate::fail::{Fail, OrBroken, Res, broken};
use crate::{files, locks, out, processes};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, Instant};

/// So long nothing is said about waiting: a worktree is normally made long before.
const SILENT: Duration = Duration::from_secs(1);

/// The first pause between two looks at a file whose line is missing; git writes it at once. Each further one is twice as long,
/// up to `LONGEST`: a git that has not written it by then may stand still, and looking costs time.
const PAUSE: Duration = Duration::from_millis(5);
const LONGEST: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub head: String,
    /// None when no branch is checked out.
    pub branch: Option<String>,
}

const LIST: [&str; 4] = ["worktree", "list", "--porcelain", "-z"];

/// Every worktree of the repository, the main checkout first.
pub fn worktrees(dir: &Path) -> Res<Vec<Worktree>> {
    Ok(parse_worktrees(&read_among(dir, &LIST, || true)?))
}

/// The same for whoever must not wait: it fails while another git is making a worktree.
pub fn worktrees_now(dir: &Path) -> Res<Vec<Worktree>> {
    Ok(parse_worktrees(&read(dir, &LIST)?))
}

/// The path of the first of [`worktrees`], by git's own rule. This reads no entry, so none that is broken is in the way.
pub fn first_worktree(dir: &Path) -> Res<PathBuf> {
    let common = common_dir(dir)?;
    Ok(match common.parent() {
        Some(checkout) if common.ends_with(".git") => checkout.into(),
        _ => common,
    })
}

/// Checks the branch, which must be there, out in a new folder. One call that also makes the branch could not be repeated: it
/// leaves the branch behind when it fails. The folder must not be there. When it is a checkout after a failure, the worktree is
/// made and a hook of the project failed: a second call would only say that the folder exists.
pub fn add_worktree(dir: &Path, folder: &Path, branch: &str) -> Res<()> {
    let path = folder.display().to_string();
    let is_to_do = || !folder.join(".git").exists();
    read_among(dir, &["worktree", "add", &path, branch], is_to_do).map(|_| ())
}

/// Removes a worktree without changes, or the entry of one whose folder is gone. Its branch stays.
pub fn remove_worktree(dir: &Path, folder: &Path) -> Res<()> {
    let folder = folder.display().to_string();
    read_among(dir, &["worktree", "remove", &folder], || true).map(|_| ())
}

fn parse_worktrees(text: &str) -> Vec<Worktree> {
    let mut found: Vec<Worktree> = Vec::new();
    for field in text.split('\0') {
        if let Some(path) = field.strip_prefix("worktree ") {
            found.push(Worktree {
                path: path.into(),
                head: String::new(),
                branch: None,
            });
        } else if let Some(last) = found.last_mut() {
            if let Some(head) = field.strip_prefix("HEAD ") {
                last.head = head.into();
            } else if let Some(branch) = field.strip_prefix("branch refs/heads/") {
                last.branch = Some(branch.into());
            }
        }
    }
    found
}

/// The same as [`super::read`] for a call that reads the entries of all worktrees: when it met one in the making, it runs again as
/// soon as that one is made, unless `is_to_do` says that the failed call has done its work all the same.
fn read_among(dir: &Path, args: &[&str], is_to_do: impl Fn() -> bool) -> Res<String> {
    let mut met = BTreeSet::new();
    loop {
        let out = run(dir, args)?;
        if out.status.success() {
            return Ok(text(&out.stdout));
        }
        let why = failed(dir, args, &out);
        let Some(file) = unread(dir, &out)? else {
            return Err(why);
        };
        if !is_to_do() {
            return Err(why);
        }
        if file.ends_with(COMMON) {
            until_written(&file)?;
        }
        // Whoever fails at the same file once more has another reason.
        if !met.insert(file) {
            return Err(why);
        }
    }
}

const COMMON: &str = "commondir";

/// The file of an entry that git names as the one it could not read, if it is one that is made or taken away while others may
/// be reading. git translates its messages, but not the path.
fn unread(dir: &Path, out: &Output) -> Res<Option<PathBuf>> {
    let text = String::from_utf8_lossy(&out.stderr);
    let named = text.lines().find_map(|line| {
        [COMMON, "locked"].into_iter().find_map(|file| {
            let (before, _) = line.rsplit_once(&format!("/{file}"))?;
            let (_, entry) = before.rsplit_once("worktrees/")?;
            (!entry.is_empty() && !entry.contains('/')).then(|| Path::new(entry).join(file))
        })
    });
    let Some(named) = named else {
        return Ok(None);
    };
    Ok(Some(common_dir(dir)?.join("worktrees").join(named)))
}

/// Waits until the line is in the file, or the file is gone. git has it open from the moment it is there until the line is
/// written, so an empty one that nobody has open stays empty: its git was killed in between.
fn until_written(file: &Path) -> Res<()> {
    let began = Instant::now();
    let file = &files::real(file);
    let mut pause = PAUSE;
    let mut told = BTreeSet::new();
    let mut maker = None;
    while is_empty(file)? {
        // To ask everybody means to read the open files of every process, so it is done only for a new one.
        maker = maker
            .filter(|pid| locks::has_open(*pid, file))
            .or_else(|| processes::all().find(|pid| locks::has_open(*pid, file)));
        match maker {
            Some(pid) if began.elapsed() > SILENT => {
                let is_paused = processes::is_paused(pid);
                if told.insert(is_paused) {
                    out::note(waiting(pid, file, is_paused));
                }
            }
            Some(_) => {}
            // It may have been written since.
            None if !is_empty(file)? => {}
            None => return Err(half_made(file)),
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(LONGEST);
    }
    Ok(())
}

fn waiting(pid: u32, file: &Path, is_paused: bool) -> String {
    let paused = if is_paused {
        format!(". It is paused and does not go on by itself: `kill -CONT {pid}` lets it go on")
    } else {
        String::new()
    };
    format!(
        "waiting for git, which is making another worktree (pid {pid}, {}){paused}",
        file.display()
    )
}

fn half_made(file: &Path) -> Fail {
    let entry = file.parent().unwrap_or(file);
    broken(format!(
        "git's entry for a worktree, {}, is half made, and no program of yours is at work on it: a git was stopped while it \
         made it. As long as it is there, git can neither list, add nor remove a worktree. Delete this folder, then repeat \
         this",
        entry.display()
    ))
}

fn is_empty(file: &Path) -> Res<bool> {
    match std::fs::metadata(file) {
        Ok(it) => Ok(it.len() == 0),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(false),
        Err(e) => Err(e).or_broken(|| format!("cannot look at {}", file.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worktree_list_is_read_with_and_without_a_branch() {
        let text = "worktree /home/alice/parser\0HEAD aa11\0branch refs/heads/main\0\0\
                    worktree /home/alice/parser-wt/001-core-PA\0HEAD bb22\0detached\0\0";
        let list = parse_worktrees(text);
        assert_eq!(list.len(), 2);
        assert_eq!(
            (list[0].branch.as_deref(), list[0].head.as_str()),
            (Some("main"), "aa11")
        );
        assert_eq!(
            list[1].path,
            PathBuf::from("/home/alice/parser-wt/001-core-PA")
        );
        assert_eq!(list[1].branch, None);
    }
}
