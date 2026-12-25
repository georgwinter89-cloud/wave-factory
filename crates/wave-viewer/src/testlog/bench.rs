//! The numbers of the test runs on the board. What an agent's command printed can be cut off, or made up by a test; the
//! records say what ran. So an answer gets the numbers of the records that were written during its call, and keeps those of its
//! text only when there are none. A record that no such call covers, as of a run in the background, is an event of its own,
//! unless an own script of the agent ran there.

use super::{Log, Run};
use crate::changes::Writer;
use crate::model::{Agent, Dir, Event, Kind};
use crate::say::{Key, Say};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Goes through a wave's events once, in their order; a live wave comes in pieces.
#[derive(Default)]
pub struct Bench {
    /// The calls that wait for their answer, by actor and call.
    open: HashMap<(String, String), Open>,
    /// The runs in the background, by actor, in their order: their answer comes at once and covers nothing.
    jobs: HashMap<String, Vec<Job>>,
    /// The runs that are counted already.
    told: HashSet<(i64, Arc<str>, Arc<str>)>,
    /// Those of them that became events of their own: whose they are, and when they began.
    apart: Vec<(String, i64)>,
}

struct Open {
    since: i64,
    bg: bool,
}

struct Job {
    since: i64,
    /// When a wait for it came back because it was over.
    until: Option<i64>,
    is_test: bool,
    /// Of the agent's own script.
    is_script: bool,
}

/// The agents whose label a record can bear, with the times that their transcripts gave them already: one that has none is of an
/// earlier run.
pub fn writers_by_transcript(agents: &[Agent], live: bool) -> Vec<Writer> {
    let known = agents.iter().filter(|a| a.start > 0);
    known
        .map(|a| Writer::of(a, (a.start, a.end), live))
        .collect()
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
                let (since, bg) = (first.t, first.bg);
                self.open.insert(id, Open { since, bg });
                continue;
            }
            let is_test = call
                .iter()
                .any(|e| matches!(e.kind, Kind::Test | Kind::Device));
            // An own script judges its runs itself: it may plant the faults on purpose.
            let is_script = first.say.key == Key::OwnScript;
            let Some(Open { since, bg }) = self.open.remove(&id) else {
                continue;
            };
            let during = since..=first.t;
            // The numbers of a record that became an event of its own are on the board already.
            let mut apart = self.apart.iter();
            let is_told = apart.any(|(who, t)| *who == id.0 && during.contains(t));
            let jobs = self.jobs.entry(id.0.clone()).or_default();
            if first.kind == Kind::Wait {
                // It does not say for which run it is, and is taken to be for the newest one. `Background` in the page's
                // state.js goes by the same rule; `job` in transcript.rs forgets an older run when the newest one is over.
                let newest = jobs.iter_mut().rfind(|j| j.until.is_none());
                if let Some(job) = newest.filter(|_| first.over) {
                    job.until = Some(first.t);
                }
                continue;
            }
            if bg {
                let until = first.over.then_some(first.t);
                // Started and awaited in one call, its answer can hold numbers, and the records count as events of their own.
                let mut its = runs.get(&*id.0).into_iter().flatten();
                let has_records = is_told || its.any(|r| during.contains(&r.start));
                jobs.push(Job {
                    since,
                    until,
                    is_test,
                    is_script,
                });
                if has_records {
                    forget_numbers(call);
                }
                continue;
            }
            if !is_test {
                continue;
            }
            let mine = runs.get_mut(&*id.0).into_iter();
            let its: Vec<&Run> = mine
                .flat_map(|its| its.extract_if(.., |r| during.contains(&r.start)))
                .collect();
            self.told.extend(its.iter().map(|r| key(r)));
            if is_script {
                continue;
            }
            if its.is_empty() {
                // Live, a record can be read before the line that begins its call: then its numbers are on the board already.
                if is_told {
                    forget_numbers(call);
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
                if is_over || !calls.any(|(_, c)| c.since <= r.start) {
                    self.told.insert(key(r));
                    // It is taken to be of the newest test run that went on in the background then.
                    let mut jobs = self.jobs.get(who).into_iter().flatten().rev();
                    let of = jobs.find(|j| {
                        let is_there = j.since <= r.start && j.until.is_none_or(|t| r.start <= t);
                        j.is_test && is_there
                    });
                    if of.is_some_and(|j| j.is_script) {
                        continue;
                    }
                    self.apart.push((who.into(), r.start));
                    events.extend(event(who, r));
                }
            }
        }
        events.sort_by_key(|e| e.t);
    }
}

fn forget_numbers(call: &mut [Event]) {
    for e in call {
        (e.pass, e.fail) = (None, None);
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
