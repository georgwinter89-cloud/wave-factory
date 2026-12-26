//! Which answers the next run takes over. An answer counts only as long as everything it was built upon still stands:
//! a check of a commit that was replaced since says nothing about the new one.

use super::journal::{Answer, Work, Works};
use crate::config::Size;
use crate::transcripts::labels::{self, INTEGRATOR, Label};
use crate::wavefile::args::Args;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Kept {
    pub have: BTreeMap<String, Answer>,
    /// Agents that never answered although the work went on without them. They stay lost: starting one now would change
    /// what others have already built upon.
    pub lost: Vec<String>,
    /// Agents that start once more, with the reason.
    pub again: Vec<(String, String)>,
}

/// Whether a lane's last fixer starts in the next run, if it has not answered yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Starts {
    Yes,
    /// The second looks are still to come.
    Perhaps,
    No,
}

impl Kept {
    pub fn last_fixer(&self, plan: &Args, id: &str) -> Starts {
        if plan.size != Size::Full || self.lost.contains(&labels::last_fixer(id)) {
            return Starts::No;
        }
        let of = |role: &str| -> Vec<(String, &Answer)> {
            let its = self.have.iter().filter_map(|(label, a)| {
                let l = labels::parse(label)?;
                (l.role == role && l.id == id && !l.post).then_some((l.lens, a))
            });
            its.collect()
        };
        let looks = of("second");
        if looks.iter().any(|(_, a)| has_findings(a)) {
            return Starts::Yes;
        }
        let is_over = |lens: &String| {
            looks.iter().any(|(l, _)| l == lens)
                || self.lost.contains(&format!("second {id} {lens}"))
        };
        // Each checker that found something looks a second time, once the fixer has answered.
        let checks = of("check");
        let mut found = checks.iter().filter(|(_, a)| has_findings(a));
        if self.have.contains_key(&format!("fix {id}")) && found.all(|(lens, _)| is_over(lens)) {
            Starts::No
        } else {
            Starts::Perhaps
        }
    }
}

fn has_findings(answer: &Answer) -> bool {
    let findings = answer.value.get("findings").and_then(Value::as_array);
    findings.is_some_and(|all| !all.is_empty())
}

/// One piece of work: a label and its repeat.
struct Piece<'a> {
    base: &'a str,
    label: Label,
    tries: Vec<(&'a str, &'a Work)>,
}

impl Piece<'_> {
    fn item(&self) -> &str {
        if self.label.role == "branch" {
            INTEGRATOR
        } else {
            &self.label.id
        }
    }

    /// Its place in the order of an item's work. What shares a place runs side by side.
    fn stage(&self) -> usize {
        const LAST: &str = "last fix";
        const ORDER: [&str; 7] = ["scope", "scout", "build", "check", "fix", "second", LAST];
        let role = if self.label.last {
            LAST
        } else {
            self.label.role
        };
        let at = ORDER.iter().position(|r| *r == role);
        match (at, self.label.post) {
            (Some(at), false) => at,
            (Some(at), true) => ORDER.len() + at,
            (None, _) => ORDER.len(),
        }
    }

    fn answer(&self) -> Option<(&str, &Answer)> {
        let all = self.tries.iter();
        all.filter_map(|(label, w)| Some((*label, w.answer.as_ref()?)))
            .max_by_key(|(_, a)| a.came)
    }

    fn last(&self) -> usize {
        match self.answer() {
            Some((_, a)) => a.came,
            None => self.tries.iter().map(|(_, w)| w.last()).max().unwrap_or(0),
        }
    }

    fn builds_upon(&self, other: &Piece, plan: &Args) -> bool {
        if self.item() == other.item() {
            self.stage() > other.stage()
        } else {
            is_behind(plan, self.item(), other.item())
        }
    }
}

/// Whether the item starts only after the other is done.
fn is_behind(plan: &Args, item: &str, other: &str) -> bool {
    let after = |id: &str| plan.lanes.iter().find(|l| l.id == id)?.after.as_deref();
    let mut before = after(item);
    if item == INTEGRATOR {
        return other != INTEGRATOR;
    }
    // A plan has no circle, but a file somebody changed may.
    for _ in &plan.lanes {
        match before {
            Some(id) if id == other => return true,
            Some(id) => before = after(id),
            None => return false,
        }
    }
    false
}

pub fn sort(works: &Works, plan: &Args) -> Kept {
    let mut pieces: BTreeMap<&str, Piece> = BTreeMap::new();
    for (name, work) in &works.by_label {
        let base = labels::base(name);
        let Some(label) = labels::parse(base) else {
            continue;
        };
        let new = || Piece {
            base,
            label,
            tries: Vec::new(),
        };
        pieces
            .entry(base)
            .or_insert_with(new)
            .tries
            .push((name, work));
    }
    // Whatever others build upon comes before them.
    let mut pieces: Vec<Piece> = pieces.into_values().collect();
    pieces.sort_by_cached_key(|x| {
        let items = plan.lanes.iter().map(|l| l.id.as_str());
        let before = items.filter(|id| is_behind(plan, x.item(), id)).count();
        (before, x.stage())
    });

    let mut kept = Kept::default();
    let mut stale: Vec<&Piece> = Vec::new();
    let mut taken: Vec<&Piece> = Vec::new();
    for x in &pieces {
        let Some((label, answer)) = x.answer() else {
            continue;
        };
        // A scout's map is a help and no ground: a new one changes nothing about what was built.
        let ground = pieces
            .iter()
            .filter(|y| y.label.role != "scout" && x.builds_upon(y, plan));
        let news = ground
            .into_iter()
            .find(|y| y.last() > answer.began || stale.iter().any(|s| s.base == y.base));
        match news {
            Some(y) => {
                let why = format!("it answered before the last work of {}", y.base);
                kept.again.push((x.base.into(), why));
                stale.push(x);
            }
            None => {
                kept.have.insert(label.into(), answer.clone());
                taken.push(x);
            }
        }
    }
    for y in pieces.iter().filter(|y| y.answer().is_none()) {
        if taken.iter().any(|x| x.builds_upon(y, plan)) {
            kept.lost.push(y.base.into());
            if !labels::is_writer(y.label.role) {
                kept.lost.push(labels::retry(y.base));
            }
        } else {
            let was_lost = y.tries.iter().all(|(_, w)| w.is_lost());
            let why = if was_lost {
                "it gave no answer"
            } else {
                "it was cut off"
            };
            kept.again.push((y.base.into(), why.into()));
        }
    }
    kept.lost.extend(never_asked(&pieces, &taken, plan));
    kept
}

/// The last fixers that a run of an earlier version did not know. Where others went on from a lane whose second looks had found
/// something, one that started now would change what they built upon.
fn never_asked(pieces: &[Piece], taken: &[&Piece], plan: &Args) -> Vec<String> {
    let found = |x: &Piece| x.answer().is_some_and(|(_, a)| has_findings(a));
    let labels = plan.lanes.iter().map(|lane| labels::last_fixer(&lane.id));
    let missing = labels.filter(|base| {
        let Some(label) = labels::parse(base) else {
            return false;
        };
        let last = Piece {
            base,
            label,
            tries: Vec::new(),
        };
        let mut looks = taken.iter().filter(|x| x.label.role == "second");
        looks.any(|x| x.item() == last.item() && found(x))
            && !pieces.iter().any(|x| x.base == last.base)
            && taken.iter().any(|x| x.builds_upon(&last, plan))
    });
    missing.collect()
}

#[cfg(test)]
mod tests;
