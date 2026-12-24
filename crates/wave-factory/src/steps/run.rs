//! One step: a `run` line in a worktree.

use super::record::StepRecord;
use super::transcript::Transcript;
use crate::config::{Part, Step};
use crate::fail::{OrBroken, Res};
use crate::locks::Lock;
use crate::out;
use crate::supervise::{self, Output, Stop};
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

/// Set for everything that runs with the gate's lock, with the project's state folder: a gate inside it would wait for
/// itself.
pub const INSIDE: &str = "WAVE_FACTORY_GATE";
/// The wave that a command belongs to. The workflow sets it for its agents, the gate for its steps.
pub const WAVE: &str = "WAVE_FACTORY_WAVE";
/// The gate's part that a step belongs to, `a` or `b`.
pub const PART: &str = "WAVE_FACTORY_GATE_PART";

/// The gate that a step runs in. The step and all it starts are told.
pub struct Gate<'a> {
    pub state: &'a Path,
    pub wave: &'a str,
    pub part: Part,
}

pub struct Done {
    pub record: StepRecord,
    /// The signal that stopped the step: the run ends here.
    pub signal: Option<i32>,
}

impl Done {
    pub fn is_green(&self) -> bool {
        self.record.is_green() && self.signal.is_none()
    }
}

pub fn step(
    step: &Step,
    folder: &Path,
    gate: Option<&Gate>,
    lock: Option<&Lock>,
    log: &mut dyn Write,
) -> Res<Done> {
    out::say(format!("step {}: {}", step.name, step.run));
    let doing = || format!("cannot run the step {:?}", step.name);
    writeln!(log, "== {}: {}", step.name, step.run).or_broken(doing)?;
    let mut shell = Command::new("sh");
    shell
        .args(["-c", &step.run])
        .current_dir(folder)
        .env("CARGO_TERM_COLOR", "never");
    if let Some(gate) = gate {
        shell
            .env(INSIDE, gate.state)
            .env(WAVE, gate.wave)
            .env(PART, gate.part.word());
    }
    let started = Instant::now();
    let mut transcript = Transcript::new(log);
    let ended = supervise::run(
        shell,
        lock,
        None,
        Output::To(&mut |bytes| transcript.feed(bytes)),
    )
    .or_broken(doing)?;
    let seconds = (started.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    let summary = transcript
        .finish()
        .or_broken(|| format!("cannot write the log of the step {:?}", step.name))?;
    let signal = match ended.stopped {
        Some(Stop::Signal(signal)) => Some(signal),
        Some(Stop::Deadline) | None => None,
    };
    let record = StepRecord {
        name: step.name.clone(),
        run: step.run.clone(),
        exit: ended.exit,
        seconds,
        warnings: summary.warnings,
    };
    let done = Done { record, signal };
    if done.record.exit != 0 {
        summary.show_tail();
    } else if done.record.warnings > 0 {
        summary.show_warnings();
    }
    if let Some(left) = ended.left {
        out::say(format!("step {}: {left}", step.name));
    }
    out::say(format!(
        "step {}: exit {}, {}, {seconds} s",
        step.name,
        ended.exit,
        out::count(summary.warnings, "warning")
    ));
    Ok(done)
}
