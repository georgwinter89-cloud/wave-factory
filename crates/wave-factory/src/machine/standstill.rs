//! Whether the programs that have a slot still get on. A test that starts cargo may wait for a build folder, while the cargo
//! that has the folder waits for a slot: then nobody would ever go on. So when nobody who has a slot works for a while, the
//! first in the queue starts beside them.

use crate::clock;
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::locks::{self, Holder};
use crate::processes;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// So long nobody has to have worked, in milliseconds.
const LONG: u64 = 10_000;
/// Work that does not count: whoever waits may look again now and then.
const LITTLE: Duration = Duration::from_millis(500);
/// How old what was seen may be. To look at all processes costs a few milliseconds.
const EVERY: Duration = Duration::from_millis(500);

/// One that has a slot, as it was when it last did more than a little.
#[derive(Serialize, Deserialize)]
struct Seen {
    pid: u32,
    /// When it got the slot, in unix seconds: a number may come back for another process.
    since: u64,
    worked: Duration,
    /// Unix milliseconds.
    at: u64,
}

impl Seen {
    fn is(&self, holder: &Holder) -> bool {
        (self.pid, self.since) == (holder.pid, holder.since)
    }
}

/// Whether all that hold these slots stand still. Only the first in the queue asks, so nobody else writes `file`. It stays
/// for the next one: after a standstill a cargo has many more compilers to start, and they shall not all wait as long again.
pub fn is_there(file: &Path, slots: &[PathBuf]) -> Res<bool> {
    // One that has left no name does not work either: it is signed before anybody else can look.
    let holders: Vec<Holder> = slots.iter().filter_map(|s| locks::holder(s)).collect();
    let text = files::text(file)?.unwrap_or_default();
    // One half written by a killed program is as good as none: the time then begins anew.
    let mut seen: Vec<Seen> = serde_json::from_str(&text).unwrap_or_default();
    let made = file.metadata().and_then(|meta| meta.modified());
    let is_new = made.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < EVERY));
    if !is_new {
        seen = look(&holders, seen);
        let text = serde_json::to_string(&seen).or_broken(|| "cannot write numbers".into())?;
        files::replace_private(file, &text)?;
    }
    let now = clock::now_ms();
    let stands = |h: &Holder| seen.iter().any(|s| s.is(h) && s.at + LONG <= now);
    Ok(holders.iter().all(stands))
}

fn look(holders: &[Holder], before: Vec<Seen>) -> Vec<Seen> {
    let pids: Vec<u32> = holders.iter().map(|h| h.pid).collect();
    let worked = processes::worked(&pids);
    let one = |h: &Holder| {
        let now = Seen {
            pid: h.pid,
            since: h.since,
            worked: worked.get(&h.pid).copied().unwrap_or_default(),
            at: clock::now_ms(),
        };
        let same = |s: &&Seen| s.is(h) && s.worked.abs_diff(now.worked) <= LITTLE;
        before.iter().find(same).map_or(now, |s| Seen { ..*s })
    };
    holders.iter().map(one).collect()
}
