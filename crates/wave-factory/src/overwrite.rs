//! What a merge would overwrite without a word: git takes an ignored file for one that can be made again, but it can as
//! well be the owner's own settings or a local database, and nobody has a copy.

use crate::fail::{OrBroken, Res};
use crate::git;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The files in the checkout that git does not track and that stand where the merge puts something. `files` is the
/// merge's result: the branch alone would not say it, because git moves a file along with a folder that main has renamed.
pub fn in_the_way(root: &Path, files: &str) -> Res<Vec<String>> {
    let tracked: HashSet<PathBuf> = git::paths(root, &["ls-files", "-z"])?.into_iter().collect();
    let written = git::paths(
        root,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--diff-filter=d",
            "HEAD",
            files,
        ],
    )?;
    let mut found = Vec::new();
    for path in written.iter().filter(|p| !tracked.contains(*p)) {
        if let Some(there) = stands_at(root, path, &tracked)? {
            let there = there.display().to_string();
            if !found.contains(&there) {
                found.push(there);
            }
        }
    }
    Ok(found)
}

/// The untracked file at `path`, or at a folder above it.
fn stands_at(root: &Path, path: &Path, tracked: &HashSet<PathBuf>) -> Res<Option<PathBuf>> {
    let mut at = PathBuf::new();
    for part in path.components() {
        at.push(part);
        let meta = match std::fs::symlink_metadata(root.join(&at)) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).or_broken(|| format!("cannot read {}", at.display())),
        };
        if !meta.is_dir() {
            return Ok((!tracked.contains(&at)).then_some(at));
        }
    }
    // A folder stands where a file goes: in the way when it holds something git does not know.
    let shown = path.to_string_lossy();
    let others = [
        "--literal-pathspecs",
        "ls-files",
        "--others",
        "-z",
        "--",
        &shown,
    ];
    let others = git::read_bytes(root, &others)?;
    Ok((!others.is_empty()).then_some(at))
}
