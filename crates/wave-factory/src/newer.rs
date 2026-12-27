//! `check-update`: whether there is a newer version than this one. It installs nothing, writes no file and remembers nothing.
//! It never fails for want of an answer, because the desk calls it before each plan, and no plan waits for a newer version.

mod ask;

use crate::desk;
use crate::fail::{Fail, Res, broken};
use crate::out;
use crate::release::Version;

/// Where the versions are published: the same place that `doctor` installs from.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const VERSION: &str = env!("CARGO_PKG_VERSION");

const SWITCH: &str = "WAVE_FACTORY_UPDATE_CHECK";

pub fn check_update() -> Res<u8> {
    // Else every agent of every wave could ask.
    desk::not_an_agent("wave-factory check-update")?;
    if is_off()? {
        out::say(format!(
            "{SWITCH}=off: nobody was asked whether there is a newer version"
        ));
        return Ok(0);
    }
    out::say(match newest() {
        Err(stop @ Fail::Stopped { .. }) => return Err(stop),
        Err(why) => format!("it could not be found out whether there is a newer version: {why}"),
        Ok((own, newest)) if newest > own => is_newer(&newest),
        Ok((_, newest)) => {
            format!("there is no newer version: you have {VERSION}, the newest one is {newest}")
        }
    });
    Ok(0)
}

fn is_off() -> Res<bool> {
    match std::env::var_os(SWITCH) {
        None => Ok(false),
        Some(value) if value.is_empty() => Ok(false),
        Some(value) if value == "off" => Ok(true),
        Some(value) => Err(broken(format!(
            "{SWITCH} is {value:?}: only `{SWITCH}=off` is known, which turns the look for newer versions off; unset it to \
             turn it on"
        ))),
    }
}

/// This version and the newest one that is published.
fn newest() -> Res<(Version, Version)> {
    let own = VERSION.parse().map_err(|e: String| broken(e))?;
    let newest = ask::newest(ask::question(REPOSITORY), ask::LIMIT)?;
    Ok((own, newest))
}

/// The way to update is the one of README.md, "Update and remove"; plugin/tests/files.mjs holds the two together.
fn is_newer(newest: &Version) -> String {
    format!(
        "Wave Factory {newest} is there, you have {VERSION}\n\
         what is new: {REPOSITORY}/releases/tag/v{newest}\n\
         to update, when no wave runs in any of your projects, first the plugin, in a terminal:\n\
         \x20 claude plugin marketplace update wave-factory\n\
         \x20 claude plugin update wave-factory@wave-factory\n\
         then start Claude Code again in your project and type /wave-factory:setup, which installs the two programs that fit it"
    )
}
