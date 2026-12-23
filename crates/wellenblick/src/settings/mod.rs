//! The settings page: what holds on this computer and in this project, and the owner's changes to it. This is the only
//! part of the program that writes.

pub mod config;
pub mod edit;
pub mod file;
mod save;

pub use save::{Refusal, save};

use crate::computer::{Computer, Defaults};
use crate::redact::Redactor;
use serde::Serialize;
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
#[derive(Serialize, PartialEq)]
struct Seen {
    machine: String,
    project: String,
}

fn mark(text: Option<&str>) -> String {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    format!("{:016x}", h.finish())
}

impl Desk<'_> {
    fn seen(&self) -> Seen {
        Seen {
            machine: mark(self.computer.machine_text().as_deref()),
            project: mark(self.computer.config_text().as_deref()),
        }
    }

    /// Why nothing can be changed here, as a word of the page.
    fn why_not(&self) -> Option<&'static str> {
        let c = self.computer;
        if c.is_an_agents() {
            Some("settings.agent")
        } else if !c.can_write() {
            Some("settings.file")
        } else if c.settings().is_err() {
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

    /// The folder that a path of the page means: one the page was given, or one that the owner typed.
    fn meant(&self, listed: &[Listed], path: &str) -> Option<PathBuf> {
        if let Some(p) = listed.iter().find(|p| self.shown(&p.path) == path) {
            return Some(p.path.clone());
        }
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
        let (values, locked) = config::shown(self.red, c.config_text().as_deref());
        // A file that cannot be read counts as the defaults, as it does for every build; `why_not` tells of it.
        let settings = c.settings().unwrap_or_default();
        let state = c.state();
        let info = |p: Listed| ProjectInfo {
            used: state
                .shares
                .iter()
                .find(|s| s.name == p.name)
                .map(|s| s.bytes),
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
        let why_not = self.why_not();
        Answer {
            machine: MachineSettings {
                values: Values {
                    memory_gb: settings.memory_gb,
                    slots: settings.slots,
                    reserve_gb: settings.reserve_gb,
                },
                defaults: c.defaults(),
                cores: c.cores(),
                total: state.total,
                projects: c
                    .projects()
                    .unwrap_or_default()
                    .into_iter()
                    .map(info)
                    .collect(),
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
