//! The numbers of the test runs on the board. What an agent's command printed can be cut off, or made up by a test; the
//! records say what ran. So an answer gets the numbers of the records that were written during its call, and keeps those of its
//! text only when there are none. A record that no such call covers, as of a run in the background, is an event of its own.

use super::{Log, Run};
use crate::changes::Writer;
use crate::model::{Agent, Dir, Event, Kind, State};
use crate::say::{Key, Say};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Goes through a wave's events once, in their order; a live wave comes in pieces.
#[derive(Default)]
pub struct Bench {
    /// The calls that wait for their answer, by actor and call, with their beginning. Those in the background are not here:
    /// their answer comes at once and covers nothing.
    open: HashMap<(String, String), i64>,
    /// The runs that are counted already.
    told: HashSet<(i64, Arc<str>, Arc<str>)>,
    /// Those of them that became events of their own: whose they are, and when they began.
    apart: Vec<(String, i64)>,
}

/// The agents of a run that have their times: whose label a record bears is one of them.
pub fn writers(agents: &[Agent]) -> Vec<Writer> {
    let known = agents.iter().filter(|a| a.start > 0);
    let one = |a: &Agent| Writer {
        id: a.id.clone(),
        label: a.label.clone(),
        lane: a.lane.clone(),
        start: a.start,
        end: if matches!(a.state, State::Running | State::Idle) {
            i64::MAX
        } else {
            a.end
        },
    };
    known.map(one).collect()
}

impl Bench {
    /// Puts the numbers of the records into the answers among these events, and adds those that no answer covers. `is_over`: a
    /// call that has no answer now gets none any more.
    pub fn count(&mut self, log: &Log, writers: &[Writer], is_over: bool, events: &mut Vec<Event>) {
        let mut runs: HashMap<&str, Vec<&Run>> = HashMap::new();
        for r in log.runs.iter().filter(|r| !self.told.contains(&key(r))) {
            // One that is older than the agent is of an earlier run of this wave.
            let of = Writer::named(writers, &r.who, r.start / 1000);
            if let Some(w) = of.filter(|w| w.start <= r.start) {
                runs.entry(&w.id).or_default().push(r);
            }
        }
        for call in events
            .chunk_by_mut(|a, b| (a.t, a.dir, &a.who, &a.call) == (b.t, b.dir, &b.who, &b.call))
        {
            let first = &call[0];
            let id = (first.who.clone(), first.call.clone());
            if first.dir == Dir::Out {
                if !first.bg {
                    self.open.insert(id, first.t);
                }
                continue;
            }
            let is_test = call
                .iter()
                .any(|e| matches!(e.kind, Kind::Test | Kind::Device));
            let since = self.open.remove(&id);
            let Some(since) = since.filter(|_| is_test) else {
                continue;
            };
            let mine = runs.get_mut(&*id.0).into_iter();
            let its: Vec<&Run> = mine
                .flat_map(|its| its.extract_if(.., |r| (since..=first.t).contains(&r.start)))
                .collect();
            self.told.extend(its.iter().map(|r| key(r)));
            // An own script judges its runs itself: it may plant the faults on purpose.
            if first.say.key == Key::OwnScript {
                continue;
            }
            if its.is_empty() {
                // Live, a record can be read before the line that begins its call: then its numbers are on the board already.
                let mut apart = self.apart.iter();
                if apart.any(|(who, t)| *who == id.0 && (since..=first.t).contains(t)) {
                    for e in call {
                        (e.pass, e.fail) = (None, None);
                    }
                }
                continue;
            }
            let (pass, fail) = (sum(&its, |r| r.passed), sum(&its, |r| r.failed));
            let is_red = its.iter().any(|r| r.is_red());
            for e in call {
                (e.pass, e.fail) = (pass, fail.or(pass.map(|_| 0)));
                if is_red {
                    e.ok = Some(false);
                }
            }
        }
        for (who, its) in runs {
            for r in its {
                let mut calls = self.open.iter().filter(|((a, _), _)| a == who);
                if is_over || !calls.any(|(_, since)| *since <= r.start) {
                    self.told.insert(key(r));
                    self.apart.push((who.into(), r.start));
                    events.extend(event(who, r));
                }
            }
        }
        events.sort_by_key(|e| e.t);
    }
}

fn key(r: &Run) -> (i64, Arc<str>, Arc<str>) {
    (r.start, r.ran.krate.clone(), r.ran.target.clone())
}

/// None when no run says it.
fn sum(runs: &[&Run], of: impl Fn(&Run) -> Option<u64>) -> Option<u32> {
    let known = runs.iter().filter_map(|r| of(r));
    let all = known.reduce(u64::saturating_add)?;
    Some(u32::try_from(all).unwrap_or(u32::MAX))
}

/// The end of a run for itself. One that was only counted by its exit code and went well has nothing to tell.
fn event(who: &str, r: &Run) -> Option<Event> {
    let say = Say::new(Key::Test).with("what", &*r.krate);
    let t = r.end.unwrap_or(r.start);
    let mut e = Event::new(t, who, Kind::Test, Dir::Back, "m:tests", say);
    e.detail = r.target.clone();
    e.pass = sum(&[r], |r| r.passed);
    e.fail = sum(&[r], |r| r.failed).or(e.pass.map(|_| 0));
    // Green says nothing: whether the call in the background went well only its agent knows.
    e.ok = r.is_red().then_some(false);
    (e.pass.is_some() || e.ok.is_some()).then_some(e)
}
