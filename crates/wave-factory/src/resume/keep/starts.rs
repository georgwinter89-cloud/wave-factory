//! Which agent starts in the next run. A fixer does so only when a checker found something, the way wave.js goes about it.

use super::super::journal::Answer;
use super::Kept;
use crate::config::Size;
use crate::transcripts::labels::{self, ALL, INTEGRATOR, LENSES, Label, POST, WHOLE};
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
        if fixer.last {
            // Whoever found something looks a second time. That the first fixer answered means that the checks are over.
            let hit = self.have.iter().filter_map(|(label, answer)| {
                let l = labels::parse(label)?;
                let is_its = l.role == "check" && l.id == *id && !l.post;
                (is_its && has_findings(answer)).then(|| format!("second {id} {}", l.lens))
            });
            return (plan.size == Size::Full).then(|| hit.collect());
        }
        let lenses: Vec<&str> = match (plan.size, id == INTEGRATOR, fixer.post) {
            (Size::Full, true, true) => WHOLE.to_vec(),
            (Size::Lean, true, true) => vec![POST],
            (Size::Full, true, false) => LENSES.to_vec(),
            (_, true, _) => return None,
            (Size::Full, false, _) => {
                let own = plan.lenses.iter().map(|l| l.key.as_str());
                LENSES.into_iter().chain(own).collect()
            }
            (_, false, _) => vec![ALL],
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
        if let Some(answer) = self.answer(label) {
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
            Some(answer) => Some(has_findings(answer)),
            None => self.is_lost(look).then_some(false),
        }
    }

    /// The answer of a label or of its repeat.
    fn answer(&self, base: &str) -> Option<&Answer> {
        let again = || self.have.get(&labels::retry(base));
        self.have.get(base).or_else(again)
    }

    fn is_lost(&self, label: &str) -> bool {
        self.lost.iter().any(|l| l == label)
    }
}

/// Whether the workflow stops behind this answer: a writer that is not done or names no commit, or a branch that git does not
/// know. It asks the same as `notDone` in wave.js, and as `checkWhole` there asks of the branch. The workflow trims both commits
/// before it looks at them, a writer's in `askWriter`. A field that is missing says nothing here: the workflow takes no such
/// answer and starts the agent again.
fn went_wrong(answer: &Answer) -> bool {
    let text = |key: &str| answer.value.get(key).and_then(Value::as_str);
    let done = answer.value.get("done").and_then(Value::as_bool);
    done == Some(false)
        || ["head", "commit"]
            .into_iter()
            .filter_map(text)
            .any(|commit| !is_commit(commit.trim()))
}

/// The same as `COMMIT` in wave.js.
fn is_commit(text: &str) -> bool {
    let is_hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    (7..=40).contains(&text.len()) && text.bytes().all(is_hex)
}

pub fn has_findings(answer: &Answer) -> bool {
    let findings = answer.value.get("findings").and_then(Value::as_array);
    findings.is_some_and(|all| !all.is_empty())
}

#[cfg(test)]
mod tests;
