//! The project's Cargo workspaces, and what cargo makes there that would turn a gate red.

use crate::fail::Res;
use crate::git;
use std::path::{Path, PathBuf};

/// The folders of the workspaces, relative to the root of a git checkout: the root alone when it is one. With several
/// the owner says which of them count.
pub fn all(root: &Path) -> Res<Vec<PathBuf>> {
    if root.join("Cargo.toml").exists() {
        return Ok(vec![PathBuf::new()]);
    }
    below(root)
}

/// The folders below the root with a Cargo.toml that git knows or would, without those inside another one: they are its
/// members.
pub fn below(root: &Path) -> Res<Vec<PathBuf>> {
    let list = ["ls-files", "-z", "--cached", "--others"];
    let list = [&list[..], &["--exclude-standard", "--", "*/Cargo.toml"]].concat();
    let names = String::from_utf8_lossy(&git::read_bytes(root, &list)?).into_owned();
    let mut folders: Vec<&Path> = names
        .split('\0')
        .filter_map(|name| Path::new(name).parent())
        .collect();
    // By its parts, so that a folder comes right before what lies in it.
    folders.sort();
    folders.dedup_by(|inner, outer| inner.starts_with(outer));
    Ok(folders.into_iter().map(Path::to_path_buf).collect())
}

/// What a build of the workspace in `folder` would leave in a checkout for git to see, each with what to do. The gate
/// refuses such a checkout, and is red when one of its own steps makes it so.
pub fn untidy(root: &Path, folder: &Path) -> Res<Vec<String>> {
    let mut found = Vec::new();
    let inside = |name: &str| folder.join(name).display().to_string();
    if !git::ignores(root, &inside("target/x"))? {
        found.push(format!(
            "git does not ignore {}: add the line `target/` to .gitignore and commit it, or a build makes the checkout \
             dirty, and the gate refuses it",
            inside("target/")
        ));
    }
    let lock = inside("Cargo.lock");
    if git::ignores(root, &lock)? {
        return Ok(found);
    }
    if !root.join(&lock).exists() {
        found.push(format!(
            "there is no {lock} yet: run `cargo generate-lockfile` beside its Cargo.toml and commit it, or the first \
             build in a worktree makes it dirty"
        ));
    } else if !git::tracks(root, &lock)? {
        found.push(format!(
            "git does not know {lock} yet: commit it, or the first build in a worktree makes it dirty"
        ));
    }
    Ok(found)
}
