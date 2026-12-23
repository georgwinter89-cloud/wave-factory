//! One call to the user's systemd.

use crate::fail::{Fail, broken};
use std::io::{self, Read};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long the user's systemd may take for one answer, and to move this process. Usually it is milliseconds.
pub const PATIENCE: Duration = Duration::from_secs(2);

/// Why systemd did not do something.
pub enum No {
    Refused(String),
    Silent(&'static str),
}

impl From<No> for Fail {
    fn from(no: No) -> Fail {
        match no {
            No::Refused(why) => broken(why),
            No::Silent(why) => broken(why),
        }
    }
}

/// Calls the user's systemd by `busctl`, which belongs to it. Its own time limit does not count while it connects, so it is
/// stopped from here.
pub fn ask(method: &str, args: &[&str]) -> Result<(), No> {
    let manager = "org.freedesktop.systemd1";
    let failed =
        |e: io::Error| No::Refused(format!("cannot run busctl, which belongs to systemd: {e}"));
    let asked = Instant::now();
    let mut busctl = Command::new("busctl")
        .args(["--user", "--quiet", "call", manager])
        .args(["/org/freedesktop/systemd1", &format!("{manager}.Manager")])
        .arg(method)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    let status = loop {
        if let Some(status) = busctl.try_wait().map_err(failed)? {
            break status;
        }
        if asked.elapsed() > PATIENCE {
            busctl.kill().map_err(failed)?;
            busctl.wait().map_err(failed)?;
            return Err(No::Silent("systemd does not answer"));
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    if status.success() {
        return Ok(());
    }
    let mut said = Vec::new();
    // A line or two, which the pipe held until now.
    let words = busctl.stderr.take().expect("it is piped");
    words.take(4096).read_to_end(&mut said).map_err(failed)?;
    let said = String::from_utf8_lossy(&said);
    let said = said.lines().next().unwrap_or("it gave no reason").trim();
    Err(No::Refused(format!("systemd did not do {method}: {said}")))
}
