//! What the desk committed itself while a wave ran: decisions, open points and repairs go straight to the main branch.

use super::Commit;
use super::commits::{found, log_of};
use crate::git::read_parts;
use crate::gitlog::{COMMITS, base_of};
use crate::plan::Plan;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::Path;

/// The most bytes that are read of the main branch's hashes and times.
const LINES: usize = 4 << 20;

/// The main branch during a wave.
pub struct Main<'a> {
    pub branch: &'a str,
    /// When the wave began (ms), 0 where nobody knows it.
    pub start: i64,
    /// When it ended, none while it runs.
    pub end: Option<i64>,
}

/// The commits of the main branch from the wave's start until it was merged, or where it was not, until its end. `seen` are
/// those of the wave's branches: they are no other ones. Without the wave's first commit nobody knows where to begin.
/// Also whether something is missing.
pub fn commits(
    repo: &Path,
    plan: &Plan,
    main: &Main,
    seen: &HashSet<String>,
) -> Result<(Vec<Commit>, bool), String> {
    let Some(base) = base_of(plan).filter(|_| main.start > 0) else {
        return Ok((Vec::new(), false));
    };
    let range = format!("{base}..refs/heads/{}", main.branch);
    let args = [
        "log",
        "--first-parent",
        "--reverse",
        "-z",
        "--format=%H %ct %(trailers:key=Wave,valueonly,separator=%x2C)",
        &range,
        "--",
    ];
    let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
    let (said, mut cut) = read_parts(repo, &args, LINES)?;
    let said = String::from_utf8_lossy(&said);
    let mut during = Vec::new();
    let mut merged = false;
    for line in said.split('\0').filter(|l| !l.is_empty()) {
        let mut parts = line.splitn(3, ' ');
        let (Some(hash), Some(time)) = (parts.next(), parts.next()) else {
            continue;
        };
        let mut waves = parts.next().unwrap_or("").split(',').map(str::trim);
        if waves.any(|wave| wave == plan.wave) {
            merged = true;
            break;
        }
        let time = time.parse::<i64>().map_err(|e| format!("{hash}: {e}"))?;
        if time >= main.start / 1000 && !seen.contains(hash) {
            during.push((hash, time));
        }
    }
    if let Some(end) = main.end.filter(|_| !merged) {
        during.retain(|(_, time)| *time <= end / 1000);
    }
    if during.len() > COMMITS {
        cut = true;
        during.drain(..during.len() - COMMITS);
    }
    if during.is_empty() {
        return Ok((Vec::new(), cut));
    }
    let hashes: Vec<&str> = during.iter().map(|(hash, _)| *hash).collect();
    let (all, short) = log_of(repo, &["--diff-merges=off"], &hashes)?;
    let commits = hashes.iter().filter_map(|hash| found(&all, hash));
    let commits = commits.map(|c| Commit {
        on_main: true,
        ..c.clone()
    });
    Ok((commits.collect(), cut || short))
}
