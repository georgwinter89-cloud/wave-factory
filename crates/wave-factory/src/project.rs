//! Finding the project: its config, its main checkout and the state folder that all its worktrees share.

use crate::config::{self, Config, Device, Lens, Program, Step};
use crate::fail::{OrBroken, Res, broken};
use crate::files::{self, value_of};
use crate::git;
use crate::transcripts::labels::INTEGRATOR;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// The file in a lane's worktree that says which lane it is.
pub const LANE_FILE: &str = ".lane";
/// What the factory itself puts into a worktree, as lines of .gitignore: that file, and the builds of a wave's agents,
/// who all build into `target/` at the worktree's root, wherever the Cargo workspace lies.
pub const OWN_FILES: [&str; 2] = [LANE_FILE, "/target/"];

#[derive(Debug)]
pub struct Project {
    /// The worktree the command runs in.
    pub here: PathBuf,
    /// The main checkout, canonical.
    pub root: PathBuf,
    /// The config of `here`: a lane's worktree may carry a changed one.
    pub config: Config,
    /// The config of the main checkout when that is not `here`; None as well when it has none yet.
    pub main_config: Option<Config>,
    /// Locks and records, outside the project.
    pub state: PathBuf,
    /// Set in a lane's worktree.
    pub lane: Option<Lane>,
}

/// The content of `.lane`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lane {
    pub wave: String,
    pub id: String,
}

impl Lane {
    pub fn parse(text: &str) -> Option<Lane> {
        Some(Lane {
            wave: value_of(text, "wave")?.into(),
            id: value_of(text, "id")?.into(),
        })
    }

    pub fn render(&self) -> String {
        format!("wave={}\nid={}\n", self.wave, self.id)
    }

    /// The lane a worktree belongs to, None for a checkout that is no lane's.
    pub fn of(worktree: &Path) -> Res<Option<Lane>> {
        let file = worktree.join(LANE_FILE);
        let Some(text) = files::text(&file)? else {
            return Ok(None);
        };
        let lane = Lane::parse(&text);
        let lane =
            lane.ok_or_else(|| broken(format!("{} has no lines wave= and id=", file.display())))?;
        Ok(Some(lane))
    }
}

impl Project {
    /// The project around the current folder.
    pub fn here() -> Res<Project> {
        let folder =
            std::env::current_dir().or_broken(|| "cannot read the current folder".into())?;
        Project::find(&folder)
    }

    /// The project around `from`.
    pub fn find(from: &Path) -> Res<Project> {
        let Some(here) = folder_with_config(from) else {
            return Err(broken(format!(
                "no {} in {} or above it: run `wave-factory init` at the project's root",
                config::FILE,
                from.display()
            )));
        };
        let here = here
            .canonicalize()
            .or_broken(|| format!("cannot open {}", here.display()))?;
        let top = git::top(from)?;
        let real_top = files::real(&top);
        if real_top.starts_with(&here) && real_top != here {
            // Else a command given in a repository inside the project would work on the project around it.
            return Err(broken(format!(
                "the repository at {} has no {}: run `wave-factory init` there. The one in {} is another project's",
                top.display(),
                config::FILE,
                here.display()
            )));
        }
        if real_top != here {
            return Err(broken(format!(
                "{} lies in {}, but the root of the git checkout is {}: move it there",
                config::FILE,
                here.display(),
                top.display()
            )));
        }
        let config = Config::load(&here.join(config::FILE))?;
        let root = main_checkout(&here)?;
        // A lane that renames the project must still meet the others at the same locks.
        let main_file = root.join(config::FILE);
        let main_config = if here != root && main_file.is_file() {
            Some(Config::load(&main_file)?)
        } else {
            None
        };
        let name = &main_config.as_ref().unwrap_or(&config).project.name;
        let state = state_dir(&state_home()?, name, &root);
        let lane = Lane::of(&here)?;
        let p = Project {
            here,
            root,
            config,
            main_config,
            state,
            lane,
        };
        if p.worktrees().starts_with(&p.root) {
            return Err(broken(format!(
                "{}: [wave] worktrees = {:?} lies inside the project, where git and cargo would find the lanes' files \
                 twice: take a folder beside it, like \"../{}-wt\"",
                p.here.join(config::FILE).display(),
                p.config.wave.worktrees,
                p.config.project.name
            )));
        }
        if p.root.starts_with(p.worktrees()) {
            return Err(broken(format!(
                "{}: [wave] worktrees = {:?} holds the project itself: take a folder for the lanes alone, like \
                 \"../{}-wt\"",
                p.here.join(config::FILE).display(),
                p.config.wave.worktrees,
                p.config.project.name
            )));
        }
        Ok(p)
    }

    /// Where the lanes' worktrees lie.
    pub fn worktrees(&self) -> PathBuf {
        plain(&self.root.join(&self.config.wave.worktrees))
    }

    /// Makes the state folder, and `locks` in it, before anything is written there. Only its owner gets in: the logs
    /// hold whatever tests and builds print, and whoever can open a lock's file can also hold it.
    pub fn make_state(&self) -> Res<()> {
        files::make_private_folder(&self.state)?;
        files::make_folder(&self.state.join("locks"))
    }

    pub fn results(&self) -> PathBuf {
        self.state.join("results")
    }

    pub fn gate_lock(&self) -> PathBuf {
        self.state.join("locks/gate.lock")
    }

    pub fn release_lock(&self) -> PathBuf {
        self.state.join("locks/release.lock")
    }

    pub fn device_lock(&self, device: &str) -> PathBuf {
        self.state.join(format!("locks/device-{device}.lock"))
    }

    /// What `config --json` prints.
    pub fn full_config(&self) -> FullConfig<'_> {
        let c = &self.config;
        FullConfig {
            root: &self.root,
            state: &self.state,
            project: &c.project,
            wave: config::WaveKeys {
                worktrees: self.worktrees().display().to_string(),
                ..c.wave.clone()
            },
            areas: c
                .areas
                .iter()
                .map(|(name, a)| (name.as_str(), self.full_area(a)))
                .collect(),
            precheck: &c.precheck,
            gate: &c.gate,
            lens: &c.lens,
            device: &c.device,
            program: &c.program,
            release: c.release.as_ref().map(|r| config::ReleaseKeys {
                version_file: self.absolute(&r.version_file),
                more_version_files: self.all_absolute(&r.more_version_files),
                version_texts: self.all_absolute(&r.version_texts),
                notes: self.absolute(&r.notes),
                artifacts: self.all_absolute(&r.artifacts),
                ..r.clone()
            }),
        }
    }

    fn full_area(&self, area: &config::Area) -> config::Area {
        config::Area {
            paths: self.all_absolute(&area.paths),
            ports: area.ports,
        }
    }

    fn absolute(&self, path: &str) -> String {
        self.root.join(path).display().to_string()
    }

    fn all_absolute(&self, paths: &[String]) -> Vec<String> {
        paths.iter().map(|p| self.absolute(p)).collect()
    }
}

/// The lane a branch belongs to: `int/<wave>` or `lane/<id>-<wave>`. An id has no dash, a wave's name may.
pub fn lane_of(branch: &str) -> Option<Lane> {
    let (id, wave) = match branch.split_once('/')? {
        ("int", wave) => (INTEGRATOR, wave),
        ("lane", lane) => lane.split_once('-')?,
        _ => return None,
    };
    Some(Lane {
        wave: wave.into(),
        id: id.into(),
    })
}

pub fn lane_branch(id: &str, wave: &str) -> String {
    format!("lane/{id}-{wave}")
}

pub fn integration_branch(wave: &str) -> String {
    format!("int/{wave}")
}

/// The config with every default filled in and every path absolute.
#[derive(Serialize)]
pub struct FullConfig<'a> {
    root: &'a Path,
    state: &'a Path,
    project: &'a config::ProjectKeys,
    wave: config::WaveKeys,
    areas: BTreeMap<&'a str, config::Area>,
    precheck: &'a [Step],
    gate: &'a config::Gate,
    lens: &'a [Lens],
    device: &'a [Device],
    program: &'a [Program],
    release: Option<config::ReleaseKeys>,
}

/// The nearest folder at or above `from` that holds a `wave-factory.toml`.
pub fn folder_with_config(from: &Path) -> Option<PathBuf> {
    from.ancestors()
        .find(|d| d.join(config::FILE).is_file())
        .map(Path::to_path_buf)
}

/// The main checkout of the repository that `dir` belongs to, canonical.
pub fn main_checkout(dir: &Path) -> Res<PathBuf> {
    look_for_main_checkout(dir)?.map_err(|first| {
        broken(format!(
            "{} is no checkout: a bare repository or a submodule cannot be the main checkout",
            first.display()
        ))
    })
}

/// The same for whoever goes on without one: the inner error is no failure, but the folder that git names in its place.
pub fn look_for_main_checkout(dir: &Path) -> Res<Result<PathBuf, PathBuf>> {
    let list = git::worktrees(dir)?;
    let first = list
        .into_iter()
        .next()
        .ok_or_else(|| broken("git names no worktree"))?
        .path;
    if !first.join(".git").exists() {
        return Ok(Err(first));
    }
    let real = first.canonicalize();
    Ok(Ok(real.or_broken(|| {
        format!("cannot open {}", first.display())
    })?))
}

/// `${XDG_STATE_HOME:-~/.local/state}`.
pub fn state_home() -> Res<PathBuf> {
    xdg_home("XDG_STATE_HOME", ".local/state", "the state")
}

/// `${XDG_CONFIG_HOME:-~/.config}`.
pub fn config_home() -> Res<PathBuf> {
    xdg_home("XDG_CONFIG_HOME", ".config", "machine.toml")
}

/// The folder that `key` names, else the one below the home folder.
fn xdg_home(key: &str, below_home: &str, what: &str) -> Res<PathBuf> {
    let set = |key: &str| {
        std::env::var_os(key)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    match (set(key), set("HOME")) {
        (Some(folder), _) if folder.is_absolute() => Ok(folder),
        (Some(folder), _) => Err(broken(format!(
            "{key} is {}: want an absolute path",
            folder.display()
        ))),
        (None, Some(home)) => Ok(home.join(below_home)),
        (None, None) => Err(broken(format!(
            "neither {key} nor HOME is set: there is no place for {what}"
        ))),
    }
}

/// The folder for all that the factory keeps outside of projects: each has a folder in it, see [`state_dir`].
pub fn state_root() -> Res<PathBuf> {
    Ok(below(&state_home()?))
}

fn below(home: &Path) -> PathBuf {
    home.join("wave-factory")
}

/// The folder below `home` for what is never committed: the same for every worktree, another one for every main
/// checkout.
pub fn state_dir(home: &Path, name: &str, main_checkout: &Path) -> PathBuf {
    below(home).join(format!("{name}-{}", short_hash(main_checkout)))
}

/// Eight letters that tell this path from others.
pub fn short_hash(path: &Path) -> String {
    let hash = format!("{:016x}", fnv1a(path.as_os_str().as_encoded_bytes()));
    hash[..8].into()
}

/// FNV-1a, 64 bits.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, b| {
        (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The path with its `..` and `.` worked out by text alone, because the folder may not exist yet.
pub fn plain(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_fnv1a_64() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn a_path_is_made_plain_by_its_text() {
        assert_eq!(
            plain(Path::new("/home/alice/parser/../parser-wt/.")),
            PathBuf::from("/home/alice/parser-wt")
        );
    }

    #[test]
    fn the_lane_file_reads_back() {
        let lane = Lane {
            wave: "001-parser".into(),
            id: "PA".into(),
        };
        assert_eq!(Lane::parse(&lane.render()), Some(lane));
        assert_eq!(Lane::parse("wave=001-parser\n"), None);
    }

    #[test]
    fn a_branch_names_its_wave_exactly() {
        let of = |branch: &str| lane_of(branch).map(|l| format!("{} {}", l.wave, l.id));
        assert_eq!(of("lane/PA-001-parser").unwrap(), "001-parser PA");
        assert_eq!(of("lane/PA-parser").unwrap(), "parser PA");
        assert_eq!(of("int/001-parser").unwrap(), "001-parser IN");
        assert_eq!(of("feature/parser"), None);
        assert_eq!(of("main"), None);
    }
}
