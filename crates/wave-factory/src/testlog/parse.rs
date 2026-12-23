//! Reads the output of libtest, the harness that rustc builds into a test program, line by line as it comes.
//!
//! A test can print anything, also a line that looks like a result. So the form of a line only proposes a name; at the end
//! libtest's own list of failures and its sums decide, and names that do not add up to the sums are not kept.

mod lines;

use super::hide::{hide, kept_name};
use crate::steps::warnings::plain;
pub use lines::asks_for_dots;
use lines::{Said, is_header, output_of, result, test_line};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Kept of a line. What is longer is no line of libtest.
const LINE: usize = 64 * 1024;
/// Kept of a failure's text.
const MESSAGE: usize = 2000;
/// Kept of the texts of all failures.
const MESSAGES: usize = 1024 * 1024;
/// With more tests than this only the failures are named.
const TESTS: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(serde::Deserialize))]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Ok,
    Failed,
    Ignored,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub struct Test {
    pub name: String,
    pub outcome: Outcome,
    /// The first lines of a failure, else empty.
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sums {
    pub passed: usize,
    pub failed: usize,
    pub ignored: usize,
}

/// What the output told.
#[derive(Debug, Default)]
pub struct Found {
    pub is_libtest: bool,
    /// None when nobody said them.
    pub sums: Option<Sums>,
    /// Whether `tests` names every test that the sums count; else it holds only the failures that have a name.
    pub names: bool,
    pub tests: Vec<Test>,
}

/// Where a test's name was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    /// At the start of a line, where libtest writes it.
    Start,
    /// Behind something that a test, or a program it started, printed without a line end.
    Middle,
    /// In the output of another test program that a test ran.
    Inner,
}

struct Seen {
    name: String,
    at: At,
    /// None when a test's own output stands where the outcome is expected.
    said: Option<Said>,
}

/// The line `test result: ..` with the list of failures above it.
struct Result {
    is_ok: bool,
    sums: Sums,
    failed: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Part {
    #[default]
    Results,
    /// The outputs of tests, below `successes:` or `failures:`.
    Outputs { of_failures: bool },
    /// The names of the failures.
    List,
}

#[derive(Default)]
pub struct Parser {
    /// libtest prints dots, so a line that names a test is not its own.
    is_quiet: bool,
    line: Vec<u8>,
    is_libtest: bool,
    part: Part,
    /// Between `running n tests` and `test result: ..` of a program that a test ran.
    is_inner: bool,
    seen: Vec<Seen>,
    by_name: HashMap<String, usize>,
    has_too_many: bool,
    /// With one thread the name comes before the test runs and the outcome after it: the test that runs, and what the last
    /// line ended with.
    running: Option<usize>,
    ending: Option<Outcome>,
    /// With `-q` only failures have a name.
    quiet_failures: Vec<String>,
    messages: HashMap<String, String>,
    kept: usize,
    /// The failure whose output is read.
    current: Option<String>,
    list: Vec<String>,
    result: Option<Result>,
}

impl Parser {
    /// `is_quiet` is what [`asks_for_dots`] says about the call.
    pub fn new(is_quiet: bool) -> Parser {
        Parser {
            is_quiet,
            ..Parser::default()
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        for piece in bytes.split_inclusive(|b| *b == b'\n') {
            let room = LINE - self.line.len();
            self.line.extend_from_slice(&piece[..piece.len().min(room)]);
            if piece.ends_with(b"\n") {
                self.end_line();
            }
        }
    }

    fn end_line(&mut self) {
        let line = plain(&String::from_utf8_lossy(&self.line));
        self.line.clear();
        if let Some((is_ok, sums)) = result(&line) {
            let failed = std::mem::take(&mut self.list);
            self.result = Some(Result {
                is_ok,
                sums,
                failed,
            });
            if std::mem::take(&mut self.is_inner) {
                self.part = Part::Results;
            }
        }
        match self.part {
            Part::Results => self.result_line(&line),
            Part::Outputs { of_failures } => self.output_line(&line, of_failures),
            Part::List => self.list_line(&line),
        }
    }

    fn result_line(&mut self, line: &str) {
        if is_header(line) {
            // The first one is the program's own.
            self.is_inner = std::mem::replace(&mut self.is_libtest, true);
        } else if line == "successes:" || line == "failures:" {
            self.outputs(line == "failures:");
        } else if let Some((name, said)) = test_line(line) {
            let at = if self.is_inner { At::Inner } else { At::Start };
            if at == At::Start {
                self.end_running();
            }
            let index = self.see(name, said, at);
            if at == At::Start && said.is_none() {
                self.running = index;
            }
        } else if let Some(name) = line.strip_suffix(" --- FAILED") {
            if self.quiet_failures.len() < TESTS {
                self.quiet_failures.push(kept_name(name));
            }
        } else if let Some((name, said)) = line.rfind("test ").and_then(|at| test_line(&line[at..]))
            && said.is_some()
            && !name.contains(' ')
        {
            self.see(name, said, At::Middle);
        }
        self.ending = if line.ends_with("ok") {
            Some(Outcome::Ok)
        } else if line.ends_with("FAILED") {
            Some(Outcome::Failed)
        } else {
            None
        };
    }

    /// The next test has started, so the last line ended with the outcome of the one before.
    fn end_running(&mut self) {
        if let Some(index) = self.running.take() {
            self.seen[index].said = self.ending.map(Said::Outcome);
        }
    }

    fn see(&mut self, name: &str, said: Option<Said>, at: At) -> Option<usize> {
        let name = kept_name(name);
        if let Some(index) = self.by_name.get(&name).copied() {
            let seen = &mut self.seen[index];
            // What stands at its place counts before the same name somewhere else.
            if at == At::Start || seen.at != At::Start {
                (seen.said, seen.at) = (said, at);
            }
            return Some(index);
        }
        if self.seen.len() == TESTS {
            self.has_too_many = true;
            return None;
        }
        let index = self.seen.len();
        self.by_name.insert(name.clone(), index);
        self.seen.push(Seen { name, at, said });
        Some(index)
    }

    fn outputs(&mut self, of_failures: bool) {
        self.part = Part::Outputs { of_failures };
        self.messages.clear();
        self.kept = 0;
        self.current = None;
        self.list.clear();
    }

    /// The same word stands above the outputs and above the list of names.
    fn output_line(&mut self, line: &str, of_failures: bool) {
        match (line, of_failures) {
            ("failures:", true) => {
                self.part = Part::List;
                self.current = None;
                self.list.clear();
            }
            ("failures:", false) => self.outputs(true),
            (_, false) => {}
            (_, true) => match output_of(line).map(kept_name) {
                Some(name) if !self.messages.contains_key(&name) => {
                    if self.messages.len() < TESTS {
                        self.messages.insert(name.clone(), String::new());
                        self.current = Some(name);
                    }
                }
                _ => self.message_line(line),
            },
        }
    }

    fn message_line(&mut self, line: &str) {
        let Some(name) = &self.current else {
            return;
        };
        let message = self
            .messages
            .get_mut(name)
            .expect("put there with the name");
        if message.len() >= MESSAGE || self.kept >= MESSAGES {
            return;
        }
        if message.is_empty() && line.trim().is_empty() {
            return;
        }
        let before = message.len();
        let hidden = hide(line);
        message.push_str(&hidden.text);
        message.push('\n');
        message.truncate(message.floor_char_boundary(MESSAGE));
        self.kept += message.len() - before;
        if hidden.is_key {
            self.current = None;
        }
    }

    /// A failing test may have printed all of this itself, and then more outputs follow.
    fn list_line(&mut self, line: &str) {
        if let Some(name) = line.strip_prefix("    ") {
            if self.list.len() < TESTS {
                self.list.push(kept_name(name));
            }
        } else if line == "failures:" {
            self.list.clear();
        } else if line.starts_with("---- ") {
            self.part = Part::Outputs { of_failures: true };
            self.output_line(line, true);
        }
    }

    /// The program has ended with this code.
    pub fn finish(mut self, exit: i32) -> Found {
        if !self.line.is_empty() {
            self.end_line();
        }
        if !self.is_libtest {
            return Found::default();
        }
        // These are the two codes that libtest ends with. With any other one the last sums are those of another program
        // that a test ran, or the program went on after them.
        match self.result.take() {
            Some(result) if exit == if result.is_ok { 0 } else { 101 } => self.ended(result),
            _ => self.cut_off(),
        }
    }

    fn ended(&self, result: Result) -> Found {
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
        let whole = if self.is_quiet || self.has_too_many {
            None
        } else if let Some(tests) = fitting(&[At::Start]) {
            // A name in the middle of a line may be a real one whose place a printed line has taken.
            let is_only_one = self.tests(&[At::Middle], outcome).is_empty();
            is_only_one.then_some(tests)
        } else {
            let middle = fitting(&[At::Start, At::Middle]);
            let inner = fitting(&[At::Start, At::Inner]);
            // Both fit with different names: nobody can tell which ones are real.
            middle.xor(inner)
        };
        Found {
            is_libtest: true,
            sums: Some(result.sums),
            names: whole.is_some(),
            tests: whole.unwrap_or_else(|| self.failures(&result.failed)),
        }
    }

    /// It was killed, or a test ended it. What was seen until then counts.
    fn cut_off(&self) -> Found {
        let said = |seen: &Seen| match seen.said {
            Some(Said::Outcome(outcome)) => Some(outcome),
            Some(Said::Measured) | None => None,
        };
        // The arguments do not always tell: rustdoc writes them into a bundle of doc tests.
        let is_quiet = self.is_quiet || self.seen.is_empty();
        let tests = if is_quiet {
            self.failures(&self.quiet_failures)
        } else {
            self.tests(&[At::Start], said)
        };
        Found {
            is_libtest: true,
            sums: (!is_quiet).then(|| sums(&tests)),
            names: !is_quiet && !self.has_too_many,
            tests,
        }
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

#[cfg(test)]
mod tests;
