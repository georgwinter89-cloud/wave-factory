//! `doctor`: whether this machine and this project have what the factory needs, one line each.

use crate::config::FILE;
use crate::fail::{Fail, Res};
use crate::machine;
use crate::out;
use crate::project::{Project, folder_with_config};
use crate::shapes;
use crate::space;
use crate::workspaces;
use std::process::{Command, Stdio};

/// How a line ends: what to do about it, and whether the factory works without.
pub enum State {
    Ok(String),
    Missing(String),
    /// Good to have.
    Note(String),
}

pub fn doctor() -> Res<u8> {
    let mut lines = vec![
        git_line(),
        program(
            "cargo",
            &["--version"],
            "install Rust from https://rustup.rs",
        ),
        program(
            "cargo clippy",
            &["clippy", "--version"],
            "run: rustup component add clippy",
        ),
        program(
            "rustfmt",
            &["fmt", "--version"],
            "run: rustup component add rustfmt",
        ),
    ];
    let folder = std::env::current_dir()
        .map_err(|e| Fail::Broken(format!("cannot read the current folder: {e}")))?;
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
    lines.push(match program("wave-viewer", &["--version"], "") {
        (name, State::Missing(_)) => (
            name,
            State::Note(format!(
                "the live view: `cargo install --locked --git {REPOSITORY} wave-viewer`"
            )),
        ),
        found => found,
    });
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

/// Where the programs are installed from.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// The oldest git that can merge without a checkout (`merge-tree --write-tree`), which `merge` needs.
const GIT: (u32, u32) = (2, 38);

fn git_line() -> (&'static str, State) {
    let repair = "install git with your distribution's package manager";
    let (name, state) = program("git", &["--version"], repair);
    let state = match state {
        State::Ok(said) if git_is_old(&said) => State::Missing(format!(
            "{said} is too old: the factory needs {}.{} or newer",
            GIT.0, GIT.1
        )),
        state => state,
    };
    (name, state)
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

/// `cargo clippy` and `rustfmt` are asked through cargo, as the steps of a project call them.
fn program(name: &'static str, args: &[&str], repair: &str) -> (&'static str, State) {
    let file = if args.len() > 1 { "cargo" } else { name };
    let state = starts(file, args).map_or(State::Missing(repair.into()), State::Ok);
    (name, state)
}

/// The first line the program says, None when it is missing or fails.
pub fn starts(file: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(file)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout);
    Some(text.lines().next().unwrap_or("").into())
}

fn of_project(p: &Project) -> Vec<(&'static str, State)> {
    let mut lines = vec![
        ("state folder", state_folder(p)),
        ("worktrees", worktrees(p)),
        ("builds", builds(p)),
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
            &["--version"],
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
    lines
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
