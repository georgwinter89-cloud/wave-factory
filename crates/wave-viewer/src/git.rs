//! Asking git the way `wave-factory` does: about the named folder, whatever repository the environment names, and
//! without a lock, because an agent's git may run at the same moment.

use std::ffi::OsStr;
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use wave_factory::git::command;

/// What git prints, or the first line of its complaint.
pub fn read(folder: &Path, args: &[&str]) -> Result<String, String> {
    let out = command(folder)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(said.lines().next().unwrap_or("git failed").to_string())
}

/// The same for output whose parts end with a NUL: only whole parts.
pub fn read_parts(folder: &Path, args: &[&OsStr], most: usize) -> Result<(Vec<u8>, bool), String> {
    let (mut said, more) = read_most(folder, args, most)?;
    if more {
        let end = said.iter().rposition(|b| *b == 0).map_or(0, |at| at + 1);
        said.truncate(end);
    }
    Ok((said, more))
}

/// The first `most` bytes that git prints, and whether there is more. Git ends by itself once nobody reads on.
pub fn read_most(folder: &Path, args: &[&OsStr], most: usize) -> Result<(Vec<u8>, bool), String> {
    let mut git = command(folder)
        // A project's own watcher is a program that this one would start.
        .args(["-c", "core.fsmonitor=false"])
        // The user's own separators would hide the line that names a commit's agent.
        .args(["-c", "trailer.separators=:"])
        .args(args)
        .env("LC_ALL", "C")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    let mut said = Vec::new();
    let read = git
        .stdout
        .take()
        .map(|out| out.take(most as u64 + 1).read_to_end(&mut said));
    let ended = git.wait().map_err(|e| format!("git: {e}"))?;
    let more = said.len() > most;
    said.truncate(most);
    match read {
        Some(Ok(_)) if more || ended.success() => Ok((said, more)),
        _ => Err("git failed".into()),
    }
}
