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

#[cfg(test)]
mod tests {
    use super::*;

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
