//! The wave's branches as rails: commits on lane branches and joins on the integration branch, read with git.

use crate::git;
use crate::model::{Dir, Event, Kind};
use crate::plan::Plan;
use crate::redact::Redactor;
use crate::say::{Key, Say};
use std::collections::HashSet;
use std::path::Path;
use wave_factory::project::lane_of;
use wave_factory::transcripts::labels::INTEGRATOR;

/// One branch: the lane or integrator it belongs to and its log, one `%h\t%ct\t%P\t%s` line per commit.
#[derive(Debug, Clone, PartialEq)]
pub struct BranchLog {
    pub rail: String,
    pub branch: String,
    pub lines: Vec<String>,
}

/// Whose branch it is: `lane/PA-001-parser` is lane PA's in 001-parser, `int/001-parser` the integrator's.
pub fn rail_of(branch: &str, wave: &str, integrator: &str) -> Option<String> {
    let lane = lane_of(branch).filter(|lane| lane.wave == wave)?;
    if lane.id == INTEGRATOR {
        return Some(integrator.to_string()).filter(|id| !id.is_empty());
    }
    Some(lane.id)
}

/// The wave's branches with the lane each belongs to, a lane before the lanes that start from it.
pub fn rails(repo: &Path, plan: &Plan) -> Result<Vec<(String, String)>, String> {
    let refs = [
        "for-each-ref",
        "--format=%(refname:short)",
        "refs/heads/lane",
        "refs/heads/int",
    ];
    let mut found: Vec<(usize, String, String)> = git::read(repo, &refs)?
        .lines()
        .filter_map(|b| Some((b.to_string(), rail_of(b, &plan.wave, &plan.integrator)?)))
        .map(|(b, rail)| (depth(plan, &rail), rail, b))
        .collect();
    found.sort();
    Ok(found.into_iter().map(|(_, rail, b)| (rail, b)).collect())
}

/// The commit the wave starts from, when its plan names one.
pub fn base_of(plan: &Plan) -> Option<&str> {
    let is_hash = plan.base.len() >= 7 && plan.base.chars().all(|c| c.is_ascii_hexdigit());
    is_hash.then_some(plan.base.as_str())
}

/// The most commits that are read of one branch.
pub const COMMITS: usize = 500;

/// Reads what a branch has of the wave: from the wave's first commit on, or where this repository does not have that, the
/// whole branch. `log` gets the range and whether the time has to bound it.
pub fn of_branch<T>(
    plan: &Plan,
    branch: &str,
    log: impl Fn(&str, bool) -> Result<T, String>,
) -> Result<T, String> {
    match base_of(plan) {
        Some(base) => log(&format!("{base}..{branch}"), false).or_else(|_| log(branch, true)),
        None => log(branch, true),
    }
}

/// The logs of the wave's branches between two times (ms).
pub fn logs(repo: &Path, plan: &Plan, since: i64, until: i64) -> Result<Vec<BranchLog>, String> {
    let most = COMMITS.to_string();
    // The board's window has an end, so here the time bounds every range.
    let log = |range: &str, _| {
        let (since, until) = (
            format!("--since=@{}", since / 1000),
            format!("--until=@{}", until / 1000 + 1),
        );
        let args = [
            "log",
            "--first-parent",
            "-n",
            &most,
            "--format=%h%x09%ct%x09%P%x09%s",
        ];
        git::read(repo, &[&args[..], &[&since, &until, range, "--"]].concat())
    };
    rails(repo, plan)?
        .into_iter()
        .map(|(rail, branch)| {
            Ok(BranchLog {
                lines: of_branch(plan, &branch, log)?
                    .lines()
                    .map(String::from)
                    .collect(),
                rail,
                branch,
            })
        })
        .collect()
}

/// How many lanes come before this one; the integrator comes last.
fn depth(plan: &Plan, rail: &str) -> usize {
    let mut at = rail.to_string();
    for n in 0..plan.lanes.len() {
        match plan.lanes.iter().find(|l| l.id == at) {
            Some(l) if !l.after.is_empty() => at = l.after.clone(),
            Some(_) => return n,
            None => break,
        }
    }
    plan.lanes.len()
}

/// The commits as events. A commit that a later lane inherited stays with the first branch that has it.
pub fn events(red: &Redactor, logs: &[BranchLog]) -> Vec<Event> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for log in logs {
        for l in &log.lines {
            if let Some(e) = commit(red, l, &log.branch, &log.rail)
                && seen.insert(e.call.clone())
            {
                out.push(e);
            }
        }
    }
    out.sort_by_key(|e| e.t);
    out
}

/// One commit as a ball onto the rail, or a join bringing a lane's rail into the integrator.
fn commit(red: &Redactor, line: &str, branch: &str, rail: &str) -> Option<Event> {
    let mut p = line.splitn(4, '\t');
    let (hash, time, parents) = (p.next()?, p.next()?, p.next()?);
    let subject = p.next().unwrap_or("");
    let t = time.parse::<i64>().ok()?.checked_mul(1000)?;
    let joined = joined_lane(subject).filter(|_| parents.split_whitespace().count() > 1);
    let (target, say) = match joined {
        Some(lane) => (
            format!("join:{lane}>{rail}"),
            Say::new(Key::Joins).with("what", lane).with("into", rail),
        ),
        None => (
            format!("rail:{rail}"),
            Say::new(Key::CommitOn).with("what", red.line(branch, 60)),
        ),
    };
    let mut e = Event::new(t, "git", Kind::Git, Dir::Out, &target, say);
    e.detail = format!("{} {}", red.line(hash, 12), red.line(subject, 110));
    e.size = subject.len() as u64 + 200;
    e.ok = Some(true);
    e.call = red.line(hash, 12);
    Some(e)
}

/// The lane a merge commit names: `Merge lane/PA-001-parser`, or git's own `Merge branch 'lane/PA-001-parser' into …`.
fn joined_lane(subject: &str) -> Option<String> {
    let rest = &subject[subject.find("lane/")? + 5..];
    let id: String = rest
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    (!id.is_empty()).then_some(id)
}
