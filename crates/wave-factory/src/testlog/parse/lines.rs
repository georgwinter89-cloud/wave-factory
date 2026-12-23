//! The forms of libtest's lines, and of the arguments that choose between them.

use super::{Outcome, Sums};
use std::ffi::OsString;

/// What a line says about a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Outcome(Outcome),
    /// A benchmark was measured. It neither passed nor failed.
    Measured,
}

/// Whether libtest prints dots instead of names when it is called with these arguments. A format that is named decides, as
/// it does in libtest.
pub fn asks_for_dots(args: &[OsString]) -> bool {
    let mut args = args.iter().map(|arg| arg.to_string_lossy());
    let mut is_quiet = false;
    while let Some(arg) = args.next() {
        let format = match &*arg {
            "--" => break,
            "-q" | "--quiet" => {
                is_quiet = true;
                continue;
            }
            "--format" => args.next(),
            glued => glued
                .strip_prefix("--format=")
                .map(|f| f.to_string().into()),
        };
        if let Some(format) = format {
            return format == "terse";
        }
    }
    is_quiet
}

/// `running 3 tests`
pub fn is_header(line: &str) -> bool {
    let words = line
        .strip_prefix("running ")
        .and_then(|l| l.split_once(' '));
    words.is_some_and(|(count, noun)| {
        count.parse::<usize>().is_ok() && (noun == "test" || noun == "tests")
    })
}

/// `test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.01s`
pub fn result(line: &str) -> Option<(bool, Sums)> {
    let rest = line.strip_prefix("test result: ")?;
    let (is_ok, rest) = match rest.strip_prefix("ok. ") {
        Some(rest) => (true, rest),
        None => (false, rest.strip_prefix("FAILED. ")?),
    };
    let mut parts = rest.split("; ");
    let mut next =
        |word: &str| -> Option<usize> { parts.next()?.strip_suffix(word)?.trim_end().parse().ok() };
    let (passed, failed, ignored) = (next("passed")?, next("failed")?, next("ignored")?);
    Some((
        is_ok,
        Sums {
            passed,
            failed,
            ignored,
        },
    ))
}

/// `test <name> ... <outcome>`. A name can have spaces in it, as those of doc tests have.
pub fn test_line(line: &str) -> Option<(&str, Option<Said>)> {
    let (name, rest) = line.strip_prefix("test ")?.split_once(" ... ")?;
    // Said in the line, but not in the list of failures.
    let marks = [" - should panic", " - compile fail", " - compile"];
    let name = name.trim_end();
    let name = marks
        .iter()
        .find_map(|mark| name.strip_suffix(mark))
        .unwrap_or(name);
    let is = |word: &str, more: &str| {
        let behind = rest.strip_prefix(word);
        behind.is_some_and(|behind| {
            behind.is_empty() || behind.starts_with(more) || behind.starts_with(" <")
        })
    };
    let said = if is("ok", " <") {
        Some(Said::Outcome(Outcome::Ok))
    } else if is("ignored", ", ") {
        Some(Said::Outcome(Outcome::Ignored))
    } else if is("FAILED", " (") {
        Some(Said::Outcome(Outcome::Failed))
    } else if rest.starts_with("bench: ") {
        Some(Said::Measured)
    } else {
        None
    };
    Some((name, said))
}

/// `---- <name> stdout ----` above what a test printed.
pub fn output_of(line: &str) -> Option<&str> {
    line.strip_prefix("---- ")?.strip_suffix(" stdout ----")
}
