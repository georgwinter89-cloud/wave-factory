//! How runs end when somebody stops them, and that nothing of them stays behind.

use crate::harness::{World, finish, finish_within, pid_in, runs, send, until, wait_for};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const WAVE: &str = "001-parser";
const GATE: [&str; 4] = ["gate", "a", "--wave", WAVE];

/// A project with a folder git ignores and one gate step.
fn world(run: &str) -> World {
    let w = World::new(&format!(
        "[[gate.a]]\nname = \"step\"\nrun = '''{run}'''\n[[precheck]]\nname = \"quick\"\nrun = '''{run}'''\n"
    ));
    std::fs::create_dir(w.root.join("target")).unwrap();
    w
}

fn pid_file(w: &World) -> PathBuf {
    w.root.join("target/pid")
}

#[test]
fn a_step_that_ignores_term_is_killed() {
    let w = world("trap '' TERM; echo $$ > target/pid; sleep 60; sleep 60");
    let child = w.start(&GATE);
    let step = pid_in(&pid_file(&w));
    send(child.id(), "TERM");
    let sent = Instant::now();
    finish(child).expect(143, &["stopped by TERM"]);
    assert!(sent.elapsed() < Duration::from_secs(20));
    wait_for("the end of the step", || (!runs(step)).then_some(()));
    assert!(w.record("001-parser/gate-a")["end"].is_u64());
}

#[test]
fn a_process_in_a_group_of_its_own_does_not_hold_the_run_up() {
    let w = world(
        "perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV' sh -c 'echo $$ > target/pid; exec sleep 40' &",
    );
    let started = Instant::now();
    let child = w.start(&GATE);
    finish_within(child, 20).expect(0, &["in a group of its own"]);
    assert!(started.elapsed() < Duration::from_secs(20));
    // It is out of the program's reach, but this test started it.
    send(pid_in(&pid_file(&w)), "KILL");
}

#[test]
fn a_step_that_reads_the_terminal_gets_nothing_and_ends() {
    let w = world("cat; echo read it");
    let mut command = w.program(&w.root, &GATE);
    // An open pipe nobody writes to: a step that inherited it would wait.
    let (_nobody_writes, ours) = {
        let (reader, writer) = std::io::pipe().unwrap();
        (writer, reader)
    };
    command.stdin(ours);
    finish_within(crate::harness::spawn(&mut command), 20).expect(0, &["read it"]);
}

#[test]
fn precheck_and_rerun_can_be_stopped() {
    let hangs = "echo $$ > target/pid; sleep 60";
    let rerun = ["reds", "rerun", "sh", "-c", hangs];
    for (args, signal, exit) in [
        (&["precheck"][..], "TERM", 143),
        (&["precheck"], "INT", 130),
        (&rerun, "TERM", 143),
        (&rerun, "INT", 130),
    ] {
        let w = world(hangs);
        let child = w.start(args);
        let step = pid_in(&pid_file(&w));
        send(child.id(), signal);
        let ran = finish_within(child, 20).expect(exit, &["stopped by"]);
        assert!(!ran.out.contains("GREEN") && !ran.out.contains("load:"));
        wait_for("the end of the step", || (!runs(step)).then_some(()));
    }
}

#[test]
fn a_run_started_with_ctrl_c_ignored_goes_on() {
    let w = world(&format!("echo $$ > target/pid; {}", until("target/go")));
    let mut command = w.program(&w.root, &GATE);
    // As a script does it for its background jobs.
    // SAFETY: between fork and exec only signal is called, which is allowed there.
    unsafe {
        use std::os::unix::process::CommandExt;
        command.pre_exec(|| {
            libc::signal(libc::SIGINT, libc::SIG_IGN);
            Ok(())
        });
    }
    let child = crate::harness::spawn(&mut command);
    pid_in(&pid_file(&w));
    send(child.id(), "INT");
    // Time enough for a program that listens to stop its step.
    std::thread::sleep(Duration::from_millis(500));
    w.write("target/go", "");
    finish(child).expect(0, &["GREEN"]);
}
