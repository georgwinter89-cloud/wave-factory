//! A program that runs in the place of this one: the same group, streams and folder. This process stays only to hold the
//! slot and to say why the program ended.

use crate::signals;
use crate::testlog::Tee;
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
        #[cfg(target_os = "linux")]
        let from_terminal = (*info).si_code == libc::SI_KERNEL;
        #[cfg(target_os = "macos")]
        let from_terminal = (*info).si_pid == 0;
        let child = CHILD.load(Ordering::Relaxed);
        if child > 0 && !from_terminal {
            libc::kill(child, signal);
        }
    }
}

pub struct Ended {
    pub status: ExitStatus,
    /// Why some of the output has not reached the caller.
    pub lost: Option<io::Error>,
}

/// Runs the program to its end. No thread may start for that: a signal has to find this one, and the program goes with it.
pub fn run(mut command: Command, output: Option<Tee>) -> io::Result<Ended> {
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
            #[cfg(target_os = "linux")]
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            #[cfg(target_os = "macos")]
            end_with(own)?;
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
    drop(command);
    // The program has started, so whatever goes wrong with its output, its end is waited for.
    let passed_on = output.map(|output| output.pass_on(|| has_ended(child.id(), libc::WNOHANG)));
    while !has_ended(child.id(), 0)? {}
    // It has ended, but its number is its own until it is waited for.
    CHILD.store(0, Ordering::Relaxed);
    Ok(Ended {
        status: child.wait()?,
        lost: passed_on.and_then(Result::err),
    })
}

/// Ends this process by the signal that ended the program; comes back when that signal ends nobody.
pub fn die_of(signal: i32) {
    // SAFETY: plain system calls without memory; from here on the process does nothing else.
    unsafe {
        // The program has left its own core dump; a second one of this process would only hide it. A limit of 0 would not
        // stop one that goes to a program, as systemd has it.
        #[cfg(target_os = "linux")]
        libc::prctl(libc::PR_SET_DUMPABLE, 0);
        #[cfg(target_os = "macos")]
        {
            let none = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            libc::setrlimit(libc::RLIMIT_CORE, &none);
        }
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

#[cfg(target_os = "macos")]
unsafe fn end_with(above: libc::pid_t) -> io::Result<()> {
    unsafe {
        let program = libc::getpid();
        let between = libc::fork();
        if between < 0 {
            return Err(io::Error::last_os_error());
        }
        if between == 0 {
            match libc::fork() {
                0 => watch(above, program),
                watcher => libc::_exit(i32::from(watcher < 0)),
            }
        }
        let mut status = 0;
        while libc::waitpid(between, &mut status, 0) < 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
        if status != 0 {
            return Err(io::Error::from_raw_os_error(libc::EAGAIN));
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
unsafe fn close_every_file() {
    unsafe {
        let mut open = [libc::proc_fdinfo {
            proc_fd: 0,
            proc_fdtype: 0,
        }; 256];
        let size = size_of_val(&open) as libc::c_int;
        let got = libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDLISTFDS,
            0,
            open.as_mut_ptr().cast(),
            size,
        );
        if 0 < got && got < size {
            let count = got as usize / size_of::<libc::proc_fdinfo>();
            for file in &open[..count] {
                libc::close(file.proc_fd);
            }
            return;
        }
        for file in 0..libc::getdtablesize() {
            libc::close(file);
        }
    }
}

#[cfg(target_os = "macos")]
unsafe fn watch(above: libc::pid_t, program: libc::pid_t) -> ! {
    unsafe {
        for signal in PASSED_ON {
            libc::signal(signal, libc::SIG_IGN);
        }
        close_every_file();
        let queue = libc::kqueue();
        let end_of = |pid: libc::pid_t| libc::kevent {
            ident: pid as usize,
            filter: libc::EVFILT_PROC,
            flags: libc::EV_ADD,
            fflags: libc::NOTE_EXIT,
            data: 0,
            udata: std::ptr::null_mut(),
        };
        let none = std::ptr::null();
        if libc::kevent(queue, &end_of(program), 1, std::ptr::null_mut(), 0, none) < 0 {
            libc::_exit(0);
        }
        if libc::kevent(queue, &end_of(above), 1, std::ptr::null_mut(), 0, none) < 0 {
            libc::kill(program, libc::SIGKILL);
            libc::_exit(0);
        }
        let mut ended = end_of(0);
        while libc::kevent(queue, none.cast(), 0, &mut ended, 1, none) < 1 {}
        if ended.ident == above as usize {
            libc::kill(program, libc::SIGKILL);
        }
        libc::_exit(0)
    }
}

/// Whether the program has ended, without taking the end away from [`std::process::Child`]. With `how` 0 it waits for that.
fn has_ended(pid: u32, how: libc::c_int) -> io::Result<bool> {
    // SAFETY: the struct is plain data, for which zero is valid, and outlives the call; si_pid is there after a waitid.
    let (done, ended) = unsafe {
        let mut info: libc::siginfo_t = std::mem::zeroed();
        let what = libc::WEXITED | libc::WNOWAIT | how;
        (
            libc::waitid(libc::P_PID, pid, &mut info, what),
            info.si_pid() != 0,
        )
    };
    if done == 0 {
        return Ok(ended);
    }
    let e = io::Error::last_os_error();
    match e.kind() {
        io::ErrorKind::Interrupted => Ok(false),
        _ => Err(e),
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
    let handler: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) = pass_on;
    // SAFETY: the handler has the form of SA_SIGINFO; it only loads from an atomic and calls kill.
    unsafe { signals::handle(signal, handler as libc::sighandler_t, libc::SA_SIGINFO) }
}
