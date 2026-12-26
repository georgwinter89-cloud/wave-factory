//! The numbers of the test runs on the board. What an agent's command printed can be cut off, or made up by a test; the
//! records say what ran. So an answer gets the numbers of the records that belong to its call, and keeps those of its text only
//! when there are none. A record belongs to the call whose command started it; one that does not say when that was, to the call
//! during which it was written. A record of no such call, as of a run in the background, is an event of its own, unless an own
//! script of the agent ran there.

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
    open: HashMap<(String, String), i64>,
    /// The answered calls, by actor, in their order.
    calls: HashMap<String, Vec<Call>>,
    /// The runs that are counted already.
    told: HashSet<Id>,
    /// Those of them that became events of their own, and whose they are.
    apart: Vec<(String, When)>,
}

/// A record, as far as two can be told apart.
type Id = (When, Arc<str>, Arc<str>);

/// When a run began, and the command that it belongs to where the record says it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct When {
    start: i64,
    command: Option<i64>,
}

struct Call {
    id: String,
    /// When it was sent, and when it began: calls that are sent together run one after the other.
    since: i64,
    began: i64,
    answered: i64,
    /// It goes on after its answer, in the background.
    bg: bool,
    /// When a run in the background was over, as far as a wait told it.
    until: Option<i64>,
    is_test: bool,
    /// Of the agent's own script, which judges its runs itself: it may plant the faults on purpose.
    is_script: bool,
}

impl Call {
    /// Whether a run is of this call, which was answered: its command was started then, or else the run itself.
    fn covers(&self, run: When) -> bool {
        match run.command {
            Some(command) => (self.began..=self.answered).contains(&command),
            None => (self.since..=self.answered).contains(&run.start),
        }
    }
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
        for r in log.runs.iter().filter(|r| !self.told.contains(&id(r))) {
            // One that is older than the agent is of an earlier run of this wave.
            let of = Writer::named(writers, &r.who, r.start / 1000);
            if let Some(w) = of.filter(|w| w.start <= r.start) {
                runs.entry(&w.id).or_default().push(r);
            }
        }
        let mut none = Vec::new();
        for call in events
            .chunk_by_mut(|a, b| (a.t, a.dir, &a.who, &a.call) == (b.t, b.dir, &b.who, &b.call))
        {
            let first = &call[0];
            let key = (first.who.clone(), first.call.clone());
            if first.dir == Dir::Out {
                self.open.insert(key, first.t);
            } else if let Some(since) = self.open.remove(&key) {
                let its = runs.get_mut(&*first.who).unwrap_or(&mut none);
                self.answered(since, call, its);
            }
        }
        for (who, its) in runs {
            for r in its {
                // Its answer can still take it in.
                if !is_over && self.is_of_an_open_call(who, when(r)) {
                    continue;
                }
                let is_planted = self.is_of_a_script(who, when(r));
                // Live, the lines of its own call may still be missing: one that names its command is looked at again then.
                if !is_planted || r.command.is_none() {
                    self.told.insert(id(r));
                }
                if is_planted {
                    continue;
                }
                self.apart.push((who.into(), when(r)));
                events.extend(event(who, r));
            }
        }
        events.sort_by_key(|e| e.t);
    }

    /// Takes the answer of a call that was sent at `since`, and out of `runs`, those of its agent, the ones that belong to it.
    fn answered(&mut self, since: i64, events: &mut [Event], runs: &mut Vec<&Run>) {
        let first = &events[0];
        let calls = self.calls.entry(first.who.clone()).or_default();
        if let (true, Some(id)) = (first.over, &first.awaits) {
            let mut its = calls.iter_mut();
            if let Some(run) = its.find(|c| c.id == *id && c.until.is_none()) {
                run.until = Some(first.t);
            }
        }
        let is_test = |e: &Event| matches!(e.kind, Kind::Test | Kind::Device);
        let starts_nothing = matches!(
            first.kind,
            Kind::Read | Kind::Write | Kind::Web | Kind::Wait
        );
        let mut call = Call {
            id: first.call.clone(),
            since,
            began: first.began,
            answered: first.t,
            // A wait has no run of its own.
            bg: first.bg && first.kind != Kind::Wait,
            until: first.over.then_some(first.t),
            is_test: first.kind != Kind::Wait && events.iter().any(is_test),
            is_script: first.say.key == Key::OwnScript,
        };
        // One in the background can be answered before its command begins, which then lies in the time of the call sent together
        // with it. A call has one command, so of several the last one is its own; and a single one is, when a record says that
        // the one in the background began in its own time. Else nobody can tell. Then one that reads, writes, fetches or waits
        // is taken to start no tests, and what an unknown program behind a pipe ran is left out; a build or a program may start
        // some without saying so.
        // Of two in the background this works in a replay alone: live, the second one is answered before its own record is there,
        // so what a script planted with such a late command is shown.
        let before = calls.last();
        if let Some(bg) = before.filter(|c| c.bg && c.answered == call.began) {
            let commands = || runs.iter().filter_map(|r| r.command);
            let late: HashSet<i64> = commands()
                .filter(|c| (call.began..=call.answered).contains(c))
                .collect();
            let own = late.iter().copied().max();
            let is_known =
                late.len() > 1 || commands().any(|c| (bg.began..bg.answered).contains(&c));
            call.began = if starts_nothing && !is_known {
                call.answered
            } else {
                own.unwrap_or(call.began)
            };
        }
        // The numbers of a record that became an event of its own are on the board already.
        let mut apart = self.apart.iter();
        let is_told = apart.any(|(who, run)| *who == first.who && call.covers(*run));
        if call.bg {
            // Started and awaited in one call, its answer can hold numbers, and the records count as events of their own.
            if is_told || runs.iter().any(|r| call.covers(when(r))) {
                forget_numbers(events);
            }
        } else if call.is_test {
            let its: Vec<&Run> = runs.extract_if(.., |r| call.covers(when(r))).collect();
            self.told.extend(its.iter().map(|r| id(r)));
            // Nothing of an own script counts.
            if !call.is_script {
                if !its.is_empty() {
                    put_numbers(events, &its);
                } else if is_told {
                    // Live, a record can be read before the line that begins its call: then its numbers are on the board already.
                    forget_numbers(events);
                }
            }
        }
        calls.push(call);
    }

    /// Whether a call that waits for its answer had begun by then.
    fn is_of_an_open_call(&self, who: &str, run: When) -> bool {
        let mut its = self.open.iter().filter(|((a, _), _)| a == who);
        match run.command {
            // One that was sent together with others begins when they have ended.
            Some(command) => {
                let last = self.calls.get(who).and_then(|calls| calls.last());
                its.any(|(_, since)| last.map_or(*since, |c| c.answered.max(*since)) <= command)
            }
            None => its.any(|(_, since)| *since <= run.start),
        }
    }

    /// Whether a run that no answer took in is of an own script of the agent.
    fn is_of_a_script(&self, who: &str, run: When) -> bool {
        let mut its = self.calls.get(who).into_iter().flatten().rev();
        let of = match run.command {
            Some(_) if self.is_of_an_open_call(who, run) => None,
            // The one that had begun last. One that was over by then did not start it: a call that has no part of the board did,
            // of which no event tells.
            Some(command) => its
                .find(|c| c.began <= command)
                .filter(|c| c.bg || c.covers(run)),
            // It is taken to be of the newest test run that went on in the background then.
            None => its.find(|c| {
                let is_there = c.since <= run.start && c.until.is_none_or(|t| run.start <= t);
                c.bg && c.is_test && is_there
            }),
        };
        of.is_some_and(|c| c.is_script)
    }
}

/// Takes the numbers of an answer from the records of its call.
fn put_numbers(call: &mut [Event], its: &[&Run]) {
    let (pass, fail) = (sum(its, |r| r.passed), sum(its, |r| r.failed));
    let is_red = its.iter().any(|r| r.is_red());
    for e in call {
        (e.pass, e.fail) = (pass, fail.or(pass.map(|_| 0)));
        if is_red {
            e.ok = Some(false);
        }
    }
}

fn forget_numbers(call: &mut [Event]) {
    for e in call {
        (e.pass, e.fail) = (None, None);
    }
}

fn when(r: &Run) -> When {
    When {
        start: r.start,
        command: r.command,
    }
}

fn id(r: &Run) -> Id {
    (when(r), r.ran.krate.clone(), r.ran.target.clone())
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
