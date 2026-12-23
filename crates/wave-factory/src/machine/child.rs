//! A program that runs in the place of this one: the same group, streams and folder. This process stays only to hold the
//! slot and to say why the program ended.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicI32, Ordering};

/// Of the range up to 1000: when memory runs out, the kernel ends what has the highest value first. Builds go before the
/// hooks and servers of a session, which run in the slice as well.
const FIRST_TO_GO: i32 = 800;

/// What somebody may send to this process and means for the program.
const PASSED_ON: [libc::c_int; 6] = [
    libc::SIGTERM,
    libc::SIGHUP,
    libc::SIGINT,
    libc::SIGQUIT,
    libc::SIGUSR1,
    libc::SIGUSR2,
];

static CHILD: AtomicI32 = AtomicI32::new(0);

extern "C" fn pass_on(signal: libc::c_int, info: *mut libc::siginfo_t, _: *mut libc::c_void) {
    // SAFETY: the kernel gives a valid info. kill may be called in a handler, and the number is the child's own, because it
    // is taken back before the child is waited for the last time.
    unsafe {
        // Ctrl-C and a closed terminal reach the whole group, and with it the child, by themselves.
        let from_terminal = (*info).si_code == libc::SI_KERNEL;
        let child = CHILD.load(Ordering::Relaxed);
        if child > 0 && !from_terminal {
            libc::kill(child, signal);
        }
    }
}

/// Runs the program to its end.
pub fn run(mut command: Command) -> io::Result<ExitStatus> {
    let own = std::process::id() as i32;
    let priority = own_oom_priority().max(FIRST_TO_GO).to_string();
    // From here to the start of the child a signal waits: it would find nobody to go to.
    let before = block(&PASSED_ON)?;
    let mut ours = Vec::new();
    for signal in PASSED_ON {
        if handle(signal)? {
            ours.push(signal);
        }
    }
    // SAFETY: between fork and exec only system calls are made, on memory that was there before the fork.
    unsafe {
        command.pre_exec(move || {
            // A killed `slot` frees its slot, so its program has to go with it.
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            if libc::getppid() != own {
                libc::_exit(128 + libc::SIGKILL);
            }
            be_first_to_go(&priority);
            for signal in &ours {
                libc::signal(*signal, libc::SIG_DFL);
            }
            restore(&before)
        });
    }
    let started = command.spawn();
    if let Ok(child) = &started {
        CHILD.store(child.id() as i32, Ordering::Relaxed);
    }
    restore(&before)?;
    let mut child = started?;
    wait_for_end(child.id())?;
    // It has ended, but its number is its own until it is waited for.
    CHILD.store(0, Ordering::Relaxed);
    child.wait()
}

/// Ends this process by the signal that ended the program; comes back when that signal ends nobody.
pub fn die_of(signal: i32) {
    // SAFETY: plain system calls on a struct that outlives them; from here on the process does nothing else.
    unsafe {
        // The program has left its own core dump; a second one of this process would only hide it.
        let none = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        libc::setrlimit(libc::RLIMIT_CORE, &none);
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

/// Waits without taking the end away from [`std::process::Child`].
fn wait_for_end(pid: u32) -> io::Result<()> {
    loop {
        // SAFETY: the struct is plain data, for which zero is valid, and outlives the call.
        let done = unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            libc::waitid(libc::P_PID, pid, &mut info, libc::WEXITED | libc::WNOWAIT)
        };
        if done == 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

fn own_oom_priority() -> i32 {
    let text = std::fs::read_to_string("/proc/self/oom_score_adj").unwrap_or_default();
    text.trim().parse().unwrap_or(0)
}

/// To raise the value needs no right. If it fails, the kernel chooses by size alone. It runs between fork and exec, where
/// nothing may be allocated.
fn be_first_to_go(priority: &str) {
    // SAFETY: a literal with its end, and a buffer with its length; the file is closed by the one who opened it.
    unsafe {
        let file = libc::open(c"/proc/self/oom_score_adj".as_ptr(), libc::O_WRONLY);
        if file >= 0 {
            libc::write(file, priority.as_ptr().cast(), priority.len());
            libc::close(file);
        }
    }
}

/// Blocks the signals and gives the mask that was there.
fn block(signals: &[libc::c_int]) -> io::Result<libc::sigset_t> {
    // SAFETY: sigset_t is plain data, for which zero is valid; all pointers are to locals.
    let (done, before) = unsafe {
        let (mut set, mut before) = (std::mem::zeroed(), std::mem::zeroed());
        libc::sigemptyset(&mut set);
        for signal in signals {
            libc::sigaddset(&mut set, *signal);
        }
        (
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, &mut before),
            before,
        )
    };
    if done == 0 {
        Ok(before)
    } else {
        Err(io::Error::from_raw_os_error(done))
    }
}

fn restore(mask: &libc::sigset_t) -> io::Result<()> {
    // SAFETY: the mask is one that the kernel gave.
    match unsafe { libc::pthread_sigmask(libc::SIG_SETMASK, mask, std::ptr::null_mut()) } {
        0 => Ok(()),
        e => Err(io::Error::from_raw_os_error(e)),
    }
}

/// Passes the signal on from now on; false when it is ignored, which the program inherits.
fn handle(signal: libc::c_int) -> io::Result<bool> {
    // SAFETY: the structs are plain data, for which zero is valid, and outlive the calls; the handler only loads from an
    // atomic and calls kill.
    unsafe {
        let mut before: libc::sigaction = std::mem::zeroed();
        if libc::sigaction(signal, std::ptr::null(), &mut before) != 0 {
            return Err(io::Error::last_os_error());
        }
        if before.sa_sigaction == libc::SIG_IGN {
            return Ok(false);
        }
        let mut new: libc::sigaction = std::mem::zeroed();
        let handler: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) = pass_on;
        new.sa_sigaction = handler as libc::sighandler_t;
        new.sa_flags = libc::SA_RESTART | libc::SA_SIGINFO;
        if libc::sigaction(signal, &new, std::ptr::null_mut()) != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(true)
}
