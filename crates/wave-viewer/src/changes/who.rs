//! Who made a commit: the agent it names, else the writer who worked on that branch at that time.

use super::Commit;
use crate::labels::base;
use crate::model::{Agent, State};
use crate::redact::Redactor;
use crate::source::Source;

/// The word for a change that no agent made.
const DESK: &str = "desk";

/// An agent that can change files, or that a commit can name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Writer {
    pub id: String,
    pub label: String,
    /// The lane whose branch it works on; empty for an agent that only reads.
    pub lane: String,
    /// When it worked (ms). One that still works has no end, one of an earlier run no times.
    pub start: i64,
    pub end: i64,
}

pub fn writers(src: &dyn Source, agents: &[Agent], live: bool) -> Vec<Writer> {
    let one = |a: &Agent| {
        let span = if a.earlier { (0, 0) } else { src.span(&a.id) };
        Writer::of(a, span, live)
    };
    agents.iter().map(one).collect()
}

impl Writer {
    /// The agent, which worked from the first to the second of these times (ms) as far as its transcript tells; `live`: the
    /// wave goes on.
    pub fn of(a: &Agent, (start, end): (i64, i64), live: bool) -> Writer {
        let writes = matches!(a.role.as_str(), "build" | "fix" | "integrate");
        let works = live && writes && a.state == State::Running;
        Writer {
            id: a.id.clone(),
            label: a.label.clone(),
            lane: if writes {
                a.lane.clone()
            } else {
                String::new()
            },
            start,
            end: if works { i64::MAX } else { end },
        }
    }

    /// The one of this label. The same label comes again when an agent was started once more: then it is the one who
    /// worked at this second, else the last one before.
    pub fn named<'a>(all: &'a [Writer], label: &str, second: i64) -> Option<&'a Writer> {
        let same = || {
            all.iter()
                .filter(|w| w.label == label || base(&w.label) == label)
        };
        same()
            .filter(|w| w.covers(second))
            .max_by_key(|w| w.start)
            .or_else(|| {
                let before = same().filter(|w| w.start / 1000 <= second);
                before.max_by_key(|w| w.start)
            })
            .or_else(|| same().next())
    }

    /// Whether it worked at this second. Git keeps no smaller time.
    fn covers(&self, second: i64) -> bool {
        self.start > 0 && self.start / 1000 <= second && second <= self.end / 1000
    }
}

/// The agent's id and what the page calls the one who made it: the desk, or nothing where nobody can say it. `is_named` tells
/// whether the wave's agents name themselves in their commits.
pub fn of_commit(
    red: &Redactor,
    all: &[Writer],
    c: &Commit,
    is_named: bool,
) -> (Option<String>, String) {
    if c.on_main() {
        return (None, DESK.into());
    }
    let told = |w: &Writer| (Some(w.id.clone()), w.label.clone());
    // A commit that was made of several can name several; the last one is who made it.
    let named = c.agent.split(',').map(str::trim).rfind(|n| !n.is_empty());
    if let Some(name) = named {
        let label = red.line(name, 80);
        return Writer::named(all, &label, c.time).map_or((None, label.clone()), told);
    }
    all.iter()
        .filter(|w| w.lane == c.lane && w.covers(c.time))
        .max_by_key(|w| w.start)
        .map_or_else(|| (None, if is_named { DESK } else { "" }.into()), told)
}

/// Who is working in a lane's folder right now.
pub fn at_work(all: &[Writer], lane: &str) -> (Option<String>, String) {
    all.iter()
        .filter(|w| w.lane == lane && w.end == i64::MAX)
        .max_by_key(|w| w.start)
        .map_or((None, DESK.into()), |w| {
            (Some(w.id.clone()), w.label.clone())
        })
}
