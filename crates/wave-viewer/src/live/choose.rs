//! Which run and which session of the desk the live board follows.

use super::talk::Heard;
use super::{Msg, Shared, Watch, send};
use crate::discover::{self, RunDir};
use crate::programs::Calls;
use crate::runs;
use crate::tail::Tail;
use crate::testlog::bench::Bench;
use crate::transcript::Parser;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::broadcast;

/// How much of the desk's large transcript is read at the start.
const DESK_TAIL: u64 = 4 << 20;
/// A finished wave stays on the board this long: the gate, the merge and the release come after it.
const LINGER: i64 = 12 * 3600 * 1000;

impl Watch {
    /// The named run, else the newest wave: a running one first, then one that finished a while ago.
    fn choose(&self, now: i64) -> Option<RunDir> {
        let dirs = self.ctx.runs().into_iter();
        if let Some(id) = &self.follow {
            return dirs
                .into_iter()
                .find(|d| &d.id == id && self.ctx.is_ours(d));
        }
        let mut recent: Vec<(bool, i64, RunDir)> = dirs
            .map(|d| (d.record.is_none(), discover::last_change(&d.dir), d))
            .filter(|(_, t, _)| now - t < LINGER)
            .collect();
        recent.sort_by_key(|(open, t, _)| {
            std::cmp::Reverse((*open && now - t < runs::RUN_QUIET, *t))
        });
        recent
            .into_iter()
            .map(|(_, _, d)| d)
            .find(|d| self.ctx.is_ours(d))
    }

    /// The desk's session while no wave runs: the newest one of the project's own folder.
    fn idle_desk(&self) -> Option<PathBuf> {
        let folders = self.ctx.folders();
        discover::newest_session(&folders.iter().find(|f| f.own)?.path)
    }

    /// Follows that run and the desk's session, and lets the pages begin anew when it is another one than before.
    pub fn pick(&mut self, now: i64, shared: &Mutex<Shared>, tx: &broadcast::Sender<Msg>) {
        let chosen = self.choose(now);
        let session = chosen
            .as_ref()
            .map(|r| r.session_file.clone())
            .or_else(|| self.idle_desk());
        let same_desk = session.as_ref() == self.desk.as_ref().map(|(t, _)| &t.path);
        let id = |r: &Option<RunDir>| r.as_ref().map(|d| d.id.clone());
        if id(&chosen) == id(&self.run) && same_desk {
            self.run = chosen; // its record may have appeared
            return;
        }
        self.run = chosen;
        self.info = None;
        self.no_git = None;
        self.tests = Arc::default();
        self.bench = Bench::default();
        self.writers.clear();
        self.tails.clear();
        self.seen.clear();
        self.talk = Heard::default();
        self.calls = Calls::default();
        let rules = self.ctx.rules.clone();
        self.desk = session.map(|p| {
            (
                Tail::from_end(p, DESK_TAIL),
                Parser::new("desk", true, rules),
            )
        });
        let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
        *s = Shared {
            locks: std::mem::take(&mut s.locks),
            machine: s.machine.take(),
            hides: self.ctx.hides,
            ..Shared::default()
        };
        drop(s);
        self.refresh(now, shared, tx);
        send(tx, "reload", &true);
    }
}
