//! A record of every test program that ran in a slot (SPEC.md 3.2). Agents shorten what they see of the output; `slot`
//! sees all of it. Whatever fails here is said once, and changes neither the output nor the end of the program.

mod hide;
pub mod libtest;
mod parse;
mod place;
mod record;
mod tee;

pub use place::COMMAND;
pub use tee::Tee;

use crate::clock;
use crate::fail::Res;
use crate::machine::{forget, note_once};
use hide::{cut, hide};
use parse::{Call, Parser};
use place::Place;
use record::Record;
use std::ffi::OsString;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, ExitStatus};

/// The target of a doc test, where one is shown.
pub const DOCUMENTATION: &str = "documentation";

/// The key of the note that a record could not be written.
const NOTE: &str = "testlog";
/// Arguments kept of a call, and bytes of each.
const ARGS: usize = 200;
const ARG: usize = 500;

/// What a record says about the program itself.
pub struct Program {
    /// The package it belongs to, empty when cargo did not start it.
    pub package: String,
    /// Its name without cargo's hash.
    pub target: String,
    pub args: Vec<String>,
    /// rustdoc made it.
    is_doc_test: bool,
    call: Call,
}

impl Program {
    /// `target` is None for a doc test: rustdoc calls each such program the same.
    pub fn new(package: Option<String>, target: Option<String>, args: &[OsString]) -> Program {
        let shown = |arg: &OsString| cut(&hide(&arg.to_string_lossy()).text, ARG).to_string();
        Program {
            package: package.unwrap_or_default(),
            // rustdoc writes the arguments of a doc test into the program, where nobody sees them.
            call: match target {
                Some(_) => Call::with(args),
                None => Call {
                    has_one_thread: false,
                    ..Call::with(args)
                },
            },
            is_doc_test: target.is_none(),
            target: target.unwrap_or_else(|| DOCUMENTATION.into()),
            args: args.iter().take(ARGS).map(shown).collect(),
        }
    }

    /// `--list` runs no test. nextest calls the runner once for each test, and that many records would push out all others.
    fn runs_tests(&self) -> bool {
        !self.args.iter().any(|arg| arg == "--list") && std::env::var_os("NEXTEST").is_none()
    }
}

/// The record of a program that runs.
pub struct Log {
    program: Program,
    place: Place,
    parser: Parser,
    start: u64,
}

/// Looks where the program belongs; None when no record is kept of it, because it belongs to no wave for example.
pub fn begin(program: Program) -> Option<Log> {
    if !program.runs_tests() {
        return None;
    }
    let place = said(Place::here())??;
    Some(Log {
        parser: Parser::new(program.call),
        program,
        place,
        start: clock::now_ms(),
    })
}

impl Log {
    /// Puts itself between the program and its output; None when the output is left alone.
    pub fn listen(&mut self, command: &mut Command) -> Option<Tee<'_>> {
        let parser = &mut self.parser;
        said(Tee::between(command, move |bytes| parser.feed(bytes)))?
    }

    /// The program has ended.
    pub fn end(self, status: ExitStatus) {
        let by_signal = || 128 + status.signal().unwrap_or(0);
        let exit = status.code().unwrap_or_else(by_signal);
        let found = self.parser.finish(exit);
        // rustdoc makes a program of its own for some doc tests. It says nothing, and there can be hundreds.
        if self.program.is_doc_test && found.total.is_none() {
            return;
        }
        let record = Record::new(self.program, &self.place, (self.start, exit), found);
        if said(record.save(&self.place.folder)).is_some() {
            forget(NOTE);
        }
    }
}

fn said<T>(done: Res<T>) -> Option<T> {
    match done {
        Ok(done) => Some(done),
        Err(e) => {
            note_once(
                NOTE,
                &format!("no record of this test program is kept: {e}"),
            );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// rustdoc may have written other arguments into the bundle than cargo gives it here.
    #[test]
    fn of_doc_tests_the_number_of_threads_is_not_known() {
        let has_one_thread = |target: Option<&str>| {
            let args = [OsString::from("--test-threads=1")];
            let program = Program::new(None, target.map(String::from), &args);
            program.call.has_one_thread
        };
        assert!(has_one_thread(Some("links")));
        assert!(!has_one_thread(None));
    }
}
