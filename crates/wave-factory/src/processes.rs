//! The processes of this computer. Those of other users cannot be read and are left out.

use std::path::Path;

pub fn all() -> impl Iterator<Item = u32> {
    let dir = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    dir.filter_map(|e| e.file_name().to_str()?.parse().ok())
}

pub fn name(pid: u32) -> String {
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    name.trim().to_string()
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

/// Whether its current folder is `dir` or lies below it. The kernel names it without links, so `dir` must have none.
pub fn is_below(pid: u32, dir: &Path) -> bool {
    std::fs::read_link(format!("/proc/{pid}/cwd")).is_ok_and(|at| at.starts_with(dir))
}
