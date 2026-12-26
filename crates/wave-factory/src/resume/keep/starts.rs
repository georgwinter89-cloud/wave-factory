//! Which agent starts in the next run. A fixer does so only when a checker found something, the way wave.js goes about it.

use super::super::journal::Answer;
use super::Kept;
use crate::config::Size;
use crate::transcripts::labels::{self, INTEGRATOR, LENSES, Label};
use crate::wavefile::args::Args;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Starts {
    Yes,
    /// It hangs on checks that are still to come.
    Perhaps,
    No,
}

/// How far something is that a fixer waits for.
#[derive(PartialEq, Eq)]
enum Step {
    Over,
    ToCome,
    /// It ended in a way after which the workflow does not go on.
    Failed,
}

impl Kept {
    /// Whether the agent of this label starts in the next run. Of one that is no fixer only the answers of the run count: it is
    /// not asked whether what comes before it will end well.
    pub fn starts(&self, plan: &Args, label: &str) -> Starts {
        if self.have.contains_key(label) || self.is_lost(label) {
            return Starts::No;
        }
        let Some(fixer) = labels::parse(label).filter(|l| l.role == "fix") else {
            return Starts::Yes;
        };
        let Some(looks) = self.looks(plan, &fixer) else {
            return Starts::No;
        };
        let before = self.before(plan, &fixer);
        let looks: Vec<Option<bool>> = looks.iter().map(|look| self.found(look)).collect();
        if before.contains(&Step::Failed) {
            Starts::No
        } else if looks.contains(&Some(true)) {
            Starts::Yes
        } else if before.contains(&Step::ToCome) || looks.contains(&None) {
            Starts::Perhaps
        } else {
            Starts::No
        }
    }

    /// The checkers whose findings the fixer answers; None where a wave of this size has no such fixer.
    fn looks(&self, plan: &Args, fixer: &Label) -> Option<Vec<String>> {
        let id = &fixer.id;
        let full = plan.size == Size::Full;
        if fixer.last {
            // Whoever found something looks a second time. That the first fixer answered means that the checks are over.
            let hit = self.have.iter().filter_map(|(label, answer)| {
                let l = labels::parse(label)?;
                let is_its = l.role == "check" && l.id == *id && !l.post;
                (is_its && has_findings(answer)).then(|| format!("second {id} {}", l.lens))
            });
            return full.then(|| hit.collect());
        }
        let lenses: Vec<&str> = match (id == INTEGRATOR, fixer.post, full) {
            (true, true, true) => vec!["wiring", "integration"],
            (true, true, false) if plan.size == Size::Lean => vec!["post"],
            (true, false, true) => LENSES.to_vec(),
            (true, ..) => return None,
            (false, _, true) => {
                let own = plan.lenses.iter().map(|l| l.key.as_str());
                LENSES.into_iter().chain(own).collect()
            }
            (false, _, false) => vec!["all"],
        };
        let tag = if fixer.post { " post" } else { "" };
        let checks = lenses.iter().map(|lens| format!("check {id}{tag} {lens}"));
        Some(checks.collect())
    }

    /// The work that has to be done before the checks can begin.
    fn before(&self, plan: &Args, fixer: &Label) -> Vec<Step> {
        let id = &fixer.id;
        let first = format!("fix {id}");
        if fixer.last {
            return vec![self.step(plan, &first)];
        }
        let mut all = vec![self.step(plan, &format!("build {id}"))];
        if let Some(whole) = plan.integrator.as_ref().filter(|_| fixer.post) {
            all.push(self.step(plan, &first));
            all.push(self.step(plan, &format!("branch {}", whole.branch)));
        }
        all
    }

    fn step(&self, plan: &Args, label: &str) -> Step {
        if let Some((_, answer)) = self.answer(label) {
            return if went_wrong(answer) {
                Step::Failed
            } else {
                Step::Over
            };
        }
        if self.is_lost(label) {
            return Step::Failed;
        }
        match self.starts(plan, label) {
            // Nobody found anything for it to do.
            Starts::No => Step::Over,
            Starts::Yes | Starts::Perhaps => Step::ToCome,
        }
    }

    /// Whether the checker found something; None while it is still to come. One that is lost found nothing.
    fn found(&self, look: &str) -> Option<bool> {
        match self.answer(look) {
            Some((_, answer)) => Some(has_findings(answer)),
            None => self.is_lost(look).then_some(false),
        }
    }

    /// The answer of a label or of its repeat.
    fn answer(&self, base: &str) -> Option<(&String, &Answer)> {
        let again = labels::retry(base);
        self.have
            .get_key_value(base)
            .or_else(|| self.have.get_key_value(&again))
    }

    fn is_lost(&self, label: &str) -> bool {
        self.lost.iter().any(|l| l == label)
    }
}

/// Whether the workflow stops behind this answer: a writer that is not done or names no commit, or a branch that git does not
/// know. A field that is missing says nothing here: the workflow takes no such answer and starts the agent again.
fn went_wrong(answer: &Answer) -> bool {
    let is_commit = |text: &str| {
        let text = text.trim();
        let is_hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        (7..=40).contains(&text.len()) && text.bytes().all(is_hex)
    };
    let names_none = |key: &str| {
        let named = answer.value.get(key).and_then(Value::as_str);
        named.is_some_and(|text| !is_commit(text))
    };
    let done = answer.value.get("done").and_then(Value::as_bool);
    done == Some(false) || names_none("head") || names_none("commit")
}

pub fn has_findings(answer: &Answer) -> bool {
    let findings = answer.value.get("findings").and_then(Value::as_array);
    findings.is_some_and(|all| !all.is_empty())
}

#[cfg(test)]
mod tests;
