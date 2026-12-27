//! Programs that run beside a test: waiting for them, ending them, and reading what they say first.

use super::Ran;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[track_caller]
pub fn wait_for<T>(what: &str, mut there: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = there() {
            return found;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "{what} did not come"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Shell words that wait for a file, but not for ever: after a failed test nobody is left to write it. They also end
/// with the test, whose folder is gone then.
pub fn until(file: &str) -> String {
    format!(
        "n=0; while [ ! -e '{file}' ] && [ $n -lt 1000 ] && env pwd >/dev/null 2>&1; do sleep 0.02; n=$((n+1)); done"
    )
}

/// The first line the program says on standard error; fails when none comes.
#[track_caller]
pub fn first_word(child: &mut Child) -> String {
    let words = child.stderr.take().unwrap();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let read = BufReader::new(words).read_line(&mut line);
        // Nobody listens any more when the test has failed.
        let _ = send.send(read.map(|_| line));
    });
    receive
        .recv_timeout(Duration::from_secs(10))
        .expect("a line on standard error")
        .unwrap()
}

pub fn spawn(command: &mut Command) -> Child {
    let piped = command.stdout(Stdio::piped()).stderr(Stdio::piped());
    piped.spawn().unwrap()
}

/// Waits for the end, but not for ever: a run that hangs is a failed test, not a hanging one.
#[track_caller]
pub fn finish(child: Child) -> Ran {
    finish_within(child, 30)
}

#[track_caller]
pub fn finish_within(child: Child, seconds: u64) -> Ran {
    let pid = child.id();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // Nobody listens any more when the time is over.
        let _ = send.send(child.wait_with_output());
    });
    match receive.recv_timeout(Duration::from_secs(seconds)) {
        Ok(output) => Ran::of(output.unwrap()),
        Err(_) => {
            // TERM lets the program stop what it has started.
            self::send(pid, "TERM");
            panic!("the run was not over after {seconds} s");
        }
    }
}

pub fn send(pid: u32, signal: &str) {
    send_to(&pid.to_string(), signal);
}

/// To every process of the group, as a terminal does it.
pub fn send_to_group(pid: u32, signal: &str) {
    send_to(&format!("-{pid}"), signal);
}

fn send_to(whom: &str, signal: &str) {
    let sent = Command::new("kill")
        .args([&format!("-{signal}"), "--", whom])
        .status()
        .unwrap();
    assert!(sent.success());
}

/// Whether the process runs; one that has ended and waits for its parent does not.
#[cfg(target_os = "macos")]
pub fn runs(pid: u32) -> bool {
    let said = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&said.stdout);
    !state.trim().is_empty() && !state.trim().starts_with('Z')
}

#[cfg(target_os = "linux")]
pub fn runs(pid: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    stat.rsplit_once(") ")
        .is_some_and(|(_, rest)| !rest.starts_with('Z'))
}

#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../../../src/processes/macos.rs"]
mod libproc;

#[cfg(target_os = "macos")]
pub fn have_open(file: &Path) -> usize {
    use std::os::unix::fs::MetadataExt;
    let inode = file.metadata().unwrap().ino();
    libproc::all()
        .filter(|pid| {
            libproc::open_files(*pid)
                .iter()
                .any(|open| open.inode == inode)
        })
        .count()
}

/// Whether that process has the file open. `real` is its path without links.
#[cfg(target_os = "linux")]
pub fn has_open(pid: u32, real: &Path) -> bool {
    let open = std::fs::read_dir(format!("/proc/{pid}/fd"));
    let mut open = open.into_iter().flatten().flatten();
    open.any(|fd| std::fs::read_link(fd.path()).is_ok_and(|target| target == real))
}

#[cfg(target_os = "macos")]
pub fn has_open(pid: u32, real: &Path) -> bool {
    libproc::open_files(pid)
        .iter()
        .any(|open| open.path == real)
}

/// The process id a script wrote into a file.
pub fn pid_in(path: &Path) -> u32 {
    wait_for("the process id", || {
        std::fs::read_to_string(path).ok()?.trim().parse().ok()
    })
}
