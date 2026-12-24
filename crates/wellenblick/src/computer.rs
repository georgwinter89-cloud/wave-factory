//! This computer with the project's own settings and notes, as the board, the settings page and the switches read and write
//! them. The demo has an invented one, and the tests use that: none of them may touch the real one.

use crate::notes::{Looked, Note, Places, Stage, Unwritten};
use crate::project::Project;
use crate::settings::file;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wave_factory::config::FILE;
use wave_factory::machine::{self, Change, Listed, Settings, State};
use wave_factory::wavefile::WaveFile;
use wave_factory::{GB, files};

/// What holds where machine.toml names no value.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Defaults {
    pub memory_gb: Option<u64>,
    /// The number of cores.
    pub slots: usize,
    pub reserve_gb: u64,
}

/// Every error is a sentence for the owner.
pub trait Computer: Send + Sync {
    /// The same computer for a project whose folders changed; none when it knows nothing of them.
    fn of(&self, _: &Project) -> Option<Arc<dyn Computer>> {
        None
    }
    fn state(&self) -> State;
    fn defaults(&self) -> Defaults;
    /// What machine.toml says.
    /// The cargo jobs of an agent where the project names no number.
    fn automatic_jobs(&self) -> usize {
        wave_factory::config::automatic_jobs()
    }
    fn settings(&self) -> Result<Settings, String>;
    fn projects(&self) -> Result<Vec<Listed>, String>;
    /// The text of machine.toml, None without one.
    fn machine_text(&self) -> Result<Option<String>, String>;
    /// The text of the project's wave-factory.toml, None without one.
    fn config_text(&self) -> Result<Option<String>, String>;
    /// Whether an agent started this program: then it changes nothing.
    fn is_an_agents(&self) -> bool;
    /// Whether both files can be written, as far as that can be told without writing.
    fn can_write(&self) -> bool;
    /// What would be wrong with a change; nothing is written.
    fn check(&self, change: &Change) -> Result<(), String>;
    /// Whether the folder is a project that can be protected; gives it back without links, as the list has it.
    fn may_protect(&self, folder: &Path) -> Result<PathBuf, String>;
    fn set(&self, change: &Change) -> Result<Vec<String>, String>;
    fn protect(&self, folder: &Path) -> Result<Vec<String>, String>;
    fn unprotect(&self, folder: &Path) -> Result<Vec<String>, String>;
    /// Replaces wave-factory.toml, but only when it still says `old`.
    fn write_config(&self, old: &str, new: &str) -> Result<(), String>;
    /// What one of the project's notes says, None without one.
    fn note(&self, note: &Note) -> Result<Option<String>, String>;
    /// The same in the last commit. None as well when nobody can say it.
    fn committed(&self, note: &Note) -> Option<String>;
    /// The names of the wave files, the newest first, with how far each wave has come.
    fn waves(&self) -> Result<Vec<(String, Stage)>, String>;
    /// What `wave-factory plan` would say to a wave.
    fn look(&self, wave: &WaveFile) -> Looked;
    /// Some letters that stay the same as long as an answer about the notes does. None when nobody can tell.
    fn stamp(&self) -> Option<String> {
        None
    }
    /// Whether this note is there and can be replaced, as far as that can be told without writing.
    fn can_write_note(&self, note: &Note) -> bool;
    /// Replaces a note, but only when it still says `old`.
    fn write_note(&self, note: &Note, old: &str, new: &str) -> Result<(), Unwritten>;
}

/// The computer this program runs on, and one project of it.
pub struct Here {
    pub places: Places,
}

impl Here {
    fn config(&self) -> PathBuf {
        self.places.root.join(FILE)
    }
}

fn said<T>(r: wave_factory::fail::Res<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

impl Computer for Here {
    fn of(&self, project: &Project) -> Option<Arc<dyn Computer>> {
        let places = Places::of(project);
        Some(Arc::new(Here { places }))
    }

    fn state(&self) -> State {
        machine::state()
    }

    fn defaults(&self) -> Defaults {
        let d = Settings::default();
        Defaults {
            memory_gb: d.limit().map(|bytes| bytes / GB),
            slots: d.slot_count(),
            reserve_gb: d.reserve().div_ceil(GB),
        }
    }

    fn settings(&self) -> Result<Settings, String> {
        said(Settings::load())
    }

    fn projects(&self) -> Result<Vec<Listed>, String> {
        said(machine::projects())
    }

    fn machine_text(&self) -> Result<Option<String>, String> {
        file::text(&said(Settings::file())?)
    }

    fn config_text(&self) -> Result<Option<String>, String> {
        file::text(&self.config())
    }

    fn is_an_agents(&self) -> bool {
        wave_factory::agent().is_some()
    }

    fn can_write(&self) -> bool {
        file::can_write(&self.config()) && Settings::file().is_ok_and(|f| file::can_write(&f))
    }

    fn check(&self, change: &Change) -> Result<(), String> {
        said(machine::check(change)).map(|_| ())
    }

    fn may_protect(&self, folder: &Path) -> Result<PathBuf, String> {
        said(machine::may_protect(folder))
    }

    fn set(&self, change: &Change) -> Result<Vec<String>, String> {
        said(machine::set(change))
    }

    fn protect(&self, folder: &Path) -> Result<Vec<String>, String> {
        said(machine::protect(folder))
    }

    fn unprotect(&self, folder: &Path) -> Result<Vec<String>, String> {
        said(machine::unprotect(folder))
    }

    fn write_config(&self, old: &str, new: &str) -> Result<(), String> {
        // A link stays one: the file behind it changes.
        let is_done = file::replace(&files::real(&self.config()), old, new)?;
        let changed = || format!("{FILE} was changed a moment ago");
        is_done.then_some(()).ok_or_else(changed)
    }

    fn note(&self, note: &Note) -> Result<Option<String>, String> {
        self.places.text(note)
    }

    fn committed(&self, note: &Note) -> Option<String> {
        self.places.committed(note)
    }

    fn waves(&self) -> Result<Vec<(String, Stage)>, String> {
        self.places.waves()
    }

    fn look(&self, wave: &WaveFile) -> Looked {
        self.places.look(wave)
    }

    fn stamp(&self) -> Option<String> {
        self.places.stamp()
    }

    fn can_write_note(&self, note: &Note) -> bool {
        self.places.can_write(note)
    }

    fn write_note(&self, note: &Note, old: &str, new: &str) -> Result<(), Unwritten> {
        self.places.write(note, old, new)
    }
}
