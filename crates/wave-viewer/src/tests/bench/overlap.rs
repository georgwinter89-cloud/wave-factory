//! Runs of one agent that go on side by side.

use super::{HUGE, Page, Told, append, bash, bench, builder, disk, live, record, replay, result};
use super::{RUN, T0, script, told, told_by, write};
use serde_json::{Value, json};

const FAULTS: &str = "setsid nohup bash /tmp/faults.sh > f.log 2>&1 & echo $!";
const TESTS: &str = "setsid nohup cargo test > t.log 2>&1 & echo $!";

/// A script that plants faults and a run that counts, both in the background: whose the later record is, the waits tell.
#[test]
fn a_wait_ends_the_run_that_it_names() {
    let planted = |waits: &[(i64, i64, &str)]| {
        let mut lines: Vec<Value> = vec![
            told(0, "none", "ITEM PA: Lists"),
            script(1),
            result(2, "c1", "ok", false),
            bash(10, "r1", TESTS),
            result(11, "r1", "4711", false),
            bash(20, "r2", FAULTS),
            result(21, "r2", "4712", false),
        ];
        for (n, (from, to, pid)) in waits.iter().enumerate() {
            let id = format!("w{n}");
            lines.push(bash(*from, &id, &format!("tail --pid={pid} -f /dev/null")));
            lines.push(result(*to, &id, "", false));
        }
        let red = record(60, "build PA", &[("keeps", "failed", "left: 1")]);
        told_by(lines, &[red]).iter().any(|(t, ..)| *t == 60)
    };
    assert!(!planted(&[]), "the script is the newest run");
    assert!(!planted(&[(30, 50, "4711")]), "it goes on");
    assert!(planted(&[(30, 50, "4712")]), "only the tests go on");
    assert!(planted(&[(30, 50, "$P")]), "nobody says it: the newest one");
    // The second wait is for the tests, which are over by then: what comes later is of no known run, and counts.
    assert!(planted(&[(30, 40, "$P"), (41, 50, "$P")]));
}

/// A record that says which command it is of: `start` and `command` in seconds, that is when the command began.
fn of(start: i64, command: f64, tests: &[(&str, &str, &str)]) -> Value {
    let mut r = record(start, "build PA", tests);
    r["command"] = json!(T0 + (command * 1000.0) as i64);
    r
}

const OK: (&str, &str, &str) = ("finds", "ok", "");
const RED: (&str, &str, &str) = ("keeps", "failed", "left: 1");

/// Tests in the background, others in the foreground at the same time, and a script that plants faults beside both.
fn side_by_side() -> (Vec<Value>, Vec<Value>) {
    let lines = vec![
        told(0, "none", "ITEM PA: Lists"),
        bash(10, "r1", TESTS),
        result(11, "r1", "4711", false),
        bash(20, "c1", "cargo test -p store"),
        result(40, "c1", HUGE, false),
        script(41),
        result(42, "c6", "ok", false),
        bash(50, "r2", FAULTS),
        result(51, "r2", "4712", false),
        bash(60, "c2", "cargo test -p store"),
        result(80, "c2", HUGE, false),
        bash(81, "c3", "ls"),
        result(82, "c3", "", false),
        // Two sent together: the second one begins when the first one has ended.
        bash(90, "c4", "cargo test -p store"),
        bash(90, "c5", "cargo test -p page"),
        result(95, "c4", HUGE, false),
        result(99, "c5", HUGE, false),
    ];
    let records = vec![
        of(12, 10.1, &[OK, OK, OK]),
        of(21, 20.1, &[OK]),
        // The run of 10 has several programs, which begin while others run in the foreground.
        of(22, 10.1, &[OK, RED]),
        of(61, 50.1, &[RED, RED, RED]),
        of(62, 60.1, &[OK, OK]),
        of(63, 10.1, &[OK, OK, OK, OK]),
        of(83, 50.1, &[RED, RED]),
        of(91, 90.1, &[OK]),
        // It waited for a place, and then the next call had begun.
        of(96, 95.1, &[OK, OK]),
        of(97, 10.1, &[OK]),
    ];
    (lines, records)
}

fn seen() -> Told {
    vec![
        (11, None, None, false),
        (12, Some(3), Some(0), false),
        (22, Some(1), Some(1), true),
        (40, Some(1), Some(0), false),
        (51, None, None, false),
        (63, Some(4), Some(0), false),
        (80, Some(2), Some(0), false),
        (95, Some(1), Some(0), false),
        (97, Some(1), Some(0), false),
        (99, Some(2), Some(0), false),
    ]
}

/// Each run counts for the command that started it, however many go on at once.
#[test]
fn a_run_counts_for_the_command_that_started_it() {
    let (lines, records) = side_by_side();
    assert_eq!(told_by(lines, &records), seen());
}

/// Records from before say nothing of a command: then a run is of the call during which it began.
#[test]
fn without_the_command_a_run_is_of_the_call_during_which_it_began() {
    let (lines, mut records) = side_by_side();
    for r in &mut records {
        r.as_object_mut().unwrap().remove("command");
    }
    let all = told_by(lines, &records);
    let at = |t: i64| all.iter().find(|(when, ..)| *when == t).unwrap();
    assert_eq!(at(40), &(40, Some(2), Some(1), true));
    assert_eq!(at(80), &(80, Some(6), Some(3), true));
}

/// A record can be there before the lines of its call, or long after them, and the pieces of a live wave end anywhere.
#[test]
fn the_live_board_counts_side_by_side_as_the_replay_does() {
    let (lines, records) = side_by_side();
    // How many seconds before its time a record is read: at its time, or before the line that begins its call.
    for early in [0, 3] {
        for step in 1..=5 {
            let (dir, d) = live();
            let mut p = Page::new(&d, None);
            p.look(5);
            for line in &lines[1..] {
                append(&dir.join("agent-a0000001.jsonl"), &format!("{line}\n"));
                let now = crate::lines::line_time(&line.to_string()).unwrap();
                let is_due = |r: &&Value| r["start"].as_i64().unwrap() <= now + early * 1000;
                let due: Vec<Value> = records.iter().filter(is_due).cloned().collect();
                write(&d, &due);
                p.look(step);
            }
            write(&d, &records);
            p.look(8);
            let ((pass, fail), told) = bench(&p.state().events);
            assert_eq!((pass, fail), (15, 1), "{early} {step}: {told:?}");
        }
    }
}

/// With `run_in_background` the call is answered before its command begins.
#[test]
fn a_call_in_the_background_may_be_answered_before_its_command_begins() {
    let lines = |command: &str| {
        let mut start = bash(20, "r1", command);
        start["message"]["content"][0]["input"]["run_in_background"] = json!(true);
        vec![
            told(0, "none", "ITEM PA: Lists"),
            script(1),
            result(2, "c1", "ok", false),
            start,
            result(20, "r1", "Command running in background with ID: b1", false),
            bash(30, "c2", "cargo test -p store"),
            result(50, "c2", HUGE, false),
        ]
    };
    let records = [of(35, 20.3, &[RED]), of(36, 30.1, &[OK])];
    let ends = [(35, Some(0), Some(1), true), (50, Some(1), Some(0), false)];
    let started = (20, None, None, false);
    assert_eq!(
        told_by(lines("cargo test"), &records),
        [started, ends[0], ends[1]]
    );
    assert_eq!(
        told_by(lines("bash /tmp/faults.sh"), &records),
        [started, ends[1]]
    );
}

/// The same with a call in the foreground sent together with it, which is taken to begin with that answer.
#[test]
fn a_late_command_in_the_background_leaves_the_next_call_alone() {
    let lines = |first: &str, second: &str| {
        let mut start = bash(10, "r1", first);
        start["message"]["content"][0]["input"]["run_in_background"] = json!(true);
        vec![
            told(0, "none", "ITEM PA: Lists"),
            script(1),
            result(2, "c6", "ok", false),
            start,
            bash(10, "c1", second),
            result(12, "r1", "Command running in background with ID: b1", false),
            result(30, "c1", HUGE, false),
        ]
    };
    let (tests, faults) = ("cargo test", "bash /tmp/faults.sh");
    let started = (12, None, None, false);
    let late = (13, Some(0), Some(1), true);
    let own = (30, Some(1), Some(0), false);
    for command in [11.999, 12.004] {
        let records = [of(13, command, &[RED]), of(14, 12.1, &[OK])];
        let told = |first, second| told_by(lines(first, second), &records);
        assert_eq!(told(tests, tests), [started, late, own], "{command}");
        assert_eq!(told(faults, tests), [started, own], "{command}");
        let script = (30, None, None, false);
        assert_eq!(told(tests, faults), [started, late, script], "{command}");
        // The other one runs no tests, so all of them are the script's, which has one command.
        let records = [of(13, command, &[RED]), of(14, command, &[OK])];
        for other in ["ls", "sleep 18", "touch done", "curl http://127.0.0.1/"] {
            let told = |first, second| told_by(lines(first, second), &records);
            assert_eq!(told(faults, other), [started], "{command} {other}");
        }
        // These are no test runs for the board, and still they may start some. By their main part the last three only write or
        // read.
        let records = [of(13, command, &[RED]), of(14, 12.1, &[OK, RED])];
        let own = (14, Some(1), Some(1), true);
        for other in [
            "make check",
            "cargo xtask ci",
            "cargo build && ./run-tests",
            "cargo xtask ci 2>&1 | tee ci.log",
            "cargo fmt && cargo xtask ci",
            "./run-tests 2>&1 | tail -30",
        ] {
            let told = told_by(lines(faults, other), &records);
            assert_eq!(told, [started, own], "{command} {other}");
        }
    }
}

/// A script that plants faults and then tests, sent together, both in the background.
fn both_in_the_background() -> Vec<Value> {
    let in_background = |id: &str, command: &str| {
        let mut start = bash(10, id, command);
        start["message"]["content"][0]["input"]["run_in_background"] = json!(true);
        start
    };
    let words = "Command running in background with ID: b1";
    vec![
        told(0, "none", "ITEM PA: Lists"),
        script(1),
        result(2, "c6", "ok", false),
        in_background("r1", "bash /tmp/faults.sh"),
        in_background("r2", "cargo test"),
        result(12, "r1", words, false),
        result(13, "r2", words, false),
    ]
}

/// The same with both in the background: what the script has planted stays its own.
#[test]
fn a_late_command_of_a_script_is_not_the_one_of_the_next_call_in_the_background() {
    for command in [11.999, 12.004] {
        let records = [of(14, command, &[RED]), of(15, 12.1, &[OK])];
        let (started, own) = (|t| (t, None, None, false), (15, Some(1), Some(0), false));
        let want = [started(12), started(13), own];
        let told = told_by(both_in_the_background(), &records);
        assert_eq!(told, want, "{command}");
    }
}

/// Live, the records come long after both answers, and the script's first. With a late command nobody can tell then that it is not
/// of the tests, so the planted failure is shown. That is a known limit; what the tests did counts all the same.
#[test]
fn live_a_late_command_of_a_script_is_taken_for_the_next_call_in_the_background() {
    for (command, is_shown) in [(11.999, false), (12.004, true)] {
        let (dir, d) = live();
        let mut p = Page::new(&d, None);
        for line in &both_in_the_background()[1..] {
            append(&dir.join("agent-a0000001.jsonl"), &format!("{line}\n"));
        }
        p.look(8);
        for record in [of(14, command, &[RED]), of(15, 12.1, &[OK])] {
            write(&d, &[record]);
            p.look(8);
        }
        let started = |t| (t, None, None, false);
        let mut want = vec![started(12), started(13)];
        want.extend(is_shown.then_some((14, Some(0), Some(1), true)));
        want.push((15, Some(1), Some(0), false));
        assert_eq!(bench(&p.state().events).1, want, "{command}");
    }
}

/// One in the background and one in the foreground: the second begins when the first is answered, not when both were sent.
#[test]
fn of_two_calls_sent_together_each_keeps_its_own_runs() {
    let lines = vec![
        told(0, "none", "ITEM PA: Lists"),
        bash(10, "r1", TESTS),
        bash(10, "c1", "cargo test -p store"),
        result(12, "r1", "4711", false),
        result(30, "c1", HUGE, false),
    ];
    let records = [of(13, 11.5, &[RED]), of(14, 12.1, &[OK])];
    let ends = [(13, Some(0), Some(1), true), (30, Some(1), Some(0), false)];
    let started = (12, None, None, false);
    assert_eq!(told_by(lines, &records), [started, ends[0], ends[1]]);
}

/// While a script goes on in the background, a record is read before the line that begins its own call.
#[test]
fn a_record_that_is_read_early_is_not_lost_to_a_script() {
    let (dir, d) = live();
    let mut p = Page::new(&d, None);
    let feed = |p: &mut Page, lines: &[Value]| {
        for line in lines {
            append(&dir.join("agent-a0000001.jsonl"), &format!("{line}\n"));
        }
        p.look(4);
    };
    feed(
        &mut p,
        &[
            script(1),
            result(2, "c6", "ok", false),
            bash(10, "r2", FAULTS),
            result(11, "r2", "4712", false),
        ],
    );
    write(&d, &[of(21, 20.1, &[OK, OK])]);
    p.look(8);
    feed(
        &mut p,
        &[
            bash(20, "c1", "cargo test -p store"),
            result(30, "c1", HUGE, false),
        ],
    );
    assert_eq!(bench(&p.state().events).0, (2, 0));
}

/// The agent was cut off: what ran in its last call counts, and is not taken for the script's in the background.
#[test]
fn the_runs_of_a_last_call_without_an_answer_are_its_own() {
    let mut lines = vec![
        told(0, "none", "ITEM PA: Lists"),
        script(1),
        result(2, "c6", "ok", false),
        bash(10, "r2", FAULTS),
        result(11, "r2", "4712", false),
        bash(20, "c1", "cargo test -p store"),
    ];
    let records = [of(21, 10.1, &[RED]), of(22, 20.1, &[OK])];
    let started = (11, None, None, false);
    assert_eq!(
        told_by(lines.clone(), &records),
        [started, (22, Some(1), Some(0), false)]
    );
    // The same in the replay of a wave whose agent went on.
    lines.push(result(30, "c1", HUGE, false));
    let d = disk();
    d.run(&d.root(), RUN, &[builder(lines, None)]);
    d.finished(&d.root(), RUN, 5);
    write(&d, &records);
    assert_eq!(bench(&replay(&d)).0, (1, 0));
}

/// What no event tells of, such as a program nobody knows, ran tests after the last call had ended.
#[test]
fn a_run_of_a_call_that_the_board_does_not_know_counts_by_itself() {
    let lines = vec![
        told(0, "none", "ITEM PA: Lists"),
        bash(10, "c1", "cargo test -p store"),
        result(20, "c1", HUGE, false),
        bash(30, "c2", "./check-everything"),
        result(50, "c2", "", false),
        // After a script that plants faults it is the same.
        script(51),
        result(52, "c6", "ok", false),
        bash(60, "c3", "bash /tmp/faults.sh"),
        result(70, "c3", "", false),
        bash(80, "c4", "./check-everything"),
        result(90, "c4", "", false),
    ];
    let records = [
        of(11, 10.1, &[OK]),
        of(31, 30.1, &[OK, RED]),
        of(61, 60.1, &[RED, RED]),
        of(81, 80.1, &[OK]),
    ];
    let ends = [
        (20, Some(1), Some(0), false),
        (31, Some(1), Some(1), true),
        (70, None, None, false),
        (81, Some(1), Some(0), false),
    ];
    assert_eq!(told_by(lines, &records), ends);
}
