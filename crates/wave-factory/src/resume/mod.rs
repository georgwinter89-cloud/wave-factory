//! `resume`: takes up a wave whose run stopped. It goes by the agents' labels. The Workflow tool's own resume compares
//! the calls in their order, and lanes that run side by side do not come back in the order they once had.

mod journal;
mod keep;
mod last;
mod rescue;
mod script;

use crate::desk;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files;
use crate::git;
use crate::out;
use crate::project::Project;
use crate::transcripts::discover;
use crate::transcripts::json::text;
use crate::wavefile::args::{self, Args};
use crate::wavefile::check;
use keep::Kept;
use last::{Last, Trouble};
use std::path::Path;

/// The scripts are written again whenever they are needed, and hold what agents said.
const KEPT_OUT: &str = "/factory/waves/*.resume.js";

pub fn resume(p: &Project, wave: &str, run: Option<&str>, claude: Option<&Path>) -> Res<u8> {
    let what = "wave-factory resume";
    desk::not_an_agent(what)?;
    desk::in_main_checkout(p, what)?;
    check::wave_name(wave).map_err(broken)?;
    if run.is_some_and(|id| !discover::valid_run(id)) {
        return Err(broken("--run wants a run's id, like wf_0a1b2c3d-4e5"));
    }
    if git::merged_waves(&p.root, &p.config.project.main)?
        .iter()
        .any(|w| w == wave)
    {
        return Err(refused(format!("the wave {wave} is merged already")));
    }
    let claude = discover::claude_dir(claude).map_err(broken)?;
    let mut newer = last::all(p, wave, &claude);
    // Any of them may be at work, also one that was not asked for.
    newer.iter().try_for_each(last::is_over)?;
    let mut last = newer.split_off(choose(p, wave, run, &claude, &newer)?);
    let mut last = last.swap_remove(0);
    pass_over(newer)?;
    if let Some(Trouble::Unreadable(why) | Trouble::NoScript(why)) = last.trouble.take() {
        return Err(why);
    }
    let plan = arguments(p, wave, &last)?;
    last::nobody_works(&plan)?;

    let works = journal::read(&last.journal, last.args.as_ref());
    let kept = keep::sort(&works, &plan);
    is_unfinished(&last, &kept)?;
    let left = rescue::look(&plan, &works, &p.config.patterns()?)?;
    let notes = rescue::save(&left, &plan, &last.at.id, &kept)?;
    let script = script::write(&plan, &kept, &notes).map_err(|size| {
        refused(format!(
            "the answers make a script of {} KB, and the Workflow tool takes {} KB: this run cannot be taken over. What \
             lay uncommitted in the worktrees is committed there. Everybody has to start again, and each builder goes on \
             from what is on its branch: {}",
            size.div_ceil(1000),
            script::LIMIT / 1000,
            stored(p, wave)
        ))
    })?;
    // Each run has a script of its own: the one that a later run began with must stay as it was.
    let name = format!("factory/waves/{wave}.{}.resume.js", last.at.id);
    let file = p.root.join(name);
    git::exclude(&p.root, KEPT_OUT)?;
    files::make_folder(&p.root.join("factory/waves"))?;
    files::replace_private(&file, &script.text)?;
    tell(&last, &kept, works.skipped, &script);
    out::say(format!(
        "wrote {}. Start it without any args:",
        file.display()
    ));
    let path = serde_json::to_string(&file).expect("a path that is text");
    out::plain(format!("Workflow({{ scriptPath: {path} }})"));
    Ok(0)
}

/// Which of the wave's runs is to go on: the named one, else the last that started an agent.
fn choose(p: &Project, wave: &str, run: Option<&str>, claude: &Path, all: &[Last]) -> Res<usize> {
    if let Some(id) = run {
        return all.iter().position(|r| r.at.id == id).ok_or_else(|| {
            broken(format!(
                "{id} is no run of the wave {wave} in {}",
                claude.display()
            ))
        });
    }
    all.iter().position(|r| r.has_begun).ok_or_else(|| {
        refused(format!(
            "no run of the wave {wave} was found in {}. If Claude Code keeps its transcripts elsewhere, name the \
             folder with --claude-dir. Without a run there is nothing to take over: {}",
            claude.display(),
            stored(p, wave)
        ))
    })
}

/// The way that is left when no run can be taken over.
fn stored(p: &Project, wave: &str) -> String {
    let file = args::stored_at(&p.results(), wave);
    if file.is_file() {
        return format!(
            "start the wave with its stored arguments, {}",
            file.display()
        );
    }
    let planned = args::planned(&p.results());
    format!(
        "no plan of a wave {wave} is stored here either, so look at the name. Planned waves: {}",
        out::known(planned.iter().map(String::as_str))
    )
}

/// Runs of the wave that are newer than the one to go on with: a finished one ends the matter, and so does one that may
/// be finished, because nobody can read how it ended.
fn pass_over(newer: Vec<Last>) -> Res<()> {
    if let Some(done) = newer.iter().find(|r| r.is_done()) {
        return Err(refused(format!(
            "the newer run {} of this wave is done: read its result, in {}",
            done.at.id,
            done.result()
        )));
    }
    for run in newer.into_iter().filter(|r| r.has_begun) {
        let why = match run.trouble {
            Some(Trouble::Unreadable(why)) => return Err(why),
            Some(Trouble::NoScript(why)) => format!(" ({why})"),
            None => String::new(),
        };
        out::say(format!(
            "the run {} is newer, and its answers are not used{why}",
            run.at.id
        ));
    }
    Ok(())
}

/// What the run was started with; the stored plan where its transcript does not say.
fn arguments(p: &Project, wave: &str, last: &Last) -> Res<Args> {
    if let Some(args) = &last.args {
        return serde_json::from_value(args.clone())
            .or_broken(|| format!("the arguments of {}", last.at.id));
    }
    Args::stored(&p.results(), wave)?
        .ok_or_else(|| refused(format!("nothing is taken over: {}", stored(p, wave))))
}

/// Refuses a run that has nothing left to do.
fn is_unfinished(last: &Last, kept: &Kept) -> Res<()> {
    let status = last.record.as_ref().map(|r| text(r, "status"));
    if last.is_done() || (status == Some("completed") && kept.again.is_empty()) {
        return Err(refused(format!(
            "the run {} came to its end and nobody would start again: read its result, in {}",
            last.at.id,
            last.result()
        )));
    }
    Ok(())
}

fn tell(last: &Last, kept: &Kept, skipped: usize, script: &script::Script) {
    let dropped = |label: &&String| script.dropped.contains(label);
    let have: Vec<&str> = kept
        .have
        .keys()
        .filter(|l| !dropped(l))
        .map(String::as_str)
        .collect();
    out::say(format!(
        "the run {}: {} taken over: {}",
        last.at.id,
        out::count(have.len(), "answer"),
        out::known(have.iter().copied())
    ));
    let mut again: Vec<String> = kept
        .again
        .iter()
        .map(|(l, why)| format!("{l} ({why})"))
        .collect();
    again.extend(
        script
            .dropped
            .iter()
            .map(|l| format!("{l} (its map is too large)")),
    );
    out::say(format!(
        "starts again: {}; and whoever had not started yet",
        out::known(again.iter().map(String::as_str))
    ));
    let list = |labels: &[String]| out::known(labels.iter().map(String::as_str));
    if !kept.lost.is_empty() {
        out::say(format!(
            "stays lost, because the work went on without it: {}",
            list(&kept.lost)
        ));
    }
    if !script.emptied.is_empty() {
        out::say(format!(
            "the script has a size limit, so these maps were left out; their builders have answered: {}",
            list(&script.emptied)
        ));
    }
    if skipped > 0 {
        out::say(format!(
            "{} of the run's journal could not be read; an agent whose answer stood there starts again",
            out::count(skipped, "line")
        ));
    }
}
