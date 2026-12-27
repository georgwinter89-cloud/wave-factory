use crate::fail::{OrBroken, Res, broken};
use crate::signals;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(50);
const GRACE: Duration = Duration::from_secs(5);
const TIME_OVER: u8 = 124;

fn limit_of(flag: &str, seconds: f64, may_be_zero: bool) -> Res<Duration> {
    Duration::try_from_secs_f64(seconds)
        .ok()
        .filter(|d| may_be_zero || !d.is_zero())
        .ok_or_else(|| broken(format!("{flag}: want a number above 0")))
}

pub fn detach(minutes: f64, command: &[String]) -> Res<u8> {
    let limit = limit_of("--minutes", minutes * 60.0, false)?;
    let (program, arguments) = command
        .split_first()
        .ok_or_else(|| broken("no command after --"))?;
    let own = std::process::id() as i32;
    if unsafe { libc::setsid() } < 0 && unsafe { libc::getpgrp() } != own {
        return Err(broken("cannot start a session of its own"));
    }
    unsafe { libc::signal(libc::SIGHUP, libc::SIG_IGN) };
    signals::watch();
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .spawn()
        .or_broken(|| format!("cannot run {program}"))?;
    let started = Instant::now();
    let mut stopped_at: Option<Instant> = None;
    loop {
        if let Some(status) = child
            .try_wait()
            .or_broken(|| format!("cannot wait for {program}"))?
        {
            let code = status
                .code()
                .unwrap_or_else(|| 128 + status.signal().unwrap_or(0));
            let over = stopped_at.is_some();
            return Ok(if over {
                TIME_OVER
            } else {
                u8::try_from(code).unwrap_or(1)
            });
        }
        match stopped_at {
            None if signals::caught().is_some() || started.elapsed() >= limit => {
                unsafe {
                    libc::signal(libc::SIGTERM, libc::SIG_IGN);
                    libc::killpg(own, libc::SIGTERM);
                }
                stopped_at = Some(Instant::now());
            }
            Some(at) if at.elapsed() > GRACE => unsafe {
                libc::killpg(own, libc::SIGKILL);
            },
            _ => {}
        }
        std::thread::sleep(TICK);
    }
}

pub fn wait(pid: u32, wait_seconds: f64) -> Res<u8> {
    let limit = limit_of("--seconds", wait_seconds, true)?;
    let pid = i32::try_from(pid)
        .ok()
        .filter(|pid| *pid > 0)
        .ok_or_else(|| broken(format!("{pid}: not a process number")))?;
    let started = Instant::now();
    loop {
        let gone = unsafe { libc::kill(pid, 0) } != 0
            && std::io::Error::last_os_error().raw_os_error() != Some(libc::EPERM);
        if gone {
            return Ok(0);
        }
        if started.elapsed() >= limit {
            return Ok(TIME_OVER);
        }
        std::thread::sleep(TICK);
    }
}
