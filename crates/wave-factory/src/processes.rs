//! The processes of this computer. Those of other users cannot be read and are left out.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn all() -> impl Iterator<Item = u32> {
    let dir = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    dir.filter_map(|e| e.file_name().to_str()?.parse().ok())
}

pub fn name(pid: u32) -> String {
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    name.trim().to_string()
}

/// The words it was started with, its own name first. None when they cannot be read, or when it has ended.
pub fn words(pid: u32) -> Option<Vec<OsString>> {
    let all = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let all = all.strip_suffix(b"\0")?;
    let words = all.split(|b| *b == 0);
    Some(words.map(|word| OsStr::from_bytes(word).into()).collect())
}

/// The process that started it, or that took it over when that one ended.
pub fn parent(pid: u32) -> Option<u32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    fields(&stat)?.get(1)?.parse().ok()
}

/// The value a process has for a variable of its environment, None when it is not set or empty.
pub fn variable(pid: u32, key: &str) -> Option<String> {
    let all = std::fs::read(format!("/proc/{pid}/environ")).ok()?;
    let value = all
        .split(|b| *b == 0)
        .find_map(|set| set.strip_prefix(key.as_bytes())?.strip_prefix(b"="))?;
    (!value.is_empty()).then(|| String::from_utf8_lossy(value).into_owned())
}

/// The group it belongs to, which `kill -- -<group>` stops as a whole; None when it has ended.
pub fn group(pid: u32) -> Option<i32> {
    let pid = i32::try_from(pid).ok()?;
    // SAFETY: getpgid takes a number, keeps nothing, and answers -1 for a process that is not there.
    let group = unsafe { libc::getpgid(pid) };
    (group > 0).then_some(group)
}

/// The file it runs, without links.
pub fn program(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
}

/// The same file, to read. The kernel opens it also when it was removed or replaced since.
pub fn file(pid: u32) -> std::io::Result<File> {
    File::open(format!("/proc/{pid}/exe"))
}

/// Its current folder. The kernel names it without links.
pub fn folder(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// Whether its current folder is `dir`, which must be without links, or lies below it.
pub fn is_below(pid: u32, dir: &Path) -> bool {
    folder(pid).is_some_and(|at| at.starts_with(dir))
}

/// The user it runs for. Unlike its file, that can be read for a process of any user.
pub fn owner(pid: u32) -> Option<u32> {
    std::fs::metadata(format!("/proc/{pid}"))
        .ok()
        .map(|it| it.uid())
}

/// The number of the user this program runs for.
pub fn user() -> u32 {
    // SAFETY: getuid takes nothing and cannot fail.
    unsafe { libc::getuid() }
}

/// Whether it is paused, by Ctrl-Z or a debugger: until somebody lets it go on it does nothing.
pub fn is_paused(pid: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"));
    stat.is_ok_and(|stat| fields(&stat).is_some_and(|f| matches!(f.first(), Some(&("T" | "t")))))
}

/// How long the processors have worked for each process and everything it has started that is still below it, or that
/// has ended and was waited for. One that is gone is left out.
pub fn worked(pids: &[u32]) -> HashMap<u32, Duration> {
    let all: Vec<(u32, u32, u64)> = all()
        .filter_map(|pid| Some((pid, times(pid)?)))
        .map(|(pid, (parent, ticks))| (pid, parent, ticks))
        .collect();
    let mut children: HashMap<u32, Vec<(u32, u64)>> = HashMap::new();
    for (pid, parent, ticks) in &all {
        children.entry(*parent).or_default().push((*pid, *ticks));
    }
    let own = all.iter().filter(|(pid, ..)| pids.contains(pid));
    own.map(|(pid, _, ticks)| {
        let (mut sum, mut open) = (0, vec![(*pid, *ticks)]);
        while let Some((pid, ticks)) = open.pop() {
            sum += ticks;
            // Taken out, so that a list that changed while it was read cannot lead in a circle.
            open.extend(children.remove(&pid).unwrap_or_default());
        }
        (*pid, Duration::from_millis(sum * 1000 / TICKS))
    })
    .collect()
}

/// In /proc a second has this many, whatever the kernel itself counts in.
const TICKS: u64 = 100;

/// The parent, and the ticks that the process and its ended children have used.
fn times(pid: u32) -> Option<(u32, u64)> {
    times_in(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

/// What stands behind the name, which is in brackets and may hold anything: first the state, then the parent.
fn fields(stat: &str) -> Option<Vec<&str>> {
    Some(stat.rsplit_once(") ")?.1.split(' ').collect())
}

fn times_in(stat: &str) -> Option<(u32, u64)> {
    let fields = fields(stat)?;
    let parent = fields.get(1)?.parse().ok()?;
    let ticks = fields.get(11..15)?.iter().map(|n| n.parse::<u64>());
    Some((parent, ticks.sum::<Result<u64, _>>().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_work_of_a_process_is_found_behind_any_name() {
        let stat =
            "812 (a) b (c) S 7 812 812 0 -1 4194560 1 2 3 4 10 20 300 4000 20 0 1 0 99 5 6\n";
        assert_eq!(times_in(stat), Some((7, 4330)));
        assert_eq!(times_in("812 (a"), None);
    }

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
