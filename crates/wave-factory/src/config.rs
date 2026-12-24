//! `wave-factory.toml`: its keys, their defaults and what a value may be. docs/config.md explains each key.

use crate::fail::{OrBroken, Res, broken};
use crate::names::{file_name, inside, is_plain_name};
use crate::secrets::Patterns;
use crate::transcripts::labels::LENSES;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const FILE: &str = "wave-factory.toml";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub project: ProjectKeys,
    #[serde(default)]
    pub wave: WaveKeys,
    #[serde(default)]
    pub areas: BTreeMap<String, Area>,
    #[serde(default)]
    pub precheck: Vec<Step>,
    #[serde(default)]
    pub gate: Gate,
    #[serde(default)]
    pub lens: Vec<Lens>,
    #[serde(default)]
    pub device: Vec<Device>,
    #[serde(default)]
    pub program: Vec<Program>,
    pub release: Option<ReleaseKeys>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectKeys {
    pub name: String,
    #[serde(default = "default_main")]
    pub main: String,
    #[serde(default = "default_language")]
    pub language: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    #[default]
    Small,
    Lean,
    Full,
}

impl Size {
    pub fn word(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Lean => "lean",
            Size::Full => "full",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct WaveKeys {
    pub size: Size,
    /// Empty in the file means `../<name>-wt`; filled in by [`Config::parse`].
    pub worktrees: String,
    /// 0 means [`automatic_jobs`]; filled in by [`Config::parse`].
    pub jobs: usize,
    pub scout_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub paths: Vec<String>,
    pub ports: Option<(u16, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub name: String,
    pub run: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Gate {
    pub min_free_gb: u64,
    pub a: Vec<Step>,
    pub b: Vec<Step>,
}

impl Default for Gate {
    fn default() -> Gate {
        Gate {
            min_free_gb: 10,
            a: Vec::new(),
            b: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lens {
    pub key: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub name: String,
    #[serde(default)]
    pub note: String,
}

/// A program of the project that agents use, and that is no shared device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub name: String,
    #[serde(default)]
    pub note: String,
    /// How it is called. None means like `name`, in capitals or not.
    pub command: Option<String>,
}

impl Program {
    /// Whether `word`, the first one of a command, calls this program: a path counts by its last part.
    pub fn is_called(&self, word: &str) -> bool {
        let Some(word) = called(word) else {
            return false;
        };
        match &self.command {
            Some(command) => called(command) == Some(word),
            None => word.eq_ignore_ascii_case(&self.name),
        }
    }

    fn check(&self) -> Result<(), String> {
        file_name("[[program]] name", &self.name)?;
        let Some(command) = &self.command else {
            return Ok(());
        };
        if called(command).is_none() || command.contains(char::is_whitespace) {
            return Err(format!(
                "[[program]] {:?}: command = {command:?} is no program: want its name or path alone, without arguments",
                self.name
            ));
        }
        Ok(())
    }

    /// Whether one word can call both.
    fn is_called_like(&self, other: &Program) -> bool {
        let word = |p: &Program| p.command.clone().unwrap_or_else(|| p.name.clone());
        self.is_called(&word(other)) || other.is_called(&word(self))
    }
}

fn called(word: &str) -> Option<&str> {
    Path::new(word).file_name()?.to_str()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ReleaseKeys {
    pub version_file: String,
    pub notes: String,
    pub artifacts: Vec<String>,
    pub build: String,
    pub forbid: Vec<String>,
    pub allow: Vec<String>,
}

impl Default for ReleaseKeys {
    fn default() -> ReleaseKeys {
        ReleaseKeys {
            version_file: "Cargo.toml".into(),
            notes: "CHANGELOG.md".into(),
            artifacts: Vec::new(),
            build: String::new(),
            forbid: Vec::new(),
            allow: Vec::new(),
        }
    }
}

/// The two parts of the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    A,
    B,
}

impl Part {
    pub fn word(self) -> &'static str {
        match self {
            Part::A => "a",
            Part::B => "b",
        }
    }
}

/// What a lens key must not be, besides the lenses every full wave has: the workflow's other words in that place.
const OTHER_LENSES: [&str; 4] = ["all", "wiring", "integration", "post"];

fn default_main() -> String {
    "main".into()
}

fn default_language() -> String {
    "en".into()
}

/// The cargo jobs of an agent when the config names no number: a quarter of the cores, at least 2.
pub fn automatic_jobs() -> usize {
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    (cores / 4).max(2)
}

impl Config {
    pub fn load(file: &Path) -> Res<Config> {
        let text = std::fs::read_to_string(file)
            .or_broken(|| format!("cannot read {}", file.display()))?;
        Config::parse(&text).or_broken(|| file.display().to_string())
    }

    /// Reads the text, fills in the defaults that depend on other keys and checks every value.
    pub fn parse(text: &str) -> Result<Config, String> {
        let mut config: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        if config.wave.worktrees.is_empty() {
            config.wave.worktrees = format!("../{}-wt", config.project.name);
        }
        if config.wave.jobs == 0 {
            config.wave.jobs = automatic_jobs();
        }
        config.check()?;
        if let Some(release) = &mut config.release {
            // `release` writes the one and publishes the other: both have to be the project's own. Kept in the form in
            // which git names them, because they are compared with git's names.
            for (key, path) in [
                ("version_file", &mut release.version_file),
                ("notes", &mut release.notes),
            ] {
                let plain = inside(path).map_err(|e| format!("[release] {key}: {e}"))?;
                *path = plain.display().to_string();
            }
        }
        Ok(config)
    }

    /// The steps of a part of the gate.
    pub fn steps(&self, part: Part) -> &[Step] {
        match part {
            Part::A => &self.gate.a,
            Part::B => &self.gate.b,
        }
    }

    /// What must not get into the history: the known secrets, and what `[release]` forbids and allows.
    pub fn patterns(&self) -> Res<Patterns> {
        let keys = self.release.clone().unwrap_or_default();
        Patterns::new(&keys.forbid, &keys.allow).map_err(broken)
    }

    /// The parts of the gate that have steps.
    pub fn parts(&self) -> Vec<Part> {
        [Part::A, Part::B]
            .into_iter()
            .filter(|p| !self.steps(*p).is_empty())
            .collect()
    }

    fn check(&self) -> Result<(), String> {
        file_name("[project] name", &self.project.name)?;
        if self.project.main.is_empty() || self.project.main.starts_with('-') {
            return Err(format!(
                "[project] main = {:?} is no branch name",
                self.project.main
            ));
        }
        if self.project.language.trim().is_empty() {
            return Err("[project] language is empty: name one, like \"en\"".into());
        }
        self.check_areas()?;
        check_steps("precheck", &self.precheck)?;
        check_steps("gate.a", &self.gate.a)?;
        check_steps("gate.b", &self.gate.b)?;
        let mut keys = BTreeSet::new();
        for lens in &self.lens {
            if !is_plain_name(&lens.key) {
                return Err(format!(
                    "[[lens]] key {:?}: want lower-case letters, digits and dashes",
                    lens.key
                ));
            }
            let key = lens.key.as_str();
            if LENSES.contains(&key) || OTHER_LENSES.contains(&key) {
                return Err(format!(
                    "[[lens]] key {:?} is one of the factory's own lenses: take another",
                    lens.key
                ));
            }
            if lens.text.trim().is_empty() {
                return Err(format!(
                    "[[lens]] {:?} has no text: its checker would not know what to look for",
                    lens.key
                ));
            }
            if !keys.insert(&lens.key) {
                return Err(format!("[[lens]] key {:?} is there twice", lens.key));
            }
        }
        let mut names = BTreeSet::new();
        for device in &self.device {
            file_name("[[device]] name", &device.name)?;
            if !names.insert(&device.name) {
                return Err(format!("[[device]] name {:?} is there twice", device.name));
            }
        }
        self.check_programs()
    }

    fn check_programs(&self) -> Result<(), String> {
        for (at, program) in self.program.iter().enumerate() {
            program.check()?;
            let before = &self.program[..at];
            if before.iter().any(|p| p.name == program.name) {
                return Err(format!(
                    "[[program]] name {:?} is there twice",
                    program.name
                ));
            }
            if let Some(other) = before.iter().find(|p| p.is_called_like(program)) {
                return Err(format!(
                    "[[program]] {:?} and {:?} have the same command: nobody could tell which one is called",
                    other.name, program.name
                ));
            }
        }
        Ok(())
    }

    fn check_areas(&self) -> Result<(), String> {
        let mut taken: Vec<(&str, u16, u16)> = Vec::new();
        for (name, area) in &self.areas {
            file_name("the name of an area", name)?;
            if area.paths.is_empty() {
                return Err(format!("[areas.{name}] has no paths"));
            }
            for path in &area.paths {
                inside(path).map_err(|e| format!("[areas.{name}] {e}"))?;
            }
            let Some((low, high)) = area.ports else {
                continue;
            };
            if low == 0 || low > high {
                return Err(format!(
                    "[areas.{name}] ports = [{low}, {high}]: want the lowest port, then the highest"
                ));
            }
            if let Some((other, ..)) = taken.iter().find(|(_, l, h)| low <= *h && *l <= high) {
                return Err(format!(
                    "the ports of [areas.{other}] and [areas.{name}] overlap"
                ));
            }
            taken.push((name, low, high));
        }
        Ok(())
    }
}

fn check_steps(table: &str, steps: &[Step]) -> Result<(), String> {
    let mut names = BTreeSet::new();
    for step in steps {
        if step.name.trim().is_empty() || step.run.trim().is_empty() {
            return Err(format!("[[{table}]]: a step needs a name and a run line"));
        }
        if !names.insert(&step.name) {
            return Err(format!(
                "[[{table}]]: the step {:?} is there twice",
                step.name
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
