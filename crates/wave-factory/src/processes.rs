//! The processes of this computer. Those of other users cannot be read and are left out.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;

#[cfg(target_os = "macos")]
pub use system::{OpenFile, open_files};
pub use system::{all, file, folder, is_paused, name, owner, parent, program, set, words};

/// The value a process has for a variable of its environment, None when it is not set or empty, or when that cannot be read.
pub fn variable(pid: u32, key: &str) -> Option<String> {
    let value = set(pid, key).ok()??;
    (!value.is_empty()).then(|| value.to_string_lossy().into_owned())
}

/// The group it belongs to, which `kill -- -<group>` stops as a whole; None when it has ended.
pub fn group(pid: u32) -> Option<i32> {
    let pid = i32::try_from(pid).ok()?;
    // SAFETY: getpgid takes a number, keeps nothing, and answers -1 for a process that is not there.
    let group = unsafe { libc::getpgid(pid) };
    (group > 0).then_some(group)
}

/// Whether its current folder is `dir`, which must be without links, or lies below it.
pub fn is_below(pid: u32, dir: &Path) -> bool {
    folder(pid).is_some_and(|at| at.starts_with(dir))
}

/// The number of the user this program runs for.
pub fn user() -> u32 {
    // SAFETY: getuid takes nothing and cannot fail.
    unsafe { libc::getuid() }
}

/// How long the processors have worked for each process and everything it has started that is still below it, or that
/// has ended and was waited for. One that is gone is left out.
pub fn worked(pids: &[u32]) -> HashMap<u32, Duration> {
    let all: Vec<(u32, u32, Duration)> = all()
        .filter_map(|pid| Some((pid, system::times(pid)?)))
        .map(|(pid, (parent, time))| (pid, parent, time))
        .collect();
    let mut children: HashMap<u32, Vec<(u32, Duration)>> = HashMap::new();
    for (pid, parent, time) in &all {
        children.entry(*parent).or_default().push((*pid, *time));
    }
    let own = all.iter().filter(|(pid, ..)| pids.contains(pid));
    own.map(|(pid, _, time)| {
        let (mut sum, mut open) = (Duration::ZERO, vec![(*pid, *time)]);
        while let Some((pid, time)) = open.pop() {
            sum += time;
            // Taken out, so that a list that changed while it was read cannot lead in a circle.
            open.extend(children.remove(&pid).unwrap_or_default());
        }
        (*pid, sum)
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_child_does_counts_for_its_parent() {
        let own = std::process::id();
        let before = worked(&[own])[&own];
        let busy = "n=0; while [ $n -lt 300000 ]; do n=$((n+1)); done";
        let mut child = std::process::Command::new("sh")
            .args(["-c", busy])
            .spawn()
            .unwrap();
        child.wait().unwrap();
        assert!(worked(&[own])[&own] > before);
        assert_eq!(worked(&[child.id()]).len(), 0);
    }
}
