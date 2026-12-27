//! The arguments of the workflow, SPEC.md 4.1, exactly: a field is added here, there and in the sample together.

use super::INTEGRATOR;
use super::parse::WaveFile;
use super::rules::Frozen;
use crate::config::{Config, Device, Lens, Part, Size};
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::names::inside;
use crate::project::{Project, integration_branch, lane_branch};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub type Ports = Vec<(u16, u16)>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Args {
    pub wave: String,
    pub size: Size,
    pub goal: String,
    pub base: String,
    pub lanes: Vec<LaneArgs>,
    pub project: ProjectArgs,
    pub integrator: Option<Integrator>,
    pub scout_model: String,
    pub jobs: usize,
    pub lenses: Vec<Lens>,
    pub devices: Vec<Device>,
    /// Missing in what was stored before there were programs.
    #[serde(default)]
    pub programs: Vec<ProgramArgs>,
    pub has_gate_b: bool,
    /// Whether the base has build rules, which hold for the whole wave. Missing in what was stored by a version that did not
    /// look.
    #[serde(default = "yes")]
    pub has_build_rules: bool,
    /// The same of what the checker for upkeep looks for.
    #[serde(default = "yes")]
    pub has_upkeep: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
}

fn yes() -> bool {
    true
}

/// A program of the project, as agents are told of it. How it is called is for the viewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramArgs {
    pub name: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaneArgs {
    pub id: String,
    pub title: String,
    pub areas: Vec<String>,
    pub owned: Vec<String>,
    pub text: String,
    pub after: Option<String>,
    pub shared: Vec<String>,
    pub branch: String,
    pub worktree: PathBuf,
    pub ports: Ports,
    /// Missing in what was stored before there were points.
    #[serde(default)]
    pub points: Vec<PointArgs>,
}

impl LaneArgs {
    /// Whether the plan gives the file to this lane, by itself or with a folder. Compared by components, so that
    /// `crates/co` does not hold `crates/core`.
    pub fn owns(&self, file: &Path) -> bool {
        plain(&self.owned).any(|path| file.starts_with(path))
    }

    pub fn shares(&self, file: &Path) -> bool {
        plain(&self.shared).any(|path| file.starts_with(path))
    }

    /// What the plan names for it, in the plain form.
    pub fn paths(&self) -> impl Iterator<Item = PathBuf> {
        plain(&self.owned).chain(plain(&self.shared))
    }
}

/// The paths of a plan's list in the plain form. `plan` has refused every other form.
pub(super) fn plain(paths: &[String]) -> impl Iterator<Item = PathBuf> {
    paths.iter().filter_map(|path| inside(path).ok())
}

/// A point of factory/SPEC.md that a lane builds, with the owner's answer in its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointArgs {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectArgs {
    pub name: String,
    pub main: String,
    pub root: PathBuf,
    pub factory: PathBuf,
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Integrator {
    pub id: String,
    pub branch: String,
    pub worktree: PathBuf,
}

/// Where an item of the wave is built: a lane, or the integrator.
pub struct Place<'a> {
    pub id: &'a str,
    pub branch: &'a str,
    pub worktree: &'a Path,
}

/// Where a lane's worktree lies.
pub fn worktree(p: &Project, wave: &str, id: &str) -> PathBuf {
    p.worktrees().join(format!("{wave}-{id}"))
}

/// The ports of each lane: its areas' ranges. Lanes in the same area share its range out among them, because two
/// servers under test cannot listen on one port. A lane that is off gets none.
pub fn ports(wave: &WaveFile, config: &Config) -> Result<Vec<Ports>, String> {
    let mut all: Vec<Ports> = vec![Vec::new(); wave.lanes.len()];
    for (name, area) in &config.areas {
        let Some((low, high)) = area.ports else {
            continue;
        };
        let users: Vec<usize> = (0..wave.lanes.len())
            .filter(|i| !wave.lanes[*i].off && wave.lanes[*i].areas.contains(name))
            .collect();
        if users.is_empty() {
            continue;
        }
        let each = (usize::from(high - low) + 1) / users.len();
        if each == 0 {
            return Err(format!(
                "{} lanes share the area {name}, which has fewer ports than that",
                users.len()
            ));
        }
        for (n, lane) in users.into_iter().enumerate() {
            let first = usize::from(low) + n * each;
            let range = [first, first + each - 1]
                .map(|port| u16::try_from(port).expect("inside the area's range"));
            all[lane].push((range[0], range[1]));
        }
    }
    Ok(all)
}

impl Args {
    /// `ports` and `points` have one entry for each lane of the file. Those that are off are left out.
    pub fn fill(
        wave: WaveFile,
        size: Size,
        base: String,
        frozen: &Frozen,
        ports: Vec<Ports>,
        points: Vec<Vec<PointArgs>>,
        p: &Project,
    ) -> Args {
        let config = &p.config;
        let name = wave.wave;
        let lanes = wave
            .lanes
            .into_iter()
            .zip(ports.into_iter().zip(points))
            .filter(|(lane, _)| !lane.off)
            .map(|(lane, (ports, points))| LaneArgs {
                branch: lane_branch(&lane.id, &name),
                worktree: worktree(p, &name, &lane.id),
                id: lane.id,
                title: lane.title,
                areas: lane.areas,
                owned: lane.owned,
                text: lane.text,
                after: lane.after,
                shared: lane.shared,
                ports,
                points,
            });
        Args {
            lanes: lanes.collect(),
            size,
            goal: wave.goal,
            base,
            project: ProjectArgs {
                name: config.project.name.clone(),
                main: config.project.main.clone(),
                root: p.root.clone(),
                factory: p.root.join("factory"),
                language: config.project.language.clone(),
            },
            integrator: (size != Size::Small).then(|| Integrator {
                id: INTEGRATOR.into(),
                branch: integration_branch(&name),
                worktree: worktree(p, &name, INTEGRATOR),
            }),
            scout_model: config.wave.scout_model.clone(),
            jobs: config.wave.jobs,
            lenses: config.lens.clone(),
            devices: config.device.clone(),
            programs: config
                .program
                .iter()
                .map(|program| ProgramArgs {
                    name: program.name.clone(),
                    note: program.note.clone(),
                })
                .collect(),
            has_gate_b: !config.steps(Part::B).is_empty(),
            has_build_rules: frozen.has_build_rules,
            has_upkeep: frozen.has_upkeep,
            system: cfg!(target_os = "macos").then(|| "macos".to_string()),
            wave: name,
        }
    }

    /// The branch that holds the wave's result.
    pub fn result_branch(&self) -> Option<&str> {
        match &self.integrator {
            Some(joins) => Some(&joins.branch),
            None => self.lanes.first().map(|l| l.branch.as_str()),
        }
    }

    pub fn places(&self) -> Vec<Place<'_>> {
        let lanes = self.lanes.iter().map(|l| Place {
            id: &l.id,
            branch: &l.branch,
            worktree: &l.worktree,
        });
        let joins = self.integrator.iter().map(|i| Place {
            id: &i.id,
            branch: &i.branch,
            worktree: &i.worktree,
        });
        lanes.chain(joins).collect()
    }

    pub fn store(&self, results: &Path) -> Res<()> {
        files::make_folder(&results.join(&self.wave))?;
        let text = serde_json::to_string_pretty(self).expect("plain data");
        files::replace(&stored_at(results, &self.wave), &format!("{text}\n"))
    }

    /// The stored plan of a wave, None when it was never planned here.
    pub fn stored(results: &Path, wave: &str) -> Res<Option<Args>> {
        let file = stored_at(results, wave);
        let args = files::text(&file)?.map(|text| serde_json::from_str(&text));
        args.transpose().or_broken(|| file.display().to_string())
    }
}

/// Where a wave's plan is stored.
pub fn stored_at(results: &Path, wave: &str) -> PathBuf {
    results.join(wave).join("wave.json")
}

/// The names of the waves that were planned here.
pub fn planned(results: &Path) -> Vec<String> {
    let folders = std::fs::read_dir(results).into_iter().flatten().flatten();
    let names = folders.map(|e| e.file_name().to_string_lossy().into_owned());
    let mut names: Vec<String> = names
        .filter(|wave| stored_at(results, wave).is_file())
        .collect();
    names.sort();
    names
}
