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
    let file = common_dir(dir)?.join("info/exclude");
    let doing = || format!("cannot write {}", file.display());
    let text = files::text(&file)?.unwrap_or_default();
    if text.lines().any(|l| l.trim() == line) {
        return Ok(());
    }
    std::fs::create_dir_all(file.parent().expect("a file in info/")).or_broken(doing)?;
    let gap = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let mut open = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&file)
        .or_broken(doing)?;
    open.write_all(format!("{gap}{line}\n").as_bytes())
        .or_broken(doing)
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

/// The agent that made the commit with this message: a wave's agents end it with the line `Wave-Agent: <label>`. None when no
/// agent did. A git that cannot be asked looks the same, but it is the one that gave the message.
///
/// It starts git once. Of many commits `git log --format='%(trailers:key=Wave-Agent,valueonly)'` tells it in one go.
pub fn wave_agent(message: &str) -> Option<String> {
    // A user's own separators would change what counts. The dashes below a commit's text mean nothing here.
    let mut git = command(Path::new("/"))
        .args(["-c", "trailer.separators=:", "interpret-trailers"])
        .args(["--parse", "--no-divider"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // It reads all before it writes, so neither waits for the other.
    let sent = git.stdin.take()?.write_all(message.as_bytes());
    let out = git.wait_with_output().ok()?;
    sent.ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let trailers = text.lines().filter_map(|line| line.split_once(':'));
    // A commit made of several has a line of each; the last one made it.
    let agents = trailers.filter(|(key, _)| key.eq_ignore_ascii_case("Wave-Agent"));
    let agent = agents.map(|(_, label)| label.trim()).next_back()?;
    (!agent.is_empty()).then(|| agent.to_string())
}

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

    #[test]
    fn the_agent_of_a_commit_is_read_from_its_last_paragraph() {
        for (message, agent) in [
            (
                "Read links\n\nWords.\n\nWave-Agent: build PA\n",
                Some("build PA"),
            ),
            (
                "Read links\n\nWave-Agent: fix IN post\nCo-Authored-By: Alice <alice@example.com>\n",
                Some("fix IN post"),
            ),
            (
                "Read links\n\nCo-Authored-By: Alice <alice@example.com>\nwave-agent:  build PA ",
                Some("build PA"),
            ),
            (
                "Two in one\n\nWave-Agent: build PA\nWave-Agent: fix PA\n",
                Some("fix PA"),
            ),
            (
                "With a line of dashes\n\n---\n\nWave-Agent: build PA\n",
                Some("build PA"),
            ),
            (
                "Cut off\n\nWave-Agent: build PA\n\nCo-Authored-By: Alice <alice@example.com>\n",
                None,
            ),
            ("Glued\nWave-Agent: build PA\n", None),
            ("Prose\n\nThe line Wave-Agent: build PA is missing.\n", None),
            ("Merge wave 001\n\nWave: 001-parser\n", None),
            ("Nobody\n\nWave-Agent:\n", None),
            ("", None),
        ] {
            assert_eq!(wave_agent(message).as_deref(), agent, "{message:?}");
        }
        let long = format!(
            "Long\n\n{}\nWave-Agent: build PA\n",
            "words and words\n".repeat(20_000)
        );
        assert_eq!(wave_agent(&long).as_deref(), Some("build PA"));
    }
}
