//! A project's `.claude/settings.local.json`: the one entry that sends Claude Code's commands through `shell`, with the script
//! it names, and the way in for whoever else changes the file. It is the owner's: only what is ours changes, and every other
//! byte stays.

pub mod edit;
mod undo;

use super::owner::{Owner, PROJECT};
use super::runtime;
use crate::fail::{Fail, OrBroken, Res, broken, refused};
use crate::files::{self, Beside};
use crate::project;
use crate::shell::quote;
use serde_json::Value;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
pub use undo::Undo;

/// The variable of Claude Code: a program that gets each command line as its one argument.
pub const KEY: &str = "CLAUDE_CODE_SHELL_PREFIX";
/// The file from the project's root.
pub const SETTINGS: &str = ".claude/settings.local.json";
/// The script's name in the project's state folder.
const SCRIPT: &str = "claude-shell";
/// Beside the script: there is no `env` in the settings but the one that our entry needed.
const MADE_ENV: &str = "claude-env-made";
/// What stands for a file that is not there.
const EMPTY: &str = "{}\n";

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

/// The script that the value of an entry names, None when the entry is not ours.
fn our_script(value: &Value) -> Option<PathBuf> {
    let path = Path::new(value.as_str()?);
    let below = project::state_root().is_ok_and(|root| path.starts_with(root));
    let leads_up = path.components().any(|part| part == Component::ParentDir);
    let is_ours = below && !leads_up && path.file_name().is_some_and(|name| name == SCRIPT);
    is_ours.then(|| path.into())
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
         # sessions share one memory limit. `wave-factory machine unprotect <folder>` ends that, or `--all`\n\
         # in place of the folder for every project.\n\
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

/// The program that has `shell`. The viewer protects a project as well, and lies beside it.
fn program(own: &Path) -> PathBuf {
    own.with_file_name("wave-factory")
}

/// The settings file, by links that stay inside the project; the owner may have made some.
fn settings_file(root: &Path) -> Res<PathBuf> {
    let file = root.join(SETTINGS);
    let folder = file.parent().expect("it lies in .claude");
    let real_root = root.canonicalize().unwrap_or_else(|_| root.into());
    for path in [folder, &file] {
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        let real = path.canonicalize();
        if !real.as_ref().is_ok_and(|real| real.starts_with(&real_root)) {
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

/// What `look` finds in the text of the file, which is that of an empty one when there is none.
pub fn read<T>(root: &Path, look: impl Fn(&str) -> Result<T, String>) -> Res<T> {
    let file = settings_file(root)?;
    let text = files::text(&file)?;
    look(text.as_deref().unwrap_or(EMPTY)).map_err(|e| unreadable(&file, &e))
}

/// Whether the file has the entry, and whose it is.
pub fn entry(root: &Path) -> Res<Entry> {
    Ok(match read(root, |text| edit::value(text, KEY))? {
        None => Entry::None,
        Some(value) if our_script(&value).is_some() => Entry::Ours,
        Some(_) => Entry::Other,
    })
}

/// The script that our entry names, None without one of ours.
fn our_entry(root: &Path) -> Res<Option<PathBuf>> {
    let value = read(root, |text| edit::value(text, KEY))?;
    Ok(value.as_ref().and_then(our_script))
}

/// The script that our entry names when it is gone or cannot be run. Then Claude Code can run no command of the project.
pub fn lost_script(root: &Path) -> Res<Option<PathBuf>> {
    // The shell that runs it has to read it, too.
    let is_whole = |script: &PathBuf| {
        script.is_file() && files::mode(script).is_some_and(|mode| mode & 0o500 == 0o500)
    };
    Ok(our_entry(root)?.filter(|script| !is_whole(script)))
}

/// Whether the entry may be in a file that [`entry`] cannot read.
pub fn may_have_entry(root: &Path) -> bool {
    let text = files::text(&root.join(SETTINGS));
    text.map_or(true, |text| text.is_some_and(|text| text.contains(KEY)))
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
    let mut had_env = true;
    let is_new = change(&owner.root, undo, |text| {
        had_env = edit::has_env(text)?;
        edit::set(text, KEY, &value)
    })?;
    if is_new {
        // One from an earlier time may lie there.
        let mark = owner.state()?.join(MADE_ENV);
        if had_env {
            files::remove(&mark)?;
        } else {
            files::replace_as(&mark, "", 0o600)?;
        }
    }
    Ok(is_new)
}

/// Takes our entry out of the file, and with it an `env` that it alone needed; somebody else's stays.
pub fn remove(root: &Path) -> Res<bool> {
    let Some(script) = our_entry(root)? else {
        return Ok(false);
    };
    let mark = script.with_file_name(MADE_ENV);
    let made_env = mark.exists();
    let is_done = change(root, &mut Undo::default(), |text| {
        let text = edit::remove(text, KEY)?;
        if made_env {
            edit::remove_empty_env(&text)
        } else {
            Ok(text)
        }
    })?;
    files::remove(&mark)?;
    Ok(is_done)
}

/// Replaces the file as a whole; true when that changed it. Claude Code writes it as well: what came in between is read
/// again, and `new` is asked again.
pub fn change(
    root: &Path,
    undo: &mut Undo,
    mut new: impl FnMut(&str) -> Result<String, String>,
) -> Res<bool> {
    let file = settings_file(root)?;
    let folder = file.parent().expect("it lies in .claude");
    for _ in 0..5 {
        let old = files::text(&file)?;
        let text = new(old.as_deref().unwrap_or(EMPTY)).map_err(|e| unreadable(&file, &e))?;
        if old.as_ref() == Some(&text) {
            return Ok(false);
        }
        match std::fs::create_dir(folder) {
            Ok(()) => undo.made(folder),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e).or_broken(|| format!("cannot make {}", folder.display())),
        }
        let mode = files::mode(&file).unwrap_or(0o600);
        let new = Beside::write(&file, &text, mode)?;
        if new.put_over(files::text(&file), old.as_deref())? {
            undo.changed(&file, old, text, root);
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
            "/home/alice/bin/wave-viewer",
            "/home/alice/bin/wave-factory",
        ] {
            assert_eq!(
                program(Path::new(own)),
                Path::new("/home/alice/bin/wave-factory")
            );
        }
    }

    /// A permission that Claude Code saves while the new text is made is read again, not lost.
    #[test]
    fn what_somebody_saves_meanwhile_stays() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(SETTINGS);
        std::fs::create_dir(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "a").unwrap();
        let mut asked = Vec::new();
        let is_changed = change(dir.path(), &mut Undo::default(), |text| {
            if asked.is_empty() {
                std::fs::write(&file, "b").unwrap();
            }
            asked.push(text.to_string());
            Ok(format!("{text}+"))
        });
        assert!(is_changed.unwrap());
        assert_eq!(asked, ["a", "b"]);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "b+");
    }
}
