//! The numbers on the test bench: from the records of the test runs where there are some, else from what a command printed.

mod overlap;

use super::live::Page;
use super::testlog::record;
use super::{Agent, Disk, RUN, T0, append, args, call, changed_at, result, told};
use crate::live::now_ms;
use crate::model::{Dir, Event};
use crate::runs;
use crate::source::Files;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

const HUGE: &str =
    "running 4294967295 tests\ntest result: ok. 4294967295 passed; 0 failed; 0 ignored\n";

pub fn bash(t: i64, id: &str, command: &str) -> Value {
    call(t, id, "Bash", json!({ "command": command }))
}

/// The agent writes a script that plants faults.
fn script(t: i64) -> Value {
    let content = "#!/bin/bash\ncargo test -p store\n";
    let input = json!({ "file_path": "/tmp/faults.sh", "content": content });
    call(t, "c6", "Write", input)
}

/// A builder of whom everything is on record but the run at 40: `cargo nextest` leaves no records.
fn lines() -> Vec<Value> {
    vec![
        told(0, "none", "ITEM PA: Lists"),
        // Two programs, one of them red, behind a pipe that hides both.
        bash(10, "c1", "cargo test 2>&1 | tail -1"),
        result(
            20,
            "c1",
            "test result: ok. 9 passed; 0 failed; 0 ignored",
            false,
        ),
        // A test prints what looks like a result.
        bash(30, "c2", "cargo test -p store"),
        result(35, "c2", HUGE, false),
        bash(40, "c3", "cargo nextest run"),
        result(
            45,
            "c3",
            "     Summary [   0.005s] 7 tests run: 7 passed, 0 skipped",
            false,
        ),
        // In the background, while something else is built.
        bash(50, "c4", "setsid nohup cargo test > t.log 2>&1 & echo $!"),
        result(51, "c4", "4711", false),
        bash(60, "c5", "cargo build"),
        result(70, "c5", "Finished", false),
        // A script that plants faults.
        script(80),
        result(81, "c6", "ok", false),
        bash(82, "c7", "bash /tmp/faults.sh"),
        result(90, "c7", "all faults were found", false),
        // The same script in the background, a build beside it, until the second wait is over. Then the tests of 50 go on, and a
        // run that counts begins.
        bash(
            100,
            "c8",
            "setsid nohup timeout 20m sh -c 'bash /tmp/faults.sh > f.log 2>&1' > /dev/null 2>&1 & echo $!",
        ),
        result(101, "c8", "4712", false),
        bash(102, "b1", "setsid nohup cargo build > b.log 2>&1 & echo $!"),
        result(103, "b1", "4714", false),
        bash(107, "b2", "tail --pid=4714 -f /dev/null"),
        result(110, "b2", "", false),
        bash(111, "c9", "tail --pid=4712 -f /dev/null"),
        result(130, "c9", "", false),
        bash(140, "c10", "setsid nohup cargo test > t.log 2>&1 & echo $!"),
        result(141, "c10", "4713", false),
    ]
}

fn records() -> Vec<Value> {
    let ok = ("finds", "ok", "");
    let red = ("keeps", "failed", "left: 1");
    vec![
        // Of an agent of this name in an earlier run, of the gate, of a person: nobody here ran them.
        record(-100, "build PA", &[ok, ok]),
        record(12, "gate a", &[ok]),
        record(13, "", &[ok]),
        record(11, "build PA", &[ok, ok, ok]),
        record(15, "build PA", &[ok, ok, red]),
        record(31, "build PA", &[ok]),
        record(55, "build PA", &[ok, ok]),
        record(65, "build PA", &[ok, red]),
        record(85, "build PA", &[red, red, red]),
        record(105, "build PA", &[red, red, red]),
        record(115, "build PA", &[ok, red]),
        record(135, "build PA", &[ok]),
        record(145, "build PA", &[ok, red]),
    ]
}

fn disk() -> Disk {
    let d = Disk::configured();
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    d
}

fn write(d: &Disk, records: &[Value]) {
    let folder = d.project().results().join("002-search/tests");
    for r in records {
        d.write(&folder.join(format!("{}.json", r["start"])), &r.to_string());
    }
}

fn builder(lines: Vec<Value>, answer: Option<Value>) -> Agent {
    Agent {
        id: "a0000001".into(),
        label: "build PA".into(),
        phase: "Build".into(),
        lines,
        answer,
    }
}

/// A wave that runs, whose builder has done nothing yet, and the folder of its transcripts.
fn live() -> (PathBuf, Disk) {
    let d = disk();
    let first = told(0, "none", "ITEM PA: Lists");
    let dir = d.run(&d.root(), RUN, &[builder(vec![first], None)]);
    changed_at(&dir, now_ms());
    (dir, d)
}

/// The bench of a wave that is over, in which one builder left these lines and records.
fn told_by(lines: Vec<Value>, records: &[Value]) -> Told {
    let d = disk();
    d.run(&d.root(), RUN, &[builder(lines, None)]);
    d.finished(&d.root(), RUN, 5);
    write(&d, records);
    bench(&replay(&d)).1
}

fn replay(d: &Disk) -> Vec<Event> {
    let ctx = d.ctx();
    let rd = ctx.runs().remove(0);
    runs::snapshot(&ctx.rules, &Files { ctx: &ctx, rd: &rd }, 0, T0 + 3_600_000).events
}

/// What the page adds up on the card, and the answers it comes from: when, passed, failed, and whether it was red.
type Told = Vec<(i64, Option<u32>, Option<u32>, bool)>;

fn bench(events: &[Event]) -> ((u64, u64), Told) {
    let on_bench = |e: &&Event| e.target == "m:tests" && e.dir == Dir::Back;
    let its: Vec<&Event> = events.iter().filter(on_bench).collect();
    let sum = |of: fn(&Event) -> Option<u32>| its.iter().filter_map(|e| of(e)).map(u64::from).sum();
    let told = its
        .iter()
        .map(|e| ((e.t - T0) / 1000, e.pass, e.fail, e.ok == Some(false)));
    ((sum(|e| e.pass), sum(|e| e.fail)), told.collect())
}

#[test]
fn the_records_say_how_many_tests_ran_and_the_text_only_without_them() {
    let d = disk();
    d.run(
        &d.root(),
        RUN,
        &[builder(lines(), Some(json!({ "done": true })))],
    );
    d.finished(&d.root(), RUN, 5);
    write(&d, &records());
    let (sum, told) = bench(&replay(&d));
    assert_eq!(
        told,
        [
            (20, Some(5), Some(1), true),
            (35, Some(1), Some(0), false),
            (45, Some(7), Some(0), false),
            (51, None, None, false),
            (55, Some(2), Some(0), false),
            (65, Some(1), Some(1), true),
            (90, None, None, false),
            (101, None, None, false),
            (135, Some(1), Some(0), false),
            (141, None, None, false),
            (145, Some(1), Some(1), true),
        ]
    );
    assert_eq!(sum, (18, 3));

    // Without any record the lines tell that fit their program; what cannot be true still breaks no sum.
    fs::remove_dir_all(d.project().results()).unwrap();
    let (_, told) = bench(&replay(&d));
    assert_eq!(told[0], (20, None, None, false), "cut off");
    assert_eq!(told[2].1, Some(7));
    assert_eq!(told.len(), 7);
}

/// A live wave comes in pieces, and a record can be there before the line that begins its call.
#[test]
fn the_live_board_adds_up_the_same_as_the_replay() {
    let d = disk();
    let lines = lines();
    let dir = d.run(&d.root(), RUN, &[builder(lines[..1].to_vec(), None)]);
    changed_at(&dir, now_ms());
    let mut p = Page::new(&d, None);
    p.look(5);
    let records = records();
    write(&d, &records[..4]);
    p.look(4);
    let file = dir.join("agent-a0000001.jsonl");
    for (i, line) in lines[1..].iter().enumerate() {
        append(&file, &format!("{line}\n"));
        // The others appear when their time has come, each at the first line that is not before it.
        let until = |r: &&Value| r["start"].as_i64() <= crate::lines::line_time(&line.to_string());
        let due: Vec<Value> = records.iter().filter(until).cloned().collect();
        write(&d, &due);
        p.look(1 + i % 5);
    }
    write(&d, &records);
    p.look(4);
    let (sum, told) = bench(&p.state().events);
    assert_eq!(sum, (18, 3), "{told:?}");
}

/// A program that was killed has no number of failures, and what is left of its output can look green.
#[test]
fn a_program_that_ended_early_makes_its_call_red() {
    let ok = ("finds", "ok", "");
    let mut killed = record(11, "build PA", &[ok, ok]);
    (killed["exit"], killed["failed"]) = (json!(134), json!(null));
    let lines = vec![
        told(0, "none", "ITEM PA: Lists"),
        bash(10, "c1", "cargo test 2>&1 | tail -1"),
        result(20, "c1", "test a ... ok", false),
    ];
    assert_eq!(told_by(lines, &[killed]), [(20, Some(2), Some(0), true)]);
}

/// The agent was cut off in the middle of a run: its call gets no answer any more, and what ran still counts.
#[test]
fn the_runs_of_a_call_without_an_answer_count() {
    let lines = vec![
        told(0, "none", "ITEM PA: Lists"),
        bash(10, "c1", "cargo test"),
    ];
    let records = [record(11, "build PA", &[("finds", "ok", "")])];
    assert_eq!(told_by(lines, &records), [(11, Some(1), Some(0), false)]);
}

/// Then the record is an event of its own already when the answer comes with the same numbers in its text.
#[test]
fn a_record_that_is_read_before_its_call_counts_once() {
    let (dir, d) = live();
    let mut p = Page::new(&d, None);
    write(&d, &[record(11, "build PA", &[("finds", "ok", "")])]);
    p.look(5);
    assert_eq!(bench(&p.state().events).0, (1, 0), "told by itself");
    let answer = "running 1 test\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured";
    for line in [
        bash(10, "c1", "cargo test -p store"),
        result(20, "c1", answer, false),
    ] {
        append(&dir.join("agent-a0000001.jsonl"), &format!("{line}\n"));
        p.look(4);
    }
    let (sum, told) = bench(&p.state().events);
    assert_eq!((sum, told.len()), ((1, 0), 2), "{told:?}");
}

/// A run that is started in the background and awaited in the same call prints its numbers there, and its record is told by itself.
#[test]
fn a_run_awaited_in_its_own_call_counts_once() {
    let answer = "running 1 test\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured";
    for command in [
        "setsid nohup cargo test -p store > /tmp/f.log 2>&1 & tail --pid=$! -f /dev/null; cat /tmp/f.log",
        "cargo test -p store > f.log 2>&1 & P=$!; timeout 540 tail --pid=$P -f /dev/null; tail -5 f.log",
        "cargo test -p store > f.log 2>&1 & wait; cat f.log",
    ] {
        let sum = |records: &[Value]| {
            let lines = vec![
                told(0, "none", "ITEM PA: Lists"),
                bash(10, "c1", command),
                result(20, "c1", answer, false),
            ];
            let told = told_by(lines, records);
            told.iter().filter_map(|(_, pass, ..)| *pass).sum::<u32>()
        };
        let record = record(11, "build PA", &[("finds", "ok", "")]);
        assert_eq!((sum(&[record]), sum(&[])), (1, 1), "{command}");
    }
}

/// Live, that record can also be read before the lines of its call: then it is an event already when the answer comes.
#[test]
fn a_run_awaited_in_its_own_call_counts_once_when_its_record_is_read_first() {
    let (dir, d) = live();
    let mut p = Page::new(&d, None);
    write(&d, &[record(11, "build PA", &[("finds", "ok", "")])]);
    p.look(5);
    assert_eq!(bench(&p.state().events).0, (1, 0), "told by itself");
    let answer = "running 1 test\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured";
    for line in [
        bash(
            10,
            "c1",
            "cargo test -p store > f.log 2>&1 & wait; cat f.log",
        ),
        result(20, "c1", answer, false),
    ] {
        append(&dir.join("agent-a0000001.jsonl"), &format!("{line}\n"));
        p.look(4);
    }
    let (sum, told) = bench(&p.state().events);
    assert_eq!(sum, (1, 0), "{told:?}");
}

/// The live look reads the records long before such a script ends: what it plants waits for the answer, and never counts.
#[test]
fn a_record_of_a_script_that_still_runs_does_not_count() {
    let (dir, d) = live();
    let mut p = Page::new(&d, None);
    let file = dir.join("agent-a0000001.jsonl");
    for line in [
        script(80),
        result(81, "c6", "ok", false),
        bash(82, "c7", "bash /tmp/faults.sh"),
    ] {
        append(&file, &format!("{line}\n"));
    }
    p.look(4);
    write(
        &d,
        &[record(85, "build PA", &[("keeps", "failed", "left: 1")])],
    );
    p.look(8);
    assert_eq!(bench(&p.state().events), ((0, 0), vec![]), "it still runs");
    append(&file, &format!("{}\n", result(90, "c7", "done", false)));
    p.look(8);
    let (sum, told) = bench(&p.state().events);
    assert_eq!((sum, told), ((0, 0), vec![(90, None, None, false)]));
}

/// The usual wait ends after nine minutes, and the script goes on: what it plants after that still does not count.
#[test]
fn a_wait_whose_time_is_up_does_not_end_a_script() {
    let wait = "timeout 540 tail --pid=4712 -f /dev/null";
    let mut lines = lines()[..1].to_vec();
    lines.extend([
        script(80),
        result(81, "c6", "ok", false),
        bash(
            100,
            "c8",
            "setsid nohup bash /tmp/faults.sh > f.log 2>&1 & echo $!",
        ),
        result(101, "c8", "4712", false),
        bash(111, "c9", wait),
        result(651, "c9", "", false),
        bash(710, "c10", wait),
        result(720, "c10", "", false),
        bash(800, "c11", "ls"),
        result(801, "c11", "", false),
    ]);
    let planted = |t| record(t, "build PA", &[("keeps", "failed", "left: 1")]);
    let started = (101, None, None, false);
    assert_eq!(told_by(lines.clone(), &[planted(700)]), [started]);
    // The second wait was over in time, so what runs later is none of the script's.
    assert_eq!(
        told_by(lines, &[planted(790)]),
        [started, (790, Some(0), Some(1), true)]
    );
}
