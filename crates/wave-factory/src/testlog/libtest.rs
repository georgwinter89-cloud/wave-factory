//! The two lines by which libtest, the harness that rustc builds into a test program, says how many tests there are and how
//! they ended. Whoever reads the output of tests reads them here.

/// The numbers of a line `test result: ..`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub is_ok: bool,
    pub passed: usize,
    pub failed: usize,
    pub ignored: usize,
    /// Benchmarks. They neither passed nor failed.
    pub measured: usize,
}

/// How many tests a line `running 3 tests` announces: all that will be named, also ignored ones and benchmarks.
pub fn announced(line: &str) -> Option<usize> {
    let (count, noun) = line.strip_prefix("running ")?.split_once(' ')?;
    let count = count.parse().ok()?;
    (noun == "test" || noun == "tests").then_some(count)
}

/// `test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.01s`. A harness that knows no
/// benchmarks may use the same form and leave `measured` out. A line without one of the first three is none of these.
pub fn totals(line: &str) -> Option<Totals> {
    let rest = line.strip_prefix("test result: ")?;
    let (is_ok, rest) = match rest.strip_prefix("ok. ") {
        Some(rest) => (true, rest),
        None => (false, rest.strip_prefix("FAILED. ")?),
    };
    let mut parts = rest.split("; ");
    let number = |part: &str, word: &str| -> Option<usize> {
        part.strip_suffix(word)?.trim_end().parse().ok()
    };
    Some(Totals {
        is_ok,
        passed: number(parts.next()?, "passed")?,
        failed: number(parts.next()?, "failed")?,
        ignored: number(parts.next()?, "ignored")?,
        measured: match parts.find(|part| part.ends_with("measured")) {
            Some(part) => number(part, "measured")?,
            None => 0,
        },
    })
}

impl Totals {
    /// How many tests the program must have announced to say this. None when it is more than any number holds.
    fn sum(&self) -> Option<usize> {
        [self.failed, self.ignored, self.measured]
            .iter()
            .try_fold(self.passed, |sum, n| sum.checked_add(*n))
    }
}

/// Reads the results of the test programs in an output that may hold anything else: a test can print such lines itself, and a
/// test program can start another one. A result counts when its numbers add up to what the program announced before it. What
/// stands between the two lines of a program belongs to it, so its own result takes the place of every sum in there.
#[derive(Debug, Default)]
pub struct Programs {
    /// What was announced and has no result yet, with how many results stood there before.
    open: Vec<(usize, usize)>,
    done: Vec<Totals>,
    /// The fewest announcements that had no result yet when a line said FAILED and fitted nothing.
    doubt: Option<usize>,
}

impl Programs {
    /// Takes one line. `line` begins where the harness began it: a name that `grep` put before it is gone.
    pub fn line(&mut self, line: &str) {
        if let Some(count) = announced(line) {
            self.open.push((count, self.done.len()));
        } else if let Some(totals) = totals(line) {
            let ran = totals.sum();
            let its = self.open.iter().rposition(|(n, _)| Some(*n) == ran);
            if let Some(at) = its {
                self.done.truncate(self.open[at].1);
                self.open.truncate(at);
                // What said FAILED since this program began, a test of it has printed.
                self.doubt = self.doubt.filter(|open| *open <= at);
                self.done.push(totals);
            } else if !totals.is_ok {
                // Behind `tail`, or in an output that was cut, the line with the announcement is gone. Its numbers prove
                // nothing then, but nobody says green about a run that says FAILED.
                let open = self.open.len();
                self.doubt = Some(self.doubt.map_or(open, |doubt| doubt.min(open)));
            }
        }
    }

    pub fn results(&self) -> &[Totals] {
        &self.done
    }

    /// Whether a line said FAILED that fits no program, and no program that ended later can have printed it.
    pub fn is_red(&self) -> bool {
        self.doubt.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What passed and failed in each program of an output, and whether a line that fits none of them said FAILED.
    fn read(lines: &[&str]) -> (Vec<(usize, usize)>, bool) {
        let mut programs = Programs::default();
        for line in lines {
            programs.line(line);
        }
        let counts = programs.results().iter().map(|t| (t.passed, t.failed));
        (counts.collect(), programs.is_red())
    }

    #[test]
    fn a_result_counts_only_when_it_adds_up_to_what_was_announced() {
        let ok = "test result: ok. 2 passed; 0 failed; 1 ignored; 1 measured; 5 filtered out; finished in 0.01s";
        let red = "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out";
        assert_eq!(read(&["running 4 tests", ok]), (vec![(2, 0)], false));
        assert_eq!(
            read(&["running 4 tests", ok, "running 2 tests", red]),
            (vec![(2, 0), (1, 1)], false),
            "one program after the other"
        );
        assert_eq!(read(&["running 3 tests", ok]), (vec![], false));
        assert_eq!(read(&[ok]), (vec![], false), "nobody announced it");
        assert_eq!(read(&[red]), (vec![], true), "red it is all the same");
        assert_eq!(
            read(&["running 3 tests", red]),
            (vec![], true),
            "the program never said how it ended, so this may be another one's"
        );
        let three = "test result: ok. 3 passed; 0 failed; 0 ignored";
        assert_eq!(
            read(&["running 3 tests", red, three]),
            (vec![(3, 0)], false),
            "invented by a test of a program that ended well"
        );
        assert_eq!(
            read(&["running 9 tests", red, "running 3 tests", three]),
            (vec![(3, 0)], true),
            "said before the program that ended well"
        );
        assert_eq!(
            read(&["running 9 tests", "running 3 tests", red, red, three]),
            (vec![(3, 0)], false)
        );
        assert_eq!(
            read(&["running 2 tests", red, red]),
            (vec![(1, 1)], true),
            "an announcement is good for one result"
        );
    }

    #[test]
    fn what_a_test_prints_is_no_result_of_its_own() {
        let result = |passed: usize| {
            format!("test result: ok. {passed} passed; 0 failed; 0 ignored; 0 measured")
        };
        let huge = result(4_294_967_295);
        let max = result(usize::MAX);
        let past = format!(
            "test result: ok. {} passed; 1 failed; 0 ignored",
            usize::MAX
        );
        let three = result(3);
        assert_eq!(
            read(&["running 3 tests", &huge, &max, &past, &three]).0,
            [(3, 0)]
        );
        // A program inside a test, whole and cut off, and an invented pair of lines.
        let one = result(1);
        let inner = ["running 1 test", &one, "running 9 tests"];
        let invented = ["running 4294967295 tests", &huge];
        let outer = [&["running 3 tests"], &inner[..], &invented, &[&three]].concat();
        assert_eq!(read(&outer).0, [(3, 0)]);
        // A program that crashed takes nothing away from the ones after it.
        let after = [
            "running 7 tests",
            "running 1 test",
            &one,
            "running 3 tests",
            &three,
        ];
        assert_eq!(read(&after).0, [(1, 0), (3, 0)]);
    }

    #[test]
    fn the_first_line_tells_how_many_tests_there_are() {
        assert_eq!(announced("running 1 test"), Some(1));
        assert_eq!(announced("running 0 tests"), Some(0));
        for line in [
            "running all tests",
            "running 3 tests now",
            "running 3 programs",
            " running 3 tests",
            "running 99999999999999999999999 tests",
            "running -1 tests",
        ] {
            assert_eq!(announced(line), None, "{line}");
        }
    }

    #[test]
    fn the_last_line_tells_how_they_ended() {
        let of = |line: &str| {
            totals(line).map(|t| (t.is_ok, [t.passed, t.failed, t.ignored, t.measured]))
        };
        let tail = "5 filtered out; finished in 0.01s";
        assert_eq!(
            of(&format!(
                "test result: ok. 4 passed; 0 failed; 2 ignored; 1 measured; {tail}"
            )),
            Some((true, [4, 0, 2, 1]))
        );
        assert_eq!(
            of(&format!(
                "test result: FAILED. 1 passed; 3 failed; 0 ignored; 0 measured; {tail}"
            )),
            Some((false, [1, 3, 0, 0]))
        );
        assert_eq!(
            of("test result: FAILED. 0 passed; 1 failed; 3 ignored; 0 filtered out"),
            Some((false, [0, 1, 3, 0])),
            "a harness without benchmarks"
        );
        for line in [
            "test result: ok",
            "test result: ok. 7 passed",
            "test result: ok. 7 passed; 2 failed",
            "test result: maybe. 7 passed; 2 failed",
            "test result: ok. 7 passed; 2 failed; some ignored",
            "test result: ok. 7 passed; 2 failed; 1 skipped",
            "test result: ok. 7 passed; 2 failed; 0 ignored; some measured",
            "test result: ok. 99999999999999999999999 passed; 0 failed; 0 ignored; 0 measured",
            "the test result: ok. 7 passed; 2 failed; 0 ignored; 0 measured",
        ] {
            assert_eq!(of(line), None, "{line}");
        }
    }
}
