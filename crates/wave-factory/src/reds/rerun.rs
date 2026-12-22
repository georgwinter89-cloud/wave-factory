//! `reds rerun`: whether a red test is red on its own or only beside other work.

use crate::fail::{OrBroken, Res, broken};
use crate::gate;
use crate::locks::Lock;
use crate::out;
use crate::project::Project;
use crate::signals;
use crate::steps::run::INSIDE;
use crate::steps::transcript::Transcript;
use crate::supervise::{self, Output, Stop};
use std::process::Command;

const TIMES: usize = 3;

/// Runs the command three times, with the gate's lock, so that no gate runs beside it and spoils the answer.
pub fn rerun(p: &Project, command: &[String]) -> Res<u8> {
    let (program, arguments) = command
        .split_first()
        .ok_or_else(|| broken("no command to run"))?;
    let shown = command.join(" ");
    gate::not_inside(p, "reds rerun")?;
    p.make_state()?;
    let lock = Lock::take(&p.gate_lock(), "the gate", &format!("reds rerun {shown}"))?;
    signals::watch();
    let mut green = 0;
    for n in 1..=TIMES {
        out::say(format!("run {n} of {TIMES}: {shown}"));
        let mut run = Command::new(program);
        run.args(arguments)
            .env("CARGO_TERM_COLOR", "never")
            .env(INSIDE, &p.state);
        let mut nowhere = std::io::sink();
        let mut transcript = Transcript::new(&mut nowhere);
        let ended = supervise::run(
            run,
            Some(&lock),
            None,
            Output::To(&mut |bytes| transcript.feed(bytes)),
        )
        .or_broken(|| format!("cannot run {program}, so there is no verdict"))?;
        let summary = transcript
            .finish()
            .or_broken(|| "cannot read the output".into())?;
        if let Some(Stop::Signal(signal)) = ended.stopped {
            out::say(format!("stopped by {}: no verdict", signals::name(signal)));
            return Ok(128 + signal as u8);
        }
        if let Some(left) = ended.left {
            out::say(left);
        }
        if ended.exit != 0 {
            summary.show_tail();
            // Only cargo's own words can be read this way; of any other program the exit code is the answer.
            if summary.gave_up && shown.contains("cargo") {
                return Err(broken(
                    "cargo gave up before any test ran, so there is no verdict: repair the command or the build first",
                ));
            }
        } else if summary.no_test_ran {
            return Err(broken(
                "the command ran no test at all, so its green says nothing: check the test's name, and whether it is \
                 ignored (`-- --ignored`)",
            ));
        } else {
            green += 1;
        }
        out::say(format!("run {n} of {TIMES}: exit {}", ended.exit));
    }
    if green == TIMES {
        out::say(format!(
            "load: green {TIMES} of {TIMES} alone, so it is red only beside other work"
        ));
        Ok(0)
    } else {
        out::say(format!(
            "real: green only {green} of {TIMES} alone, so the red is its own"
        ));
        Ok(1)
    }
}
