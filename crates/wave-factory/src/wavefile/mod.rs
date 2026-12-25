//! `plan`: a wave file, checked before any agent starts, and the arguments for the workflow made from it. Wellenblick asks the
//! same of a wave that has not started: [`look`] writes nothing.

pub(crate) mod args;
pub(crate) mod check;
mod count;
mod look;
mod parse;
mod points;
mod rules;
mod switch;

use crate::fail::{OrBroken, Res, refused};
use crate::out;
use crate::project::Project;
use crate::shapes::SPEC;
use args::Args;
use std::path::Path;

pub use crate::transcripts::labels::INTEGRATOR;
pub use count::{Agents, agents};
pub use look::{Look, look, look_at, used};
pub use parse::{LaneEntry, WaveFile};
pub use points::Undecided;
pub use switch::{SwitchedLanes, switch_lane, switch_size};

/// The command `plan`.
pub(crate) fn plan(p: &Project, file: &Path) -> Res<u8> {
    let text =
        std::fs::read_to_string(file).or_broken(|| format!("cannot read {}", file.display()))?;
    let wave = WaveFile::parse(&text).or_broken(|| file.display().to_string())?;
    let look = look(p, &wave)?;
    let refusals = look.refusals();
    let (Some(base), Some(ports), true) = (look.base, look.ports, refusals.is_empty()) else {
        let list: Vec<String> = refusals.iter().map(|e| format!("\n{e}")).collect();
        return Err(refused(format!("the wave cannot start:{}", list.concat())));
    };
    let off = wave.lanes.iter().filter(|lane| lane.off);
    let off: Vec<String> = off.map(|l| format!("  {:<4}  {}", l.id, l.title)).collect();
    let rules = rules::at(p, &base)?;
    let has_rules = rules.is_there;
    let args = Args::fill(wave, look.size, base, has_rules, ports, look.points, p);
    p.make_state()?;
    args.store(&p.results())?;
    table(&args, &off, look.has_spec);
    if let Some(note) = rules.note {
        out::note(note);
    }
    out::plain(serde_json::to_string_pretty(&args).expect("plain data"));
    Ok(0)
}

/// The plan for a person, beside the arguments on standard output.
fn table(args: &Args, off: &[String], has_spec: bool) {
    let agents = agents(args.size, args.lanes.len(), args.lenses.len());
    let agents = agents.expect("the check has counted the lanes");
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
        if !lane.points.is_empty() {
            let ids: Vec<&str> = lane.points.iter().map(|p| p.id.as_str()).collect();
            out::plain_note(format!("        builds {}", ids.join(", ")));
        }
    }
    for lane in off {
        out::plain_note(format!("{lane} (off: not in this wave)"));
    }
    if let Some(joins) = &args.integrator {
        out::plain_note(format!(
            "  {:<4}  joins the lanes on {}",
            joins.id, joins.branch
        ));
    }
    let without = args.lanes.iter().filter(|lane| lane.points.is_empty());
    let without: Vec<&str> = without.map(|lane| lane.id.as_str()).collect();
    if has_spec && !without.is_empty() {
        out::note(format!(
            "no point of {SPEC} is named in `spec` of: {}",
            without.join(", ")
        ));
    }
    out::note(format!(
        "agents: at least {} when every lane finishes and no check finds anything, at most {}",
        agents.least, agents.most
    ));
}
