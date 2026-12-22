//! Asking git the way `wave-factory` does: about the named folder, whatever repository the environment names, and
//! without a lock, because an agent's git may run at the same moment.

use std::path::Path;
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
