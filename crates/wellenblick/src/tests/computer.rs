//! The demo's computer with trouble on it.

use crate::computer::{Computer, Defaults};
use crate::demo::Invented;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wave_factory::machine::{Change, Listed, Settings, State};

/// What goes wrong on the computer of a test.
#[derive(Default)]
pub struct Trouble {
    pub agent: bool,
    pub locked: bool,
    pub broken: bool,
    /// machine.toml is fine, but the list of known projects is none.
    pub no_list: bool,
    /// wave-factory.toml is there and cannot be read.
    pub no_text: bool,
    pub no_set: bool,
    /// The values are written, but the builds that run keep the old ones.
    pub half_set: bool,
    pub no_config: bool,
}

/// The demo's computer with trouble; it counts what is written.
pub struct Test {
    rest: Invented,
    trouble: Trouble,
    /// What it says of itself instead of the demo's.
    state: Option<Arc<Mutex<State>>>,
    pub written: Mutex<Vec<&'static str>>,
}

impl Test {
    pub fn new(root: &Path, config: &str, trouble: Trouble) -> Test {
        Test {
            rest: Invented::new(root, config),
            trouble,
            state: None,
            written: Mutex::default(),
        }
    }

    /// A computer without trouble that says of itself what the test puts there.
    pub fn saying(root: &Path, config: &str, state: Arc<Mutex<State>>) -> Test {
        Test {
            state: Some(state),
            ..Test::new(root, config, Trouble::default())
        }
    }

    /// The text of wave-factory.toml.
    pub fn config(&self) -> String {
        self.config_text().unwrap().unwrap()
    }

    fn wrote(&self, what: &'static str) {
        self.written.lock().unwrap().push(what);
    }

    pub fn files(&self) -> [Result<Option<String>, String>; 2] {
        [self.machine_text(), self.config_text()]
    }
}

impl Computer for Test {
    fn state(&self) -> State {
        match &self.state {
            Some(state) => state.lock().unwrap().clone(),
            None => self.rest.state(),
        }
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
        self.settings()?;
        if self.trouble.no_list {
            return Err("projects.json is no list of folders: remove it".into());
        }
        self.rest.projects()
    }
    fn machine_text(&self) -> Result<Option<String>, String> {
        self.rest.machine_text()
    }
    fn config_text(&self) -> Result<Option<String>, String> {
        if self.trouble.no_text {
            return Err("cannot read wave-factory.toml".into());
        }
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
    fn may_protect(&self, folder: &Path) -> Result<PathBuf, String> {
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
