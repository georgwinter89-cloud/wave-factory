//! Ctrl-C, Ctrl-\\, TERM and a closed terminal only leave a mark here, so that a run can stop its step and finish its record.

use crate::fail::{Res, stopped};
use std::io;
use std::sync::atomic::{AtomicI32, Ordering};

static CAUGHT: AtomicI32 = AtomicI32::new(0);

extern "C" fn mark(signal: libc::c_int) {
    CAUGHT.store(signal, Ordering::Relaxed);
}

/// From here on the signals are marked instead of ending the program. Called only once a lock is held: while the
/// program waits, Ctrl-C shall simply end it.
pub fn watch() {
    let mark = mark as extern "C" fn(libc::c_int) as libc::sighandler_t;
    for signal in [libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: mark takes the one number that a handler without flags gets, and only stores it to an atomic.
        unsafe { handle(signal, mark, 0) }.expect("the kernel lets everybody handle these");
    }
}

/// Lets `handler` have the signal from now on. False when the signal is ignored (nohup, a script's background job): it
/// stays ignored.
///
/// # Safety
///
/// `handler` is a function of the form that `flags` ask for, and does only what a signal handler may do.
pub unsafe fn handle(
    signal: libc::c_int,
    handler: libc::sighandler_t,
    flags: libc::c_int,
) -> io::Result<bool> {
    // SAFETY: the structs are plain data, for which zero is valid, and outlive the calls; the caller answers for the
    // handler.
    unsafe {
        let mut before: libc::sigaction = std::mem::zeroed();
        if libc::sigaction(signal, std::ptr::null(), &mut before) != 0 {
            return Err(io::Error::last_os_error());
        }
        if before.sa_sigaction == libc::SIG_IGN {
            return Ok(false);
        }
        let mut new: libc::sigaction = std::mem::zeroed();
        new.sa_sigaction = handler;
        new.sa_flags = flags | libc::SA_RESTART;
        if libc::sigaction(signal, &new, std::ptr::null_mut()) != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(true)
}

/// The signal that asked this program to stop.
pub fn caught() -> Option<i32> {
    match CAUGHT.load(Ordering::Relaxed) {
        0 => None,
        signal => Some(signal),
    }
}

/// Asked between two steps of a longer work: an error when the work shall stop.
pub fn go_on() -> Res<()> {
    caught().map_or(Ok(()), |signal| Err(stopped(signal)))
}

pub fn name(signal: i32) -> &'static str {
    match signal {
        libc::SIGINT => "Ctrl-C",
        libc::SIGQUIT => "Ctrl-\\",
        libc::SIGTERM => "TERM",
        libc::SIGHUP => "a closed terminal",
        _ => "a signal",
    }
}
