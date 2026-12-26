//! Where a test program belongs: which wave, which agent, which commit.

use crate::desk;
use crate::fail::{OrBroken, Res, broken};
use crate::files;
use crate::git;
use crate::machine::{self, forget, note_once};
use crate::project::{Lane, lane_of};
use crate::steps::run::{INSIDE, PART, WAVE};
use crate::wavefile::check::wave_name;
use std::path::{Path, PathBuf};

/// When the command of Claude Code that this program belongs to was started, in unix milliseconds. `wave-factory shell` sets it anew
/// for each command, and whatever the command starts inherits it.
pub const COMMAND: &str = "WAVE_FACTORY_COMMAND";

/// The key of the note that it holds no time.
const NOTE: &str = "command";

pub struct Place {
    /// Where the wave's records lie.
    pub folder: PathBuf,
    pub wave: String,
    /// Empty for a person.
    pub agent: String,
    /// What [`COMMAND`] says; None when nobody set it.
    pub command: Option<u64>,
    /// Empty when git did not say it.
    pub commit: String,
    pub dirty: bool,
}

impl Place {
    /// Of a program that starts now; an agent may commit while it runs. None when it belongs to no wave.
    pub fn here() -> Res<Option<Place>> {
        let folder =
            std::env::current_dir().or_broken(|| "cannot read the current folder".into())?;
        let state = match std::env::var_os(INSIDE) {
            Some(state) => PathBuf::from(state),
            None => match machine::state_folder(&folder)? {
                Some(state) => state,
                None => return Ok(None),
            },
        };
        // The commit is worth less than the record. A worktree nobody knows is not a clean one.
        let standing = git::standing(&folder).ok();
        let branch = standing.as_ref().and_then(|s| s.branch.as_deref());
        let Some(wave) = wave(&folder, branch)? else {
            return Ok(None);
        };
        // It becomes a part of the path.
        wave_name(&wave).map_err(broken)?;
        files::make_private_folder(&state)?;
        Ok(Some(Place {
            folder: state.join("results").join(&wave).join("tests"),
            wave,
            agent: agent(),
            command: command(),
            dirty: standing.as_ref().is_none_or(|s| s.dirty),
            commit: standing.and_then(|s| s.commit).unwrap_or_default(),
        }))
    }
}

/// The gate's part before the agent that started the gate. `reds rerun` names no part: it belongs to whoever called it.
fn agent() -> String {
    let part = std::env::var(PART).ok().filter(|part| !part.is_empty());
    part.map(|part| format!("gate {part}"))
        .or_else(desk::agent)
        .unwrap_or_default()
}

/// Anybody can set the variable. One that holds no time costs the record this field alone.
fn command() -> Option<u64> {
    let text = std::env::var_os(COMMAND).filter(|text| !text.is_empty())?;
    // Whoever reads the record takes its times as signed numbers.
    let time = text.to_str().and_then(|text| text.parse::<u64>().ok());
    let time = time.filter(|time| i64::try_from(*time).is_ok());
    match time {
        Some(_) => forget(NOTE),
        None => note_once(
            NOTE,
            &format!(
                "{COMMAND} holds no time: the records of tests do not say which command they belong to"
            ),
        ),
    }
    time
}

/// The variable comes first: a checker's throwaway copy has neither a lane nor a branch to tell the wave from.
fn wave(folder: &Path, branch: Option<&str>) -> Res<Option<String>> {
    if let Some(wave) = std::env::var(WAVE).ok().filter(|wave| !wave.is_empty()) {
        return Ok(Some(wave));
    }
    let lane = match Lane::of(&git::top(folder)?)? {
        Some(lane) => Some(lane),
        None => branch.and_then(lane_of),
    };
    Ok(lane.map(|lane| lane.wave))
}
