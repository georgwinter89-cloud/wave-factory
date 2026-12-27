//! Running a command so that nothing of it stays behind: it gets its own process group, and Ctrl-C, TERM, a deadline
//! or its own end stop whatever is left of that group.

use crate::locks::Lock;
use crate::signals;
use std::io::{self, PipeReader, Read};
use std::os::fd::AsRawFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(50);
/// How long a stopped group usually has between TERM and KILL, to save what it was at.
const GRACE: Duration = Duration::from_secs(5);
/// How long what a command started may take to end after the command itself.
const LINGER: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Signal(i32),
    Deadline,
}

#[derive(Debug)]
pub struct Ended {
    /// The exit code, or 128 and the signal's number.
    pub exit: i32,
    /// Why the command was stopped, None when it ended by itself.
    pub stopped: Option<Stop>,
    /// What had to be said about processes the command left behind.
    pub left: Option<&'static str>,
}

/// What is done with the command's output.
pub enum Output<'a> {
    /// It goes where this program's own goes.
    Inherit,
    /// Both streams go here, in the order they were written.
    To(&'a mut dyn FnMut(&[u8])),
}

/// Runs the command to its end. The error is that it could not be started or watched.
pub fn run(
    command: Command,
    lock: Option<&Lock>,
    deadline: Option<Duration>,
    output: Output,
) -> io::Result<Ended> {
    run_with_grace(command, lock, deadline, GRACE, output)
}

/// The same with another time between TERM and KILL, for a command that has nothing to save. Once the command has ended or
/// the deadline is over, this takes no longer than [`LINGER`] and twice the grace.
pub fn run_with_grace(
    mut command: Command,
    lock: Option<&Lock>,
    deadline: Option<Duration>,
    grace: Duration,
    output: Output,
) -> io::Result<Ended> {
    if let Some(lock) = lock {
        lock.pass_to(&mut command);
    }
    command.process_group(0);
    let (mut pipe, mut sink) = match output {
        Output::Inherit => (None, None),
        Output::To(sink) => {
            let (reader, writer) = io::pipe()?;
            // A background group that reads the terminal is stopped by the kernel and would hang.
            command
                .stdin(Stdio::null())
                .stdout(writer.try_clone()?)
                .stderr(writer);
            (Some(reader), Some(sink))
        }
    };
    let started = Instant::now();
    let mut child = command.spawn()?;
    // Holds the pipe's writing end: with it alive the end of the output would never come.
    drop(command);
    let group = child.id() as i32;

    let mut status: Option<(ExitStatus, Instant)> = None;
    let mut stopped: Option<(Option<Stop>, Instant)> = None;
    let mut killed = false;
    loop {
        match (&mut pipe, &mut sink) {
            (Some(reader), Some(sink)) => {
                if drain(reader, sink)? {
                    pipe = None;
                }
            }
            _ => std::thread::sleep(TICK),
        }
        if status.is_none() {
            status = child.try_wait()?.map(|s| (s, Instant::now()));
        }
        let lingered = status.is_some_and(|(_, at)| at.elapsed() > LINGER);
        let alive = status.is_none() || exists(group);
        if !alive && (pipe.is_none() || lingered) {
            break;
        }
        match stopped {
            None => {
                let why = match (signals::caught(), deadline) {
                    (Some(signal), _) => Some(Some(Stop::Signal(signal))),
                    (None, Some(d)) if status.is_none() && started.elapsed() >= d => {
                        Some(Some(Stop::Deadline))
                    }
                    _ if lingered => Some(None),
                    _ => None,
                };
                if let Some(why) = why {
                    send(group, libc::SIGTERM);
                    stopped = Some((why, Instant::now()));
                }
            }
            Some((_, at)) if !killed && at.elapsed() > grace => {
                send(group, libc::SIGKILL);
                killed = true;
            }
            // Not even KILL ends a process that hangs in the kernel; waiting for it would hang this run too.
            Some((_, at)) if status.is_some() && at.elapsed() > 2 * grace => break,
            Some(_) => {}
        }
    }
    let (status, _) = status.expect("the loop ends only after the command has");
    let left = match (stopped, &pipe) {
        (Some((None, _)), _) => Some("it left processes running, and they were stopped"),
        (None, Some(_)) => {
            Some("a process it started in a group of its own still runs and holds its output")
        }
        _ => None,
    };
    Ok(Ended {
        exit: status
            .code()
            .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)),
        stopped: stopped.and_then(|(why, _)| why),
        left,
    })
}

/// Runs a command in this program's own process group, so that it can ask at the terminal, for a key's passphrase
/// perhaps. Ctrl-C reaches it there by itself; a signal that only this program got is passed on. Gives how it ended
/// and what it said.
pub fn attended(mut command: Command) -> io::Result<(ExitStatus, Vec<u8>)> {
    let (mut reader, writer) = io::pipe()?;
    command.stdout(writer.try_clone()?).stderr(writer);
    let mut child = command.spawn()?;
    // Holds the pipe's writing end, see `run`.
    drop(command);
    let mut words = Vec::new();
    let (mut open, mut told) = (true, false);
    loop {
        let before = words.len();
        if open {
            open = !drain(&mut reader, &mut |bytes| words.extend_from_slice(bytes))?;
        } else {
            std::thread::sleep(TICK);
        }
        // Something it left running may keep the pipe open; its own words are all there once a tick brings no more.
        if words.len() == before
            && let Some(status) = child.try_wait()?
        {
            return Ok((status, words));
        }
        if !told && signals::caught().is_some() {
            // SAFETY: the child has not been waited for, so its number is still its own.
            unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
            told = true;
        }
    }
}

/// Reads what is there, waiting a tick at most; true at the end of the output.
fn drain(reader: &mut PipeReader, sink: &mut dyn FnMut(&[u8])) -> io::Result<bool> {
    let mut poll = libc::pollfd {
        fd: reader.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd, which outlives the call.
    let ready = unsafe { libc::poll(&mut poll, 1, TICK.as_millis() as i32) };
    if ready < 0 {
        let e = io::Error::last_os_error();
        return if e.kind() == io::ErrorKind::Interrupted {
            Ok(false)
        } else {
            Err(e)
        };
    }
    if ready == 0 {
        return Ok(false);
    }
    let mut buffer = [0; 64 * 1024];
    let n = reader.read(&mut buffer)?;
    sink(&buffer[..n]);
    Ok(n == 0)
}

fn exists(group: i32) -> bool {
    // SAFETY: signal 0 only asks whether the group is there.
    unsafe { libc::killpg(group, 0) == 0 }
}

fn send(group: i32, signal: i32) {
    // SAFETY: the group is the one this module made for its child. That it may be gone by now is fine.
    unsafe { libc::killpg(group, signal) };
}
