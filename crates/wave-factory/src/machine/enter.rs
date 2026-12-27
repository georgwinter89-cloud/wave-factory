//! `shell`, and the same for the program's own runs: into the slice, and cargo pointed at the queue.
//!
//! The protection must never stop work. Whatever fails here is said once, and the command runs all the same.

use super::kept::{self, RUSTC_WRAPPER};
use super::owner::{Owner, PROJECT};
use super::runtime::{self, RUN_LINK, RUSTC_LINK, forget, note_once, say_left};
use super::settings::Settings;
use super::slice::Slice;
use crate::clock;
use crate::fail::{OrBroken, Res};
use crate::testlog::COMMAND;
use std::ffi::{OsStr, OsString};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

type Variables = Vec<(String, OsString)>;

/// Runs a line as Claude Code would, with this process's number, streams and folder; only an error comes back.
pub fn shell(line: &OsStr) -> Res<u8> {
    let started = clock::now_ms();
    let mut bash = Command::new("bash");
    // Behind the two dashes a line that begins with one is no option.
    bash.args(["-c", "--"]).arg(line);
    // What is there already is of the command around this one.
    bash.env_remove(COMMAND);
    if let Some(owner) = Owner::here() {
        let variables = protect(&owner);
        // Without any, no test program is sent to the queue, which would write the time down.
        if !variables.is_empty() {
            bash.env(COMMAND, started.to_string()).envs(variables);
        }
    }
    Err(bash.exec()).or_broken(|| "cannot start bash".into())
}

/// The same for the rest of this run and whatever it starts: the gate also protects when it is started by hand.
pub fn enter(root: &Path) {
    for (key, value) in protect(&Owner::of(root)) {
        // SAFETY: the command line calls this before the program has a second thread, and so nobody reads the
        // environment at the same time.
        unsafe { std::env::set_var(key, value) };
    }
}

/// Moves this process into the slice, and gives the variables that send cargo's programs to the queue. A project that is
/// not on the owner's list gets neither. The list is read each time, because a session keeps the prefix it began with.
fn protect(owner: &Owner) -> Variables {
    let settings = Settings::in_force();
    if !settings.protects(&owner.root) {
        return Vec::new();
    }
    say_left();
    match &settings.wrong {
        Some(wrong) => note_once("settings", wrong),
        None => forget("settings"),
    }
    if cfg!(target_os = "linux") {
        let joined = Slice::shared().and_then(|slice| {
            if slice.holds_me() {
                return Ok(());
            }
            slice.join(
                &owner.id(),
                settings.settings.limit(),
                settings.wrong.is_none(),
            )
        });
        match joined {
            Ok(()) => forget("slice"),
            Err(e) => note_once(
                "slice",
                &format!(
                    "the shared memory limit does not hold here, the commands run without it: {e}"
                ),
            ),
        }
    }
    match variables(owner) {
        Ok(variables) => {
            forget("slots");
            variables
        }
        Err(e) => {
            note_once(
                "slots",
                &format!("compilers and tests do not wait for each other here: {e}"),
            );
            Vec::new()
        }
    }
}

fn variables(owner: &Owner) -> Res<Variables> {
    let mut all = vec![(PROJECT.to_string(), owner.root.clone().into_os_string())];
    // What was set already is kept beside, and runs inside the slot. Ours is there in a command that a command starts.
    let mut put = |key: String, link: &Path| {
        if let Some(before) = std::env::var_os(&key).filter(|value| !runtime::is_own(value)) {
            all.push((kept::name(&key), before));
        }
        all.push((key, link.as_os_str().into()));
    };
    let link = runtime::link(RUSTC_LINK)?;
    put(RUSTC_WRAPPER.into(), &link);
    let link = runtime::link(RUN_LINK)?;
    // cargo takes this value apart at each space, and has no way to write one that belongs to a path.
    if link
        .as_os_str()
        .to_string_lossy()
        .contains(char::is_whitespace)
    {
        note_once(
            "runner",
            &format!(
                "tests do not wait for a slot: there is a space in {}",
                link.display()
            ),
        );
        return Ok(all);
    }
    for target in kept::host_targets() {
        put(kept::runner_key(&target), &link);
    }
    Ok(all)
}
