//! `plan`: a wave file, checked before any agent starts, and the arguments for the workflow made from it.

pub mod args;
pub mod check;
mod count;
mod parse;

use crate::fail::{OrBroken, Res, broken, refused};
use crate::git;
use crate::out;
use crate::project::{Project, lane_of};
use crate::shapes;
use args::Args;
use parse::WaveFile;
use std::path::Path;

pub use crate::transcripts::labels::INTEGRATOR;

pub fn plan(p: &Project, file: &Path) -> Res<u8> {
    let text =
        std::fs::read_to_string(file).or_broken(|| format!("cannot read {}", file.display()))?;
    let wave: WaveFile = serde_json::from_str(&text).or_broken(|| file.display().to_string())?;
    let size = wave.size.unwrap_or(p.config.wave.size);
    let mut errors = check::check(&wave, size, &p.config);
    if check::wave_name(&wave.wave).is_ok()
        && let Some(why) = used(p, &wave.wave)?
    {
        errors.push(format!(
            "the wave name {:?} is used already ({why}): take another",
            wave.wave
        ));
    }
    let base = base(p, &wave.base)?;
    if let Err(why) = &base {
        errors.push(why.clone());
    }
    let ports = args::ports(&wave, &p.config);
    if let Err(why) = &ports {
        errors.push(why.clone());
    }
    // Before a wave the desk can still put them right; its agents may not touch most of these files.
    let notes = shapes::wrong(&p.root).unwrap_or_default();
    errors.extend(shapes::some(notes));
    let (Ok(base), Ok(ports), true) = (base, ports, errors.is_empty()) else {
        let list: Vec<String> = errors.iter().map(|e| format!("\n{e}")).collect();
        return Err(refused(format!("the wave cannot start:{}", list.concat())));
    };
    let args = Args::fill(wave, size, base, ports, p);
    p.make_state()?;
    args.store(&p.results())?;
    table(&args);
    out::plain(serde_json::to_string_pretty(&args).expect("plain data"));
    Ok(0)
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
fn used(p: &Project, wave: &str) -> Res<Option<String>> {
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

/// The plan for a person, beside the arguments on standard output.
fn table(args: &Args) {
    let agents = count::agents(args.size, args.lanes.len(), args.lenses.len());
    out::note(format!(
        "wave {}, size {}, from {}",
        args.wave,
        args.size.word(),
        &args.base[..12]
    ));
    for lane in &args.lanes {
        let after = lane
            .after
            .as_ref()
            .map_or(String::new(), |a| format!(", after {a}"));
        out::plain_note(format!("  {:<4}  {}", lane.id, lane.title));
        out::plain_note(format!(
            "        areas {}{after}; owns {}",
            lane.areas.join(", "),
            lane.owned.join(", ")
        ));
        if !lane.shared.is_empty() {
            out::plain_note(format!("        shares {}", lane.shared.join(", ")));
        }
    }
    if let Some(joins) = &args.integrator {
        out::plain_note(format!(
            "  {:<4}  joins the lanes on {}",
            joins.id, joins.branch
        ));
    }
    out::note(format!(
        "agents: at least {} when every lane finishes and no check finds anything, at most {}",
        agents.least, agents.most
    ));
}
