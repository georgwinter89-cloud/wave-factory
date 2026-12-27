//! `release`: a version for the public. `dry` shows it, `publish` does it, and nothing else does.

mod checks;
mod glob;
mod history;
mod lock_files;
mod publish;
mod raised;
mod remote;
mod scan;
mod undo;
mod version;
mod version_file;
mod version_text;
mod withdrawn;

pub use checks::link_in;
pub use publish::publish;
pub use scan::{listed, uncommitted as uncommitted_secrets};
pub use version::Version;

use crate::desk;
use crate::fail::{OrBroken, Res, refused, stopped};
use crate::files;
use crate::git;
use crate::locks::Lock;
use crate::out;
use crate::project::Project;
use crate::signals;
use crate::steps::run;
use checks::Plan;
use std::fs::File;
use std::path::{Path, PathBuf};

/// Everything `publish` checks and builds, with nothing set and nothing sent.
pub fn dry(p: &Project, version: &str) -> Res<u8> {
    let what = "wave-factory release dry";
    let (p, lock) = &begin(p, what)?;
    let plan = checks::check(p, version, what)?;
    signals::watch();
    withdrawn::look(p, &plan, lock)?;
    let artifacts = build(p, &plan, lock)?;
    checks::still_there(p, &plan)?;
    let changes = git::changes(&p.root)?;
    if !changes.is_empty() {
        return Err(refused(format!(
            "the build changes the checkout ({}): what it makes belongs into .gitignore",
            git::shorten(&changes)
        )));
    }
    out::say(format!(
        "version {} would be published like this:",
        plan.version
    ));
    for file in &plan.version_files {
        out::plain(if file.is(&plan.version) {
            format!("  {} has this version already", file.shown())
        } else {
            format!("  set the version in {}", file.shown())
        });
    }
    for text in &plan.version_texts {
        out::plain(match text.places() {
            0 => format!("  {} has this version already", text.shown()),
            n => format!(
                "  set the version in {}, in {}",
                text.shown(),
                out::count(n, "place")
            ),
        });
    }
    for file in &plan.lock_files {
        out::plain(format!("  set the version in {}", file.name));
    }
    out::plain(if plan.to_set().next().is_some() {
        "  commit that"
    } else {
        "  no commit, because there is nothing to set"
    });
    out::plain(format!("  tag {}", plan.tag()));
    out::plain(format!(
        "  push {} and the tag to {}, {}",
        plan.main,
        plan.remote.name_shown(),
        plan.remote.shown()
    ));
    out::plain(format!(
        "  release on {} with {}:",
        plan.remote.repo,
        out::count(artifacts.len(), "file")
    ));
    for file in &artifacts {
        out::plain(format!("    {}", file.display()));
    }
    out::plain("  and this text:");
    for line in plan.notes.lines() {
        out::plain(format!("    {line}"));
    }
    Ok(out::verdict(
        true,
        format!(
            "release {} can be published; nothing was changed",
            plan.version
        ),
    ))
}

/// One release at a time, and no merge beside it. The project is read again, because this may have waited.
fn begin(p: &Project, what: &str) -> Res<(Project, Lock)> {
    desk::not_an_agent(what)?;
    p.make_state()?;
    let lock = Lock::take(&p.release_lock(), "the release or merge that runs", what)?;
    Ok((Project::find(&p.here)?, lock))
}

/// Where the build's log and the notes for GitHub lie.
fn folder(p: &Project) -> Res<PathBuf> {
    let folder = p.state.join("release");
    files::make_folder(&folder)?;
    Ok(folder)
}

/// Runs the build line and finds the files to attach.
fn build(p: &Project, plan: &Plan, lock: &Lock) -> Res<Vec<PathBuf>> {
    if !plan.build.is_empty() {
        let path = folder(p)?.join(format!("build-{}.log", plan.version));
        let mut log =
            File::create(&path).or_broken(|| format!("cannot write {}", path.display()))?;
        let step = crate::config::Step {
            name: "release build".into(),
            run: plan.build.clone(),
        };
        let done = run::step(&step, &p.root, None, Some(lock), &mut log)?;
        if let Some(signal) = done.signal {
            return Err(stopped(signal));
        }
        if !done.is_green() {
            return Err(refused(format!(
                "the release build is red, see {}",
                path.display()
            )));
        }
    }
    let mut found: Vec<PathBuf> = Vec::new();
    for pattern in &plan.artifacts {
        let files = glob::files(&p.root, pattern).or_broken(|| format!("artifacts {pattern:?}"))?;
        if files.is_empty() {
            return Err(refused(format!(
                "the artifacts pattern {pattern:?} matches no file"
            )));
        }
        found.extend(
            files
                .into_iter()
                .filter(|f| !found.contains(f))
                .collect::<Vec<_>>(),
        );
    }
    // A release holds its files by name alone.
    let name = |f: &Path| f.file_name().map(|n| n.to_os_string());
    if let Some(double) = found
        .iter()
        .enumerate()
        .find(|(i, f)| found[..*i].iter().any(|g| name(g) == name(f)))
    {
        return Err(refused(format!(
            "two artifacts have the same file name: {}",
            double.1.display()
        )));
    }
    Ok(found)
}
