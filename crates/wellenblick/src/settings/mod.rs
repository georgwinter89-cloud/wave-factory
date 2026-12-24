//! The settings page: what holds on this computer and in this project, and the owner's changes to it. Beside the
//! switches of `notes` this is the only part of the program that writes.

pub mod config;
pub mod edit;
pub mod file;
mod save;

pub use save::{Refusal, Wrong, save};

use crate::computer::{Computer, Defaults};
use crate::redact::Redactor;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use wave_factory::machine::Listed;

/// Everything the page's settings are about.
pub struct Desk<'a> {
    pub computer: &'a dyn Computer,
    pub red: &'a Redactor,
    /// The project's name.
    pub name: &'a str,
    pub home: &'a Path,
}

#[derive(Serialize)]
pub struct Answer {
    machine: MachineSettings,
    project: ProjectSettings,
    seen: Seen,
    writable: bool,
    why_not: Option<&'static str>,
}

#[derive(Serialize)]
struct MachineSettings {
    /// What machine.toml says; 0 and nothing stand for the defaults.
    values: Values,
    defaults: Defaults,
    cores: usize,
    total: Option<u64>,
    projects: Vec<ProjectInfo>,
}

#[derive(Serialize)]
struct Values {
    memory_gb: u64,
    slots: usize,
    reserve_gb: Option<u64>,
}

#[derive(Serialize)]
struct ProjectInfo {
    name: String,
    path: String,
    protected: bool,
    building_outside: bool,
    used: Option<u64>,
    slots: usize,
}

#[derive(Serialize)]
struct ProjectSettings {
    name: String,
    values: Map<String, Value>,
    /// The keys that only a hand in the file can change.
    locked: Vec<&'static str>,
}

/// What both files said when the page read them.
#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Seen {
    machine: String,
    project: String,
}

/// Some letters that stand for exactly this content.
pub fn mark(content: impl Hash) -> String {
    let mut h = DefaultHasher::new();
    content.hash(&mut h);
    format!("{:016x}", h.finish())
}

impl Desk<'_> {
    fn seen(&self) -> Seen {
        Seen {
            machine: mark(self.computer.machine_text()),
            project: mark(self.computer.config_text()),
        }
    }

    /// Why nothing can be changed here, as a word of the page. `listed` is what the computer says of its projects: that needs
    /// machine.toml too, so its error stands for every file of the computer that is broken.
    fn why_not(&self, listed: &Result<Vec<Listed>, String>) -> Option<&'static str> {
        let c = self.computer;
        if c.is_an_agents() {
            Some("settings.agent")
        } else if !c.can_write() || c.config_text().is_err() {
            Some("settings.file")
        } else if listed.is_err() {
            Some("settings.broken")
        } else {
            None
        }
    }

    /// How the page names a folder of this computer.
    fn shown(&self, path: &Path) -> String {
        let short = match path.strip_prefix(self.home) {
            Ok(inside) if inside.as_os_str().is_empty() => "~".into(),
            Ok(inside) => format!("~/{}", inside.display()),
            Err(_) => path.display().to_string(),
        };
        self.red.redact(&short)
    }

    /// The project that the page names by this path, among those with or without protection. Two whose names are hidden can
    /// look the same: then nobody can say which one is meant.
    fn listed_as<'a>(
        &self,
        listed: &'a [Listed],
        path: &str,
        protected: bool,
    ) -> Result<Option<&'a Listed>, String> {
        let is_it = |p: &&Listed| p.protected == protected && self.shown(&p.path) == path;
        let mut all = listed.iter().filter(is_it);
        let first = all.next();
        if all.next().is_some() {
            let word = if protected { "unprotect" } else { "protect" };
            return Err(format!(
                "several projects look like this here, because their names are hidden: use `wave-factory machine {word} <folder>`"
            ));
        }
        Ok(first)
    }

    /// The folder that the owner typed.
    fn typed(&self, path: &str) -> Option<PathBuf> {
        let full = match path.strip_prefix("~/") {
            Some(inside) => self.home.join(inside),
            None => path.into(),
        };
        full.is_absolute().then_some(full)
    }

    pub fn answer(&self) -> Answer {
        let c = self.computer;
        // Read first: what changes from here on is noticed when the page comes back with these.
        let seen = self.seen();
        let listed = c.projects();
        // Of a file that cannot be read, `why_not` tells here and below; until then the defaults are shown.
        let why_not = self.why_not(&listed);
        let listed = listed.unwrap_or_default();
        let config = c.config_text().unwrap_or_default();
        let (values, locked) = config::shown(self.red, config.as_deref());
        let settings = c.settings().unwrap_or_default();
        let state = c.state();
        // A share has only a name. Where two projects or two shares have the same one, nobody can say whose it is.
        let used = |name: &str| {
            let mut shares = state.shares.iter().filter(|s| s.name == name);
            let share = shares.next().filter(|_| shares.next().is_none())?;
            let is_one = listed.iter().filter(|p| p.name == name).count() == 1;
            is_one.then_some(share.bytes)
        };
        let info = |p: &Listed| ProjectInfo {
            used: used(&p.name),
            slots: state
                .holding
                .iter()
                .filter(|w| w.project.as_ref().is_some_and(|o| o.root == p.path))
                .count(),
            path: self.shown(&p.path),
            name: self.red.line(&p.name, 60),
            protected: p.protected,
            building_outside: p.building_outside,
        };
        let defaults = c.defaults();
        Answer {
            machine: MachineSettings {
                values: Values {
                    memory_gb: settings.memory_gb,
                    slots: settings.slots,
                    reserve_gb: settings.reserve_gb,
                },
                cores: defaults.slots,
                defaults,
                total: state.total,
                projects: listed.iter().map(info).collect(),
            },
            project: ProjectSettings {
                name: self.red.line(self.name, 60),
                values,
                locked,
            },
            seen,
            writable: why_not.is_none(),
            why_not,
        }
    }
}
