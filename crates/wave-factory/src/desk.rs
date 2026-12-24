//! Who may do what. This guards against mistakes, not against intent: whoever can run the program can also unset a
//! variable.

use crate::config::FILE;
use crate::fail::{Res, refused};
use crate::git;
use crate::project::Project;
use std::ffi::OsStr;
use std::path::Path;

pub const AGENT: &str = "WAVE_FACTORY_AGENT";

/// Files of these names, in any folder.
const STEERING_NAMES: [&str; 8] = [
    "AGENTS.md",
    "CLAUDE.md",
    "clippy.toml",
    ".clippy.toml",
    "rustfmt.toml",
    ".rustfmt.toml",
    "rust-toolchain",
    "rust-toolchain.toml",
];
/// Everything in folders of these names.
const STEERING_FOLDERS: [&str; 2] = [".claude", ".cargo"];
const STEERING_FACTORY: [&str; 5] = [
    "BUILD-RULES.md",
    "UPKEEP.md",
    "DECISIONS.md",
    "SPEC.md",
    "OPEN.md",
];

/// Whether the file steers the gate or later agents, so that a wave must not change it unseen (SPEC.md 4.5). The
/// workflow has the same list; plugin/tests/desk-files.json holds the two together.
pub fn is_desk_file(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default();
    let is_one_of = |list: &[&str], name: &OsStr| list.iter().any(|n| *n == name);
    path == Path::new(FILE)
        || is_one_of(&STEERING_NAMES, name)
        || path.iter().any(|part| is_one_of(&STEERING_FOLDERS, part))
        || path
            .strip_prefix("factory")
            .is_ok_and(|below| is_one_of(&STEERING_FACTORY, below.as_os_str()))
}

/// The label of the wave's agent that runs this command, None for the desk.
pub fn agent() -> Option<String> {
    std::env::var(AGENT).ok().filter(|label| !label.is_empty())
}

/// Refuses `what` for an agent of a wave.
pub fn not_an_agent(what: &str) -> Res<()> {
    match agent() {
        None => Ok(()),
        Some(label) => Err(refused(format!(
            "`{what}` is the desk's alone, and {AGENT} says this is the agent {label:?}: put it into your report instead"
        ))),
    }
}

/// Refuses `what` in every other worktree than the main checkout.
pub fn in_main_checkout(p: &Project, what: &str) -> Res<()> {
    if let Some(lane) = &p.lane {
        return Err(refused(format!(
            "`{what}` is the desk's alone, and {} is the worktree of lane {}: run it in {}",
            p.here.display(),
            lane.id,
            p.root.display()
        )));
    }
    if p.here != p.root {
        return Err(refused(format!(
            "run `{what}` in the main checkout, {}",
            p.root.display()
        )));
    }
    Ok(())
}

/// Refuses `what` unless the desk runs it in the main checkout, on the main branch, with nothing uncommitted.
pub fn main_and_clean(p: &Project, what: &str) -> Res<()> {
    not_an_agent(what)?;
    in_main_checkout(p, what)?;
    let main = &p.config.project.main;
    let on = git::branch(&p.here)?;
    if on.as_deref() != Some(main) {
        return Err(refused(format!(
            "the main checkout is on {}, not on {main}: switch to it first",
            git::phrase(on.as_deref())
        )));
    }
    clean(p)
}

/// Refuses a worktree with uncommitted changes.
pub fn clean(p: &Project) -> Res<()> {
    let changes = git::changes(&p.here)?;
    if changes.is_empty() {
        return Ok(());
    }
    Err(refused(format!(
        "{} has uncommitted changes ({}): commit or remove them first",
        p.here.display(),
        git::shorten(&changes)
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desk_s_files_are_those_the_workflow_knows() {
        let text = include_str!("../../../plugin/tests/desk-files.json");
        let lists: std::collections::BTreeMap<String, Vec<String>> =
            serde_json::from_str(text).unwrap();
        for (list, wanted) in [("desk", true), ("lanes", false)] {
            assert!(!lists[list].is_empty());
            for path in &lists[list] {
                assert_eq!(is_desk_file(Path::new(path)), wanted, "{path}");
            }
        }
    }
}
