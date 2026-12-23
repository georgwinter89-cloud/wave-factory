//! `machine.toml`: what holds on this computer for all projects. docs/config.md explains each key.

use super::memory::{self, GB};
use super::slice::Slice;
use crate::desk;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files;
use crate::locks::Lock;
use crate::project;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const HEAD: &str = "# Wave Factory's settings for this computer. `wave-factory machine` writes this file; every key: docs/config.md in\n\
                    # Wave Factory's repository.\n\n";

/// The memory that has to be free before another program starts, when the file names none.
const RESERVE_GB: u64 = 2;
/// Percent of the computer's memory that the slice gets when the file names no limit.
const SHARE: u64 = 70;
/// More than any computer has cores; a number far above is a slip of the finger.
const MOST_SLOTS: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    /// 0: a share of the computer's memory.
    pub memory_gb: u64,
    /// 0: the number of cores.
    pub slots: usize,
    pub reserve_gb: u64,
    /// The protected projects.
    #[serde(rename = "project", skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<Protected>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Protected {
    /// The main checkout.
    pub path: PathBuf,
}

/// New values; what is None stays as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Change {
    pub memory_gb: Option<u64>,
    pub slots: Option<usize>,
    pub reserve_gb: Option<u64>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            memory_gb: 0,
            slots: 0,
            reserve_gb: RESERVE_GB,
            projects: Vec::new(),
        }
    }
}

impl Settings {
    /// `${XDG_CONFIG_HOME:-~/.config}/wave-factory/machine.toml`.
    pub fn file() -> Res<PathBuf> {
        let set = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty());
        let home = match (set("XDG_CONFIG_HOME").map(PathBuf::from), set("HOME")) {
            (Some(config), _) if config.is_absolute() => config,
            (Some(config), _) => {
                return Err(broken(format!(
                    "XDG_CONFIG_HOME is {}: want an absolute path",
                    config.display()
                )));
            }
            (None, Some(home)) => Path::new(&home).join(".config"),
            (None, None) => {
                return Err(broken(
                    "neither XDG_CONFIG_HOME nor HOME is set: there is no place for machine.toml",
                ));
            }
        };
        Ok(home.join("wave-factory/machine.toml"))
    }

    /// The settings that hold now; without a file the defaults, and no project is protected.
    pub fn load() -> Res<Settings> {
        let file = Settings::file()?;
        let text = files::text(&file)?.unwrap_or_default();
        Settings::parse(&text).or_broken(|| file.display().to_string())
    }

    fn parse(text: &str) -> Result<Settings, String> {
        let settings: Settings = toml::from_str(text).map_err(|e| e.to_string())?;
        settings.check(memory::total())?;
        Ok(settings)
    }

    /// Whether the values fit together and to a computer with `total` bytes of memory.
    fn check(&self, total: Option<u64>) -> Result<(), String> {
        // The kernel keeps some for itself: a computer sold with 32 GB has a little less.
        let most = total.map(|bytes| bytes.div_ceil(GB));
        if let Some(most) = most {
            if self.memory_gb > most {
                return Err(format!(
                    "memory_gb = {}: this computer has only {most} GB",
                    self.memory_gb
                ));
            }
            if self.reserve_gb >= most {
                return Err(format!(
                    "reserve_gb = {}: this computer has only {most} GB, so there would never be room",
                    self.reserve_gb
                ));
            }
        }
        if self.memory_gb > 0 && self.memory_gb <= self.reserve_gb {
            return Err(format!(
                "memory_gb = {} is not above reserve_gb = {}: there would never be room",
                self.memory_gb, self.reserve_gb
            ));
        }
        if self.slots > MOST_SLOTS {
            return Err(format!("slots = {}: want {MOST_SLOTS} at most", self.slots));
        }
        for project in &self.projects {
            if !project.path.is_absolute() {
                return Err(format!(
                    "[[project]] path = {:?}: want an absolute path",
                    project.path.display().to_string()
                ));
            }
        }
        Ok(())
    }

    /// The limit in bytes, None when the computer's memory cannot be read and the file names no limit.
    pub fn limit(&self) -> Option<u64> {
        match self.memory_gb {
            0 => memory::total().map(|total| total / 100 * SHARE),
            gb => Some(gb * GB),
        }
    }

    /// How many compilers and test programs run at once.
    pub fn slot_count(&self) -> usize {
        match self.slots {
            0 => std::thread::available_parallelism().map_or(1, |n| n.get()),
            n => n,
        }
    }

    /// The reserve in bytes.
    pub fn reserve(&self) -> u64 {
        self.reserve_gb * GB
    }

    /// Whether the project with this main checkout, canonical, is on the list.
    pub fn protects(&self, root: &Path) -> bool {
        self.projects.iter().any(|p| is_same(&p.path, root))
    }

    /// The caller holds [`changing`].
    pub(super) fn save(&self) -> Res<()> {
        let file = Settings::file()?;
        if let Some(folder) = file.parent() {
            files::make_folder(folder)?;
        }
        let text = toml::to_string(self).or_broken(|| "cannot write the settings".into())?;
        files::replace(&file, &format!("{HEAD}{text}"))
    }
}

/// The list may have been written by hand, through a link.
pub(super) fn is_same(listed: &Path, root: &Path) -> bool {
    listed == root || files::real(listed) == root
}

/// Held while machine.toml or the list of known projects changes: several sessions may do it at once.
pub(super) fn changing() -> Res<Lock> {
    let folder = project::state_home()?.join("wave-factory");
    files::make_folder(&folder)?;
    let who = "a change of this computer's settings";
    Lock::take(&folder.join("machine.lock"), who, who)
}

/// What the settings would be with the change; the error says which value cannot be. Nothing is written.
pub fn check(change: &Change) -> Res<Settings> {
    let mut settings = Settings::load()?;
    let Change {
        memory_gb,
        slots,
        reserve_gb,
    } = *change;
    settings.memory_gb = memory_gb.unwrap_or(settings.memory_gb);
    settings.slots = slots.unwrap_or(settings.slots);
    settings.reserve_gb = reserve_gb.unwrap_or(settings.reserve_gb);
    settings.check(memory::total()).map_err(refused)?;
    Ok(settings)
}

/// Writes the change, and gives the new limit to a slice that already runs. The answer is what the owner should hear.
pub fn set(change: &Change) -> Res<Vec<String>> {
    desk::not_an_agent("wave-factory machine set")?;
    let _lock = changing()?;
    let settings = check(change)?;
    let slice = Slice::shared()?;
    settings.save()?;
    let mut said = vec![format!("wrote {}", Settings::file()?.display())];
    let Some(limit) = settings.limit().filter(|_| slice.is_there()) else {
        said.push("the limit holds from the next command of a protected project on".into());
        return Ok(said);
    };
    slice.set_limit(limit).map_err(|e| {
        e.after("the file is written, but the commands that run keep the old limit")
    })?;
    said.push(format!("the limit is {} now", memory::shown(limit)));
    if slice.used().is_some_and(|used| used > limit) {
        said.push("the commands that run need more than that: the kernel ends some of them".into());
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_key_has_its_default_and_an_unknown_one_is_an_error() {
        let empty = Settings::parse("").unwrap();
        assert_eq!(empty, Settings::default());
        assert_eq!(empty.reserve_gb, 2);
        assert!(empty.slot_count() >= 1);
        let total = memory::total().unwrap();
        let share = empty.limit().unwrap() as f64 / total as f64;
        assert!((0.69..0.71).contains(&share), "{share}");
        assert!(Settings::parse("slot = 3").unwrap_err().contains("slot"));
        assert!(Settings::parse("[[project]]\npaht = \"/x\"").is_err());
    }

    #[test]
    fn values_that_cannot_work_are_refused() {
        let check = |text: &str| {
            let settings: Settings = toml::from_str(text).unwrap();
            settings.check(Some(32 * GB - 1))
        };
        for good in [
            "",
            "memory_gb = 32",
            "memory_gb = 1\nreserve_gb = 0",
            "slots = 1024",
        ] {
            assert_eq!(check(good), Ok(()), "{good}");
        }
        for (bad, why) in [
            ("memory_gb = 33", "only 32 GB"),
            ("memory_gb = 2", "not above reserve_gb"),
            ("reserve_gb = 32", "never be room"),
            ("slots = 1025", "1024 at most"),
            ("[[project]]\npath = \"parser\"", "absolute"),
        ] {
            let said = check(bad).unwrap_err();
            assert!(said.contains(why), "{bad}: {said}");
        }
    }

    #[test]
    fn what_is_written_reads_back() {
        let settings = Settings {
            memory_gb: 5,
            slots: 3,
            reserve_gb: 1,
            projects: vec![Protected {
                path: "/home/alice/My \"Project\"".into(),
            }],
        };
        let text = toml::to_string(&settings).unwrap();
        let back: Settings = toml::from_str(&format!("{HEAD}{text}")).unwrap();
        assert_eq!(back, settings);
    }
}
