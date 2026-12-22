//! Ctrl-C, Ctrl-\\, TERM and a closed terminal only leave a mark here, so that a run can stop its step and finish its record.

use crate::fail::{Res, stopped};
use std::sync::atomic::{AtomicI32, Ordering};

static CAUGHT: AtomicI32 = AtomicI32::new(0);

extern "C" fn mark(signal: libc::c_int) {
    CAUGHT.store(signal, Ordering::Relaxed);
}

/// From here on the signals are marked instead of ending the program. Called only once a lock is held: while the
/// program waits, Ctrl-C shall simply end it.
pub fn watch() {
    for signal in [libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: mark only stores to an atomic, which a signal handler may do; the structs are plain data, for which
        // zero is valid, and outlive the calls.
        unsafe {
            let mut before: libc::sigaction = std::mem::zeroed();
            libc::sigaction(signal, std::ptr::null(), &mut before);
            // Started with the signal ignored (nohup, a script's background job): it stays ignored.
            if before.sa_sigaction == libc::SIG_IGN {
                continue;
            }
            let mut new: libc::sigaction = std::mem::zeroed();
            new.sa_sigaction = mark as extern "C" fn(libc::c_int) as libc::sighandler_t;
            new.sa_flags = libc::SA_RESTART;
            libc::sigaction(signal, &new, std::ptr::null_mut());
        }
    }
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
