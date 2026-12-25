//! The invented computer: two other projects build on it, and one agent waits for its turn. What is saved on the settings
//! page and what is switched in the notes changes this one alone, in memory. The tests use it too, so that none of them reads
//! or writes the real one.

use crate::computer::{Computer, Defaults};
use crate::notes::{Looked, Note, Stage, Unwritten, WAVES};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use wave_factory::GB;
use wave_factory::config::Config;
use wave_factory::machine::{Change, Listed, Owner, Protected, Settings, Share, State, Work};
use wave_factory::notes;
use wave_factory::wavefile::{self, WaveFile};

const CORES: usize = 8;
const TOTAL: u64 = 32 * GB;

pub struct Invented {
    root: PathBuf,
    /// The text of wave-factory.toml.
    config: Mutex<String>,
    settings: Mutex<Settings>,
    /// The texts of the project's notes by their paths, and what the last commit has.
    notes: Mutex<BTreeMap<String, String>>,
    committed: BTreeMap<String, String>,
    /// The file of the wave that is being built.
    building: Option<&'static str>,
    /// The other projects this computer knows, with whether one builds outside of the shared memory.
    known: Vec<(&'static str, bool)>,
    /// When it was invented, in Unix seconds: its builds began a little before.
    began: u64,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Invented {
    pub fn new(root: &Path, config: &str) -> Invented {
        let home = root.parent().unwrap_or(root);
        let on = |path: PathBuf| Protected { path };
        Invented {
            settings: Mutex::new(Settings {
                memory_gb: 18,
                projects: vec![
                    on(root.into()),
                    on(home.join("tidepool")),
                    on(home.join("lantern")),
                ],
                ..Settings::default()
            }),
            began: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            root: root.into(),
            config: Mutex::new(config.into()),
            notes: Mutex::default(),
            committed: BTreeMap::new(),
            building: None,
            known: vec![("tidepool", false), ("lantern", false), ("old-atlas", true)],
        }
    }

    /// The same with these notes, all of them committed.
    pub fn with_notes(mut self, notes: &[(&str, &str)]) -> Invented {
        let notes = notes.iter();
        self.committed = notes.map(|(p, t)| (p.to_string(), t.to_string())).collect();
        self.notes = Mutex::new(self.committed.clone());
        self
    }

    /// The same where the wave of this name has begun.
    pub fn building(self, wave: &'static str) -> Invented {
        Invented {
            building: Some(wave),
            ..self
        }
    }

    fn sibling(&self, name: &str) -> PathBuf {
        self.root.parent().unwrap_or(&self.root).join(name)
    }

    fn changed(&self, change: &Change) -> Result<Settings, String> {
        let settings = held(&self.settings);
        let new = settings.with(change, Some(TOTAL));
        new.map_err(|e| e.to_string())
    }
}

impl Computer for Invented {
    fn state(&self) -> State {
        let s = held(&self.settings);
        let owner = |name: &str| Owner {
            name: name.into(),
            root: self.sibling(name),
        };
        let work = |name: &str, agent: Option<&str>, what: &str, ago: u64| Work {
            project: Some(owner(name)),
            agent: agent.map(String::from),
            what: what.into(),
            pid: 1,
            since: self.began.saturating_sub(ago),
        };
        let share = |name: &str, tenths: u64| {
            let owner = owner(name);
            Share {
                id: owner.id(),
                name: owner.name,
                root: Some(owner.root),
                bytes: tenths * GB / 10,
            }
        };
        State {
            limit: s.limit_of(Some(TOTAL)),
            used: Some(112 * GB / 10),
            shares: vec![share("tidepool", 64), share("lantern", 45)],
            killed: Some(1),
            total: Some(TOTAL),
            available: Some(12 * GB),
            slots: Some(if s.slots == 0 { CORES } else { s.slots }),
            holding: vec![
                work("tidepool", Some("build SEA"), "crate tidepool-core", 48),
                work("tidepool", Some("check TI tests"), "test currents", 21),
                work("lantern", None, "crate lantern", 9),
            ],
            waiting: vec![work("inkwell", Some("build HT"), "test render", 4)],
        }
    }

    fn defaults(&self) -> Defaults {
        let d = Settings::default();
        Defaults {
            memory_gb: d.limit_of(Some(TOTAL)).map(|bytes| bytes / GB),
            slots: CORES,
            reserve_gb: d.reserve_of(Some(TOTAL)).div_ceil(GB),
        }
    }

    fn automatic_jobs(&self) -> usize {
        CORES / 4
    }

    fn settings(&self) -> Result<Settings, String> {
        Ok(held(&self.settings).clone())
    }

    fn projects(&self) -> Result<Vec<Listed>, String> {
        let settings = held(&self.settings);
        let name = |path: &Path| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        let known = self.known.iter().map(|(name, _)| self.sibling(name));
        let mut all: Vec<PathBuf> = known.chain([self.root.clone()]).collect();
        all.extend(settings.projects.iter().map(|p| p.path.clone()));
        all.sort();
        all.dedup();
        let listed = |path: PathBuf| Listed {
            name: name(&path),
            protected: settings.protects(&path),
            building_outside: self
                .known
                .iter()
                .any(|(n, outside)| *outside && *n == name(&path)),
            path,
        };
        Ok(all.into_iter().map(listed).collect())
    }

    fn machine_text(&self) -> Result<Option<String>, String> {
        Ok(Some(format!("{:?}", held(&self.settings))))
    }

    fn config_text(&self) -> Result<Option<String>, String> {
        Ok(Some(held(&self.config).clone()))
    }

    fn is_an_agents(&self) -> bool {
        false
    }

    fn can_write(&self) -> bool {
        true
    }

    fn check(&self, change: &Change) -> Result<(), String> {
        self.changed(change).map(|_| ())
    }

    fn may_protect(&self, folder: &Path) -> Result<PathBuf, String> {
        Ok(folder.into())
    }

    fn set(&self, change: &Change) -> Result<Vec<String>, String> {
        let new = self.changed(change)?;
        *held(&self.settings) = new;
        Ok(Vec::new())
    }

    fn protect(&self, folder: &Path) -> Result<Vec<String>, String> {
        held(&self.settings).projects.push(Protected {
            path: folder.into(),
        });
        Ok(Vec::new())
    }

    fn unprotect(&self, folder: &Path) -> Result<Vec<String>, String> {
        held(&self.settings).projects.retain(|p| p.path != folder);
        Ok(Vec::new())
    }

    fn write_config(&self, old: &str, new: &str) -> Result<(), String> {
        let mut config = held(&self.config);
        if *config != old {
            return Err("wave-factory.toml was changed a moment ago".into());
        }
        *config = new.into();
        Ok(())
    }

    fn note(&self, note: &Note) -> Result<Option<String>, String> {
        Ok(held(&self.notes).get(&note.path()).cloned())
    }

    fn committed(&self, note: &Note) -> Option<String> {
        self.committed.get(&note.path()).cloned()
    }

    fn waves(&self) -> Result<Vec<(String, Stage)>, String> {
        let notes = held(&self.notes);
        let names = notes.keys().rev().filter_map(|path| {
            let name = path.strip_prefix(WAVES)?.strip_suffix(".json")?;
            let is_begun = self.building == Some(name);
            let stage = if is_begun { Stage::Begun } else { Stage::New };
            Some((name.to_string(), stage))
        });
        Ok(names.collect())
    }

    /// Of what `plan` looks at there are only the texts here.
    fn look(&self, wave: &WaveFile) -> Looked {
        let config = match Config::parse(&held(&self.config)) {
            Ok(config) => config,
            Err(why) => {
                return Looked {
                    problems: vec![why.to_string()],
                    ..Looked::default()
                };
            }
        };
        let spec = held(&self.notes).get(&Note::Spec.path()).cloned();
        let spec = spec.map(|text| notes::spec(&text));
        Looked::of(&config, wavefile::look_at(wave, spec.as_ref(), &config))
    }

    fn can_write_note(&self, _: &Note) -> bool {
        true
    }

    fn write_note(&self, note: &Note, old: &str, new: &str) -> Result<(), Unwritten> {
        match held(&self.notes).get_mut(&note.path()) {
            Some(text) if text == old => *text = new.into(),
            _ => return Err(Unwritten::Changed),
        }
        Ok(())
    }
}
