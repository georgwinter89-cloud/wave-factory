//! Which wave a workflow's run is. The desk's call that started it says so, in a transcript that can be large, and git has to
//! say where the project keeps its state. So that is asked once for each run, and the answer lies in the state folder of all
//! projects: the hook has nothing but the run's id to find it by.

use super::record::Exchange;
use crate::clock;
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::project::{Project, state_root};
use crate::transcripts::json::text;
use crate::transcripts::launch::{self, Launches};
use crate::wavefile::args::Args;
use crate::wavefile::check::wave_name;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A run that is no wave, or whose start is not in the transcript yet, is looked at again after so many milliseconds.
const AGAIN: u64 = 60_000;

/// What is remembered of a run.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Known {
    /// The folder of the results of all waves of its project, and the wave.
    Wave { results: PathBuf, wave: String },
    /// Nothing was found at this time, in unix milliseconds.
    Nothing { looked: u64 },
}

/// The messages of the wave that this run is; None when it is none.
pub fn exchange(session_file: &Path, run: &str) -> Res<Option<Exchange>> {
    let folder = state_root()?.join("talk-runs");
    let file = folder.join(format!("{run}.json"));
    let known = files::text(&file)?.and_then(|text| serde_json::from_str(&text).ok());
    let known = match known {
        Some(Known::Nothing { looked }) if clock::now_ms().abs_diff(looked) >= AGAIN => None,
        known => known,
    };
    let known = match known {
        Some(known) => known,
        None => {
            // Why it is none is nobody's concern here: most often it is a workflow of somebody else.
            let known = look(session_file, run).unwrap_or(Known::Nothing {
                looked: clock::now_ms(),
            });
            files::make_private_folder(&folder)?;
            let text = serde_json::to_string(&known).or_broken(|| "a path is no text".into())?;
            files::replace_as(&file, &text, 0o600)?;
            known
        }
    };
    Ok(match known {
        Known::Wave { results, wave } => Some(Exchange::of(&results, &wave)),
        Known::Nothing { .. } => None,
    })
}

/// The wave as the desk's call names it, when that project has planned it.
fn look(session_file: &Path, run: &str) -> Option<Known> {
    let launch = Launches::default().find(session_file, run);
    let args = launch::args_of(None, launch.as_ref())?;
    let wave = text(&args, "wave");
    wave_name(wave).ok()?;
    let root = Path::new(args.pointer("/project/root").and_then(Value::as_str)?);
    if !root.is_absolute() {
        return None;
    }
    let results = Project::find(root).ok()?.results();
    Args::stored(&results, wave).ok()??;
    Some(Known::Wave {
        results,
        wave: wave.into(),
    })
}
