//! Whether the programs that have a slot still get on. A test that starts cargo may wait for a build folder, while the cargo
//! that has the folder waits for a slot: then nobody would ever go on. So when nobody who has a slot works for a while, the
//! first in the queue starts beside them.

use crate::clock;
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::locks::{self, Holder};
use crate::processes;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// So long nobody has to have worked, in milliseconds.
const LONG: u64 = 10_000;
/// Work that does not count: whoever waits may look again now and then.
const LITTLE: Duration = Duration::from_millis(500);
/// How old what was seen may be. To look at all processes costs a few milliseconds.
const EVERY: Duration = Duration::from_millis(500);

/// One that has a slot, as it was when it last did more than a little.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

/// Whether all that hold these slots stand still. Only the first in the queue asks; one that was paused may do so beside it
/// for a moment, so `file` is written under a name of its own first. It stays for the next one: after a standstill a cargo
/// has many more compilers to start, and they shall not all wait as long again.
pub fn is_there(file: &Path, slots: &[PathBuf]) -> Res<bool> {
    // One without a name was paused, or killed, before it signed. It does not work, so it does not count against a standstill.
    let holders: Vec<Holder> = slots.iter().filter_map(|s| locks::holder(s)).collect();
    let text = files::text(file)?.unwrap_or_default();
    // One half written by a killed program is as good as none: the time then begins anew.
    let mut seen: Vec<Seen> = serde_json::from_str(&text).unwrap_or_default();
    if !files::is_younger(file, EVERY) {
        let pids: Vec<u32> = holders.iter().map(|h| h.pid).collect();
        seen = look(&holders, &seen, &processes::worked(&pids), clock::now_ms());
        let text = serde_json::to_string(&seen).or_broken(|| "cannot write numbers".into())?;
        files::replace_as(file, &text, 0o600)?;
    }
    let now = clock::now_ms();
    let stands = |h: &Holder| seen.iter().any(|s| s.is(h) && s.at + LONG <= now);
    Ok(holders.iter().all(stands))
}

/// What is known of each holder now: who has done more than a little since `before` is new again.
fn look(
    holders: &[Holder],
    before: &[Seen],
    worked: &HashMap<u32, Duration>,
    now: u64,
) -> Vec<Seen> {
    let one = |h: &Holder| {
        let worked = worked.get(&h.pid).copied().unwrap_or_default();
        let same = |s: &&Seen| s.is(h) && s.worked.abs_diff(worked) <= LITTLE;
        before.iter().find(same).cloned().unwrap_or(Seen {
            pid: h.pid,
            since: h.since,
            worked,
            at: now,
        })
    };
    holders.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Else a compiler that takes longer than ten seconds would let further ones in beside it.
    #[test]
    fn whoever_works_begins_anew_and_whoever_does_not_keeps_its_time() {
        let holder = Holder {
            pid: 7,
            since: 100,
            ..Holder::now("build PA", None)
        };
        let seen = |since: u64, worked: u64, at: u64| Seen {
            pid: 7,
            since,
            worked: Duration::from_millis(worked),
            at,
        };
        let look = |before: Seen, worked: u64| {
            let worked = HashMap::from([(7, Duration::from_millis(worked))]);
            look(std::slice::from_ref(&holder), &[before], &worked, 9000)
        };
        assert_eq!(look(seen(100, 2000, 1000), 2501), [seen(100, 2501, 9000)]);
        assert_eq!(look(seen(100, 2000, 1000), 2500), [seen(100, 2000, 1000)]);
        // The number has come back for another process.
        assert_eq!(look(seen(99, 2000, 1000), 2000), [seen(100, 2000, 9000)]);
    }
}
