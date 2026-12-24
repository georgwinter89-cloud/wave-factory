//! What `plan` finds in a wave file, without writing anything.

use super::args::{self, PointArgs, Ports};
use super::points::{self, Undecided};
use super::{WaveFile, check};
use crate::config::{Config, Size};
use crate::fail::{Res, broken};
use crate::files;
use crate::git;
use crate::notes::{self, Spec};
use crate::project::{Project, lane_of};
use crate::shapes::{self, SPEC};

/// A wave file against the project as it is now.
#[derive(Debug)]
pub struct Look {
    /// The file's, or the project's own when it names none.
    pub size: Size,
    /// Open points that lanes which are in would build. The owner decides them.
    pub open: Vec<Undecided>,
    /// Everything else that `plan` refuses, in its words.
    pub problems: Vec<String>,
    /// The commit to start from.
    pub(super) base: Option<String>,
    /// Those of each lane of the file.
    pub(super) ports: Option<Vec<Ports>>,
    /// What each lane of the file builds.
    pub(super) points: Vec<Vec<PointArgs>>,
    /// Whether the specification has any point.
    pub(super) has_spec: bool,
}

impl Look {
    /// Every reason why the wave cannot start.
    pub fn refusals(&self) -> Vec<String> {
        let open = self.open.iter().map(Undecided::to_string);
        self.problems.iter().cloned().chain(open).collect()
    }
}

/// What the texts alone tell: the wave's file, the specification if there is one, and the project's settings.
pub fn look_at(wave: &WaveFile, spec: Option<&Spec>, config: &Config) -> Look {
    let size = wave.size.unwrap_or(config.wave.size);
    let mut problems = check::check(wave, size, config);
    let found = points::find(wave, spec);
    problems.extend(found.problems);
    let ports = args::ports(wave, config);
    let ports = ports.map_err(|why| problems.push(why)).ok();
    Look {
        size,
        open: found.open,
        problems,
        base: None,
        ports,
        points: found.of_lanes,
        has_spec: spec.is_some_and(|spec| !spec.points.is_empty()),
    }
}

/// Looks at the project's main checkout, committed or not.
pub fn look(p: &Project, wave: &WaveFile) -> Res<Look> {
    let spec = files::text(&p.root.join(SPEC))?.map(|text| notes::spec(&text));
    let mut look = look_at(wave, spec.as_ref(), &p.config);
    let problems = &mut look.problems;
    if check::wave_name(&wave.wave).is_ok()
        && let Some(why) = used(p, &wave.wave)?
    {
        problems.push(format!(
            "the wave name {:?} is used already ({why}): take another",
            wave.wave
        ));
    }
    look.base = base(p, &wave.base)?.map_err(|why| problems.push(why)).ok();
    // Before a wave the desk can still put them right; its agents may not touch most of these files.
    let notes = shapes::wrong(&p.root).unwrap_or_default();
    problems.extend(shapes::some(notes));
    Ok(look)
}

/// The commit to start from, or why there is none.
fn base(p: &Project, name: &str) -> Res<Result<String, String>> {
    let Some(commit) = git::commit(&p.root, name)? else {
        return Ok(Err(format!("base: {}", git::no_commit(&p.root, name)?)));
    };
    // The lanes' worktrees are made from it, and every command in them looks for the config.
    let config = git::read(
        &p.root,
        &["ls-tree", "--name-only", &commit, "--", crate::config::FILE],
    )?;
    if config.is_empty() {
        return Ok(Err(format!(
            "base {name:?} has no {}: commit it first",
            crate::config::FILE
        )));
    }
    Ok(Ok(commit))
}

/// Where the wave's name was used before, None when it is free. A stored plan alone does not count: the desk plans
/// again until the owner says go.
pub fn used(p: &Project, wave: &str) -> Res<Option<String>> {
    let branches = git::read(
        &p.root,
        &[
            "for-each-ref",
            "--format=%(refname:lstrip=2)",
            "refs/heads/int",
            "refs/heads/lane",
        ],
    )?;
    if let Some(branch) = branches
        .lines()
        .find(|b| lane_of(b).is_some_and(|l| l.wave == wave))
    {
        return Ok(Some(format!("there is a branch {branch}")));
    }
    if git::merged_waves(&p.root, &p.config.project.main)?
        .iter()
        .any(|w| w == wave)
    {
        return Ok(Some("it is merged".into()));
    }
    let results = p.results().join(wave);
    let ran = match std::fs::read_dir(&results) {
        Ok(entries) => entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("gate-")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(broken(format!("cannot read {}: {e}", results.display()))),
    };
    Ok(ran.then(|| format!("a gate ran for it, {}", results.display())))
}
