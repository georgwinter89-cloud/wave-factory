//! Calling git. Everything goes through [`command`], so that a git hook's variables or a user's settings for the
//! terminal cannot change what the program reads.

use crate::fail::{Fail, OrBroken, Res, broken};
use crate::files;
use std::ffi::OsStr;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

pub fn command(dir: &Path) -> Command {
    let mut git = Command::new("git");
    git.arg("-C").arg(dir).args(["-c", "core.quotePath=false"]);
    for inherited in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_NAMESPACE",
        "GIT_PREFIX",
    ] {
        git.env_remove(inherited);
    }
    // `git status` would else lock the index of a worktree in which an agent is about to commit.
    git.env("GIT_OPTIONAL_LOCKS", "0").stdin(Stdio::null());
    git
}

/// What a git command printed, without the line end; its failure carries git's own words.
pub fn read(dir: &Path, args: &[&str]) -> Res<String> {
    let bytes = read_bytes(dir, args)?;
    Ok(String::from_utf8_lossy(&bytes)
        .trim_end_matches('\n')
        .to_string())
}

pub fn read_bytes(dir: &Path, args: &[&str]) -> Res<Vec<u8>> {
    let out = run(dir, args)?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(failed(dir, args, &out))
    }
}

/// A git question: what it printed when the answer is there (exit 0), None when there is none (exit 1). Anything else
/// is an error, so that a repository git cannot read is not taken for an empty one.
pub fn answer(dir: &Path, args: &[&str]) -> Res<Option<String>> {
    let out = run(dir, args)?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().into())),
        Some(1) => Ok(None),
        _ => Err(failed(dir, args, &out)),
    }
}

/// A git question whose exit code is the answer.
pub fn asks(dir: &Path, args: &[&str]) -> Res<bool> {
    Ok(answer(dir, args)?.is_some())
}

fn run(dir: &Path, args: &[&str]) -> Res<Output> {
    command(dir)
        .args(args)
        .output()
        .or_broken(|| "cannot run git".into())
}

fn failed(dir: &Path, args: &[&str], out: &Output) -> Fail {
    broken(format!(
        "git {} failed in {}: {}",
        args.join(" "),
        dir.display(),
        String::from_utf8_lossy(&out.stderr).trim()
    ))
}

/// The full hash of the commit `name` stands for, None when there is no such commit.
pub fn commit(dir: &Path, name: &str) -> Res<Option<String>> {
    resolve(dir, &format!("{name}^{{commit}}"))
}

/// Why a name that somebody gave stands for no commit.
pub fn no_commit(dir: &Path, name: &str) -> Res<String> {
    Ok(match commit(dir, "HEAD")? {
        None => "this repository has no commit yet: commit first".into(),
        Some(_) => format!("{name:?} is no commit of this repository"),
    })
}

/// The hash of the files a commit holds: two commits with the same tree have the same content.
pub fn tree(dir: &Path, name: &str) -> Res<Option<String>> {
    resolve(dir, &format!("{name}^{{tree}}"))
}

fn resolve(dir: &Path, name: &str) -> Res<Option<String>> {
    let args = ["rev-parse", "--verify", "--quiet", "--end-of-options", name];
    answer(dir, &args)
}

/// The hashes of a commit's parents, the first one first.
pub fn parents(dir: &Path, commit: &str) -> Res<Vec<String>> {
    let text = read(dir, &["rev-parse", &format!("{commit}^@")])?;
    Ok(text.lines().map(str::to_string).collect())
}

pub fn head(dir: &Path) -> Res<String> {
    commit(dir, "HEAD")?.ok_or_else(|| {
        broken(format!(
            "{} has no commit yet: make the first one",
            dir.display()
        ))
    })
}

/// The branch checked out in `dir`, None when no branch is.
pub fn branch(dir: &Path) -> Res<Option<String>> {
    answer(dir, &["symbolic-ref", "--short", "--quiet", "HEAD"])
}

/// A branch in the middle of a sentence.
pub fn phrase(branch: Option<&str>) -> String {
    branch.map_or("no branch".into(), |b| format!("the branch {b}"))
}

/// What a merge of two commits gives.
pub enum Merged {
    /// The hash of its files.
    Files(String),
    /// The paths git cannot decide.
    Conflicts(Vec<String>),
}

/// Merges the two without touching the checkout.
pub fn merged(dir: &Path, ours: &str, theirs: &str) -> Res<Merged> {
    let how = ["--write-tree", "-z", "--name-only", "--no-messages"];
    let args = [&["merge-tree"], &how[..], &[ours, theirs]].concat();
    let out = run(dir, &args)?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut fields = text
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(str::to_string);
    match (out.status.code(), fields.next()) {
        (Some(0), Some(files)) => Ok(Merged::Files(files)),
        (Some(1), Some(_)) => Ok(Merged::Conflicts(fields.collect())),
        _ => Err(failed(dir, &args, &out)),
    }
}

/// The paths of a list git ends with NUL.
pub fn paths(dir: &Path, args: &[&str]) -> Res<Vec<PathBuf>> {
    let bytes = read_bytes(dir, args)?;
    let names = bytes.split(|b| *b == 0).filter(|n| !n.is_empty());
    Ok(names.map(|n| OsStr::from_bytes(n).into()).collect())
}

/// The files in which `to` differs from the commit where it left `from`; of one that was moved both names.
pub fn changed_since(dir: &Path, from: &str, to: &str) -> Res<Vec<PathBuf>> {
    let range = format!("{from}...{to}");
    paths(dir, &["diff", "--name-only", "-z", "--no-renames", &range])
}

/// The files with uncommitted changes, each new one by itself, also in a new folder.
pub fn uncommitted(dir: &Path) -> Res<Vec<PathBuf>> {
    let how = ["-z", "--no-renames", "--untracked-files=all"];
    let entries = paths(dir, &[&["status", "--porcelain"], &how[..]].concat())?;
    // Two letters and a space stand before each path.
    let path =
        |entry: &PathBuf| Some(OsStr::from_bytes(entry.as_os_str().as_bytes().get(3..)?).into());
    let all: Option<Vec<PathBuf>> = entries.iter().map(path).collect();
    all.ok_or_else(|| {
        broken(format!(
            "cannot read what git status says of {}",
            dir.display()
        ))
    })
}

pub fn branch_exists(dir: &Path, branch: &str) -> Res<bool> {
    let name = format!("refs/heads/{branch}");
    asks(dir, &["show-ref", "--verify", "--quiet", &name])
}

/// The hash of the tag's own object, None when there is no such tag.
pub fn tag(dir: &Path, tag: &str) -> Res<Option<String>> {
    resolve(dir, &format!("refs/tags/{tag}"))
}

pub fn is_ancestor(dir: &Path, older: &str, newer: &str) -> Res<bool> {
    asks(dir, &["merge-base", "--is-ancestor", older, newer])
}

/// Uncommitted changes and untracked files, one per line as git names them; empty means clean.
pub fn changes(dir: &Path) -> Res<Vec<String>> {
    let text = read(dir, &["status", "--porcelain", "--untracked-files=normal"])?;
    Ok(text.lines().map(str::to_string).collect())
}

/// Where a worktree stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// None before the first commit.
    pub commit: Option<String>,
    /// None when no branch is checked out.
    pub branch: Option<String>,
    /// Whether there are uncommitted changes or untracked files.
    pub dirty: bool,
}

/// [`head`], [`branch`] and [`changes`] in one call, for whoever asks at each test program.
pub fn standing(dir: &Path) -> Res<Standing> {
    let how = ["--porcelain=v2", "--branch", "--untracked-files=normal"];
    let text = read(dir, &[&["status"], &how[..]].concat())?;
    let header = |key: &str| {
        let value = text.lines().find_map(|line| line.strip_prefix(key));
        // git writes `(initial)` and `(detached)` where there is none.
        value
            .filter(|value| !value.starts_with('('))
            .map(str::to_string)
    };
    Ok(Standing {
        commit: header("# branch.oid "),
        branch: header("# branch.head "),
        dirty: text.lines().any(|line| !line.starts_with('#')),
    })
}

/// The files that git ignores, a folder of them as one name with a slash at its end.
pub fn ignored(dir: &Path) -> Res<Vec<String>> {
    let how = ["--others", "--ignored", "--exclude-standard", "--directory"];
    let text = read_bytes(dir, &[&["ls-files", "-z"], &how[..]].concat())?;
    let names = text.split(|b| *b == 0).filter(|name| !name.is_empty());
    Ok(names
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect())
}

/// Whether git ignores the path, which need not be there.
pub fn ignores(dir: &Path, path: &str) -> Res<bool> {
    asks(dir, &["check-ignore", "--quiet", path])
}

/// Whether the file is in git's index.
pub fn tracks(dir: &Path, path: &str) -> Res<bool> {
    asks(dir, &["ls-files", "--error-unmatch", "--", path])
}

/// The changes as a short list for a message.
pub fn shorten(changes: &[String]) -> String {
    let shown: Vec<&str> = changes.iter().take(5).map(|c| c.trim()).collect();
    let more = changes.len().saturating_sub(shown.len());
    let rest = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    format!("{}{rest}", shown.join(", "))
}

/// The folder all worktrees share, usually `.git` of the main checkout.
pub fn common_dir(dir: &Path) -> Res<PathBuf> {
    Ok(PathBuf::from(read(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?))
}

/// Keeps files out of git in every worktree, without touching the project's own .gitignore. `line` is one of its lines.
pub fn exclude(dir: &Path, line: &str) -> Res<()> {
    exclude_noting(dir, line, &mut Excluded::default())
}

/// What [`exclude_noting`] has made and written: nothing when the line was there already.
#[derive(Debug, Default)]
pub struct Excluded {
    /// The list's folder, when it was not there before.
    pub folder: Option<PathBuf>,
    /// The list, without links; None when it was not opened to write. And whether it was not there before.
    pub file: Option<PathBuf>,
    pub is_new: bool,
    /// What was added at its end, and where in the file the line began. It has a line end in front when there was none.
    pub text: String,
    pub at: usize,
}

/// The same as [`exclude`]. `noted` says what was written also when it breaks off, on a full disk for example.
pub fn exclude_noting(dir: &Path, line: &str, noted: &mut Excluded) -> Res<()> {
    let folder = common_dir(dir)?.join("info");
    let file = folder.join("exclude");
    let doing = || format!("cannot write {}", file.display());
    let there = files::text(&file)?;
    let before = there.as_deref().unwrap_or_default();
    if before.lines().any(|l| l.trim() == line) {
        return Ok(());
    }
    match std::fs::create_dir(&folder) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        made => noted.folder = made.map(|()| Some(folder)).or_broken(doing)?,
    }
    let mut open = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&file)
        .or_broken(doing)?;
    // Only now: a link may have led to no file yet.
    noted.file = Some(files::real(&file));
    noted.is_new = there.is_none();
    let has_end = before.is_empty() || before.ends_with('\n');
    let gap = if has_end { "" } else { "\n" };
    noted.at = before.len() + gap.len();
    let text = format!("{gap}{line}\n");
    // A disk that is nearly full takes a part, and gives the error only for the rest.
    let part = open.write(text.as_bytes()).or_broken(doing)?;
    noted.text = String::from_utf8_lossy(&text.as_bytes()[..part]).into();
    open.write_all(&text.as_bytes()[part..]).or_broken(doing)?;
    noted.text = text;
    Ok(())
}

pub fn top(dir: &Path) -> Res<PathBuf> {
    Ok(PathBuf::from(read(dir, &["rev-parse", "--show-toplevel"])?))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub head: String,
    /// None when no branch is checked out.
    pub branch: Option<String>,
}

/// Every worktree of the repository, the main checkout first.
pub fn worktrees(dir: &Path) -> Res<Vec<Worktree>> {
    let text = read(dir, &["worktree", "list", "--porcelain", "-z"])?;
    Ok(parse_worktrees(&text))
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

/// The trailer that names the agent of a commit: a wave's agents end their messages with the line `Wave-Agent: <label>`.
pub const WAVE_AGENT: &str = "Wave-Agent";

/// The waves whose result is on `main`: `wave-factory merge` leaves a `Wave:` line in its commit.
pub fn merged_waves(dir: &Path, main: &str) -> Res<Vec<String>> {
    if commit(dir, main)?.is_none() {
        return Ok(Vec::new());
    }
    waves_in(dir, &[main])
}

/// The waves that the commit itself names as merged.
pub fn waves_of(dir: &Path, commit: &str) -> Res<Vec<String>> {
    waves_in(dir, &["-1", commit])
}

fn waves_in(dir: &Path, which: &[&str]) -> Res<Vec<String>> {
    let mut args = vec![
        "log",
        "--no-show-signature",
        "--format=%(trailers:key=Wave,valueonly)",
    ];
    args.extend(which);
    args.push("--");
    let text = read(dir, &args)?;
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    Ok(lines.map(str::to_string).collect())
}

#[cfg(test)]
mod tests;
