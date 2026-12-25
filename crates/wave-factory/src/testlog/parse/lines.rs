//! The forms of libtest's lines, and of the arguments that choose between them.

use super::Outcome;
use std::ffi::OsString;

/// What a line says about a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Outcome(Outcome),
    /// A benchmark was measured. It neither passed nor failed.
    Measured,
}

/// What the call of a test program says about its output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Call {
    /// libtest prints dots, so a line that names a test is not its own.
    pub is_quiet: bool,
    /// libtest names each test before it runs. With more threads it does so only when one has ended.
    pub has_one_thread: bool,
}

impl Call {
    /// Of a program that is called with these arguments from here, so with the same environment.
    pub fn with(args: &[OsString]) -> Call {
        let set = std::env::var("RUST_TEST_THREADS").ok();
        let cores = || std::thread::available_parallelism().map_or(1, |n| n.get());
        Call {
            is_quiet: asks_for_dots(args),
            has_one_thread: threads(args, set.as_deref(), cores) == Some(1),
        }
    }
}

/// How many threads libtest takes: what the arguments say, else the variable, else one for each core. None when it takes none
/// of that and ends with an error. Of several numbers in the arguments the last one holds; an older libtest refuses them and
/// runs nothing.
fn threads(args: &[OsString], set: Option<&str>, cores: impl Fn() -> usize) -> Option<usize> {
    let mut args = args.iter().map(|arg| arg.to_string_lossy());
    let mut asked = None;
    while let Some(arg) = args.next() {
        if arg == "--" {
            break;
        }
        if arg == "--test-threads" {
            asked = Some(args.next()?.parse().ok());
        } else if let Some(count) = arg.strip_prefix("--test-threads=") {
            asked = Some(count.parse().ok());
        }
    }
    asked.unwrap_or_else(|| set.map_or_else(|| Some(cores()), |set| set.parse().ok()))
}

/// Whether libtest prints dots instead of names when it is called with these arguments. A format that is named decides, as
/// it does in libtest.
fn asks_for_dots(args: &[OsString]) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn words(args: &str) -> Vec<OsString> {
        args.split(' ').map(OsString::from).collect()
    }

    #[test]
    fn the_arguments_say_whether_libtest_prints_dots() {
        for (args, is_quiet) in [
            ("", false),
            ("quiet --exact", false),
            ("-q", true),
            ("lexer --quiet --test-threads=1", true),
            ("--format terse", true),
            ("--format=terse", true),
            ("-q --format pretty", false),
            ("--format=pretty --quiet", false),
            ("-- -q", false),
        ] {
            assert_eq!(asks_for_dots(&words(args)), is_quiet, "{args}");
        }
    }

    #[test]
    fn the_arguments_come_before_the_variable_and_that_before_the_cores() {
        for (args, set, count) in [
            ("--test-threads 1", Some("4"), Some(1)),
            ("lexer --test-threads=3 --exact", Some("1"), Some(3)),
            ("lexer", Some("1"), Some(1)),
            ("lexer", None, Some(8)),
            ("-- --test-threads=1", None, Some(8)),
            ("--test-threads=8 --test-threads=1", None, Some(1)),
            ("--test-threads 1 --test-threads 8", Some("1"), Some(8)),
            ("--test-threads=2 -- --test-threads=1", None, Some(2)),
            ("--test-threads", None, None),
            ("--test-threads=x", Some("1"), None),
            ("lexer", Some("x"), None),
        ] {
            assert_eq!(threads(&words(args), set, || 8), count, "{args} {set:?}");
        }
    }
}
