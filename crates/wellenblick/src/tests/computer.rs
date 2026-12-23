//! The demo's computer with trouble on it.

use crate::computer::{Computer, Defaults};
use crate::demo::Invented;
use std::path::Path;
use std::sync::Mutex;
use wave_factory::machine::{Change, Listed, Settings, State};

/// What goes wrong on the computer of a test.
#[derive(Default)]
pub struct Trouble {
    pub agent: bool,
    pub locked: bool,
    pub broken: bool,
    pub no_set: bool,
    /// The values are written, but the builds that run keep the old ones.
    pub half_set: bool,
    pub no_config: bool,
}

/// The demo's computer with trouble; it counts what is written.
pub struct Test {
    rest: Invented,
    trouble: Trouble,
    pub written: Mutex<Vec<&'static str>>,
}

impl Test {
    pub fn new(root: &Path, config: &str, trouble: Trouble) -> Test {
        Test {
            rest: Invented::new(root, config),
            trouble,
            written: Mutex::default(),
        }
    }

    fn wrote(&self, what: &'static str) {
        self.written.lock().unwrap().push(what);
    }

    pub fn files(&self) -> (Option<String>, Option<String>) {
        (self.machine_text(), self.config_text())
    }
}

impl Computer for Test {
    fn state(&self) -> State {
        self.rest.state()
    }
    fn cores(&self) -> usize {
        self.rest.cores()
    }
    fn defaults(&self) -> Defaults {
        self.rest.defaults()
    }
    fn settings(&self) -> Result<Settings, String> {
        if self.trouble.broken {
            return Err("machine.toml: broken".into());
        }
        self.rest.settings()
    }
    fn projects(&self) -> Result<Vec<Listed>, String> {
        self.rest.projects()
    }
    fn machine_text(&self) -> Option<String> {
        self.rest.machine_text()
    }
    fn config_text(&self) -> Option<String> {
        self.rest.config_text()
    }
    fn is_an_agents(&self) -> bool {
        self.trouble.agent
    }
    fn can_write(&self) -> bool {
        !self.trouble.locked
    }
    fn check(&self, change: &Change) -> Result<(), String> {
        self.rest.check(change)
    }
    fn may_protect(&self, folder: &Path) -> Result<(), String> {
        if folder.ends_with("no-project") {
            return Err(format!("{} is no git project", folder.display()));
        }
        self.rest.may_protect(folder)
    }
    fn set(&self, change: &Change) -> Result<Vec<String>, String> {
        if self.trouble.no_set {
            return Err("the disk is full".into());
        }
        self.wrote("machine");
        let done = self.rest.set(change);
        if self.trouble.half_set {
            return Err("the builds that run keep the old limit".into());
        }
        done
    }
    fn protect(&self, folder: &Path) -> Result<Vec<String>, String> {
        self.wrote("protect");
        self.rest.protect(folder)?;
        Ok(vec!["Builds of it share the memory now.".into()])
    }
    fn unprotect(&self, folder: &Path) -> Result<Vec<String>, String> {
        self.wrote("unprotect");
        self.rest.unprotect(folder)
    }
    fn write_config(&self, old: &str, new: &str) -> Result<(), String> {
        if self.trouble.no_config {
            return Err("cannot write wave-factory.toml".into());
        }
        self.wrote("config");
        self.rest.write_config(old, new)
    }
}
