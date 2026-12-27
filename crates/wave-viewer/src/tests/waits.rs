use super::bench::bash;
use super::{T0, result, rules};
use crate::model::{Dir, Event, Kind};
use crate::say::{Arg, Key};
use crate::transcript::Parser;
use crate::waits::{Limit, Wait, over, seconds, wait_of};
use serde_json::Value;
use std::collections::BTreeMap;

#[test]
fn a_duration_has_the_units_timeout_knows() {
    let table = [
        ("540", 540.0),
        ("1.5m", 90.0),
        ("2h", 7200.0),
        ("1d", 86_400.0),
        (".5s", 0.5),
    ];
    for (text, want) in table {
        assert_eq!(seconds(text), Some(want), "{text}");
    }
    for bad in ["", "h", "inf", "nan", "cargo", "5x", "-3"] {
        assert_eq!(seconds(bad), None, "{bad}");
    }
}

#[test]
fn a_wait_lasts_as_long_as_its_timeout_says() {
    let table = [
        ("cargo test", None),
        ("tail --pid=7 -f /dev/null", Some(Limit::Open)),
        (
            "timeout 540 tail --pid=7 -f /dev/null",
            Some(Limit::Until(540_000)),
        ),
        (
            "timeout -k 5 1h tail --pid=7",
            Some(Limit::Until(3_600_000)),
        ),
        ("timeout 0 tail --pid=7", Some(Limit::Open)),
        (
            "wave-factory await 7 --seconds 540; cat t.exit",
            Some(Limit::Until(540_000)),
        ),
        (
            "/opt/bin/wave-factory await 7 --seconds 60; tail --pid=8",
            Some(Limit::Until(60_000)),
        ),
        ("wave-factory talk await 7", None),
    ];
    for (cmd, want) in table {
        assert_eq!(wait_of(cmd).map(|w| w.limit), want, "{cmd}");
    }
}

#[test]
fn a_huge_number_is_only_a_long_wait() {
    let wait = wait_of("timeout 9223372036854775807h tail --pid=1 -f /dev/null");
    let until = |ms| Wait {
        limit: Limit::Until(ms),
        pid: Some(1),
    };
    assert_eq!(wait, Some(until(i64::MAX)));
    assert!(over(wait, 1000, false));
    assert!(!over(Some(until(i64::MIN)), 1000, false));
}

#[test]
fn a_wait_names_its_process_only_by_a_number() {
    for (cmd, want) in [
        (
            "timeout 540 tail --pid=4711 -f /dev/null; cat t.log",
            Some(4711),
        ),
        ("tail -f /dev/null --pid=4711; cat t.log", Some(4711)),
        ("tail --pid '4711' -f /dev/null", Some(4711)),
        ("tail --pid=$P -f /dev/null", None),
        ("tail --pid=4711$P -f /dev/null", None),
        ("tail --pid=99999999999 -f /dev/null", None),
        ("tail --pid", None),
        ("sleep 4711", None),
        (
            "wave-factory await 4711 --seconds 540; cat t.exit",
            Some(4711),
        ),
        ("wave-factory await $P --seconds 540", None),
    ] {
        assert_eq!(wait_of(cmd).and_then(|w| w.pid), want, "{cmd}");
    }
}

fn parsed(lines: &[Value]) -> Vec<Event> {
    let mut parser = Parser::new("a1", false, rules());
    let mut events = Vec::new();
    for line in lines {
        parser.feed(&line.to_string(), &mut events);
    }
    events
}

/// The page gets the end of a call's id, backwards.
fn id_of(call: &str) -> String {
    call.chars().rev().collect()
}

/// The waits among the events of these lines, out and back: when, the call they name, and what they say of it.
fn waits(lines: &[Value]) -> Vec<(i64, Option<String>, Option<Key>)> {
    let events = parsed(lines);
    let named = |e: &Event| match e.say.args.get("job") {
        Some(Arg::Say(job)) => Some(job.key),
        _ => None,
    };
    // Only a wait names a run.
    let others = events.iter().filter(|e| e.kind != Kind::Wait);
    assert_eq!(others.filter(|e| e.awaits.is_some()).count(), 0);
    let its = events.iter().filter(|e| e.kind == Kind::Wait);
    its.map(|e| {
        let run = e.awaits.as_deref().map(id_of);
        ((e.t - T0) / 1000, run, named(e))
    })
    .collect()
}

fn told(t: i64, run: &str, job: Key) -> (i64, Option<String>, Option<Key>) {
    (t, Some(run.into()), Some(job))
}

const TESTS: &str = "setsid nohup cargo test > t.log 2>&1 & echo $!";
const BUILD: &str = "setsid nohup cargo build > b.log 2>&1 & echo $!";

/// Two runs that overlap; the waits say no number that the parser knows.
#[test]
fn a_wait_is_for_the_newest_run_and_then_for_the_one_before_it() {
    let wait = "timeout 540 tail --pid=$P -f /dev/null";
    let lines = [
        bash(0, "r1", TESTS),
        result(1, "r1", "4711", false),
        bash(2, "r2", BUILD),
        result(3, "r2", "4712", false),
        // Its time is up, so the build goes on.
        bash(4, "w1", wait),
        result(544, "w1", "", false),
        bash(550, "w2", wait),
        result(560, "w2", "", false),
        bash(570, "w3", wait),
        result(580, "w3", "", false),
        bash(590, "w4", wait),
        result(591, "w4", "", false),
    ];
    let mut want = vec![];
    for t in [4, 544, 550, 560] {
        want.push(told(t, "r2", Key::BuildAll));
    }
    for t in [570, 580] {
        want.push(told(t, "r1", Key::TestAll));
    }
    want.extend([(590, None, None), (591, None, None)]);
    assert_eq!(waits(&lines), want);
}

/// The start printed the number of its process, and the wait names it.
#[test]
fn a_wait_that_names_its_process_is_for_that_run() {
    let lines = [
        bash(0, "r1", TESTS),
        result(1, "r1", "4711\n", false),
        bash(2, "r2", BUILD),
        result(3, "r2", "4712\n", false),
        bash(4, "w1", "tail --pid=4711 -f /dev/null"),
        result(100, "w1", "", false),
        // That one is over, so the build still is not.
        bash(101, "w2", "tail --pid=4711 -f /dev/null"),
        result(102, "w2", "", false),
        bash(103, "w3", "tail --pid=$P -f /dev/null"),
        result(200, "w3", "", false),
    ];
    let first = [4, 100, 101, 102].map(|t| told(t, "r1", Key::TestAll));
    let second = [103, 200].map(|t| told(t, "r2", Key::BuildAll));
    assert_eq!(waits(&lines), [&first[..], &second[..]].concat());
}

/// Calls sent together run one after the other, and are answered so.
#[test]
fn calls_sent_together_wait_for_what_began_before_them() {
    let wait = "tail --pid=$P -f /dev/null";
    let lines = [
        bash(0, "r1", TESTS),
        bash(0, "w1", wait),
        bash(0, "r2", BUILD),
        bash(0, "w2", wait),
        result(1, "r1", "4711", false),
        result(50, "w1", "", false),
        result(51, "r2", "4712", false),
        result(90, "w2", "", false),
    ];
    let want = [
        told(0, "r1", Key::TestAll),
        told(0, "r2", Key::BuildAll),
        told(50, "r1", Key::TestAll),
        told(90, "r2", Key::BuildAll),
    ];
    assert_eq!(waits(&lines), want);
    // Two waits at once: when the first has ended the newest run, the second one is for the run before it.
    let lines = [
        bash(0, "r1", TESTS),
        result(1, "r1", "4711", false),
        bash(2, "r2", BUILD),
        result(3, "r2", "4712", false),
        bash(4, "w1", wait),
        bash(4, "w2", wait),
        result(50, "w1", "", false),
        result(90, "w2", "", false),
    ];
    let runs = waits(&lines)
        .into_iter()
        .map(|(t, run, _)| (t, run.unwrap()));
    let want = [(4, "r2"), (4, "r2"), (50, "r2"), (90, "r1")].map(|(t, run)| (t, run.into()));
    assert!(runs.eq(want));
}

/// The page hears at once for which run the others go on; it cannot know that by itself.
#[test]
fn the_end_of_a_run_says_what_the_other_waits_are_for() {
    let wait = "tail --pid=$P -f /dev/null";
    let lines = [
        bash(0, "r1", TESTS),
        result(1, "r1", "4711", false),
        bash(2, "r2", BUILD),
        result(3, "r2", "4712", false),
        bash(4, "w1", wait),
        bash(4, "w2", wait),
        // One that names its process stays with it.
        bash(4, "w3", "tail --pid=4712 -f /dev/null"),
        result(50, "w1", "", false),
        result(90, "w2", "", false),
        result(91, "w3", "", false),
    ];
    let events = parsed(&lines);
    let told = events.iter().filter(|e| !e.still_awaits.is_empty());
    let told: Vec<_> = told
        .map(|e| ((e.t - T0) / 1000, e.still_awaits.clone()))
        .collect();
    let of = |all: &[(&str, &str)]| -> BTreeMap<String, String> {
        all.iter().map(|(w, r)| (id_of(w), id_of(r))).collect()
    };
    let want = [
        (50, of(&[("w2", "r1"), ("w3", "r2")])),
        (90, of(&[("w3", "r2")])),
    ];
    assert_eq!(told, want);
}

/// Started and awaited in one call, a run is over with its answer: the next wait is for the one before it.
#[test]
fn a_run_awaited_in_its_own_call_is_over_with_it() {
    let lines = [
        bash(0, "r1", TESTS),
        result(1, "r1", "4711", false),
        bash(
            2,
            "r2",
            "cargo build > b.log 2>&1 & tail --pid=$! -f /dev/null",
        ),
        result(60, "r2", "", false),
        bash(61, "w1", "tail --pid=$P -f /dev/null"),
        result(90, "w1", "", false),
    ];
    let want = [61, 90].map(|t| told(t, "r1", Key::TestAll));
    assert_eq!(waits(&lines), want);
}

/// Neither a wait in the background nor a program that the board does not know hides the run that is waited for.
#[test]
fn a_run_on_the_board_comes_before_one_that_is_not() {
    let lines = [
        bash(0, "r1", TESTS),
        result(1, "r1", "4711", false),
        bash(2, "r2", "./server &"),
        result(3, "r2", "", false),
        bash(4, "w1", "timeout 540 tail --pid=$P -f /dev/null &"),
        result(5, "w1", "", true),
        bash(6, "w2", "tail --pid=$P -f /dev/null"),
        result(90, "w2", "", false),
        bash(91, "w3", "tail --pid=$P -f /dev/null"),
    ];
    let runs = waits(&lines)
        .into_iter()
        .map(|(t, run, _)| (t, run.unwrap()));
    let want = [(4, "r1"), (5, "r1"), (6, "r1"), (90, "r1"), (91, "r2")];
    assert!(runs.eq(want.map(|(t, run)| (t, run.into()))));
}

/// What the page reads: the field stands only where there is something to say.
#[test]
fn the_page_gets_the_field_only_of_a_wait() {
    let mut e = Event::new(1, "a1", Kind::Wait, Dir::Out, "", Key::Waits);
    let of = |e: &Event| serde_json::to_value(e).unwrap();
    for field in ["awaits", "still_awaits", "began"] {
        assert!(of(&e).get(field).is_none(), "{field}");
    }
    e.awaits = Some("c1".into());
    e.still_awaits = BTreeMap::from([("c3".into(), "c2".into())]);
    assert_eq!(of(&e)["awaits"], "c1");
    assert_eq!(of(&e)["still_awaits"]["c3"], "c2");
}

/// A run in the background, and the wait that says which one it is for.
#[test]
fn the_demo_waits_for_a_run_in_the_background() {
    let ctx = crate::demo::ctx();
    let s = crate::demo::wave(ctx.computer.clone()).snapshot(&ctx.rules);
    let waits: Vec<_> = s.events.iter().filter(|e| e.awaits.is_some()).collect();
    assert_eq!(waits.len(), 2, "out and back");
    assert!(waits[1].over);
    let is_its = |e: &&Event| e.who == waits[0].who && Some(&e.call) == waits[0].awaits.as_ref();
    let its: Vec<_> = s.events.iter().filter(is_its).collect();
    assert_eq!((its.len(), &*its[0].target), (2, "m:compiler"));
    assert!(its.iter().all(|e| e.bg && !e.over));
}
