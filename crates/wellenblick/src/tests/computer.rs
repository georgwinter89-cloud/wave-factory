//! The demo's computer with trouble on it.

use crate::computer::{Computer, Defaults};
use crate::demo::Invented;
use crate::notes::{Looked, Note, Stage, Unwritten};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wave_factory::machine::{Change, Listed, Settings, State};
use wave_factory::wavefile::WaveFile;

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
    /// The note at this path cannot be written.
    pub no_note: Option<&'static str>,
}

/// The demo's computer with trouble; it counts what is written.
pub struct Test {
    rest: Invented,
    trouble: Trouble,
    /// What it says of itself instead of the demo's.
    state: Option<Arc<Mutex<State>>>,
    /// The file on the disk that it takes for wave-factory.toml, instead of a text of its own.
    config: Option<PathBuf>,
    pub written: Mutex<Vec<&'static str>>,
    /// What somebody else makes of a note right before each of the next writes, the first one last.
    pub meanwhile: Mutex<Vec<Meanwhile>>,
}

type Meanwhile = (Note, Box<dyn Fn(&str) -> String + Send>);

impl Test {
    pub fn new(root: &Path, config: &str, trouble: Trouble) -> Test {
        Test {
            rest: Invented::new(root, config),
            trouble,
            state: None,
            config: None,
            written: Mutex::default(),
            meanwhile: Mutex::default(),
        }
    }

    /// A computer without trouble that says of itself what the test puts there.
    pub fn saying(root: &Path, config: &str, state: Arc<Mutex<State>>) -> Test {
        Test {
            state: Some(state),
            ..Test::new(root, config, Trouble::default())
        }
    }

    /// A computer without trouble on which others can write the project's own wave-factory.toml.
    pub fn on_disk(root: &Path) -> Test {
        Test {
            config: Some(root.join(wave_factory::config::FILE)),
            ..Test::new(root, "", Trouble::default())
        }
    }

    /// The same with these notes, all of them committed.
    pub fn with_notes(self, notes: &[(&str, &str)]) -> Test {
        Test {
            rest: self.rest.with_notes(notes),
            ..self
        }
    }

    /// Somebody else changes a note.
    pub fn change(&self, note: &Note, new: impl Fn(&str) -> String) {
        let old = self.text(note);
        self.rest.write_note(note, &old, &new(&old)).unwrap();
    }

    pub fn text(&self, note: &Note) -> String {
        self.rest.note(note).unwrap().unwrap()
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
    fn automatic_jobs(&self) -> usize {
        self.rest.automatic_jobs()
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
        if let Some(file) = &self.config {
            return crate::settings::file::text(file);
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
    fn note(&self, note: &Note) -> Result<Option<String>, String> {
        self.rest.note(note)
    }
    fn committed(&self, note: &Note) -> Option<String> {
        self.rest.committed(note)
    }
    fn waves(&self) -> Result<Vec<(String, Stage)>, String> {
        self.rest.waves()
    }
    fn look(&self, wave: &WaveFile) -> Looked {
        self.rest.look(wave)
    }
    fn can_write_note(&self, _: &Note) -> bool {
        !self.trouble.locked
    }
    fn write_note(&self, note: &Note, old: &str, new: &str) -> Result<(), Unwritten> {
        if let Some((note, new)) = self.meanwhile.lock().unwrap().pop() {
            self.change(&note, new);
        }
        if self.trouble.no_note == Some(&note.path()) {
            return Err(Unwritten::Failed(format!("cannot write {}", note.path())));
        }
        self.rest.write_note(note, old, new)?;
        self.wrote("note");
        Ok(())
    }
}
