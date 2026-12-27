//! Which command of Claude Code a test program belongs to: the record says when it was started.

use super::{PLAIN, WAVE, World, folder, only, records, slot};
use crate::harness::write;
use crate::machine::{PROGRAM, cargo, package, protected, ran, settings_file, shell};
use serde_json::{Value, json};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const COMMAND: &str = "WAVE_FACTORY_COMMAND";

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap().as_millis() as u64
}

/// The records' times, the oldest record first. There is one of each, and then none is left.
fn times(w: &World) -> Vec<Value> {
    let times = records(w).iter().map(|r| r["command"].clone()).collect();
    std::fs::remove_dir_all(folder(w)).unwrap();
    times
}

fn in_wave(mut command: Command) -> Command {
    command.env("WAVE_FACTORY_WAVE", WAVE);
    command
}

#[test]
fn every_command_has_its_own_time_and_what_runs_below_it_inherits_it() {
    let w = protected("");
    let test = "#[test]\nfn one() {}\n";
    package(&w.root, &[("tests/a.rs", test), ("tests/b.rs", test)]);
    let mut all = Vec::new();
    for _ in 0..2 {
        let before = now();
        ran(&mut in_wave(cargo(
            &w,
            "cargo test --offline --test a --test b",
        )))
        .expect(0, &[]);
        let its = times(&w);
        assert_eq!(
            (its.len(), &its[0]),
            (2, &its[1]),
            "two programs, one command"
        );
        let time = its[0].as_u64().unwrap();
        assert!((before..=now()).contains(&time), "{time}");
        all.push(time);
    }
    assert!(all[0] < all[1], "{all:?}");
}

/// The time of the command around it, or one that somebody has set, is not that of this command.
#[test]
fn a_command_does_not_take_over_a_time_that_is_there() {
    let w = protected("");
    let one = format!("'{PROGRAM}' slot true");
    let nested = format!("{one}; sleep 0.01; '{PROGRAM}' shell -- \"{one}\"; {one}");
    let before = now();
    ran(in_wave(shell(&w, &nested)).env(COMMAND, "12")).expect(0, &[]);
    let its: Vec<u64> = times(&w).iter().map(|t| t.as_u64().unwrap()).collect();
    assert!(before <= its[0] && its[0] < its[1], "{its:?}");
    assert_eq!(its[2], its[0], "the outer command goes on");
}

#[test]
fn a_rerun_belongs_to_the_command_that_asked_for_it() {
    let w = protected("");
    w.fake("probe", &format!("exec '{PROGRAM}' slot true"));
    let line = format!("'{PROGRAM}' reds rerun probe");
    ran(&mut in_wave(shell(&w, &line))).expect(0, &["load"]);
    let its = times(&w);
    assert_eq!(its.len(), 3);
    assert!(
        its[0].is_u64() && its.iter().all(|t| *t == its[0]),
        "{its:?}"
    );
}

#[test]
fn what_no_command_started_has_no_time() {
    let w = World::new(PLAIN);
    ran(&mut slot(&w, "true")).expect(0, &[]);
    assert_eq!(times(&w), [json!(null)], "typed by hand");
    // In a project that is not protected, the time that is there is of another one's command.
    write(&settings_file(&w), "");
    let line = format!("echo [${COMMAND}]; '{PROGRAM}' slot true");
    let free = ran(in_wave(shell(&w, &line)).env(COMMAND, "12"));
    assert_eq!(free.out, "[]\n");
    assert_eq!(times(&w), [json!(null)]);
}

/// The viewer reads signed numbers: one that is larger would cost it the whole record.
#[test]
fn a_time_that_is_none_costs_the_record_only_this_field() {
    let w = World::new(PLAIN);
    let note = "WAVE_FACTORY_COMMAND holds no time";
    for (n, bad) in ["soon", "-5", "9223372036854775808", "1e3"]
        .into_iter()
        .enumerate()
    {
        let ran = ran(slot(&w, "true").env(COMMAND, bad)).expect(0, &[]);
        assert_eq!(ran.err.contains(note), n == 0, "said once: {}", ran.err);
        assert_eq!(times(&w), [json!(null)], "{bad}");
    }
    let good = ran(slot(&w, "true").env(COMMAND, "1767600000000")).expect(0, &[]);
    assert_eq!(good.err, "");
    assert_eq!(only(&w)["command"], 1_767_600_000_000_u64);
    let again = ran(slot(&w, "true").env(COMMAND, "soon"));
    assert!(again.err.contains(note), "it had worked in between");
}
