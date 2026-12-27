//! `doctor`: whether this machine and this project have what the factory needs, one line each.

mod programs;

use crate::config::FILE;
use crate::fail::{Fail, Res};
use crate::git;
use crate::init;
use crate::machine;
use crate::out;
use crate::permissions;
use crate::project::{Project, folder_with_config};
use crate::shapes;
use crate::space;
use crate::workspaces;
use programs::program;
pub use programs::starts;
use std::path::Path;

/// How a line ends: what to do about it, and whether the factory works without.
pub enum State {
    Ok(String),
    Missing(String),
    /// Good to have.
    Note(String),
}

/// `plugin` is the folder of the plugin that asks, whose version must be ours.
pub fn doctor(plugin: Option<&Path>) -> Res<u8> {
    let folder = std::env::current_dir()
        .map_err(|e| Fail::Broken(format!("cannot read the current folder: {e}")))?;
    let git = starts("git", &["--version"]);
    let has_git = git.is_some();
    let mut lines = vec![("git", git_line(git))];
    // Without git its own line says enough.
    if has_git {
        lines.push(("git identity", identity(&folder)));
    }
    lines.extend(programs::toolchain());
    lines.extend(plugin.map(|plugin| ("versions", programs::fits(plugin))));
    let mut broken = false;
    if folder_with_config(&folder).is_none() {
        lines.push((
            FILE,
            State::Missing("run `wave-factory init` at the project's root".into()),
        ));
    } else {
        match Project::find(&folder) {
            Ok(p) => {
                lines.push((FILE, State::Ok(p.here.join(FILE).display().to_string())));
                lines.extend(of_project(&p));
            }
            Err(e) => {
                broken = true;
                lines.push((FILE, State::Missing(e.to_string())));
            }
        }
    }
    let machine = machine::doctor();
    broken |= machine.broken;
    lines.extend(machine.lines);
    lines.push(("wave-viewer", programs::viewer()));
    let mut missing = false;
    for (name, state) in &lines {
        let (word, text) = match state {
            State::Ok(text) => ("ok     ", text),
            State::Missing(text) => ("missing", text),
            State::Note(text) => ("note   ", text),
        };
        missing |= matches!(state, State::Missing(_));
        out::plain(format!("{word} {name}: {text}"));
    }
    Ok(if broken { 2 } else { u8::from(missing) })
}

/// The oldest git that can merge without a checkout (`merge-tree --write-tree`), which `merge` needs.
const GIT: (u32, u32) = (2, 38);

/// `said` is what git says about its version, None when it does not start.
fn git_line(said: Option<String>) -> State {
    match said {
        None => State::Missing("install git with your distribution's package manager".into()),
        Some(said) if git_is_old(&said) => State::Missing(format!(
            "{said} is too old: the factory needs {}.{} or newer; install a newer one with your distribution's package manager",
            GIT.0, GIT.1
        )),
        Some(said) => State::Ok(said),
    }
}

/// `git version 2.45.1`; words of another form are let pass.
fn git_is_old(said: &str) -> bool {
    let mut numbers = said
        .split_whitespace()
        .nth(2)
        .unwrap_or_default()
        .split('.')
        .map(str::parse::<u32>);
    match (numbers.next(), numbers.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) < GIT,
        _ => false,
    }
}

/// Who the commits are by. git's own words are not shown: they hold an address, a set one or a guessed one.
fn identity(folder: &Path) -> State {
    match git::read(folder, &["var", "GIT_COMMITTER_IDENT"]) {
        Ok(_) => State::Ok("git knows who makes the commits".into()),
        // git fails alike when it cannot read its settings. This question tells the two apart: no answer is no failure, and the
        // words of a failure name the file and the line and no address.
        Err(_) => match git::answer(folder, &["config", "--get", "user.email"]) {
            Ok(_) => State::Missing(
                "run git config --global user.name \"...\" and git config --global user.email \"...\""
                    .into(),
            ),
            Err(e) => State::Missing(format!(
                "git cannot read its settings, repair what it names: {e}"
            )),
        },
    }
}

fn of_project(p: &Project) -> Vec<(&'static str, State)> {
    let mut lines = vec![
        ("state folder", state_folder(p)),
        ("worktrees", worktrees(p)),
        ("builds", builds(p)),
        ("permissions", allowed(p)),
    ];
    let wanted = p.config.gate.min_free_gb;
    for (name, path) in [("space, project", &p.here), ("space, state", &p.state)] {
        lines.push((
            name,
            match space::free_gb(path) {
                Ok(gb) if gb >= wanted => {
                    State::Ok(format!("{gb} GB free, the gate wants {wanted}"))
                }
                Ok(gb) => State::Missing(format!(
                    "only {gb} GB free, the gate wants {wanted}: free some space"
                )),
                Err(e) => State::Missing(e.to_string()),
            },
        ));
    }
    if p.config.release.is_some() {
        lines.push(program(
            "gh",
            "install the GitHub CLI, then `gh auth login`: `release` needs it",
        ));
    }
    if !p.here.join(shapes::SPEC).exists() {
        lines.push((
            "specification",
            State::Note(format!(
                "there is no {}, which says how the finished program shall be: the skill `wave-factory:spec` writes it with you",
                shapes::SPEC
            )),
        ));
    }
    lines.extend(texts(p));
    lines.extend(explanations(p).map(|state| ("explanations", state)));
    lines
}

/// Whether the project still explains its files with the words of an earlier version. It works with those, too.
fn explanations(p: &Project) -> Option<State> {
    let found = init::outdated(&p.here, &p.config)?;
    let mut said: Vec<String> = found.unread.iter().map(Fail::to_string).collect();
    if !found.files.is_empty() {
        said.push(format!(
            "the explanations in {} are not those of this version, because they are from an earlier one or because somebody \
             changed them: `wave-factory init` prints the ones of this version and changes nothing in a file that is there",
            found.files.join(" and ")
        ));
    }
    Some(if said.is_empty() {
        State::Ok("the explanations in factory/ are those of this version".into())
    } else {
        State::Note(said.join("; "))
    })
}

/// The Markdown files in `factory/`. Nothing is missing when an entry has another form, so it is a hint here; `plan`
/// refuses it.
fn texts(p: &Project) -> Vec<(&'static str, State)> {
    let name = "texts";
    let Some(wrong) = shapes::wrong(&p.here) else {
        return Vec::new();
    };
    if wrong.is_empty() {
        return vec![(
            name,
            State::Ok("the entries in factory/ have their form".into()),
        )];
    }
    let shown = shapes::some(wrong).into_iter();
    shown.map(|hint| (name, State::Note(hint))).collect()
}

/// Claude Code reads its settings when a session starts, and passes over a folder in them that is not there.
fn worktrees(p: &Project) -> State {
    let folder = p.worktrees();
    let shown = folder.display();
    if folder.is_dir() {
        return State::Ok(shown.to_string());
    }
    State::Note(format!(
        "{shown} is not there yet: `wave-factory init` makes it, or set `[wave] worktrees` in {FILE} to a folder you may \
         write in. Then start a new Claude Code session, or agents may have to ask before they write there"
    ))
}

fn allowed(p: &Project) -> State {
    match permissions::note(p) {
        Ok(None) => State::Ok(format!(
            "{} has what the agents of a wave need",
            machine::SETTINGS
        )),
        Ok(Some(note)) => State::Note(note),
        Err(e) => State::Note(e.to_string()),
    }
}

fn builds(p: &Project) -> State {
    look_at_builds(p).unwrap_or_else(|e| State::Missing(e.to_string()))
}

fn look_at_builds(p: &Project) -> Res<State> {
    let folders = workspaces::all(&p.here)?;
    let mut found = Vec::new();
    for folder in &folders {
        found.extend(workspaces::untidy(&p.here, folder)?);
    }
    Ok(if folders.is_empty() {
        State::Note(
            "there is no Cargo.toml yet: run `wave-factory doctor` again when there is one".into(),
        )
    } else if found.is_empty() {
        State::Ok("what cargo makes stays out of git's way".into())
    } else if folders.len() == 1 {
        State::Missing(found.join("; "))
    } else {
        State::Note(format!(
            "there are several workspaces; this counts for each that a step builds: {}",
            found.join("; ")
        ))
    })
}

fn state_folder(p: &Project) -> State {
    let path = &p.state;
    if let Err(e) = p.make_state() {
        return State::Missing(e.to_string());
    }
    let probe = path.join(format!("doctor-{}", std::process::id()));
    let tried = std::fs::write(&probe, "").and_then(|()| std::fs::remove_file(&probe));
    match tried {
        Ok(()) => State::Ok(path.display().to_string()),
        Err(e) => State::Missing(format!("{} cannot be written: {e}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_git_is_noticed() {
        for (said, old) in [
            ("git version 2.37.9", true),
            ("git version 1.99", true),
            ("git version 2.38.0", false),
            ("git version 3.0", false),
            ("git version 2.45.1.rc0", false),
            ("git", false),
        ] {
            assert_eq!(git_is_old(said), old, "{said}");
        }
    }
}
