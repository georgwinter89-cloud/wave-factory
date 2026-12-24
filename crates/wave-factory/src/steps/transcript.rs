//! What a step prints: every byte into its log, a short form onto the terminal.

use super::warnings::{Counter, plain};
use crate::libtest;
use crate::out;
use std::collections::VecDeque;
use std::io::{self, Write};

/// Lines of a step the terminal shows while it runs.
const HEAD: usize = 20;
/// Lines shown again from the end of a red step.
const TAIL: usize = 40;
/// Warnings named at the end of a step.
const WARNINGS: usize = 10;
/// Characters of a line on the terminal.
const WIDTH: usize = 200;
/// A line longer than this is cut into pieces, so that output without line ends needs no endless buffer.
const PIECE: usize = 64 * 1024;

pub struct Transcript<'a> {
    log: &'a mut dyn Write,
    log_error: Option<io::Error>,
    partial: Vec<u8>,
    lines: usize,
    tail: VecDeque<String>,
    warnings: Vec<String>,
    counter: Counter,
    tests: Tests,
}

/// What the test harness reported. The number in `running 3 tests` holds the ignored ones too, so only the lines with
/// the results tell what ran.
#[derive(Default)]
struct Tests {
    said: bool,
    ran: usize,
    /// cargo or the compiler gave up: `error: could not compile`, `error: no such command`. A failed test reads
    /// `error: test failed`.
    gave_up: bool,
}

impl Tests {
    fn line(&mut self, line: &str) {
        self.gave_up |= (line.starts_with("error: ") || line.starts_with("error["))
            && !line.starts_with("error: test ");
        self.said |= libtest::announced(line).is_some();
        if let Some(t) = libtest::totals(line) {
            self.said = true;
            // Whatever a program prints can stand in such a line.
            for ran in [t.passed, t.failed, t.measured] {
                self.ran = self.ran.saturating_add(ran);
            }
        }
    }
}

impl<'a> Transcript<'a> {
    pub fn new(log: &'a mut dyn Write) -> Transcript<'a> {
        Transcript {
            log,
            log_error: None,
            partial: Vec::new(),
            lines: 0,
            tail: VecDeque::new(),
            warnings: Vec::new(),
            counter: Counter::default(),
            tests: Tests::default(),
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        if self.log_error.is_none() {
            self.log_error = self.log.write_all(bytes).err();
        }
        for piece in bytes.split_inclusive(|b| *b == b'\n') {
            self.partial.extend_from_slice(piece);
            if piece.ends_with(b"\n") || self.partial.len() >= PIECE {
                self.line();
            }
        }
    }

    fn line(&mut self) {
        let line = plain(&String::from_utf8_lossy(&self.partial));
        self.partial.clear();
        if self.counter.line(&line) && self.warnings.len() < WARNINGS {
            self.warnings.push(cut(&line));
        }
        self.tests.line(&line);
        let line = cut(&line);
        self.lines += 1;
        if self.lines <= HEAD {
            out::plain(format!("  {line}"));
        } else {
            if self.lines == HEAD + 1 {
                out::plain("  ...");
            }
            self.tail.push_back(line);
            if self.tail.len() > TAIL {
                self.tail.pop_front();
            }
        }
    }

    /// The end of the output. A log that could not be written is an error: the record would point to a gap.
    pub fn finish(mut self) -> io::Result<Summary> {
        if !self.partial.is_empty() {
            self.line();
        }
        match self.log_error.or(self.log.flush().err()) {
            Some(e) => Err(e),
            None => Ok(Summary {
                warnings: self.counter.total(),
                named: self.warnings,
                tail: self.tail.into(),
                no_test_ran: self.tests.said && self.tests.ran == 0,
                gave_up: self.tests.gave_up && self.tests.ran == 0,
            }),
        }
    }
}

pub struct Summary {
    pub warnings: usize,
    /// The first warnings.
    named: Vec<String>,
    /// The last lines that the terminal has not shown.
    tail: Vec<String>,
    /// The test harness started and had nothing to run: a green that says nothing.
    pub no_test_ran: bool,
    /// cargo ended with an error before the first test: a red that says nothing about a test.
    pub gave_up: bool,
}

impl Summary {
    pub fn show_tail(&self) {
        for line in &self.tail {
            out::plain(format!("  {line}"));
        }
    }

    pub fn show_warnings(&self) {
        for line in &self.named {
            out::plain(format!("  {line}"));
        }
    }
}

fn cut(line: &str) -> String {
    match line.char_indices().nth(WIDTH) {
        Some((at, _)) => format!("{}...", &line[..at]),
        None => line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_gets_the_bytes_and_the_count_reads_the_lines() {
        let mut log = Vec::new();
        let mut t = Transcript::new(&mut log);
        t.feed(b"\xff\xfe odd\nwarning: unu");
        t.feed(b"sed\nlast line without an end");
        let s = t.finish().unwrap();
        assert_eq!(s.warnings, 1);
        assert_eq!(
            log,
            b"\xff\xfe odd\nwarning: unused\nlast line without an end"
        );
    }

    #[test]
    fn a_line_is_cut_at_a_character() {
        assert_eq!(cut(&"ä".repeat(WIDTH)), "ä".repeat(WIDTH));
        assert_eq!(
            cut(&"ä".repeat(WIDTH + 1)),
            format!("{}...", "ä".repeat(WIDTH))
        );
    }

    #[test]
    fn a_harness_with_nothing_to_run_is_noticed() {
        let ran = |text: &str| {
            let mut log = Vec::new();
            let mut t = Transcript::new(&mut log);
            t.feed(text.as_bytes());
            !t.finish().unwrap().no_test_ran
        };
        let result = |passed: usize, failed: usize, ignored: usize| {
            format!(
                "running {} tests\ntest result: ok. {passed} passed; {failed} failed; {ignored} ignored; \
                 0 measured; 4 filtered out; finished in 0.01s\n",
                passed + failed + ignored
            )
        };
        let none = result(0, 0, 0);
        assert!(!ran(&none) && !ran(&format!("{none}{none}")));
        assert!(!ran(&result(0, 0, 3)), "ignored tests did not run");
        assert!(ran(&format!("{none}{}", result(1, 0, 0))) && ran(&result(0, 1, 2)));
        let measured = "0 failed; 0 ignored; 3 measured; 0 filtered out; finished in 0.01s";
        let benchmarks = format!("running 3 tests\ntest result: ok. 0 passed; {measured}\n");
        assert!(ran(&benchmarks), "benchmarks ran");
        let other =
            "running 1 test\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 filtered out\n";
        assert!(ran(other), "a harness that knows no benchmarks");
        assert!(ran("no harness at all\n"));
        assert!(ran("running all tests\n"), "a script's own words");
        let max = usize::MAX;
        assert!(ran(&format!(
            "{0}{0}",
            format!("test result: ok. {max} passed; 0 failed; 0 ignored; 0 measured\n")
        )));
    }

    #[test]
    fn a_full_log_is_an_error() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut full = Full;
        let mut t = Transcript::new(&mut full);
        t.feed(b"x\n");
        assert!(t.finish().is_err());
    }
}
