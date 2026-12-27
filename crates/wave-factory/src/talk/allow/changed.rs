//! What another lane has changed so far, which only git knows.

use super::no;
use crate::fail::{OrBroken, Res, refused};
use crate::git;
use crate::project::Project;
use crate::wavefile::args::{Args, LaneArgs};
use std::path::PathBuf;

/// Refuses each of the files that the lane has changed, and all of them when git cannot tell.
pub fn not_by(p: &Project, args: &Args, lane: &LaneArgs, files: &[PathBuf]) -> Res<()> {
    let id = &lane.id;
    let all = changes(p, args, lane).map_err(|e| {
        e.after(&format!(
            "nothing was allowed, because nobody can say what lane {id} has changed"
        ))
    })?;
    for file in files {
        // A lane may have made a folder where the other one wants a file, and git names a repository of its own in there as
        // one path.
        let meets = |c: &&PathBuf| c.starts_with(file) || file.starts_with(c);
        if let Some(path) = all.iter().find(meets) {
            let why = if path == file {
                format!("lane {id} has changed it")
            } else {
                format!("lane {id} has changed `{}`", path.display())
            };
            return Err(no(file, &why));
        }
    }
    Ok(())
}

fn changes(p: &Project, args: &Args, lane: &LaneArgs) -> Res<Vec<PathBuf>> {
    let (branch, folder) = (&lane.branch, &lane.worktree);
    let is_there = folder.try_exists();
    let is_there = is_there.or_broken(|| format!("cannot look at {}", folder.display()))?;
    match (git::branch_exists(&p.root, branch)?, is_there) {
        // It has not started.
        (false, false) => return Ok(Vec::new()),
        (true, false) => {
            return Err(refused(format!(
                "its branch {branch} is there, but not its worktree {}",
                folder.display()
            )));
        }
        (_, true) => {}
    }
    let on = git::branch(folder)?;
    if on.as_ref() != Some(branch) {
        return Err(refused(format!(
            "its worktree {} is on {}, not on {branch}",
            folder.display(),
            git::phrase(on.as_deref())
        )));
    }
    // First what is not committed: a commit between the two questions then shows in the second.
    let mut all = git::uncommitted(folder)?;
    // A lane that comes after another has started from that one's branch, whose changes are not its own.
    let before = lane.after.as_ref();
    let before = before.and_then(|id| args.lanes.iter().find(|l| l.id == *id));
    let from = before.map_or(args.base.clone(), |l| format!("refs/heads/{}", l.branch));
    all.extend(git::changed_since(
        &p.root,
        &from,
        &format!("refs/heads/{branch}"),
    )?);
    Ok(all)
}
