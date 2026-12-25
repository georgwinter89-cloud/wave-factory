//! Reads the output of libtest, the harness that rustc builds into a test program, line by line as it comes.
//!
//! A test can print anything, also a line that looks like a result. So the form of a line only proposes a name; at the end
//! libtest's own list of failures and its sums decide, and names that do not add up to the sums are not kept.

mod decide;
mod lines;

use super::hide::{end_of_key, hide, kept_name};
use super::libtest::{announced, totals};
use crate::secrets::{HIDDEN, Trail};
use crate::steps::warnings::plain;
pub use lines::Call;
use lines::{Said, output_of, test_line};
use serde::Serialize;
use std::collections::HashMap;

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
    /// How many tests the program announced; None when it is not libtest's.
    pub total: Option<usize>,
    /// None when nobody said them.
    pub sums: Option<Sums>,
    /// Whether `tests` names every test that the sums count; else it holds only the failures that have a name.
    pub names: bool,
    pub tests: Vec<Test>,
    /// Those that had begun when the program ended before its time, as far as its output holds it.
    pub running: Vec<String>,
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
    call: Call,
    line: Vec<u8>,
    /// More of the line came than is kept.
    is_cut: bool,
    /// What the program's own `running n tests` said. Without that line it is no libtest.
    total: Option<usize>,
    part: Part,
    /// Between `running n tests` and `test result: ..` of a program that a test ran: how many of its tests have not named
    /// themselves yet.
    inner: Option<usize>,
    /// More tests than that did: one of them is the program's own.
    has_stray: bool,
    seen: Vec<Seen>,
    by_name: HashMap<String, usize>,
    has_too_many: bool,
    /// With one thread the name comes before the test runs and the outcome after it: the test that runs, and what the last
    /// line ended with.
    running: Option<usize>,
    ending: Option<Outcome>,
    /// A line since the name of the test that runs ended like an outcome, or its end is not known: the test may be over.
    may_be_over: bool,
    /// Lines stood where libtest does not put its own, so nobody can say any more which test runs.
    is_unclear: bool,
    /// With `-q` only failures have a name.
    quiet_failures: Vec<String>,
    messages: HashMap<String, String>,
    kept: usize,
    /// The failure whose output is read, and what of its lines may be a private key without a first line.
    current: Option<String>,
    trail: Trail<usize>,
    list: Vec<String>,
    result: Option<Result>,
}

impl Parser {
    pub fn new(call: Call) -> Parser {
        Parser {
            call,
            ..Parser::default()
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        for piece in bytes.split_inclusive(|b| *b == b'\n') {
            let room = LINE - self.line.len();
            self.line.extend_from_slice(&piece[..piece.len().min(room)]);
            self.is_cut |= piece.trim_ascii_end().len() > room;
            if piece.ends_with(b"\n") {
                self.end_line();
            }
        }
    }

    fn end_line(&mut self) {
        let line = plain(&String::from_utf8_lossy(&self.line));
        self.line.clear();
        let is_cut = std::mem::take(&mut self.is_cut);
        if let Some(totals) = totals(&line) {
            let failed = std::mem::take(&mut self.list);
            self.result = Some(Result {
                is_ok: totals.is_ok,
                sums: Sums {
                    passed: totals.passed,
                    failed: totals.failed,
                    ignored: totals.ignored,
                },
                failed,
            });
            if self.inner.take().is_some() {
                self.part = Part::Results;
            } else {
                // The program's own: no test runs behind it.
                self.is_unclear = true;
            }
        }
        match self.part {
            Part::Results => {
                self.result_line(&line);
                if is_cut {
                    self.ending = None;
                }
                self.may_be_over |= is_cut || (self.inner.is_none() && self.ending.is_some());
            }
            Part::Outputs { of_failures } => self.output_line(&line, of_failures),
            Part::List => self.list_line(&line),
        }
    }

    fn result_line(&mut self, line: &str) {
        if let Some(count) = announced(line) {
            // The first one is the program's own.
            if self.total.is_none() {
                self.total = Some(count);
            } else {
                self.inner = Some(self.inner.unwrap_or(0).saturating_add(count));
            }
        } else if line == "successes:" || line == "failures:" {
            self.outputs(line == "failures:");
        } else if let Some((name, said)) = test_line(line) {
            let at = match &mut self.inner {
                Some(left) => {
                    self.has_stray |= *left == 0;
                    *left = left.saturating_sub(1);
                    At::Inner
                }
                None => At::Start,
            };
            if at == At::Start {
                self.end_running();
            }
            let index = self.see(name, said, at);
            if at == At::Start && said.is_none() {
                self.running = index;
                self.may_be_over = false;
            }
        } else if let Some(name) = line.strip_suffix(" --- FAILED") {
            if self.quiet_failures.len() < TESTS {
                self.quiet_failures.push(kept_name(name));
            }
        } else {
            // Perhaps the next test, behind what a thread of the one before has printed. The first place counts here: a test
            // may print the word itself, behind its name.
            let first = line.find("test ");
            self.is_unclear |= first.is_some_and(|at| test_line(&line[at..]).is_some());
            let last = line.rfind("test ").and_then(|at| test_line(&line[at..]));
            if let Some((name, said)) = last
                && said.is_some()
                && !name.contains(' ')
            {
                self.see(name, said, At::Middle);
            }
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
            // Without an outcome in between, one of the two names is not the program's own.
            self.is_unclear |= self.ending.is_none();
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
                        self.trail = Trail::default();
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
        let before = message.len();
        // Also when nothing more is kept: only its end shows that the lines above were a key.
        if let Some(start) = end_of_key(&mut self.trail, line, before) {
            message.truncate(start);
            message.push_str(HIDDEN);
            message.push('\n');
            message.truncate(message.floor_char_boundary(MESSAGE));
            self.kept = self.kept - before + message.len();
            // Behind that end another key may begin in this line. Its place is in the text as it is now, not as it was before.
            self.trail = Trail::default();
            end_of_key(&mut self.trail, line, message.len());
            if hide(line).is_key {
                self.current = None;
            }
            return;
        }
        if before >= MESSAGE || self.kept >= MESSAGES {
            return;
        }
        if message.is_empty() && line.trim().is_empty() {
            return;
        }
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
            let (before, may_be_over) = (self.running, self.may_be_over);
            self.end_line();
            // libtest ends the line behind an outcome, so this one holds none, however long it is.
            self.ending = None;
            self.may_be_over = may_be_over && self.running == before;
        }
        if self.total.is_none() {
            return Found::default();
        }
        // These are the two codes that libtest ends with. With any other one the last sums are those of another program
        // that a test ran, or the program went on after them.
        match self.result.take() {
            Some(result) if exit == if result.is_ok { 0 } else { 101 } => self.ended(result),
            _ => self.cut_off(),
        }
    }
}

#[cfg(test)]
mod tests;
