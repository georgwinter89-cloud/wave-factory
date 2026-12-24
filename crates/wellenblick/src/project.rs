//! The project Wellenblick looks at: found and named by the parts of `wave-factory`, so that both mean the same folders.
//! Of the config only what the board needs is read, and leniently: the program that judges the file is `wave-factory`.

use crate::git;
use crate::say::{Key, Say};
use std::path::{Path, PathBuf};
use toml::Table;
use wave_factory::config::FILE as CONFIG;
use wave_factory::project::{folder_with_config, main_checkout, plain, state_dir};

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub name: String,
    pub note: String,
}

/// A program of the project that agents use, and that is no shared device.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub name: String,
    pub note: String,
    /// How it is called; none when it is like its name.
    pub command: Option<String>,
}

/// A named command of the config: a quick check or a step of the gate.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub name: String,
    pub run: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    /// The project's folder in the main checkout.
    pub root: PathBuf,
    /// The main checkout itself; the project may be a folder inside it.
    pub checkout: PathBuf,
    pub name: String,
    /// The branch that finished waves go into.
    pub main: String,
    pub worktrees: Option<PathBuf>,
    pub state: PathBuf,
    /// The folder that holds the state folders of all projects.
    pub state_home: PathBuf,
    /// The text of the main checkout's wave-factory.toml that all this comes from; none when it has none.
    pub config: Option<String>,
    pub prechecks: Vec<Step>,
    pub gate_a: Vec<Step>,
    pub gate_b: Vec<Step>,
    pub devices: Vec<Device>,
    pub programs: Vec<Program>,
    pub release: bool,
    /// The entries of `[release] forbid`, nothing for one that is no text.
    pub forbid: Vec<Option<String>>,
    /// What the page says about the setup.
    pub notes: Vec<Say>,
}

impl Project {
    /// The project around `start`; without a config the git root (or `start`) with defaults and a note.
    pub fn find(start: &Path, state_home: &Path) -> Result<Project, String> {
        let start = start
            .canonicalize()
            .map_err(|e| format!("{}: {e}", start.display()))?;
        if !start.is_dir() {
            return Err(format!("{} is no folder", start.display()));
        }
        let configured = folder_with_config(&start);
        let mut notes = Vec::new();
        let top = git_path(&start, "--show-toplevel")
            .map_err(|e| notes.push(Say::new(Key::NoGit).with("error", e)))
            .ok();
        let here = configured.clone().or(top.clone()).unwrap_or(start);
        let checkout = main_checkout(&here).unwrap_or_else(|_| top.clone().unwrap_or(here.clone()));
        // In a lane's worktree the same folder of the main checkout is the project.
        let root = match top.as_deref().and_then(|t| here.strip_prefix(t).ok()) {
            Some(inside) if !inside.as_os_str().is_empty() => checkout.join(inside),
            Some(_) => checkout.clone(),
            None => here.clone(),
        };
        let mut read = None;
        let config = if configured.is_none() {
            notes.push(Key::NoConfig.into());
            Table::new()
        } else {
            // The main checkout's config counts: a lane may be changing its own.
            let main = root.join(CONFIG);
            let is_main = main.is_file();
            let file = if is_main { main } else { here.join(CONFIG) };
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let config = text.parse::<Table>().unwrap_or_else(|e| {
                notes.push(Say::new(Key::BadConfig).with("error", e.message()));
                notes.push(Key::NoForbid.into());
                Table::new()
            });
            read = Some(text).filter(|text| is_main && !text.is_empty());
            config
        };
        Ok(Project {
            config: read,
            ..Project::from_config(&config, root, checkout, state_home, notes)
        })
    }

    /// The same project as another text of its config makes it; the error says why the text is none. Git is not asked again.
    pub fn again(&self, text: &str) -> Result<Project, String> {
        let config: Table = text
            .parse()
            .map_err(|e: toml::de::Error| e.message().to_string())?;
        let project = config.get("project").and_then(toml::Value::as_table);
        // The start is lenient. Here the board has something better to show than the defaults.
        if !project.is_some_and(|p| plain_name(&self::text(p, "name"))) {
            return Err("[project] has no name".into());
        }
        let notes = self.notes.iter().filter(|n| n.key == Key::NoGit);
        let (root, checkout) = (self.root.clone(), self.checkout.clone());
        Ok(Project {
            config: Some(text.into()),
            ..Project::from_config(
                &config,
                root,
                checkout,
                &self.state_home,
                notes.cloned().collect(),
            )
        })
    }

    pub fn from_config(
        config: &Table,
        root: PathBuf,
        checkout: PathBuf,
        state_home: &Path,
        mut notes: Vec<Say>,
    ) -> Project {
        let folder = root.file_name().map(|n| n.to_string_lossy().into_owned());
        let project = config.get("project").and_then(toml::Value::as_table);
        let wave = config.get("wave").and_then(toml::Value::as_table);
        let name = project
            .map(|p| text(p, "name"))
            .filter(|n| plain_name(n))
            .or(folder)
            .unwrap_or_else(|| "project".into());
        let main = project.map(|p| text(p, "main"));
        let gate = config.get("gate").and_then(toml::Value::as_table);
        let part = |k: &str| gate.map_or(Vec::new(), |g| steps(g, k));
        let release = config.get("release").and_then(toml::Value::as_table);
        let state = state_dir(state_home, &name, &checkout);
        // `release = 3` or `[[release]]` may hold what is to stay hidden, and nobody can tell what.
        if config.contains_key("release") && release.is_none() {
            notes.push(Key::NoForbid.into());
        }
        Project {
            worktrees: wave
                .map(|w| text(w, "worktrees"))
                .filter(|w| !w.is_empty())
                .map(|w| plain(&root.join(w))),
            state,
            state_home: state_home.into(),
            config: None,
            name,
            main: main
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| "main".into()),
            prechecks: steps(config, "precheck"),
            gate_a: part("a"),
            gate_b: part("b"),
            devices: tables(config, "device")
                .map(|d| Device {
                    name: text(d, "name"),
                    note: text(d, "note"),
                })
                .filter(|d| plain_name(&d.name))
                .collect(),
            programs: tables(config, "program")
                .map(|p| Program {
                    name: text(p, "name"),
                    note: text(p, "note"),
                    command: Some(text(p, "command")).filter(|c| !c.is_empty()),
                })
                .filter(|p| plain_name(&p.name))
                .collect(),
            release: release.is_some(),
            forbid: match release.and_then(|r| r.get("forbid")) {
                None => Vec::new(),
                Some(toml::Value::Array(a)) => {
                    a.iter().map(|x| x.as_str().map(String::from)).collect()
                }
                Some(_) => {
                    notes.push(Key::NoForbid.into());
                    Vec::new()
                }
            },
            root,
            checkout,
            notes,
        }
    }

    /// Whether this is `old` with more devices or programs and nothing else. Their notes may have changed.
    pub fn only_adds_to(&self, old: &Project) -> bool {
        let same = Project {
            devices: old.devices.clone(),
            programs: old.programs.clone(),
            config: old.config.clone(),
            ..self.clone()
        };
        let has_device = |d: &Device| self.devices.iter().any(|new| new.name == d.name);
        let has_program = |p: &Program| {
            let mut new = self.programs.iter();
            new.any(|new| (&new.name, &new.command) == (&p.name, &p.command))
        };
        same == *old && old.devices.iter().all(has_device) && old.programs.iter().all(has_program)
    }

    pub fn results(&self) -> PathBuf {
        self.state.join("results")
    }

    pub fn locks(&self) -> PathBuf {
        self.state.join("locks")
    }
}

/// A name that may become part of a path: wave names, device names, project names.
pub fn plain_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && !s.starts_with(['.', '-'])
        && !s.contains("..")
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn text(t: &Table, k: &str) -> String {
    t.get(k)
        .and_then(toml::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn tables<'a>(t: &'a Table, k: &str) -> impl Iterator<Item = &'a Table> {
    t.get(k)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
}

fn steps(t: &Table, k: &str) -> Vec<Step> {
    tables(t, k)
        .map(|s| Step {
            name: text(s, "name"),
            run: text(s, "run"),
        })
        .filter(|s| !s.run.is_empty())
        .collect()
}

fn git_path(dir: &Path, what: &str) -> Result<PathBuf, String> {
    let said = git::read(dir, &["rev-parse", "--path-format=absolute", what])?;
    Ok(PathBuf::from(said.trim_end_matches('\n')))
}
