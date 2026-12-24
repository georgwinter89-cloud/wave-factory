//! The one entry in a project's `.claude/settings.local.json` that sends Claude Code's commands through `shell`, and the
//! script it names. The file is the owner's: only the entry changes, and every other byte stays.

mod edit;
mod undo;

use super::owner::{Owner, PROJECT};
use super::runtime;
use crate::fail::{Fail, OrBroken, Res, broken, refused};
use crate::files;
use crate::project;
use crate::shell::quote;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
pub use undo::{Ours, Undo};

/// The variable of Claude Code: a program that gets each command line as its one argument.
pub const KEY: &str = "CLAUDE_CODE_SHELL_PREFIX";
/// The file from the project's root.
pub const SETTINGS: &str = ".claude/settings.local.json";
/// The script's name in the project's state folder.
const SCRIPT: &str = "claude-shell";

/// What the file says about the entry.
#[derive(Debug, PartialEq, Eq)]
pub enum Entry {
    None,
    Ours,
    /// Somebody else's prefix.
    Other,
}

/// The value of the entry. Claude Code takes a value apart at its last ` -`, and what stands before is one word: so it is
/// the path of a script, which may hold spaces.
pub fn value(owner: &Owner) -> Res<String> {
    let path = owner.state()?.join(SCRIPT);
    let path = path.to_str().map(str::to_string).ok_or_else(|| {
        refused(format!(
            "the state folder {} has a name that JSON cannot hold",
            path.display()
        ))
    })?;
    if path.contains(" -") {
        return Err(refused(format!(
            "Claude Code would take {path} apart, because it holds a space before a dash: set XDG_STATE_HOME to another folder"
        )));
    }
    Ok(path)
}

fn is_ours(value: &str) -> bool {
    let path = Path::new(value);
    let below = project::state_root().is_ok_and(|root| path.starts_with(root));
    let leads_up = path.components().any(|part| part == Component::ParentDir);
    below && !leads_up && path.file_name().is_some_and(|name| name == SCRIPT)
}

/// Writes the script. It must outlive the program: when that is gone, or an older one that has no `shell`, the lines run
/// as if there were no prefix.
pub fn write_script(owner: &Owner) -> Res<()> {
    let folder = owner.state()?;
    files::make_private_folder(&folder)?;
    let root = quote(&owner.root.display().to_string());
    let program = quote(&program(&runtime::own_path()?).display().to_string());
    let text = format!(
        "#!/bin/sh\n\
         # Written by `wave-factory`. Claude Code runs every command of the project through this script, so that all\n\
         # sessions share one memory limit. `wave-factory machine unprotect <folder>` ends that.\n\
         export {PROJECT}={root}\n\
         for program in {program} wave-factory; do\n\
         \x20   if \"$program\" shell --help >/dev/null 2>&1; then\n\
         \x20       exec \"$program\" shell -- \"$1\"\n\
         \x20   fi\n\
         done\n\
         exec bash -c -- \"$1\"\n"
    );
    files::replace_as(&folder.join(SCRIPT), &text, 0o700)
}

/// The program that has `shell`. Wellenblick protects a project as well, and lies beside it.
fn program(own: &Path) -> PathBuf {
    own.with_file_name("wave-factory")
}

/// The settings file, by links that stay inside the project; the owner may have made some.
fn settings_file(root: &Path) -> Res<PathBuf> {
    let file = root.join(SETTINGS);
    let folder = file.parent().expect("it lies in .claude");
    for path in [folder, &file] {
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        let real = path.canonicalize();
        if !real.as_ref().is_ok_and(|real| real.starts_with(root)) {
            let to = std::fs::read_link(path).unwrap_or_default();
            return Err(refused(format!(
                "{} leads out of the project, to {}: nothing is written there",
                path.display(),
                to.display()
            )));
        }
        if path == folder && !real.is_ok_and(|real| real.is_dir()) || path == file && meta.is_dir()
        {
            return Err(refused(format!("{} is in the way", path.display())));
        }
    }
    Ok(files::real(&file))
}

/// Whether the file has the entry, and whose it is.
pub fn entry(root: &Path) -> Res<Entry> {
    let file = settings_file(root)?;
    let Some(text) = files::text(&file)? else {
        return Ok(Entry::None);
    };
    let value = edit::value(&text, KEY).map_err(|e| unreadable(&file, &e))?;
    Ok(match value {
        None => Entry::None,
        Some(value) if value.as_str().is_some_and(is_ours) => Entry::Ours,
        Some(_) => Entry::Other,
    })
}

fn unreadable(file: &Path, why: &str) -> Fail {
    refused(format!(
        "{}: {why}. Nothing was changed there",
        file.display()
    ))
}

/// Whether the entry can go into the file, and what its value will be.
pub fn may_add(owner: &Owner) -> Res<String> {
    let value = value(owner)?;
    if entry(&owner.root)? == Entry::Other {
        return Err(refused(format!(
            "{} sets {KEY} to something else already. Only one program can stand there: take it out first",
            owner.root.join(SETTINGS).display()
        )));
    }
    Ok(value)
}

/// Puts the entry into the file; true when that changed it. `undo` learns what it takes to have it as before.
pub fn add(owner: &Owner, undo: &mut Undo) -> Res<bool> {
    let value = may_add(owner)?;
    change(&owner.root, undo, |text| match text {
        Some(text) => edit::set(text, KEY, &value),
        None => edit::set("{}\n", KEY, &value),
    })
}

/// Takes our entry out of the file; somebody else's stays.
pub fn remove(root: &Path) -> Res<bool> {
    if entry(root)? != Entry::Ours {
        return Ok(false);
    }
    change(root, &mut Undo::default(), |text| {
        edit::remove(text.unwrap_or("{}"), KEY)
    })
}

/// Replaces the file as a whole. Claude Code writes it as well: what came in between is read again.
fn change(
    root: &Path,
    undo: &mut Undo,
    new: impl Fn(Option<&str>) -> Result<String, String>,
) -> Res<bool> {
    let file = settings_file(root)?;
    let folder = file.parent().expect("it lies in .claude");
    for _ in 0..5 {
        let old = files::text(&file)?;
        let text = new(old.as_deref()).map_err(|e| unreadable(&file, &e))?;
        if old.as_ref() == Some(&text) {
            return Ok(false);
        }
        match std::fs::create_dir(folder) {
            Ok(()) => undo.made(folder),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e).or_broken(|| format!("cannot make {}", folder.display())),
        }
        let mode = files::mode(&file).unwrap_or(0o600);
        if files::text(&file)? == old {
            files::replace_as(&file, &text, mode)?;
            undo.changed(&file, old, Some(text), Ours::Entry(root.into()));
            return Ok(true);
        }
    }
    Err(broken(format!(
        "{} changes all the time: try again",
        file.display()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_names_the_program_that_has_the_command() {
        for own in [
            "/home/alice/bin/wellenblick",
            "/home/alice/bin/wave-factory",
        ] {
            assert_eq!(
                program(Path::new(own)),
                Path::new("/home/alice/bin/wave-factory")
            );
        }
    }
}
