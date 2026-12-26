//! Which files belong to which lane: what the plan says, what the desk allowed on the way, and what the lanes' commits
//! changed of it. Paths are compared as git names them and hidden only afterwards.

use super::{Kind, Message, Talk};
use crate::changes::{Commits, shown};
use crate::plan::Plan;
use crate::redact::Redactor;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use wave_factory::project::plain;

/// The most paths of one list.
const MOST: usize = 500;

/// cargo writes it in every lane.
const EVERYBODYS: &str = "Cargo.lock";

#[derive(Serialize, Debug)]
pub struct LaneFiles {
    lanes: Vec<Lane>,
    /// What a lane changed although nobody gave it the file; nothing when it is not known what belongs to the lanes, or
    /// what the desk allowed.
    foreign: Option<Vec<Foreign>>,
    /// Git had more to tell than was read, or a list here is not whole.
    cut: bool,
}

#[derive(Serialize, Debug)]
struct Lane {
    id: String,
    /// Nothing when no plan tells it.
    owned: Option<Vec<Place>>,
    shared: Option<Vec<Place>>,
    allowed: Vec<Place>,
}

/// A file or a folder of a lane.
#[derive(Serialize, Debug)]
struct Place {
    path: String,
    /// A commit of this lane changed it, or something in it.
    changed: bool,
    /// The other lanes that may change it, too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    with: Vec<String>,
    /// The message that allowed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    n: Option<u64>,
}

#[derive(Serialize, Debug)]
struct Foreign {
    lane: String,
    path: String,
}

/// A path of the plan with what it is from the checkout on.
struct PlannedPath<'a> {
    text: &'a str,
    path: PathBuf,
}

/// `./src` is `src`, and `.` is everything.
fn planned_paths<'a>(inside: &str, list: &'a [String]) -> Vec<PlannedPath<'a>> {
    list.iter()
        .map(|text| PlannedPath {
            text,
            path: plain(&Path::new(inside).join(text)),
        })
        .collect()
}

/// `crates/co` does not hold `crates/core`: whole names are compared, as `wave-factory plan` does.
fn touch(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

pub fn lane_files(
    red: &Redactor,
    inside: &str,
    plan: &Plan,
    talk: &Talk,
    commits: &Commits,
) -> LaneFiles {
    let mut changed: BTreeMap<&str, BTreeSet<PathBuf>> = BTreeMap::new();
    for c in &commits.list {
        let its = changed.entry(&c.lane).or_default();
        its.extend(c.files.iter().map(|f| PathBuf::from(&f.path)));
    }
    let of_plan: Vec<_> = plan
        .lanes
        .iter()
        .map(|l| {
            let files = plan.files.get(&l.id);
            let both = files.map(|f| {
                (
                    planned_paths(inside, &f.owned),
                    planned_paths(inside, &f.shared),
                )
            });
            (l.id.as_str(), both)
        })
        .collect();
    let (mut lanes, mut foreign, mut cut) = (Vec::new(), Vec::new(), commits.cut);
    let is_known = of_plan.iter().any(|(_, files)| files.is_some());
    for (id, files) in &of_plan {
        let none = BTreeSet::new();
        let its = changed.get(id).unwrap_or(&none);
        let is_changed = |path: &Path| its.iter().any(|f| f.starts_with(path));
        let may_too = |path: &Path| -> Vec<String> {
            let others = of_plan.iter().filter(|(other, _)| other != id);
            let has = |files: &Option<(Vec<PlannedPath>, Vec<PlannedPath>)>| {
                let all = files
                    .iter()
                    .flat_map(|(owned, shared)| owned.iter().chain(shared));
                all.into_iter().any(|g| touch(&g.path, path))
            };
            let others = others.filter(|(_, files)| has(files));
            others.map(|(other, _)| other.to_string()).collect()
        };
        let place = |g: &PlannedPath, with: Vec<String>| Place {
            path: red.redact(g.text),
            changed: is_changed(&g.path),
            with,
            n: None,
        };
        let leaves: Vec<&Message> = (talk.messages.iter())
            .filter(|m| m.kind == Kind::Allow && m.to == *id)
            .collect();
        let allowed = leaves.iter().flat_map(|m| {
            m.files.iter().zip(&m.paths).map(|(path, raw)| Place {
                path: path.clone(),
                changed: is_changed(raw),
                with: Vec::new(),
                n: Some(m.n),
            })
        });
        let (owned, shared) = match files {
            Some((owned, shared)) => {
                // What stands in both lists is shared.
                let is_own = |g: &&PlannedPath| !shared.iter().any(|s| s.path == g.path);
                let own = owned.iter().filter(is_own);
                let own: Vec<Place> = own.map(|g| place(g, Vec::new())).collect();
                let both = shared.iter().map(|g| place(g, may_too(&g.path)));
                (Some(own), Some(both.collect::<Vec<_>>()))
            }
            None => (None, None),
        };
        let mut lane = Lane {
            id: id.to_string(),
            owned,
            shared,
            allowed: allowed.collect(),
        };
        let lists = [&mut lane.owned, &mut lane.shared];
        let lists = lists.into_iter().flatten().chain([&mut lane.allowed]);
        for list in lists {
            cut |= list.len() > MOST;
            list.truncate(MOST);
        }
        lanes.push(lane);
        let Some((owned, shared)) = files else {
            continue;
        };
        let may = |f: &Path| {
            let planned = owned.iter().chain(shared).any(|g| f.starts_with(&g.path));
            planned
                || leaves
                    .iter()
                    .flat_map(|m| &m.paths)
                    .any(|p| f.starts_with(p))
        };
        let is_foreign = |f: &&PathBuf| f.file_name().is_none_or(|n| n != EVERYBODYS) && !may(f);
        foreign.extend(its.iter().filter(is_foreign).map(|f| Foreign {
            lane: id.to_string(),
            path: shown(red, inside, &f.to_string_lossy()),
        }));
    }
    cut |= foreign.len() > MOST;
    foreign.truncate(MOST);
    LaneFiles {
        lanes,
        foreign: (is_known && !talk.unreadable).then_some(foreign),
        cut,
    }
}
