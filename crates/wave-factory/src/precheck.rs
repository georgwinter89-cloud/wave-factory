//! `precheck`: the quick steps a lane runs before its report. No lock: lanes run it beside each other.

use crate::fail::{OrBroken, Res, broken};
use crate::files;
use crate::out;
use crate::project::Project;
use crate::signals;
use crate::steps::run;
use std::fs::File;

pub fn precheck(p: &Project) -> Res<u8> {
    if p.config.precheck.is_empty() {
        return Err(broken(
            "wave-factory.toml has no [[precheck]] step: there is nothing to run",
        ));
    }
    let folder = p.state.join("precheck");
    p.make_state()?;
    files::make_folder(&folder)?;
    let name = p
        .here
        .file_name()
        .map_or("root".into(), |n| n.to_string_lossy().into_owned());
    let path = folder.join(format!("{name}.log"));
    let mut log = File::create(&path).or_broken(|| format!("cannot write {}", path.display()))?;
    signals::watch();
    let mut red = Vec::new();
    for step in &p.config.precheck {
        let done = run::step(step, &p.here, None, None, &mut log)?;
        if !done.is_green() {
            red.push(match done.record.warnings {
                0 => step.name.clone(),
                n => format!("{} ({})", step.name, out::count(n, "warning")),
            });
        }
        if let Some(signal) = done.signal.or(signals::caught()) {
            out::verdict(
                false,
                format!(
                    "precheck was stopped by {}, {}",
                    signals::name(signal),
                    path.display()
                ),
            );
            return Ok(128 + signal as u8);
        }
    }
    let text = if red.is_empty() {
        out::count(p.config.precheck.len(), "step")
    } else {
        red.join(", ")
    };
    Ok(out::verdict(
        red.is_empty(),
        format!("precheck: {text}, {}", path.display()),
    ))
}
