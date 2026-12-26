//! What an agent that was cut off left in its worktree: committed as it is, and told to the agent that takes over.

use super::journal::Works;
use super::keep::{Kept, Starts};
use crate::fail::{Res, refused};
use crate::git;
use crate::out;
use crate::release;
use crate::secrets::Patterns;
use crate::transcripts::labels::{self, INTEGRATOR};
use crate::wavefile::args::{Args, Place};
use std::collections::BTreeMap;
use std::path::Path;

/// The files git keeps while one of these is half done. To commit everything then would take conflict marks for work.
const HALF_DONE: [(&str, &str); 5] = [
    ("MERGE_HEAD", "merge"),
    ("CHERRY_PICK_HEAD", "cherry-pick"),
    ("REVERT_HEAD", "revert"),
    ("rebase-merge", "rebase"),
    ("rebase-apply", "rebase"),
];

/// A worktree of the wave with the writer that was at work in it last and never answered.
pub struct Left<'a> {
    place: Place<'a>,
    writer: Option<String>,
    changes: Vec<String>,
    half_done: Option<&'static str>,
}

/// Looks at every worktree of the wave, and refuses before anything is changed when one is not as the wave left it.
pub fn look<'a>(plan: &'a Args, works: &Works, patterns: &Patterns) -> Res<Vec<Left<'a>>> {
    let mut all = Vec::new();
    for place in plan.places() {
        // Without a checkout the builder has not begun, or its folder was removed: it makes a new one.
        if !place.worktree.join(".git").exists() {
            continue;
        }
        let half_done = half_done(&place)?;
        let on = git::branch(place.worktree)?;
        // A rebase has no branch while it runs.
        if on.as_deref() != Some(place.branch) && half_done.is_none() {
            return Err(refused(format!(
                "{} is on {}, not on {}: look at it first",
                place.worktree.display(),
                git::phrase(on.as_deref()),
                place.branch
            )));
        }
        let is_open = |label: &String| works.by_label.get(label).is_some_and(|w| w.is_open());
        let left = Left {
            writer: writers(place.id).into_iter().rfind(is_open),
            changes: changes(place.worktree)?,
            half_done,
            place,
        };
        if left.writer.is_some() && left.half_done.is_none() && !left.changes.is_empty() {
            has_no_secret(left.place.worktree, patterns)?;
        }
        all.push(left);
    }
    Ok(all)
}

/// What is uncommitted, without the folder of builds and logs: a project may have forgotten to ignore it.
fn changes(worktree: &Path) -> Res<Vec<String>> {
    let mut all = git::changes(worktree)?;
    all.retain(|line| !line.starts_with("?? target/"));
    Ok(all)
}

/// What is committed here goes into the history, and an agent that was cut off had no time to clean up.
fn has_no_secret(worktree: &Path, patterns: &Patterns) -> Res<()> {
    let places = release::uncommitted_secrets(worktree, patterns)?;
    if places.is_empty() {
        return Ok(());
    }
    Err(refused(format!(
        "the uncommitted work in {} has something that must not get into the history (values are not shown):{}\nTake \
         it out, or put a false alarm into [release] allow, then repeat this",
        worktree.display(),
        release::listed(&places)
    )))
}

/// The labels that write in an item's worktree, in their order.
fn writers(id: &str) -> Vec<String> {
    let mut all = vec![format!("build {id}"), format!("fix {id}")];
    all.push(if id == INTEGRATOR {
        format!("fix {id} post")
    } else {
        labels::last_fixer(id)
    });
    all
}

fn half_done(place: &Place) -> Res<Option<&'static str>> {
    for (file, what) in HALF_DONE {
        let args = ["rev-parse", "--path-format=absolute", "--git-path", file];
        if Path::new(&git::read(place.worktree, &args)?).exists() {
            return Ok(Some(what));
        }
    }
    Ok(None)
}

/// Commits what was left, and gives the notes for those who take over, by label.
pub fn save(all: &[Left], plan: &Args, run: &str, kept: &Kept) -> Res<BTreeMap<String, String>> {
    let mut notes = BTreeMap::new();
    for left in all {
        let folder = left.place.worktree.display();
        let Some(writer) = &left.writer else {
            if !left.changes.is_empty() {
                out::say(format!(
                    "left {folder} as it is: nobody was at work there, but it has uncommitted changes ({})",
                    git::shorten(&left.changes)
                ));
            }
            continue;
        };
        let found = secure(left, writer, &plan.wave, run)?;
        // Whoever writes there next: the same label, or a later one when an earlier answer of this one counts. When the
        // work went on without it, nobody waits for what it left.
        let id = left.place.id;
        let last = labels::last_fixer(id);
        let labels = writers(id).into_iter();
        let next = labels
            .skip_while(|l| l != writer)
            .take_while(|_| !kept.lost.contains(writer))
            .find(|l| !kept.have.contains_key(l))
            .map(|l| {
                let starts = if l == last {
                    kept.last_fixer(plan, id)
                } else {
                    Starts::Yes
                };
                (l, starts)
            })
            .filter(|(_, starts)| *starts != Starts::No);
        if let Some((label, Starts::Perhaps)) = &next {
            out::say(format!(
                "{label} takes over what {writer} left in {folder}{}, but starts only when a second look finds \
                 something: else look at it yourself",
                found.place()
            ));
        }
        match next {
            Some((label, _)) => {
                let cut = format!("{writer} was at work in {folder} and was cut off.");
                notes.insert(label, format!("{cut} {} Do not start over.", found.task()));
            }
            None => out::say(format!(
                "nobody takes over what {writer} left in {folder}{}: look at it yourself",
                found.place()
            )),
        }
    }
    Ok(notes)
}

/// What a cut agent left, once it is safe.
enum Found {
    HalfDone(&'static str),
    /// The commit's id and subject.
    Commit(String, String),
    Nothing,
}

impl Found {
    /// For the agent that takes over.
    fn task(&self) -> String {
        match self {
            Found::HalfDone(what) => format!(
                "A {what} is half done there. Look at git status first and finish it, then go on from what is there."
            ),
            Found::Commit(id, subject) => format!(
                "What it had not committed is the commit {id}, \"{subject}\". Read that commit first: an edit in it may \
                 be half done. Go on from there."
            ),
            Found::Nothing => "It left nothing uncommitted. Read its commits first, if it made any, and go on from there."
                .into(),
        }
    }

    /// For the desk, behind the folder.
    fn place(&self) -> String {
        match self {
            Found::HalfDone(what) => format!(", a half done {what}"),
            Found::Commit(id, _) => format!(", the commit {id}"),
            Found::Nothing => String::new(),
        }
    }
}

fn secure(left: &Left, writer: &str, wave: &str, run: &str) -> Res<Found> {
    let folder = left.place.worktree;
    let subject = format!("WIP: {writer} of wave {wave} was cut off");
    if let Some(what) = left.half_done {
        out::say(format!(
            "left {} as it is: a {what} is half done in it",
            folder.display()
        ));
        return Ok(Found::HalfDone(what));
    }
    if !left.changes.is_empty() {
        commit(folder, writer, &subject, run)?;
        out::say(format!(
            "committed what {writer} left in {} as {}",
            folder.display(),
            short_head(folder)?
        ));
    }
    // Also from an earlier try of this command.
    if git::read(folder, &["log", "-1", "--format=%s"])? != subject {
        return Ok(Found::Nothing);
    }
    Ok(Found::Commit(short_head(folder)?, subject))
}

fn short_head(folder: &Path) -> Res<String> {
    Ok(git::head(folder)?[..12].into())
}

/// Commits everything but builds and logs, whatever the project's hooks say.
fn commit(folder: &Path, writer: &str, subject: &str, run: &str) -> Res<()> {
    let body = format!(
        "All that lay uncommitted in the worktree when the run {run} stopped. An edit may be half done.\n\
         Committed by wave-factory resume."
    );
    let trailer = format!("{}: {writer}", git::WAVE_AGENT);
    let mut add = vec!["add", "--all"];
    // git takes a pathspec that names something ignored for a mistake, and fails.
    if !git::ignores(folder, "target/x")? {
        add.extend(["--", ".", ":(exclude)target"]);
    }
    git::read(folder, &add)?;
    // The hooks may refuse what is half done, and nobody may be there to sign.
    let how = [
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "commit.gpgSign=false",
    ];
    let what = [
        "commit",
        "--quiet",
        "--no-verify",
        "-m",
        subject,
        "-m",
        &body,
        "-m",
        &trailer,
    ];
    git::read(folder, &[&how[..], &what[..]].concat())?;
    Ok(())
}
