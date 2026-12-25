//! What of all that was seen is kept: names only when one reading of the output, and no other, fits libtest's sums.

use super::{At, Found, Outcome, Parser, Part, Result, Said, Seen, Sums, Test};
use std::collections::HashSet;

impl Parser {
    /// libtest itself has ended the program, and `result` is its own word.
    pub(super) fn ended(&self, result: Result) -> Found {
        let failed: HashSet<&str> = result.failed.iter().map(String::as_str).collect();
        let outcome = |seen: &Seen| match seen.said {
            Some(Said::Measured) => None,
            _ if failed.contains(&*seen.name) => Some(Outcome::Failed),
            Some(Said::Outcome(Outcome::Ignored)) => Some(Outcome::Ignored),
            _ => Some(Outcome::Ok),
        };
        let fitting = |places: &[At]| {
            let tests = self.tests(places, outcome);
            (sums(&tests) == result.sums).then_some(tests)
        };
        let has_middle = self.seen.iter().any(|seen| seen.at == At::Middle);
        let whole = if self.call.is_quiet || self.has_too_many {
            None
        } else if let Some(tests) = fitting(&[At::Start]) {
            // A name elsewhere may be a real one whose place a printed line has taken.
            (!has_middle && !self.has_stray).then_some(tests)
        } else {
            let middle = fitting(&[At::Start, At::Middle]);
            let inner = fitting(&[At::Start, At::Inner]);
            // Each reading holds only when nothing speaks for a name that it leaves out.
            match (middle, inner) {
                (Some(tests), None) if !self.has_stray => Some(tests),
                (None, Some(tests)) if !has_middle => Some(tests),
                _ => None,
            }
        };
        Found {
            total: self.total,
            sums: Some(result.sums),
            names: whole.is_some(),
            tests: whole.unwrap_or_else(|| self.failures(&result.failed)),
            running: Vec::new(),
        }
    }

    /// It was killed, or a test ended it. What was seen until then counts.
    pub(super) fn cut_off(&self) -> Found {
        let said = |seen: &Seen| match seen.said {
            Some(Said::Outcome(outcome)) => Some(outcome),
            Some(Said::Measured) | None => None,
        };
        // The arguments do not always tell: rustdoc writes them into a bundle of doc tests.
        let is_quiet = self.call.is_quiet || self.seen.is_empty();
        let tests = if is_quiet {
            self.failures(&self.quiet_failures)
        } else {
            self.tests(&[At::Start], said)
        };
        Found {
            total: self.total,
            sums: (!is_quiet).then(|| sums(&tests)),
            names: !is_quiet && !self.has_too_many,
            tests,
            running: self.still_running().into_iter().collect(),
        }
    }

    /// The test that had begun and not ended. Only with one thread the output holds that, and only as long as each line stands
    /// where libtest would put it: a wrong name would send somebody to a test that is innocent.
    fn still_running(&self) -> Option<String> {
        let is_told = self.call.has_one_thread && !self.call.is_quiet && !self.is_unclear;
        // Another program that a test ran was cut off as well, and later names may have counted as its own.
        let is_own = self.inner.is_none() && self.part == Part::Results;
        // Had a line ended like an outcome, it could be that of the test, or a word that it printed.
        let index = self
            .running
            .filter(|_| is_told && is_own && !self.may_be_over)?;
        // Only doc tests have a name of several words, and of them the number of threads is not known.
        let name = &self.seen[index].name;
        (!name.contains(' ')).then(|| name.clone())
    }

    fn tests(&self, places: &[At], outcome: impl Fn(&Seen) -> Option<Outcome>) -> Vec<Test> {
        let seen = self.seen.iter().filter(|seen| places.contains(&seen.at));
        seen.filter_map(|seen| Some(self.test(&seen.name, outcome(seen)?)))
            .collect()
    }

    fn failures(&self, names: &[String]) -> Vec<Test> {
        let test = |name: &String| self.test(name, Outcome::Failed);
        names.iter().map(test).collect()
    }

    fn test(&self, name: &str, outcome: Outcome) -> Test {
        let message = match outcome {
            Outcome::Failed => self.messages.get(name).map(|m| m.trim_end()),
            Outcome::Ok | Outcome::Ignored => None,
        };
        Test {
            name: name.into(),
            outcome,
            message: message.unwrap_or_default().into(),
        }
    }
}

fn sums(tests: &[Test]) -> Sums {
    let count = |outcome| tests.iter().filter(|test| test.outcome == outcome).count();
    Sums {
        passed: count(Outcome::Ok),
        failed: count(Outcome::Failed),
        ignored: count(Outcome::Ignored),
    }
}
