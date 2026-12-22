//! `worktree`: one folder and one branch per lane.

use crate::config::FILE;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files::{self, real};
use crate::git::{self, Worktree};
use crate::out;
use crate::project::{
    LANE_FILE, Lane, OWN_FILES, Project, integration_branch, lane_branch, lane_of,
};
use crate::wavefile::args::{self, Args};
use crate::wavefile::{INTEGRATOR, check};
use std::collections::BTreeSet;
use std::path::Path;

pub fn add(p: &Project, id: &str, wave: &str, from: &str, integrator: bool) -> Res<u8> {
    check::lane_id(id).map_err(broken)?;
    check::wave_name(wave).map_err(broken)?;
    if integrator != (id == INTEGRATOR) {
        return Err(broken(format!(
            "{INTEGRATOR} is the id of the integrator and of nobody else: --integrator and {INTEGRATOR} belong together"
        )));
    }
    let Some(start) = git::commit(&p.root, from)? else {
        return Err(broken(git::no_commit(&p.root, from)?));
    };
    let branch = if integrator {
        integration_branch(wave)
    } else {
        lane_branch(id, wave)
    };
    let path = args::worktree(p, wave, id);
    let lane = Lane {
        wave: wave.into(),
        id: id.into(),
    };
    if path.exists() {
        return already_there(p, &path, &branch, &lane);
    }
    let folder = path.display().to_string();
    if known_at(p, &path)?.is_some() {
        if let Some(why) = away(p) {
            return Err(refused(why));
        }
        // Somebody deleted the folder; git would refuse the path as long as it has the entry.
        forget(p, &path)?;
        out::say(format!("{folder} was deleted: cleared git's entry for it"));
    }
    let plan = Args::stored(&p.results(), wave)?;
    let is_planned = plan.is_some_and(|a| match integrator {
        true => a.integrator.is_some(),
        false => a.lanes.iter().any(|l| l.id == id),
    });
    if !is_planned {
        out::say(format!(
            "note: no plan of a wave {wave} has {id}. If that is not on purpose, look at the names again"
        ));
    }
    if git::branch_exists(&p.root, &branch)? {
        // A worktree that was removed while its branch stayed: its work goes on, if it began at the same place.
        if !git::is_ancestor(&p.root, &start, &branch)? {
            return Err(refused(format!(
                "the branch {branch} exists and does not come from {from}: look at it, then delete or rename it"
            )));
        }
        git::read(&p.root, &["worktree", "add", &folder, &branch])?;
        out::say(format!(
            "the branch {branch} was there already and is checked out again"
        ));
    } else {
        git::read(
            &p.root,
            &["worktree", "add", &folder, "-b", &branch, &start],
        )?;
    }
    mark(p, &path, &lane)?;
    out::say(format!("{folder} on {branch}, from {}", &start[..12]));
    Ok(0)
}

fn already_there(p: &Project, path: &Path, branch: &str, lane: &Lane) -> Res<u8> {
    let Some(known) = known_at(p, path)? else {
        return Err(refused(format!(
            "{} exists and is no worktree of this project: move it away",
            path.display()
        )));
    };
    if !is_checkout(path) {
        return Err(refused(no_checkout(path)));
    }
    if known.branch.as_deref() != Some(branch) {
        return Err(refused(format!(
            "{} exists, but it is on {}, not on {branch}",
            path.display(),
            git::phrase(known.branch.as_deref())
        )));
    }
    mark(p, path, lane)?;
    out::say(format!("{} is there already, on {branch}", path.display()));
    Ok(0)
}

/// Whether the folder still is a worktree. One that was deleted comes back without its `.git` when a build that was
/// still running writes into it.
fn is_checkout(path: &Path) -> bool {
    path.join(".git").exists()
}

fn no_checkout(path: &Path) -> String {
    format!(
        "{} is no checkout any more, its .git is gone: move the folder away, then try again",
        path.display()
    )
}

/// Why nothing is said about single folders when the folder that holds them all is missing: a disk that is not mounted
/// looks like that, and clearing git's entries would cost the worktrees on it.
fn away(p: &Project) -> Option<String> {
    let all = p.worktrees();
    (!all.is_dir()).then(|| {
        format!(
            "{} is missing, perhaps a disk that is not mounted. If it was deleted, make the empty folder again, then \
             repeat this",
            all.display()
        )
    })
}

/// Makes the folder that holds the lanes. When git knows worktrees in a folder that is not there, it stays missing: an
/// empty one would make them look deleted.
pub fn make_folder(p: &Project) -> Res<()> {
    let folder = p.worktrees();
    let is_below = |w: &Worktree| real(&w.path).starts_with(real(&folder));
    match away(p) {
        Some(why) if git::worktrees(&p.root)?.iter().any(is_below) => {
            out::say(why);
            Ok(())
        }
        _ => files::make_folder(&folder).map_err(|e| {
            broken(format!(
                "{e}: set `[wave] worktrees` in {FILE} to a folder you may write in, then run `wave-factory init` again"
            ))
        }),
    }
}

/// git's entry for the worktree at `path`, also when its folder is gone.
fn known_at(p: &Project, path: &Path) -> Res<Option<Worktree>> {
    let path = real(path);
    let mut all = git::worktrees(&p.root)?.into_iter();
    Ok(all.find(|w| real(&w.path) == path))
}

/// Clears git's entry for a worktree whose folder is gone. Its branch stays.
fn forget(p: &Project, path: &Path) -> Res<()> {
    git::read(
        &p.root,
        &["worktree", "remove", &path.display().to_string()],
    )
    .map(|_| ())
}

fn mark(p: &Project, path: &Path, lane: &Lane) -> Res<()> {
    // A clone made since `init` ran does not have these lines.
    for line in OWN_FILES {
        git::exclude(&p.root, line)?;
    }
    let file = path.join(LANE_FILE);
    std::fs::write(&file, lane.render()).or_broken(|| format!("cannot write {}", file.display()))
}

struct Entry {
    lane: Lane,
    at: Worktree,
    state: State,
}

enum State {
    /// Merged and clean.
    Done,
    /// It stays, for this reason.
    Kept(String),
    /// Somebody deleted the folder, and git still has the entry.
    Gone,
}

fn entries(p: &Project) -> Res<Vec<Entry>> {
    let mut lanes: Vec<(Lane, Worktree)> = Vec::new();
    for at in git::worktrees(&p.root)?.into_iter().skip(1) {
        // A worktree without a mark is no lane's; with the folder the mark is gone, but path and branch still say it.
        let lane = if is_checkout(&at.path) {
            Lane::of(&at.path)?
        } else {
            at.branch
                .as_deref()
                .and_then(lane_of)
                .filter(|l| real(&at.path) == real(&args::worktree(p, &l.wave, &l.id)))
        };
        lanes.extend(lane.map(|lane| (lane, at)));
    }
    if lanes.is_empty() {
        return Ok(Vec::new());
    }
    let main = &p.config.project.main;
    let merged = git::merged_waves(&p.root, main)?;
    let line = git::read(&p.root, &["rev-list", "--first-parent", main, "--"])?;
    let line: BTreeSet<&str> = line.lines().collect();
    let entry = |(lane, at): (Lane, Worktree)| {
        let state = if at.path.is_dir() && !is_checkout(&at.path) {
            State::Kept(no_checkout(&at.path))
        } else if !at.path.is_dir() {
            away(p).map_or(State::Gone, State::Kept)
        } else {
            reason_to_keep(p, main, &at, merged.contains(&lane.wave), &line)?
                .map_or(State::Done, State::Kept)
        };
        Ok(Entry { lane, at, state })
    };
    lanes.into_iter().map(entry).collect()
}

fn reason_to_keep(
    p: &Project,
    main: &str,
    at: &Worktree,
    wave_merged: bool,
    main_line: &BTreeSet<&str>,
) -> Res<Option<String>> {
    if !git::is_ancestor(&p.root, &at.head, main)? {
        return Ok(Some(format!("it has commits that are not in {main}")));
    }
    // A branch without a commit of its own is part of main too, but its lane may only just have started.
    if !wave_merged && main_line.contains(at.head.as_str()) {
        return Ok(Some(
            "its wave is not merged and it has no commit of its own yet".into(),
        ));
    }
    let changes = git::changes(&at.path)?;
    if !changes.is_empty() {
        return Ok(Some(format!(
            "it has uncommitted changes ({})",
            git::shorten(&changes)
        )));
    }
    // git itself removes a worktree with such files in it and says nothing.
    let mut ignored = git::ignored(&at.path)?;
    ignored.retain(|name| !is_made_anew(&at.path, name));
    Ok((!ignored.is_empty()).then(|| {
        format!(
            "it has files that git ignores, which removing it would delete without a word ({}): move them, or delete them",
            git::shorten(&ignored)
        )
    }))
}

/// Whether an ignored file or folder is the lane's mark or cargo's own work.
fn is_made_anew(worktree: &Path, name: &str) -> bool {
    let (folder, last) = name
        .trim_end_matches('/')
        .rsplit_once('/')
        .unwrap_or(("", name.trim_end_matches('/')));
    let is_cargos = || worktree.join(folder).join("Cargo.toml").is_file();
    match last {
        "target" => folder.is_empty() || is_cargos(),
        "Cargo.lock" => is_cargos(),
        _ => name == LANE_FILE,
    }
}

pub fn list(p: &Project) -> Res<u8> {
    let all = entries(p)?;
    if all.is_empty() {
        out::say(format!(
            "no lane has a worktree in {}",
            p.worktrees().display()
        ));
    }
    for e in all {
        let state = match e.state {
            State::Done => "merged, can be removed".into(),
            State::Kept(why) => format!("stays: {why}"),
            State::Gone => format!(
                "its folder was deleted; `wave-factory worktree add` sets the lane up again, `wave-factory worktree \
                 remove {}` clears git's entry",
                e.lane.wave
            ),
        };
        let branch = e.at.branch.as_deref().unwrap_or("no branch");
        out::plain(format!(
            "{} {} {branch} {}: {state}",
            e.lane.wave,
            e.lane.id,
            e.at.path.display()
        ));
    }
    Ok(0)
}

/// Removes the wave's worktrees that are merged and clean, and the entries of those whose folder is gone; red when it
/// had to leave one.
pub fn remove(p: &Project, wave: &str) -> Res<u8> {
    check::wave_name(wave).map_err(broken)?;
    let mine: Vec<Entry> = entries(p)?
        .into_iter()
        .filter(|e| e.lane.wave == wave)
        .collect();
    if mine.is_empty() {
        return Err(refused(format!("the wave {wave} has no worktree")));
    }
    let mut left = 0;
    for e in mine {
        let path = e.at.path.display();
        match e.state {
            State::Kept(why) => {
                left += 1;
                out::say(format!("left {path}: {why}"));
            }
            State::Done => {
                git::read(&p.root, &["worktree", "remove", &path.to_string()])?;
                out::say(format!("removed {path}"));
            }
            State::Gone => {
                forget(p, &e.at.path)?;
                out::say(format!(
                    "{path} was deleted already: cleared git's entry, {} stays",
                    git::phrase(e.at.branch.as_deref())
                ));
            }
        }
    }
    Ok(u8::from(left > 0))
}
