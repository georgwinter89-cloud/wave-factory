//! `release publish`: the version, the tag, the push, the release on GitHub. Until the push is through, everything
//! can be and is taken back; after it, nothing is.

use super::checks::{self, Plan};
use super::undo::Work;
use super::version;
use crate::fail::{Fail, OrBroken, Res, refused, stopped};
use crate::git;
use crate::locks::Lock;
use crate::merge;
use crate::out;
use crate::project::Project;
use crate::shell;
use crate::signals;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const LOCK_FILE: &str = "Cargo.lock";

pub fn publish(p: &Project, version: &str, owner_said: &str) -> Res<u8> {
    let what = "wave-factory release publish";
    let said = merge::words(p, owner_said)?;
    let (p, lock) = &super::begin(p, what)?;
    let plan = checks::check(p, version, what)?;
    // From here on Ctrl-C only stops the next step, so that what was begun can be taken back.
    signals::watch();
    let mut work = Work::default();
    let ready = match prepare(p, &plan, &said, lock, &mut work) {
        Ok(ready) => ready,
        Err(why) => return Err(work.take_back(p, &plan, why)),
    };
    match push(p, &plan, &ready) {
        Push::Out => {}
        Push::Not(why) => return Err(work.take_back(p, &plan, why)),
        Push::Unknown(why) => return Err(unknown(p, &plan, &ready, &why)),
    }
    out::say(format!(
        "{} and {} are on {}",
        plan.main,
        plan.tag(),
        plan.remote.name_shown()
    ));
    release(p, &ready)
}

/// Everything the push and GitHub need.
struct Ready {
    /// What goes to main and to the tag, by hash: the names here may move on.
    refs: [String; 2],
    /// The hash of the tag's object.
    tag: String,
    /// What gh is told.
    gh: Vec<String>,
}

/// Sets the version, builds, commits and tags. The build comes after the version, so that the files carry it.
fn prepare(p: &Project, plan: &Plan, said: &str, lock: &Lock, work: &mut Work) -> Res<Ready> {
    if !plan.version_file.is(&plan.version) {
        let name = plan.version_file.shown();
        work.write(p, name, || plan.version_file.set(&plan.version))?;
        if !git::read(&p.root, &["ls-files", "--", LOCK_FILE])?.is_empty() {
            work.write(p, LOCK_FILE, || update_lock_file(p))?;
        }
    }
    signals::go_on()?;
    let artifacts = super::build(p, plan, lock)?;
    signals::go_on()?;
    checks::still_there(p, plan)?;
    let gh = gh_words(p, plan, &artifacts)?;
    let commit = commit(p, plan, said, work)?;
    let hash = tag(p, plan, said, &commit, work)?;
    signals::go_on()?;
    Ok(Ready {
        refs: [
            format!("{commit}:refs/heads/{}", plan.main),
            format!("{hash}:refs/tags/{}", plan.tag()),
        ],
        tag: hash,
        gh,
    })
}

/// Makes the tag and gives the hash of its object.
fn tag(p: &Project, plan: &Plan, said: &str, commit: &str, work: &mut Work) -> Res<String> {
    let (tag, title) = (plan.tag(), plan.title());
    let there = || refused(format!("somebody has made the tag {tag} meanwhile"));
    if git::tag(&p.root, &tag)?.is_some() {
        return Err(there());
    }
    let made = git::read(
        &p.root,
        &["tag", "--annotate", "-m", &title, "-m", said, &tag, commit],
    );
    let now = git::tag(&p.root, &tag)?;
    // A stopped git may have made it all the same; else a tag that is there now is somebody else's and stays.
    if made.is_ok() || is_ours(p, plan, commit)? {
        work.tag = now;
    } else if now.is_some() {
        return Err(there());
    }
    made?;
    work.tag.clone().ok_or_else(|| {
        refused(format!(
            "the tag {tag} is gone again: somebody has deleted it"
        ))
    })
}

/// Whether the tag of the release's name is the one this run has just asked for.
fn is_ours(p: &Project, plan: &Plan, commit: &str) -> Res<bool> {
    let tag = format!("refs/tags/{}", plan.tag());
    if git::commit(&p.root, &tag)?.as_deref() != Some(commit) {
        return Ok(false);
    }
    // A plain tag has no words of its own: git would show those of the commit.
    let words = [
        "for-each-ref",
        "--format=%(objecttype) %(contents:subject)",
        &tag,
    ];
    Ok(git::read(&p.root, &words)? == format!("tag {}", plan.title()))
}

/// Commits the version and nothing else, on exactly the commit that was checked. Gives the commit to publish, which
/// holds the version.
fn commit(p: &Project, plan: &Plan, said: &str, work: &mut Work) -> Res<String> {
    let commit = commit_changes(p, plan, said, work)?;
    let name = plan.version_file.shown();
    let text = git::read(&p.root, &["show", &format!("{commit}:{name}")])?;
    if !version::of(name, &text)?.is(&plan.version) {
        // git does not look at a file that is marked with --skip-worktree or --assume-unchanged.
        return Err(refused(format!(
            "git did not take the new version in {name} into the commit: `git ls-files -v {name}` says whether the file \
             is marked as one to pass over"
        )));
    }
    Ok(commit)
}

fn commit_changes(p: &Project, plan: &Plan, said: &str, work: &mut Work) -> Res<String> {
    let status = [
        "status",
        "--porcelain",
        "-z",
        "--no-renames",
        "--untracked-files=normal",
    ];
    let changed = git::read(&p.root, &status)?;
    let changed: Vec<&str> = changed.split('\0').filter_map(|e| e.get(3..)).collect();
    if let Some(other) = changed.iter().find(|path| !work.wrote(path)) {
        return Err(refused(format!(
            "the build changes {other}: what it makes belongs into .gitignore"
        )));
    }
    work.unchanged(p)?;
    if changed.is_empty() {
        return Ok(plan.head.clone());
    }
    let title = plan.title();
    let mut commit = vec!["commit", "--quiet", "-m", &title, "-m", said, "--"];
    commit.extend(&changed);
    work.committing = true;
    git::read(&p.root, &commit)?;
    // A hook, or somebody in another terminal, can have added to it: what goes out is what was looked at.
    let made = git::head(&p.root)?;
    if git::parents(&p.root, &made)? != [&plan.head[..]] {
        return Err(refused(format!(
            "{} has got another commit meanwhile",
            plan.main
        )));
    }
    let names = [
        "diff",
        "--name-only",
        "-z",
        "--no-renames",
        &plan.head,
        &made,
    ];
    let names = git::read(&p.root, &names)?;
    if let Some(other) = names.split('\0').find(|n| !n.is_empty() && !work.wrote(n)) {
        return Err(refused(format!(
            "a hook has put {other} into the release's commit"
        )));
    }
    work.unchanged(p)?;
    Ok(made)
}

/// Only the project's own packages change in it; the dependencies stay as the gate has tested them.
fn update_lock_file(p: &Project) -> Res<()> {
    let out = Command::new("cargo")
        .args(["update", "--workspace", "--offline"])
        .current_dir(&p.root)
        .stdin(Stdio::null())
        .output()
        .or_broken(|| "cannot run cargo".into())?;
    if out.status.success() {
        return Ok(());
    }
    Err(refused(format!(
        "cargo cannot bring {LOCK_FILE} to the new version (a package of the project may ask for the old one): {}",
        String::from_utf8_lossy(&out.stderr).trim()
    )))
}

/// How a push ended.
enum Push {
    Out,
    /// The remote has nothing of it.
    Not(Fail),
    /// It broke off, and the remote does not have it, or does not have it yet.
    Unknown(String),
}

/// Main and the tag together or not at all. The first push is a rehearsal that sends nothing: whatever fails there, a
/// connection, a hook, a main that somebody has moved, fails with nothing public.
fn push(p: &Project, plan: &Plan, ready: &Ready) -> Push {
    let not = |why| {
        let failed = || refused(format!("the push failed: {why}"));
        Push::Not(signals::caught().map_or_else(failed, stopped))
    };
    let rehearsal = push_with(p, plan, ready, &["--dry-run"]);
    if let Err((why, _)) = rehearsal {
        return not(why);
    }
    if let Err(stop) = signals::go_on() {
        return Push::Not(stop);
    }
    // The hook has said yes in the rehearsal.
    let Err((why, refusal)) = push_with(p, plan, ready, &["--porcelain", "--no-verify"]) else {
        return Push::Out;
    };
    if refusal {
        return not(why);
    }
    // The line can break after the remote has taken everything: then the version is out and must not be taken back.
    // Asked at the address git pushes to, which can be another one than it fetches from.
    let name = format!("refs/tags/{}", plan.tag());
    let there = git::read(&p.root, &["ls-remote", &plan.remote.address, &name]);
    if there.is_ok_and(|text| text.split_whitespace().next() == Some(&ready.tag)) {
        out::say(format!(
            "the push reported an error, but {} has the tag: going on ({why})",
            plan.remote.name_shown()
        ));
        return Push::Out;
    }
    // A remote without the tag proves nothing: it may still be at work on what it has got.
    Push::Unknown(why)
}

/// The error holds git's words, and whether the remote itself has said no.
fn push_with(p: &Project, plan: &Plan, ready: &Ready, how: &[&str]) -> Result<(), (String, bool)> {
    let [main, tag] = &ready.refs;
    let done = git::command(&p.root)
        .arg("push")
        .args(how)
        .args(["--atomic", "--no-follow-tags", &plan.remote.name, main, tag])
        .output();
    match done {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err((
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
            is_refusal(&String::from_utf8_lossy(&out.stdout)),
        )),
        Err(e) => Err((format!("cannot run git: {e}"), false)),
    }
}

/// Whether the lines of `push --porcelain` say that a ref was refused. A `!` alone does not: git writes it also when the
/// remote went away without an answer.
fn is_refusal(lines: &str) -> bool {
    let marked = || lines.lines().filter(|l| l.starts_with('!'));
    let refused = |l: &str| l.contains("\t[rejected]") || l.contains("\t[remote rejected]");
    marked().any(refused) && !marked().any(|l| l.contains("\t[remote failure]"))
}

/// Nobody knows whether the version is out. Taking it back here would let a second try make another commit for the
/// same version, so everything stays, and the owner gets the commands for both cases.
fn unknown(p: &Project, plan: &Plan, ready: &Ready, why: &str) -> Fail {
    let (tag, remote) = (plan.tag(), plan.remote.name_shown());
    let [main_ref, tag_ref] = &ready.refs;
    let text = format!(
        "the push broke off before {remote} confirmed it, so it is not known whether {tag} is out ({why}). The commit \
         and the tag stay here. Do not publish again; look in a minute, in {}:\n\
         git ls-remote {} refs/tags/{tag}\n\
         When it shows nothing, push again:\n\
         git push --atomic {remote} {main_ref} {tag_ref}\n\
         When the tag is there, only the release is missing:\n\
         gh {}\n\
         To give the version up instead, but only when the tag is not there:\n\
         git tag --delete {tag} && git reset --keep {}",
        p.root.display(),
        plan.remote.shown(),
        line(&ready.gh),
        plan.head,
    );
    match signals::caught() {
        Some(signal) => Fail::Stopped { signal, why: text },
        None => refused(text),
    }
}

/// What gh is told to make the release, and the file with its text.
fn gh_words(p: &Project, plan: &Plan, artifacts: &[PathBuf]) -> Res<Vec<String>> {
    let notes = super::folder(p)?.join(format!("notes-{}.md", plan.version));
    std::fs::write(&notes, format!("{}\n", plan.notes))
        .or_broken(|| format!("cannot write {}", notes.display()))?;
    let (tag, notes) = (plan.tag(), notes.display().to_string());
    let words = [
        "release",
        "create",
        &tag,
        "--repo",
        &plan.remote.repo,
        "--verify-tag",
        "--title",
        &tag,
        "--notes-file",
        &notes,
    ];
    let mut words: Vec<String> = words.map(String::from).to_vec();
    if plan.version.is_pre() {
        words.push("--prerelease".into());
    }
    words.extend(artifacts.iter().map(|f| f.display().to_string()));
    Ok(words)
}

/// The release on GitHub. The version is out by now, so a failure only says what is left to do.
fn release(p: &Project, ready: &Ready) -> Res<u8> {
    let out = Command::new("gh")
        .args(&ready.gh)
        .current_dir(&p.root)
        .stdin(Stdio::null())
        .output();
    let why = match out {
        Ok(out) if out.status.success() => {
            let address = String::from_utf8_lossy(&out.stdout).trim().to_string();
            out::say(format!("released {} {address}", ready.gh[2]));
            return Ok(0);
        }
        Ok(out) => String::from_utf8_lossy(&out.stderr).trim().to_string(),
        Err(e) => e.to_string(),
    };
    Err(refused(format!(
        "the version is pushed, but the release on GitHub failed ({why}). When the cause is gone, run in {}:\ngh {}",
        p.root.display(),
        line(&ready.gh)
    )))
}

/// The words as a line for the shell.
fn line(words: &[String]) -> String {
    let words: Vec<String> = words.iter().map(|w| shell::quote(w)).collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_remote_s_own_no_is_a_refusal() {
        let line = |end: &str| format!("To x\n!\taa:refs/tags/v1\t{end}\nDone\n");
        assert!(is_refusal(&line("[rejected] (fetch first)")));
        assert!(is_refusal(&line(
            "[remote rejected] (pre-receive hook declined)"
        )));
        assert!(!is_refusal(&line(
            "[remote failure] (remote failed to report status)"
        )));
        assert!(!is_refusal("To x\n*\taa:refs/tags/v1\t[new tag]\n") && !is_refusal(""));
    }
}
