//! `device`: test devices that several lanes share, one user at a time.

use crate::config::Device;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::locks::{self, Lock};
use crate::out;
use crate::project::Project;
use crate::signals;
use crate::supervise::{self, Output, Stop};
use std::io::IsTerminal;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Set for the command that holds a device, with the device's name.
const HELD: &str = "WAVE_FACTORY_DEVICE";

pub struct Hold<'a> {
    pub device: &'a str,
    pub who: &'a str,
    pub minutes: f64,
    pub command: &'a [String],
}

pub fn hold(p: &Project, hold: &Hold) -> Res<u8> {
    let device = find(p, hold.device)?;
    if let Some(held) = std::env::var_os(HELD).filter(|v| !v.is_empty()) {
        return Err(broken(format!(
            "this already runs inside a hold of {}: a hold inside a hold can wait for itself for ever",
            held.to_string_lossy()
        )));
    }
    let who = hold.who.trim();
    if who.is_empty() {
        return Err(broken(
            "--who is empty: say which lane or person uses the device",
        ));
    }
    let limit = Duration::try_from_secs_f64(hold.minutes * 60.0)
        .ok()
        .filter(|d| !d.is_zero())
        .ok_or_else(|| broken(format!("--minutes {}: want a number above 0", hold.minutes)))?;
    let (program, arguments) = hold
        .command
        .split_first()
        .ok_or_else(|| broken("no command after --"))?;

    p.make_state()?;
    let lock = Lock::take(
        &p.device_lock(&device.name),
        &format!("the device {}", device.name),
        who,
    )?;
    signals::watch();
    let mut command = Command::new(program);
    command.args(arguments).env(HELD, &device.name);
    // The command is a background group; reading the terminal would stop it for ever.
    if std::io::stdin().is_terminal() {
        command.stdin(Stdio::null());
    }
    let ended = supervise::run(command, Some(&lock), Some(limit), Output::Inherit)
        .or_broken(|| format!("cannot run {program}"))?;
    if let Some(left) = ended.left {
        out::note(format!("{program}: {left}"));
    }
    match ended.stopped {
        Some(Stop::Deadline) => Err(refused(format!(
            "{} minutes are over: {program} was stopped here, and the lock of {} is free. What it started on the device \
             itself may still run there: look before the next one uses it",
            hold.minutes, device.name
        ))),
        Some(Stop::Signal(signal)) => Ok(128 + signal as u8),
        None => Ok(u8::try_from(ended.exit).unwrap_or(1)),
    }
}

/// One line per device: free, or who has it since when.
pub fn status(p: &Project) -> Res<u8> {
    if p.config.device.is_empty() {
        out::say("wave-factory.toml has no [[device]]");
    }
    for device in &p.config.device {
        let path = p.device_lock(&device.name);
        let state = if locks::is_held(&path)? {
            format!("held by {}", locks::describe(&path))
        } else {
            "free".into()
        };
        let note = if device.note.is_empty() {
            String::new()
        } else {
            format!(" ({})", device.note)
        };
        out::plain(format!("{}: {state}{note}", device.name));
    }
    Ok(0)
}

fn find<'a>(p: &'a Project, name: &str) -> Res<&'a Device> {
    p.config
        .device
        .iter()
        .find(|d| d.name == name)
        .ok_or_else(|| {
            broken(format!(
                "wave-factory.toml has no device {name:?}; its devices: {}",
                out::known(p.config.device.iter().map(|d| d.name.as_str()))
            ))
        })
}
