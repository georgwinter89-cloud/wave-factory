use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn program() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wave-factory"))
}

fn started_as_an_agent_does(line: &str) -> i32 {
    let started = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "{} {line} > /dev/null 2>&1 & echo $!",
            env!("CARGO_BIN_EXE_wave-factory")
        ))
        .output()
        .unwrap();
    String::from_utf8(started.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

fn group_exists(group: i32) -> bool {
    unsafe { libc::killpg(group, 0) == 0 }
}

fn wait_until(what: &str, seconds: u64, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(
            started.elapsed() < Duration::from_secs(seconds),
            "{what} did not come"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_job_is_the_head_of_a_group_that_kill_stops_whole() {
    let pid = started_as_an_agent_does("detach --minutes 1 -- sh -c 'sleep 60 & sleep 60'");
    wait_until("the group", 10, || unsafe { libc::getpgid(pid) } == pid);
    let stopped = Command::new("kill")
        .args(["--", &format!("-{pid}")])
        .status()
        .unwrap();
    assert!(stopped.success());
    wait_until("the end of the group", 10, || !group_exists(pid));
}

#[test]
fn when_the_time_is_over_all_of_it_stops_and_await_sees_it() {
    let pid = started_as_an_agent_does("detach --minutes 0.03 -- sh -c 'sleep 60 & sleep 60'");
    wait_until("the group", 10, || unsafe { libc::getpgid(pid) } == pid);
    let waited = program()
        .args(["await", &pid.to_string(), "--seconds", "20"])
        .status()
        .unwrap();
    assert_eq!(waited.code(), Some(0));
    assert!(!group_exists(pid));
}

#[test]
fn it_prints_nothing_and_ends_as_its_command_does() {
    let ran = program()
        .args(["detach", "--minutes", "1", "--", "sh", "-c", "exit 3"])
        .output()
        .unwrap();
    assert_eq!(ran.status.code(), Some(3));
    assert!(ran.stdout.is_empty() && ran.stderr.is_empty());
}

#[test]
fn a_command_that_reads_its_input_gets_nothing() {
    let ran = program()
        .args(["detach", "--minutes", "1", "--", "cat"])
        .stdin(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(ran.status.code(), Some(0));
}

#[test]
fn a_wrong_time_or_no_command_is_refused() {
    for args in [
        &["detach", "--minutes", "0", "--", "true"][..],
        &["detach", "--minutes", "-1", "--", "true"],
        &["await", "0", "--seconds", "1"],
    ] {
        let ran = program().args(args).output().unwrap();
        assert!(!ran.status.success(), "{args:?}");
    }
}

#[test]
fn await_says_whether_the_process_is_gone_or_the_time_is_over() {
    let mut running = Command::new("sleep").arg("60").spawn().unwrap();
    let started = Instant::now();
    let waited = program()
        .args(["await", &running.id().to_string(), "--seconds", "0.3"])
        .output()
        .unwrap();
    assert_eq!(waited.status.code(), Some(124));
    assert!(waited.stdout.is_empty() && started.elapsed() < Duration::from_secs(10));
    let pid = running.id();
    running.kill().unwrap();
    running.wait().unwrap();
    let waited = program()
        .args(["await", &pid.to_string(), "--seconds", "20"])
        .status()
        .unwrap();
    assert_eq!(waited.code(), Some(0));
}
