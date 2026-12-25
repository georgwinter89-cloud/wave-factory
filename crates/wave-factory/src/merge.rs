//! `merge`: a wave's result into the main branch, on the owner's word and only when the gate was green for exactly
//! that commit.

use crate::config::{Config, FILE, Part, Step};
use crate::desk;
use crate::fail::{Fail, OrBroken, Res, broken, refused, stopped};
use crate::git::{self, Merged};
use crate::locks::Lock;
use crate::out;
use crate::overwrite;
use crate::project::Project;
use crate::secrets::{PRIVATE_KEY, Patterns, Writing};
use crate::signals;
use crate::steps::record::{self, Record};
use crate::supervise;
use crate::wavefile::{args::Args, check};
use std::path::PathBuf;
use std::process::Command;

/// What a merge is made of.
struct Pair<'a> {
    wave: &'a str,
    branch: &'a str,
    /// The commit the gate was green for. Everything below takes this one, whatever the branch points to by then.
    head: String,
    /// Main as it was.
    before: String,
}

impl Pair<'_> {
    /// Said before the reason of every refusal, once git was asked.
    fn untouched(&self) -> String {
        format!(
            "{} is not merged, and the checkout is as it was",
            self.branch
        )
    }
}

pub fn merge(p: &Project, wave: &str, owner_said: &str) -> Res<u8> {
    check::wave_name(wave).map_err(broken)?;
    let said = words(p, owner_said)?;
    let what = "wave-factory merge";
    desk::not_an_agent(what)?;
    // A release has checked main as it is: nothing may join it before the release is out.
    p.make_state()?;
    let _lock = Lock::take(
        &p.release_lock(),
        "the release or merge that runs",
        &format!("the merge of {wave}"),
    )?;
    let p = &Project::find(&p.here)?;
    desk::main_and_clean(p, what)?;
    let args = Args::stored(&p.results(), wave)?.ok_or_else(|| {
        refused(format!(
            "the wave {wave} was never planned here: `wave-factory plan` stores what `merge` needs"
        ))
    })?;
    let branch = args
        .result_branch()
        .ok_or_else(|| broken(format!("the stored plan of {wave} has no lane")))?;
    let head = git::commit(&p.root, &format!("refs/heads/{branch}"))?.ok_or_else(|| {
        refused(format!(
            "there is no branch {branch}: the wave {wave} has no result yet"
        ))
    })?;
    let pair = Pair {
        wave,
        branch,
        head,
        before: git::head(&p.root)?,
    };
    let files = may_merge(p, &pair)?;
    // From here on a signal ends git, and what git has begun is taken back.
    signals::watch();
    let (ended, words) =
        supervise::attended(command(p, &pair, &said)).or_broken(|| "cannot run git".into())?;
    let words = String::from_utf8_lossy(&words).trim().to_string();
    let wrong = if let Some(signal) = signals::caught() {
        Some(stopped(signal))
    } else if !ended.success() {
        Some(refused(format!("git refused the merge: {words}")))
    } else {
        not_as_wanted(p, &pair, &files)?.map(refused)
    };
    if let Some(why) = wrong {
        return Err(undo(p, &pair, why)?);
    }
    let now = git::head(&p.root)?;
    out::say(format!(
        "merged {branch} ({}) into {} as {}",
        &pair.head[..12],
        p.config.project.main,
        &now[..12]
    ));
    out::say(format!(
        "`wave-factory worktree remove {wave}` removes its worktrees"
    ));
    Ok(0)
}

/// Everything that has to hold before git is asked to merge. Gives the hash of the files that the merge has to make.
fn may_merge(p: &Project, pair: &Pair) -> Res<String> {
    let main = &p.config.project.main;
    if git::is_ancestor(&p.root, &pair.head, &pair.before)? {
        return Err(refused(format!(
            "{} is in {main} already: there is nothing to merge",
            pair.branch
        )));
    }
    say_steering(p, pair)?;
    gate_is_green(p, pair)?;
    if has_moved_on(p, pair)? {
        out::say(format!(
            "{main} moved on after the wave began: the gate has tested the wave, not the two together. Run \
             `wave-factory gate all --wave {}` here after the merge",
            pair.wave
        ));
    }
    let files = match git::merged(&p.root, &pair.before, &pair.head)? {
        Merged::Files(files) => files,
        Merged::Conflicts(paths) => {
            return Err(refused(format!(
                "conflicts in {}. Merge {main} into the branch in its worktree, run the gate there again, then merge",
                paths.join(", ")
            ))
            .after(&pair.untouched()));
        }
    };
    let lost = overwrite::in_the_way(&p.root, &files)?;
    if !lost.is_empty() {
        return Err(refused(format!(
            "the merge would overwrite files here that git does not track: {}. Move them away first",
            lost.join(", ")
        )));
    }
    Ok(files)
}

/// Whether main has got more since the wave began than the desk's notes and wave files, which no gate reads. The wave's
/// own plan is such a commit, so that without this every merge would ask for another gate.
fn has_moved_on(p: &Project, pair: &Pair) -> Res<bool> {
    let range = format!("{}...{}", pair.head, pair.before);
    let args = ["diff", "--name-only", "-z", "--no-renames", &range];
    let changed = git::paths(&p.root, &args)?;
    Ok(changed.iter().any(|path| !path.starts_with("factory")))
}

/// Names the files that steer the gate or later agents and that the branch changes, whatever main has got since.
fn say_steering(p: &Project, pair: &Pair) -> Res<()> {
    let range = format!("{}...{}", pair.before, pair.head);
    let changed = ["diff", "--name-only", "-z", "--no-renames", &range];
    let changed = git::paths(&p.root, &changed)?;
    let steering: Vec<String> = changed
        .iter()
        .filter(|path| desk::is_desk_file(path))
        .map(|path| path.display().to_string())
        .collect();
    if !steering.is_empty() {
        out::say(format!(
            "note: the wave changes {}: the desk's own files, which steer the gate and every later agent. The owner has \
             to know what changed there",
            steering.join(", ")
        ));
    }
    Ok(())
}

/// git's merge with everything said that a user's settings could change: these may ask for no commit, a squash,
/// another strategy or another way to compare than [`git::merged`] has.
fn command(p: &Project, pair: &Pair, said: &str) -> Command {
    let own_options = format!("branch.{}.mergeOptions=", p.config.project.main);
    let subject = format!("Merge wave {}", pair.wave);
    let trailer = format!("Wave: {}", pair.wave);
    let mut git = git::command(&p.root);
    git.args(["-c", &own_options, "-c", "diff.algorithm=histogram"])
        .args(["merge", "--no-ff", "--commit", "--strategy=ort"])
        .args(["--no-squash", "--no-log", "--no-edit"])
        .args(["-m", &subject, "-m", said, "-m", &trailer, &pair.head]);
    git
}

/// What git's success has to mean: a commit of exactly the two with exactly their files, which names the wave.
fn not_as_wanted(p: &Project, pair: &Pair, files: &str) -> Res<Option<String>> {
    let now = git::head(&p.root)?;
    if !is_theirs(p, pair, &now)? {
        return Ok(Some("git made no merge commit of the two".into()));
    }
    if git::tree(&p.root, &now)?.as_deref() != Some(files) {
        return Ok(Some(
            "a hook or a setting changed the files while git merged, and no gate has seen those"
                .into(),
        ));
    }
    let named = git::waves_of(&p.root, &now)?;
    Ok((!named.iter().any(|w| w == pair.wave)).then(|| {
        format!(
            "a hook or a setting took the line `Wave: {}` from the merge commit, by which the wave is known as merged",
            pair.wave
        )
    }))
}

/// Whether the commit is the merge of the two.
fn is_theirs(p: &Project, pair: &Pair, commit: &str) -> Res<bool> {
    Ok(git::parents(&p.root, commit)? == [&pair.before[..], &pair.head[..]])
}

/// The owner's yes as a paragraph of a commit message. It becomes part of the history, so it is held to what a release
/// asks of every message.
pub fn words(p: &Project, owner_said: &str) -> Res<String> {
    let said = owner_said.trim();
    if said.is_empty() {
        return Err(refused(
            "--owner-said is empty: nothing happens without the owner's yes, in the owner's own words",
        ));
    }
    if let Some(name) = secret_in(&p.config.patterns()?, said) {
        return Err(refused(format!(
            "--owner-said has something that must not get into the history ({name}): leave it out"
        )));
    }
    Ok(format!("The owner said: \"{said}\""))
}

/// The name of the pattern that a text of a few lines fits: a secret, or what the project forbids. Lines that the project
/// allows are passed over.
pub fn secret_in(patterns: &Patterns, text: &str) -> Option<String> {
    let in_line = text
        .lines()
        .filter(|line| !patterns.is_allowed(line))
        .find_map(|line| {
            let mut hits = patterns.secrets(line, Writing::Text);
            hits.extend(patterns.forbidden(line));
            hits.into_iter().next()
        });
    // Without its first line a key shows only in all of its lines together.
    let is_key = || {
        patterns.keys(text).into_iter().any(|key| {
            let mut lines = text[key.at].lines();
            let ends = [lines.next(), lines.next_back()];
            !ends.into_iter().flatten().any(|l| patterns.is_allowed(l))
        })
    };
    in_line
        .map(|hit| hit.name)
        .or_else(|| is_key().then(|| PRIVATE_KEY.into()))
}

/// Every part of the gate that main or the branch configures was green for exactly this commit, main's own steps
/// among them. The branch alone must not decide: a wave could drop or change what is red.
fn gate_is_green(p: &Project, pair: &Pair) -> Res<()> {
    let (branch, head) = (pair.branch, &pair.head[..]);
    let text = git::read(&p.root, &["show", &format!("{head}:{FILE}")])?;
    let theirs = Config::parse(&text).or_broken(|| format!("{FILE} of {branch}"))?;
    let mut parts: Vec<Part> = p.config.parts();
    parts.extend(theirs.parts());
    parts.sort();
    parts.dedup();
    if parts.is_empty() {
        return Err(refused(format!(
            "{FILE} has no gate step, so nothing says that {branch} works: add one to [[gate.a]]"
        )));
    }
    let runs = record::all(&p.results())?;
    let red: Vec<String> = parts
        .into_iter()
        .filter_map(|part| part_is_green(p, &runs, part, head).err())
        .collect();
    if red.is_empty() {
        return Ok(());
    }
    let all = git::worktrees(&p.root)?;
    let there = all
        .iter()
        .find(|w| w.branch.as_deref() == Some(branch))
        .map_or(format!("a worktree of {branch}"), |w| {
            w.path.display().to_string()
        });
    Err(refused(format!(
        "{branch} is at {}: {}. Run `wave-factory gate all --wave {}` in {there}",
        &head[..12],
        red.join("; "),
        pair.wave
    )))
}

fn part_is_green(
    p: &Project,
    runs: &[(PathBuf, Record)],
    part: Part,
    head: &str,
) -> Result<(), String> {
    let record = record::newest_green(runs, part, |c| c == head)?;
    let main = &p.config.project.main;
    let ran = |step: &Step| record.steps.iter().any(|s| s.run == step.run);
    match p.config.steps(part).iter().find(|step| !ran(step)) {
        None => Ok(()),
        Some(step) => Err(format!(
            "gate part {} on it is green, but it did not run {main}'s step {:?}: run the gate there again, it takes the \
             steps of {main} along",
            part.word(),
            step.name
        )),
    }
}

/// Takes back what git has begun or done, and says why.
fn undo(p: &Project, pair: &Pair, why: Fail) -> Res<Fail> {
    let left = |more: String| {
        broken(format!(
            "the merge of {} failed ({why}), and the checkout is not as it was{more}. Look at `git status` in {}; \
             `git merge --quit && git reset --keep {}` takes the merge back",
            pair.branch,
            p.root.display(),
            pair.before
        ))
    };
    if let Err(e) = back(p, pair) {
        return Err(left(format!(": {e}")));
    }
    let changes = git::changes(&p.root)?;
    if git::head(&p.root)? != pair.before || !changes.is_empty() {
        return Err(left(String::new()));
    }
    Ok(why.after(&pair.untouched()))
}

fn back(p: &Project, pair: &Pair) -> Res<()> {
    let now = git::head(&p.root)?;
    if now == pair.before {
        // Also right when git was stopped before it wrote down that a merge is going on.
        git::read(&p.root, &["reset", "--quiet", "--merge", &pair.before])?;
    } else if is_theirs(p, pair, &now)? {
        // Stopped in the hook after the commit, git still has a merge going on, in which it would not reset.
        git::read(&p.root, &["merge", "--quit"])?;
        git::read(&p.root, &["reset", "--quiet", "--keep", &pair.before])?;
    }
    Ok(())
}
