//! The notes of a real project: files of its main checkout, its last commit, and what `wave-factory` says of its waves.

use super::{Looked, Note, Places, Stage, Unwritten, WAVES};
use crate::changes;
use crate::documents;
use crate::project::plain_name;
use crate::settings::file;
use std::cmp::Reverse;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use wave_factory::config::{Config, FILE};
use wave_factory::git;
use wave_factory::project::Project;
use wave_factory::wavefile::{self, WaveFile};

impl Places {
    /// The file behind a note, without links; None when there is none.
    fn file(&self, note: &Note) -> Result<Option<PathBuf>, String> {
        documents::real(&self.root, &note.path())
    }

    pub fn text(&self, note: &Note) -> Result<Option<String>, String> {
        match self.file(note)? {
            Some(real) => file::text(&real),
            None => Ok(None),
        }
    }

    /// The text that the last commit has. None when it has no such file, and when there is no commit to ask.
    pub fn committed(&self, note: &Note) -> Option<String> {
        // Of a link git has only where it leads, so the file behind it is asked for.
        let path = match self.file(note).ok()? {
            Some(real) => {
                let checkout = self.checkout.canonicalize().ok()?;
                real.strip_prefix(checkout).ok()?.to_path_buf()
            }
            None => format!("{}{}", self.inside, note.path()).into(),
        };
        let blob = changes::blob(&self.checkout, "HEAD", path.as_os_str(), file::MOST + 1)?;
        let is_whole = blob.bytes.len() <= file::MOST;
        String::from_utf8(blob.bytes).ok().filter(|_| is_whole)
    }

    pub fn can_write(&self, note: &Note) -> bool {
        matches!(self.file(note), Ok(Some(real)) if file::can_write(&real))
    }

    /// Replaces a note, but only when it still says `old`. A link stays one, and the file behind it keeps its mode.
    pub fn write(&self, note: &Note, old: &str, new: &str) -> Result<(), Unwritten> {
        let real = self.file(note).map_err(Unwritten::Failed)?;
        let real = real.ok_or(Unwritten::Changed)?;
        let is_done = file::replace(&real, old, new).map_err(Unwritten::Failed)?;
        is_done.then_some(()).ok_or(Unwritten::Changed)
    }

    /// The project as `wave-factory` knows it. Looking it up there would write down that it was seen.
    fn project(&self) -> Result<Project, String> {
        let text = file::text(&self.root.join(FILE))?;
        let text = text.ok_or_else(|| format!("there is no {FILE}"))?;
        Ok(Project {
            here: self.root.clone(),
            root: self.root.clone(),
            config: Config::parse(&text).map_err(|e| format!("{FILE}: {e}"))?,
            main_config: None,
            state: self.state.clone(),
            lane: None,
        })
    }

    /// The names of the wave files, the newest first, with how far each wave has come.
    pub fn waves(&self) -> Result<Vec<(String, Stage)>, String> {
        let names = self.wave_names()?;
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let p = self.project()?;
        let merged = git::merged_waves(&p.root, &p.config.project.main);
        let merged = merged.map_err(|e| e.to_string())?;
        // Asked for all merged ones at once: only a few others are left, and each of them costs git several calls.
        let stage = |name: &str| -> Result<Stage, String> {
            if merged.iter().any(|m| m == name) {
                return Ok(Stage::Merged);
            }
            let text = self.text(&Note::Wave(name.into())).ok().flatten();
            let wave = text.and_then(|text| WaveFile::parse(&text).ok());
            let wave = wave.map_or(name.to_string(), |wave| wave.wave);
            if merged.contains(&wave) {
                return Ok(Stage::Merged);
            }
            let used = wavefile::used(&p, &wave).map_err(|e| e.to_string())?;
            Ok(used.map_or(Stage::New, |_| Stage::Begun))
        };
        let all = names.into_iter().map(|name| Ok((stage(&name)?, name)));
        all.map(|one| one.map(|(stage, name)| (name, stage)))
            .collect()
    }

    fn wave_names(&self) -> Result<Vec<String>, String> {
        let folder = match fs::read_dir(self.root.join(WAVES)) {
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                return Ok(Vec::new());
            }
            folder => folder.map_err(|e| format!("cannot read it: {e}"))?,
        };
        let names = folder.flatten().filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let name = name.strip_suffix(".json")?;
            plain_name(name).then(|| name.to_string())
        });
        let mut names: Vec<String> = names.collect();
        // `10-x` comes after `9-x`, however many digits a project writes.
        names.sort_by_cached_key(|name| Reverse((number(name), name.clone())));
        Ok(names)
    }

    pub fn look(&self, wave: &WaveFile) -> Looked {
        let p = match self.project() {
            Ok(p) => p,
            Err(why) => {
                return Looked {
                    size: wave.size.unwrap_or_default(),
                    problems: vec![why],
                    ..Looked::default()
                };
            }
        };
        let own = p.config.wave.size;
        let lenses = p.config.lens.len();
        match wavefile::look(&p, wave) {
            Ok(look) => Looked {
                size: look.size,
                own,
                lenses,
                blocked_by: look.open.into_iter().map(|open| open.id).collect(),
                problems: look.problems,
            },
            Err(e) => Looked {
                size: wave.size.unwrap_or(own),
                own,
                lenses,
                blocked_by: Vec::new(),
                problems: vec![e.to_string()],
            },
        }
    }
}

/// The number that a wave's name begins with.
fn number(name: &str) -> Option<u64> {
    let digits = name.find(|c: char| !c.is_ascii_digit());
    name[..digits.unwrap_or(name.len())].parse().ok()
}
