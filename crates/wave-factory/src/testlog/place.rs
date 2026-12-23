//! Where a test program belongs: which wave, which agent, which commit.

use crate::config::Part;
use crate::desk;
use crate::fail::{OrBroken, Res, broken};
use crate::files;
use crate::git;
use crate::locks;
use crate::machine;
use crate::project::{Lane, lane_of};
use crate::steps::record;
use crate::steps::run::INSIDE;
use crate::wavefile::check::wave_name;
use std::path::{Path, PathBuf};

/// The wave that a command belongs to. A checker's throwaway copy has neither a lane nor a branch to tell it from.
const WAVE: &str = "WAVE_FACTORY_WAVE";

pub struct Place {
    /// Where the wave's records lie.
    pub folder: PathBuf,
    pub wave: String,
    /// Empty for a person.
    pub agent: String,
    /// Empty when git did not say it.
    pub commit: String,
    pub dirty: bool,
}

impl Place {
    /// Of a program that starts now; an agent may commit while it runs. None when it belongs to no wave.
    pub fn here() -> Res<Option<Place>> {
        let gate = std::env::var_os(INSIDE).map(PathBuf::from);
        let state = match &gate {
            Some(state) => Some(state.clone()),
            None => machine::state_folder()?,
        };
        let Some(state) = state else {
            return Ok(None);
        };
        let folder =
            std::env::current_dir().or_broken(|| "cannot read the current folder".into())?;
        // The commit is worth less than the record. A worktree nobody knows is not a clean one.
        let standing = git::standing(&folder).ok();
        let results = state.join("results");
        let gate = match gate {
            Some(_) => of_gate(&state.join("locks/gate.lock"), &results)?,
            None => None,
        };
        let (wave, agent) = match gate {
            Some(both) => both,
            None => {
                let branch = standing.as_ref().and_then(|s| s.branch.as_deref());
                let Some(wave) = wave(&folder, branch)? else {
                    return Ok(None);
                };
                (wave, desk::agent().unwrap_or_default())
            }
        };
        // It becomes a part of the path.
        wave_name(&wave).map_err(broken)?;
        files::make_private_folder(&state)?;
        Ok(Some(Place {
            folder: results.join(&wave).join("tests"),
            wave,
            agent,
            dirty: standing.as_ref().is_none_or(|s| s.dirty),
            commit: standing.and_then(|s| s.commit).unwrap_or_default(),
        }))
    }
}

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

/// The wave and the part of the gate that holds the lock; None when `reds rerun` does, which belongs to whoever called it.
/// `gate.rs` writes `gate <a|b|all> of wave <wave> in <folder>` there. Any other text is an error: a record without the gate
/// would pass for one of a person.
fn of_gate(lock: &Path, results: &Path) -> Res<Option<(String, String)>> {
    let who = locks::holder(lock).map(|h| h.who).unwrap_or_default();
    let words: Vec<&str> = who.split(' ').collect();
    let (part, wave) = match words[..] {
        ["gate", part, "of", "wave", wave, ..] => (part, wave),
        ["reds", "rerun", ..] => return Ok(None),
        _ => {
            return Err(broken(format!(
                "{} does not say which gate runs",
                lock.display()
            )));
        }
    };
    wave_name(wave).map_err(broken)?;
    let part = match part {
        "all" => open_part(&results.join(wave))?.map_or("all", Part::word),
        part => part,
    };
    Ok(Some((wave.into(), format!("gate {part}"))))
}

/// The part that runs now, when one call runs both: the newest record without an end. An older one is of a killed run.
fn open_part(wave: &Path) -> Res<Option<Part>> {
    let doing = || format!("cannot read {}", wave.display());
    let mut newest = None;
    for run in std::fs::read_dir(wave).or_broken(doing)? {
        let run = run.or_broken(doing)?;
        if !run.file_name().to_string_lossy().starts_with("gate-") {
            continue;
        }
        let Some(text) = files::text(&run.path().join("run.json"))? else {
            continue;
        };
        // The gate itself says it when one of its records cannot be read.
        if let Ok(record) = serde_json::from_str::<record::Record>(&text)
            && record.end.is_none()
        {
            newest = newest.max(Some((record.start, record.part)));
        }
    }
    Ok(newest.map(|(_, part)| part))
}
