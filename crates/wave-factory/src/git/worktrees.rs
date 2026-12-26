//! The worktrees of a repository. For most of what git does with one it reads the entries of all of them, in the folder
//! `worktrees` of the shared one, and it fails while another git is making one: `git worktree add` creates the entry's file
//! `commondir` and writes its line only afterwards, and it takes the file `locked` away at the end. Lanes start at the same
//! moment, so this happens. A lock of ours cannot help: checkers call git themselves, and the hooks of a project run inside of
//! `git worktree add`.

use super::{common_dir, failed, run};
use crate::fail::{Fail, OrBroken, Res, broken};
use crate::{locks, out, processes};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub head: String,
    /// None when no branch is checked out.
    pub branch: Option<String>,
}

/// Every worktree of the repository, the main checkout first.
pub fn worktrees(dir: &Path) -> Res<Vec<Worktree>> {
    let text = read_among(dir, &["worktree", "list", "--porcelain", "-z"])?;
    Ok(parse_worktrees(&text))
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
/// leaves the branch behind when it fails.
pub fn add_worktree(dir: &Path, folder: &Path, branch: &str) -> Res<()> {
    let folder = folder.display().to_string();
    read_among(dir, &["worktree", "add", &folder, branch]).map(|_| ())
}

/// Removes a worktree without changes, or the entry of one whose folder is gone. Its branch stays.
pub fn remove_worktree(dir: &Path, folder: &Path) -> Res<()> {
    let folder = folder.display().to_string();
    read_among(dir, &["worktree", "remove", &folder]).map(|_| ())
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
/// soon as that one is made.
fn read_among(dir: &Path, args: &[&str]) -> Res<String> {
    let mut met = BTreeSet::new();
    loop {
        let out = run(dir, args)?;
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            return Ok(text.trim_end_matches('\n').to_string());
        }
        let why = failed(dir, args, &out);
        let Some(file) = unread(dir, &out)? else {
            return Err(why);
        };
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
    let mut told = false;
    while is_empty(file)? {
        match processes::all().find(|pid| locks::has_open(*pid, file)) {
            Some(pid) if !told && began.elapsed() > Duration::from_secs(1) => {
                out::note(format!(
                    "waiting for git, which is making another worktree (pid {pid}, {})",
                    file.display()
                ));
                told = true;
            }
            Some(_) => {}
            // It may have been written since.
            None if !is_empty(file)? => {}
            None => return Err(half_made(file)),
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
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
