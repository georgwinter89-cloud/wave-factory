//! The invented computer: two other projects build on it, and one agent waits for its turn. What is saved on the settings
//! page changes this one alone, in memory. The tests use it too, so that none of them reads or writes the real one.

use crate::computer::{Computer, Defaults, GB};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use wave_factory::machine::{Change, Listed, Owner, Protected, Settings, Share, State, Work};

const CORES: usize = 8;
const TOTAL: u64 = 32 * GB;
/// What holds without a setting: the share of the memory, and the reserve.
const LIMIT_GB: u64 = 22;
const RESERVE_GB: u64 = 2;

pub struct Invented {
    root: PathBuf,
    /// The text of wave-factory.toml.
    config: Mutex<String>,
    settings: Mutex<Settings>,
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
            known: vec![("tidepool", false), ("lantern", false), ("old-atlas", true)],
        }
    }

    fn sibling(&self, name: &str) -> PathBuf {
        self.root.parent().unwrap_or(&self.root).join(name)
    }

    fn changed(&self, change: &Change) -> Result<Settings, String> {
        let mut s = held(&self.settings).clone();
        s.memory_gb = change.memory_gb.unwrap_or(s.memory_gb);
        s.slots = change.slots.unwrap_or(s.slots);
        s.reserve_gb = change.reserve_gb.or(s.reserve_gb);
        let limit = if s.memory_gb == 0 {
            LIMIT_GB
        } else {
            s.memory_gb
        };
        if s.memory_gb > TOTAL / GB {
            return Err(format!(
                "memory_gb = {}: this computer has only 32 GB",
                s.memory_gb
            ));
        }
        let reserve = s.reserve_gb.unwrap_or(RESERVE_GB);
        if limit <= reserve {
            return Err(format!(
                "memory_gb = {limit} is not above reserve_gb = {reserve}: there would never be room"
            ));
        }
        Ok(s)
    }
}

impl Computer for Invented {
    fn state(&self) -> State {
        let s = held(&self.settings);
        let work = |name: &str, agent: Option<&str>, what: &str, ago: u64| Work {
            project: Some(Owner {
                name: name.into(),
                root: self.sibling(name),
            }),
            agent: agent.map(String::from),
            what: what.into(),
            pid: 1,
            since: self.began.saturating_sub(ago),
        };
        let share = |name: &str, tenths: u64| Share {
            name: name.into(),
            bytes: tenths * GB / 10,
        };
        State {
            limit: Some(match s.memory_gb {
                0 => LIMIT_GB * GB,
                gb => gb * GB,
            }),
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
        Defaults {
            memory_gb: Some(LIMIT_GB),
            slots: CORES,
            reserve_gb: RESERVE_GB,
        }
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
}
