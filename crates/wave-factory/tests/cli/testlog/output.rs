//! The caller of a test program must see the same as without the record.

use super::{WAVE, only, slot};
use crate::harness::{PLAIN, World, finish, spawn, until, wait_for, write};
use serde_json::json;
use std::io::Read;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};

#[test]
fn the_caller_gets_every_byte_as_it_was_written() {
    let w = World::new(PLAIN);
    let loops =
        "i=0; while [ $i -lt 300 ]; do echo out $i; printf 'err %s' $i >&2; i=$((i+1)); done; ";
    let script = format!(
        "{loops}printf '\\377\\000\\033[31mtest a ... ok'; head -c 300000 /dev/zero; exit 7"
    );
    let ended = |command: &mut Command| {
        let done = command.output().unwrap();
        (done.stdout, done.stderr, done.status.code())
    };
    let alone = ended(Command::new("sh").args(["-c", &script]));
    assert!(alone.0.len() > 300_000);
    assert_eq!(ended(&mut slot(&w, &script)), alone);
    assert_eq!(only(&w)["exit"], 7);

    // Both into one file, as an agent does it with 2>&1: the order of the lines is the program's.
    let both = |mut command: Command, name: &str| {
        let file = w.dir.path().join(name);
        let out = std::fs::File::create(&file).unwrap();
        command.stderr(out.try_clone().unwrap()).stdout(out);
        assert!(command.status().unwrap().success());
        std::fs::read(file).unwrap()
    };
    let mut alone = Command::new("sh");
    alone.args(["-c", loops.trim_end_matches("; ")]);
    let alone = both(alone, "alone");
    assert_eq!(both(slot(&w, loops.trim_end_matches("; ")), "slot"), alone);
}

#[test]
fn a_line_without_an_end_is_seen_while_the_program_runs() {
    let w = World::new(PLAIN);
    let go = w.dir.path().join("go");
    let script = format!(
        "printf 'test a ... '; {}; echo ok",
        until(go.to_str().unwrap())
    );
    let mut child = spawn(&mut slot(&w, &script));
    let mut seen = [0; 11];
    child
        .stdout
        .as_mut()
        .unwrap()
        .read_exact(&mut seen)
        .unwrap();
    assert_eq!(&seen, b"test a ... ");
    write(&go, "");
    finish(child).expect(0, &["ok\n"]);
}

#[test]
fn a_caller_that_is_gone_is_gone_for_the_program_too() {
    let w = World::new(PLAIN);
    let mut child = w.program(&w.root, &["slot", "yes"]);
    let mut child = child
        .env("WAVE_FACTORY_WAVE", WAVE)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let ended = wait_for("the end", || child.try_wait().unwrap());
    assert_eq!(ended.signal(), Some(libc::SIGPIPE));
    let record = only(&w);
    assert_eq!(
        (&record["exit"], &record["target"]),
        (&json!(128 + libc::SIGPIPE), &json!("yes"))
    );
}

#[test]
fn what_a_program_leaves_running_is_not_waited_for() {
    let w = World::new(PLAIN);
    let go = w.dir.path().join("go");
    let waits = until(go.to_str().unwrap());
    // It holds the output open, and writes on.
    let script = format!("({waits}; echo late) 2>/dev/null & head -c 100000 /dev/zero; echo end");
    let done = finish(spawn(&mut slot(&w, &script))).expect(0, &["end\n"]);
    assert_eq!(done.out.len(), 100_004);
    assert!(!go.exists());
    assert_eq!(only(&w)["exit"], 0);
    write(&go, "");
}
