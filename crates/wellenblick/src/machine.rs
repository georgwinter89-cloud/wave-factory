//! What the board shows of this computer: the memory that all builds share, and who holds or waits for one of the slots.

use crate::redact::Redactor;
use crate::runs::Ctx;
use serde::Serialize;
use wave_factory::machine::{State, Work};

/// A memory number that moved less than this is not worth a message: it moves all the time.
const STEP: u64 = 64 << 20;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Machine {
    limit: Option<u64>,
    used: Option<u64>,
    used_by: Vec<Used>,
    killed: Option<u64>,
    total: Option<u64>,
    available: Option<u64>,
    slots: Option<usize>,
    holding: Vec<Place>,
    waiting: Vec<Place>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
struct Used {
    project: String,
    bytes: u64,
}

/// One compiler or test program. Another project is named by its name alone: where it lies is nobody's matter here.
#[derive(Serialize, Clone, Debug, PartialEq)]
struct Place {
    project: String,
    who: String,
    what: String,
    since: i64,
    mine: bool,
}

impl Machine {
    /// How it is now; nothing where neither the memory nor the queue can be read.
    pub fn read(ctx: &Ctx) -> Option<Machine> {
        let mut state = ctx.computer.state();
        if state.total.is_none() && state.slots.is_none() {
            return None;
        }
        // The limit is there from the first build on. Until then the page shows what it will be.
        if state.limit.is_none() {
            state.limit = ctx.computer.settings().unwrap_or_default().limit();
        }
        Some(Machine::of(&ctx.rules.red, state, &|w| {
            let root = w.project.as_ref().map(|p| &p.root);
            root.is_some_and(|r| *r == ctx.project.checkout || *r == ctx.project.root)
        }))
    }

    fn of(red: &Redactor, s: State, mine: &dyn Fn(&Work) -> bool) -> Machine {
        let place = |w: &Work| Place {
            project: w
                .project
                .as_ref()
                .map_or(String::new(), |p| red.line(&p.name, 60)),
            who: w.agent.as_ref().map_or("desk".into(), |a| red.line(a, 80)),
            what: red.line(&w.what, 80),
            since: i64::try_from(w.since).unwrap_or(0).saturating_mul(1000),
            mine: mine(w),
        };
        Machine {
            limit: s.limit,
            used: s.used,
            used_by: s
                .shares
                .iter()
                .map(|u| Used {
                    project: red.line(&u.name, 60),
                    bytes: u.bytes,
                })
                .collect(),
            killed: s.killed,
            total: s.total,
            available: s.available,
            slots: s.slots,
            holding: s.holding.iter().map(place).collect(),
            waiting: s.waiting.iter().map(place).collect(),
        }
    }

    /// Whether the pages have to hear of it: something else changed than a few bytes, or it can be read only now, or not
    /// any more.
    pub fn is_news(now: &Option<Machine>, sent: &Option<Machine>) -> bool {
        match (now, sent) {
            (Some(now), Some(sent)) => now.differs(sent),
            (now, sent) => now.is_some() != sent.is_some(),
        }
    }

    fn differs(&self, sent: &Machine) -> bool {
        let bytes = |m: &Machine| -> Vec<Option<u64>> {
            let shares = m.used_by.iter().map(|u| Some(u.bytes));
            [m.used, m.available].into_iter().chain(shares).collect()
        };
        let moved = |(a, b): (Option<u64>, Option<u64>)| {
            a.zip(b).is_some_and(|(a, b)| a.abs_diff(b) >= STEP)
        };
        self.without_bytes() != sent.without_bytes()
            || bytes(self).into_iter().zip(bytes(sent)).any(moved)
    }

    fn without_bytes(&self) -> Machine {
        let mut m = self.clone();
        m.used = m.used.map(|_| 0);
        m.available = m.available.map(|_| 0);
        m.used_by.iter_mut().for_each(|u| u.bytes = 0);
        m
    }
}
