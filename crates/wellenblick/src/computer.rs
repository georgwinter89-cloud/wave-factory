//! This computer and the project's own settings, as the board and the settings page read and write them. The demo has an
//! invented one, and the tests use that: none of them may touch the real one.

use crate::settings::file;
use std::path::{Path, PathBuf};
use wave_factory::config::FILE;
use wave_factory::machine::{self, Change, Listed, Settings, State};
use wave_factory::{git, project};

pub const GB: u64 = 1 << 30;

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
    fn state(&self) -> State;
    fn defaults(&self) -> Defaults;
    /// What machine.toml says.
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
}

/// The computer this program runs on, and one project of it.
pub struct Here {
    /// The project's folder in the main checkout.
    pub root: PathBuf,
}

impl Here {
    fn config(&self) -> PathBuf {
        self.root.join(FILE)
    }
}

fn said<T>(r: wave_factory::fail::Res<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

impl Computer for Here {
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
        std::env::var_os("WAVE_FACTORY_AGENT").is_some_and(|a| !a.is_empty())
    }

    fn can_write(&self) -> bool {
        file::can_write(&self.config()) && Settings::file().is_ok_and(|f| file::can_write(&f))
    }

    fn check(&self, change: &Change) -> Result<(), String> {
        said(machine::check(change)).map(|_| ())
    }

    fn may_protect(&self, folder: &Path) -> Result<PathBuf, String> {
        let folder = folder
            .canonicalize()
            .map_err(|e| format!("{}: {e}", folder.display()))?;
        if !folder.is_dir() {
            return Err(format!("{} is no folder", folder.display()));
        }
        let top =
            git::top(&folder).map_err(|_| format!("{} is no git project", folder.display()))?;
        let root = said(project::main_checkout(&folder))?;
        if root != folder || top.canonicalize().unwrap_or(top) != folder {
            return Err(format!(
                "{} is not the project's main checkout: name {}",
                folder.display(),
                root.display()
            ));
        }
        Ok(folder)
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
        if self.config_text()?.as_deref() != Some(old) {
            return Err(format!("{FILE} was changed a moment ago"));
        }
        file::replace(&self.config(), new).map_err(|e| format!("cannot write {FILE}: {e}"))
    }
}
