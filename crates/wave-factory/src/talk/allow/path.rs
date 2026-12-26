//! Whether a path names one file of the repository and nothing else.

use super::{no, nothing};
use crate::fail::{OrBroken, Res};
use crate::names::inside;
use crate::project::{LANE_FILE, Project};
use crate::wavefile::args::{Args, LaneArgs};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The path in its plain form. It goes to agents in backticks and into lines of a table, so it can break neither.
pub fn plain(given: &str) -> Result<PathBuf, String> {
    if let Some(c) = given.chars().find(|c| c.is_control() || *c == '`') {
        return Err(format!("the path {given:?} holds {c:?}"));
    }
    let file = inside(given)?;
    if given.ends_with('/') || given.ends_with("/.") {
        return Err(is_folder(&file));
    }
    let is_git_s = file.iter().any(|part| part == ".git");
    if is_git_s || file == Path::new(LANE_FILE) {
        return Err(format!(
            "the path {given:?} is no file of the repository: git or Wave Factory keeps its own there"
        ));
    }
    Ok(file)
}

fn is_folder(file: &Path) -> String {
    format!(
        "`{}` is a folder: name the single files in it",
        file.display()
    )
}

/// Refuses a folder, and a path through a link: that could lead out of the repository, or to a file of somebody else.
/// Both as the main checkout has it and as the lane has it.
pub fn is_single(p: &Project, args: &Args, lane: &LaneArgs, file: &Path) -> Res<()> {
    let is_above = |path: &PathBuf| path != file && path.starts_with(file);
    if args.lanes.iter().any(|l| l.paths().any(|p| is_above(&p))) {
        return Err(nothing(is_folder(file)));
    }
    for checkout in [&p.root, &lane.worktree] {
        let mut at = checkout.clone();
        for part in file {
            at.push(part);
            let kind = match at.symlink_metadata() {
                Ok(meta) => meta.file_type(),
                Err(e) if e.kind() == ErrorKind::NotFound => break,
                Err(e) => return Err(e).or_broken(|| format!("cannot look at {}", at.display())),
            };
            if kind.is_symlink() {
                let why = format!(
                    "{} is a link, which can lead out of the repository or to a file of somebody else. Name the file \
                     that it leads to",
                    at.display()
                );
                return Err(no(file, &why));
            }
            if kind.is_dir() && at == checkout.join(file) {
                return Err(nothing(is_folder(file)));
            }
        }
    }
    Ok(())
}
