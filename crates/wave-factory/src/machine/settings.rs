//! `machine.toml`: what holds on this computer for all projects. docs/config.md explains each key.

use super::memory;
use super::slice::{ONLY_QUEUE, Slice};
use crate::desk;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files;
use crate::locks::Lock;
use crate::project;
use crate::space::GB;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const HEAD: &str = "# Wave Factory's settings for this computer. `wave-factory machine` writes this file; every key: docs/config.md in\n\
                    # Wave Factory's repository.\n\n";

/// The memory that has to be free before another program starts, when the file names none; on a small computer a quarter
/// of all there is.
const RESERVE: u64 = 2 * GB;
/// Percent of the computer's memory that the slice gets when the file names no limit.
const SHARE: u64 = 70;
/// More than any computer has cores; a number far above is a slip of the finger.
const MOST_SLOTS: usize = 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    /// 0: a share of the computer's memory.
    pub memory_gb: u64,
    /// 0: the number of cores.
    pub slots: usize,
    /// None: 2, or a quarter of the computer's memory when that is less.
    pub reserve_gb: Option<u64>,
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

/// What the commands go by, whatever is in the file. This is the one place that decides what a broken file means: the
/// defaults hold, and every project counts as protected, because nobody knows whether it is on the list and to protect one
/// too many costs little.
pub struct InForce {
    pub settings: Settings,
    /// What is wrong with the file, and what holds instead; for the owner.
    pub wrong: Option<String>,
}

impl InForce {
    pub fn protects(&self, root: &Path) -> bool {
        self.wrong.is_some() || self.settings.protects(root)
    }
}

impl Settings {
    /// `${XDG_CONFIG_HOME:-~/.config}/wave-factory/machine.toml`.
    pub fn file() -> Res<PathBuf> {
        Ok(project::config_home()?.join("wave-factory/machine.toml"))
    }

    pub fn in_force() -> InForce {
        match Settings::load() {
            Ok(settings) => InForce {
                settings,
                wrong: None,
            },
            Err(e) => InForce {
                settings: Settings::default(),
                wrong: Some(format!("{e}\nuntil that is repaired the defaults hold")),
            },
        }
    }

    /// The settings that hold now; without a file the defaults, and no project is protected.
    pub fn load() -> Res<Settings> {
        let file = Settings::file()?;
        let text = match files::text(&file)? {
            Some(text) => text,
            None => {
                leads_nowhere(&file)?;
                String::new()
            }
        };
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
        if let Some(most) = most.filter(|most| self.memory_gb > *most) {
            return Err(format!(
                "memory_gb = {}: this computer has only {most} GB",
                self.memory_gb
            ));
        }
        let reserve = self.reserve_of(total);
        if let Some(limit) = self.limit_of(total).filter(|limit| *limit <= reserve) {
            let gb = self
                .reserve_gb
                .map_or(reserve as f64 / GB as f64, |gb| gb as f64);
            return Err(match self.memory_gb {
                0 => format!(
                    "reserve_gb = {gb}: the memory limit is {} here, so there would never be room",
                    memory::shown(limit)
                ),
                limit => format!(
                    "memory_gb = {limit} is not above reserve_gb = {gb}: there would never be room"
                ),
            });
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

    /// These settings with the change, on a computer with `total` bytes of memory; the error says which value cannot be.
    pub fn with(&self, change: &Change, total: Option<u64>) -> Res<Settings> {
        let Change {
            memory_gb,
            slots,
            reserve_gb,
        } = *change;
        let settings = Settings {
            memory_gb: memory_gb.unwrap_or(self.memory_gb),
            slots: slots.unwrap_or(self.slots),
            reserve_gb: reserve_gb.or(self.reserve_gb),
            projects: self.projects.clone(),
        };
        settings.check(total).map_err(refused)?;
        Ok(settings)
    }

    /// The limit in bytes, None when the computer's memory cannot be read and the file names no limit.
    pub fn limit(&self) -> Option<u64> {
        self.limit_of(memory::total())
    }

    /// The same for a computer with `total` bytes of memory.
    pub fn limit_of(&self, total: Option<u64>) -> Option<u64> {
        match self.memory_gb {
            0 => total.map(|total| total / 100 * SHARE),
            gb => Some(gb.saturating_mul(GB)),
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
        self.reserve_of(memory::total())
    }

    /// The same for a computer with `total` bytes of memory.
    pub fn reserve_of(&self, total: Option<u64>) -> u64 {
        match self.reserve_gb {
            Some(gb) => gb.saturating_mul(GB),
            None => total.map_or(RESERVE, |total| RESERVE.min(total / 4)),
        }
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
        // It may be a link into a folder where its owner keeps settings: the file there is the one to change.
        let file = files::real(&file);
        let mode = files::mode(&file).unwrap_or(0o600);
        files::replace_as(&file, &format!("{HEAD}{text}"), mode)
    }
}

/// An error when there is no such file because a link leads to something that is not there, on a disk that is not mounted
/// perhaps. Whoever took that for no file would let all projects run free, and write a file in the link's place.
fn leads_nowhere(file: &Path) -> Res<()> {
    for path in file.ancestors().take(2) {
        if let Ok(to) = std::fs::read_link(path)
            && !path.exists()
        {
            return Err(broken(format!(
                "{} is a link to {}, which is not there",
                path.display(),
                to.display()
            )));
        }
    }
    Ok(())
}

/// The list may have been written by hand, through a link.
pub(super) fn is_same(listed: &Path, root: &Path) -> bool {
    listed == root || files::real(listed) == root
}

/// Held while machine.toml or the list of known projects changes: several sessions may do it at once.
pub(super) fn changing() -> Res<Lock> {
    let folder = project::state_root()?;
    files::make_folder(&folder)?;
    let who = "a change of this computer's settings";
    Lock::take(&folder.join("machine.lock"), who, who)
}

/// What the settings would be with the change; the error says which value cannot be. Nothing is written.
pub fn check(change: &Change) -> Res<Settings> {
    Settings::load()?.with(change, memory::total())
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
        said.push(if cfg!(target_os = "macos") {
            format!("{ONLY_QUEUE}, so memory_gb has no effect here")
        } else {
            "the limit holds from the next command of a protected project on".into()
        });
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
        assert_eq!(empty.reserve_of(Some(32 * GB)), 2 * GB);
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
        // Without a file the values fit every computer.
        for total in [GB / 2, GB, 2_000_000 * 1024, 2 * GB, 4 * GB] {
            assert_eq!(Settings::default().check(Some(total)), Ok(()), "{total}");
        }
        for good in [
            "",
            "memory_gb = 32",
            "memory_gb = 1\nreserve_gb = 0",
            "reserve_gb = 22",
            "slots = 1024",
        ] {
            assert_eq!(check(good), Ok(()), "{good}");
        }
        for (bad, why) in [
            ("memory_gb = 33", "only 32 GB"),
            ("memory_gb = 2", "not above reserve_gb"),
            ("memory_gb = 1", "not above reserve_gb = 2"),
            ("reserve_gb = 32", "never be room"),
            // Below the computer's memory, but above the 70 percent of it that hold without a memory_gb.
            ("reserve_gb = 23", "the memory limit is 22.4 GB"),
            ("reserve_gb = 99999999999999999", "never be room"),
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
            reserve_gb: Some(1),
            projects: vec![Protected {
                path: "/home/alice/My \"Project\"".into(),
            }],
        };
        let text = toml::to_string(&settings).unwrap();
        let back: Settings = toml::from_str(&format!("{HEAD}{text}")).unwrap();
        assert_eq!(back, settings);
    }
}
