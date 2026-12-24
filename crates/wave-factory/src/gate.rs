//! `gate`: the tests that decide whether a wave's result may be merged, one run at a time in the whole project.

use crate::clock;
use crate::config::{Part, Step};
use crate::desk;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::git;
use crate::locks::Lock;
use crate::machine;
use crate::out;
use crate::project::{Lane, Project};
use crate::reds;
use crate::shapes;
use crate::signals;
use crate::space;
use crate::steps::record::{self, Record, StepRecord};
use crate::steps::run::{self, INSIDE};
use crate::wavefile::{self, args::Args};
use std::fs::File;
use std::path::Path;

/// Runs the parts one after the other; each leaves its own record.
pub fn gate(p: &Project, asked: Option<Part>, wave: &str) -> Res<u8> {
    wavefile::check::wave_name(wave).map_err(broken)?;
    let what = format!("gate {}", asked.map_or("all", Part::word));
    parts_of(p, asked)?;
    allowed(p, asked, &what, wave)?;
    not_inside(p, &what)?;
    desk::clean(p)?;
    p.make_state()?;
    let who = format!("{what} of wave {wave} in {}", p.here.display());
    let lock = Lock::take(&p.gate_lock(), "the gate", &who)?;
    signals::watch();
    // Read again: this run may have waited an hour, and the worktree has gone on.
    let p = &Project::find(&p.here)?;
    let parts = parts_of(p, asked)?;
    let mut worst = 0;
    let mut said = Vec::new();
    for part in parts {
        let done = one_part(p, part, wave, &lock)?;
        worst = worst.max(done.0);
        said.push(done.1);
        if done.0 > 1 {
            break;
        }
    }
    out::verdict(worst == 0, said.join("; "));
    Ok(worst)
}

/// The steps of the part here, and those of main that this worktree's config does not have: the wave changed or dropped
/// them, or main got them later. They run as well: a wave could else make a red gate green by changing the gate.
fn steps_of(p: &Project, part: Part) -> (Vec<Step>, Vec<Step>) {
    let own = p.config.steps(part).to_vec();
    let main = p.main_config.as_ref().map_or(&[][..], |c| c.steps(part));
    let lost = main.iter().filter(|m| own.iter().all(|o| o.run != m.run));
    let lost = lost.map(|m| Step {
        name: format!("{} (as on {})", m.name, p.config.project.main),
        run: m.run.clone(),
    });
    let lost = lost.collect();
    (own, lost)
}

/// The parts to run; asking for steps that do not exist is no green.
fn parts_of(p: &Project, asked: Option<Part>) -> Res<Vec<Part>> {
    let has_steps = |part: Part| {
        let (own, lost) = steps_of(p, part);
        !own.is_empty() || !lost.is_empty()
    };
    let parts = match asked {
        Some(part) if !has_steps(part) => {
            return Err(broken(format!(
                "wave-factory.toml has no [[gate.{}]] step: there is nothing to run",
                part.word()
            )));
        }
        Some(part) => vec![part],
        None => [Part::A, Part::B]
            .into_iter()
            .filter(|part| has_steps(*part))
            .collect(),
    };
    if parts.is_empty() {
        return Err(broken(
            "wave-factory.toml has no [[gate.a]] and no [[gate.b]] step: there is nothing to run",
        ));
    }
    Ok(parts)
}

/// A gate or a rerun started by a gate or a rerun would wait for the lock that its own run holds.
pub fn not_inside(p: &Project, what: &str) -> Res<()> {
    if std::env::var_os(INSIDE).is_some_and(|state| state == p.state.as_os_str()) {
        return Err(broken(format!(
            "`{what}` was started by a run that holds the gate's lock and would wait for itself for ever"
        )));
    }
    Ok(())
}

/// Part A belongs to whoever finishes the wave's result, everything else to the desk. In a lane's worktree the gate
/// runs only when that lane's branch is the wave's result, and outside of lanes only in the main checkout.
fn allowed(p: &Project, asked: Option<Part>, what: &str, wave: &str) -> Res<()> {
    let Some(lane) = &p.lane else {
        desk::not_an_agent(what)?;
        return desk::in_main_checkout(p, what);
    };
    if lane.wave != wave {
        return Err(refused(format!(
            "this is a worktree of wave {}, not of {wave}",
            lane.wave
        )));
    }
    if !holds_result(p, lane)? {
        return Err(refused(format!(
            "`{what}` runs where the wave's result is, and {} is the worktree of lane {}: run `wave-factory precheck` and \
             the tests of your files here",
            p.here.display(),
            lane.id
        )));
    }
    if asked == Some(Part::A) {
        Ok(())
    } else {
        desk::not_an_agent(what)
    }
}

/// Whether the wave's result is that lane's branch: the integrator's, or the only lane's when nobody joins.
fn holds_result(p: &Project, lane: &Lane) -> Res<bool> {
    if lane.id == wavefile::INTEGRATOR {
        return Ok(true);
    }
    let Some(args) = Args::stored(&p.results(), &lane.wave)? else {
        return Ok(false);
    };
    Ok(args.integrator.is_none() && args.lanes.iter().any(|l| l.id == lane.id))
}

/// Exit code and what the last line says about this part.
fn one_part(p: &Project, part: Part, wave: &str, lock: &Lock) -> Res<(u8, String)> {
    desk::clean(p)?;
    space::need_free(p.config.gate.min_free_gb, &[&p.here, &p.state])?;
    let commit = git::head(&p.here)?;
    let folder = record::claim(&p.results(), wave, part)?;
    let mut record = Record {
        part,
        commit: commit.clone(),
        branch: git::branch(&p.here)?,
        dirty: false,
        wave: wave.into(),
        start: clock::now_ms(),
        end: None,
        exit: None,
        steps: Vec::new(),
    };
    record.save(&folder)?;
    out::say(format!(
        "gate part {} of {} on {}",
        part.word(),
        &commit[..12],
        record.branch.as_deref().unwrap_or("no branch")
    ));
    if part == Part::B {
        say_others();
    }
    let (own, lost) = steps_of(p, part);
    let steps = [&own[..], &lost[..]].concat();
    let ran = run_steps(p, part, &steps, lock, &folder, &mut record);
    // Whatever happened, the record gets its end: an open one looks like a run that still goes on.
    let changed = left_changes(p, &commit);
    record.dirty = !matches!(&changed, Ok(None));
    record.end = Some(clock::now_ms());
    record.exit = Some(match &ran {
        Ok(Some(signal)) => 128 + signal,
        Ok(None) if !record.dirty && record.steps.iter().all(StepRecord::is_green) => 0,
        _ => 1,
    });
    record.save(&folder)?;
    let stopped = ran?;
    if let Some(change) = changed? {
        out::say(format!(
            "the run changed the worktree ({change}): what it tested is not the commit"
        ));
    }
    let file = folder.join("run.json");
    let named = format!("gate part {}", part.word());
    let text = match stopped {
        Some(signal) => format!(
            "{named} was stopped by {}, {}",
            signals::name(signal),
            file.display()
        ),
        None => format!(
            "{named}{}{}, {}",
            red_steps(&record),
            also_ran(p, &lost),
            file.display()
        ),
    };
    Ok((record.exit.map_or(1, |e| e as u8), text))
}

/// Part B is for a quiet computer. Whoever reads its times has to know when it was not; waiting could take for ever.
fn say_others() {
    let others: Vec<String> = machine::state().holding.iter().map(machine::said).collect();
    if !others.is_empty() {
        out::say(format!(
            "the computer is not quiet, so what part B measures may be off. At work are: {}",
            others.join("; ")
        ));
    }
}

fn run_steps(
    p: &Project,
    part: Part,
    steps: &[Step],
    lock: &Lock,
    folder: &Path,
    record: &mut Record,
) -> Res<Option<i32>> {
    let name = folder.join("run.log");
    let mut log = File::create(&name).or_broken(|| format!("cannot write {}", name.display()))?;
    if part == Part::A {
        let reds = reds::check_file(&p.here);
        let (notes, before) = shapes::of_branch(p)?;
        if before > 0 {
            out::say(format!(
                "{} in factory/ of another form stood there before this branch; `wave-factory notes` names them, and \
                 `plan` wants them right",
                out::count(before, "line")
            ));
        }
        own_step(record, "known reds", "wave-factory reds check", &reds);
        own_step(record, "notes", "wave-factory notes", &notes);
        record.save(folder)?;
    }
    let wave = record.wave.clone();
    let gate = run::Gate {
        state: &p.state,
        wave: &wave,
        part,
    };
    for step in steps {
        if let Some(signal) = signals::caught() {
            return Ok(Some(signal));
        }
        let done = run::step(step, &p.here, Some(&gate), Some(lock), &mut log)?;
        record.steps.push(done.record);
        record.save(folder)?;
        if done.signal.is_some() {
            return Ok(done.signal);
        }
    }
    Ok(signals::caught())
}

/// A step of the factory's own: what it found wrong, one line each.
fn own_step(record: &mut Record, name: &str, run: &str, wrong: &[String]) {
    for line in wrong {
        out::plain(format!("  {line}"));
    }
    record.steps.push(StepRecord {
        name: name.into(),
        run: run.into(),
        exit: i32::from(!wrong.is_empty()),
        seconds: 0.0,
        warnings: 0,
    });
}

/// Said beside the verdict, because the owner hears it before the yes: this branch has another gate than main.
fn also_ran(p: &Project, lost: &[Step]) -> String {
    if lost.is_empty() {
        return String::new();
    }
    let names: Vec<&str> = lost.iter().map(|s| s.name.as_str()).collect();
    format!(
        "; {}'s gate has steps that this branch does not have, so these ran too: {}",
        p.config.project.main,
        names.join(", ")
    )
}

fn red_steps(record: &Record) -> String {
    let red: Vec<String> = record
        .steps
        .iter()
        .filter_map(|s| match (s.exit, s.warnings) {
            (0, 0) => None,
            (0, n) => Some(format!("{} ({})", s.name, out::count(n, "warning"))),
            (exit, _) => Some(format!("{} (exit {exit})", s.name)),
        })
        .collect();
    match (red.is_empty(), record.dirty) {
        (true, false) => String::new(),
        (true, true) => ": the worktree changed".into(),
        (false, _) => format!(": {}", red.join(", ")),
    }
}

/// What makes the worktree something else than the commit the run began with.
fn left_changes(p: &Project, commit: &str) -> Res<Option<String>> {
    let now = git::head(&p.here)?;
    if now != commit {
        return Ok(Some(format!("it is at {} now", &now[..12])));
    }
    let changes = git::changes(&p.here)?;
    Ok((!changes.is_empty()).then(|| git::shorten(&changes)))
}
