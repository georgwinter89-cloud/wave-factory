//! What /proc says about the processes.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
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

/// The file it runs, without links.
pub fn program(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
}

/// Its current folder. The kernel names it without links.
pub fn folder(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// Whether it is paused, by Ctrl-Z or a debugger: until somebody lets it go on it does nothing.
pub fn is_paused(pid: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"));
    stat.is_ok_and(|stat| fields(&stat).is_some_and(|f| matches!(f.first(), Some(&("T" | "t")))))
}

/// In /proc a second has this many, whatever the kernel itself counts in.
const TICKS: u64 = 100;

/// The parent, and how long the process and its ended children have worked.
pub fn times(pid: u32) -> Option<(u32, Duration)> {
    let (parent, ticks) = times_in(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)?;
    Some((parent, Duration::from_millis(ticks * 1000 / TICKS)))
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
}
