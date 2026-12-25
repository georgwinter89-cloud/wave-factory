//! What a command's answer says: whether it went well, and how many tests passed and failed.

use crate::classify::judge;
use crate::model::Kind;

#[test]
fn an_answer_tells_success_and_the_test_counts() {
    let green = "running 7 tests
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
9:running 6 tests
12:test result: ok. 5 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s";
    let o = judge(Kind::Test, green, false);
    assert_eq!((o.ok, o.pass, o.fail), (true, Some(12), Some(0)));
    let red = "Exit code 101\nrunning 7 tests\ntest result: FAILED. 6 passed; 1 failed; 0 ignored";
    let o = judge(Kind::Test, red, true);
    assert_eq!((o.ok, o.pass, o.fail), (false, Some(6), Some(1)));
    assert!(!judge(Kind::Build, "error: could not compile `store`", false).ok);
    assert!(!judge(Kind::Build, "error[E0308]: mismatched types", false).ok);
    let own = "In all 7 passed and 2 failed: 3 passed, 1 failed\nrunning 4 tests\ntest result: bad. 3 passed; 1 failed; 0 ignored";
    assert_eq!(
        judge(Kind::Test, own, false).pass,
        None,
        "not cargo's words"
    );
    let o = judge(Kind::Build, "Finished", false);
    assert_eq!((o.ok, o.pass), (true, None));
}

/// A test can print such a line itself, as the tests of a reader of test results do.
#[test]
fn a_result_that_does_not_fit_its_program_is_none() {
    let of = |text: &str| {
        let o = judge(Kind::Test, text, false);
        (o.ok, o.pass, o.fail)
    };
    let result = |word: &str, passed: u64, failed: u64| {
        format!("test result: {word}. {passed} passed; {failed} failed; 0 ignored; 0 measured\n")
    };
    let huge = result("ok", 4_294_967_295, 0);
    let three = result("ok", 3, 0);
    assert_eq!(
        of(&format!(
            "running 3 tests\n{huge}{}{three}",
            result("FAILED", 0, 7)
        )),
        (true, Some(3), Some(0))
    );
    assert_eq!(of(&huge), (true, None, None));
    // Two programs, one of whose tests starts another one.
    let inner = format!("running 1 test\n{}", result("ok", 1, 0));
    assert_eq!(
        of(&format!("running 3 tests\n{inner}{three}{inner}")),
        (true, Some(4), Some(0))
    );
    // Behind `tail` the announcement is gone: red it is, but nobody knows how much of it.
    assert_eq!(of(&result("FAILED", 6, 1)), (false, None, None));
    // The same when the first program was cut off, or the middle of the output is gone.
    for between in ["", "... [900 lines truncated] ...\n", "test a ... ok\n"] {
        let cut = format!("running 300 tests\n{between}{}", result("FAILED", 19, 1));
        assert_eq!(of(&cut), (false, None, None), "{cut}");
        assert_eq!(of(&format!("{cut}{inner}")), (false, Some(1), Some(0)));
    }
    let program = format!("running 4294967295 tests\n{huge}");
    assert_eq!(
        of(&format!("{program}{program}")),
        (true, Some(u32::MAX), Some(0)),
        "the sum stops at the largest number"
    );
}

/// `cargo nextest run 2>&1 | tail` ends well whatever the tests did: only its last line tells.
#[test]
fn the_summary_of_nextest_tells_a_red_run_behind_a_pipe() {
    for (line, ok, pass, fail) in [
        ("3 tests run: 2 passed, 1 failed, 0 skipped", false, 2, 1),
        ("3 tests run: 3 passed, 0 skipped", true, 3, 0),
        (
            "1 test run: 1 passed (1 slow, 1 failed before), 4 skipped",
            true,
            1,
            0,
        ),
        (
            "4/9 tests run: 1 passed (1 flaky), 1 failed, 1 timed out, 1 exec failed, 0 skipped",
            false,
            1,
            3,
        ),
        ("2 tests run: 0 passed, 2 timed out, 0 skipped", false, 0, 2),
    ] {
        let said = format!("────────────\n     Summary [   0.005s] {line}\nerror: test run failed");
        let o = judge(Kind::Test, &said, false);
        assert_eq!(
            (o.ok, o.pass, o.fail),
            (ok, Some(pass), Some(fail)),
            "{line}"
        );
    }
    // It shows what a failed test printed, and the program's own sum in that. What comes behind the summary is another run.
    let sum = |passed: u8, failed: u8| {
        let word = if failed == 0 { "ok" } else { "FAILED" };
        format!(
            "running {} tests\ntest result: {word}. {passed} passed; {failed} failed; 0 ignored; 0 measured; 2 filtered out\n",
            passed + failed
        )
    };
    let said = format!(
        "        FAIL [   0.003s] zz tests::b\n--- STDOUT:              zz tests::b ---\n\n{}\
         ------------\n     Summary [   0.005s] 3 tests run: 2 passed, 1 failed, 0 skipped\n",
        sum(0, 1)
    );
    let o = judge(Kind::Test, &said, false);
    assert_eq!((o.ok, o.pass, o.fail), (false, Some(2), Some(1)));
    let o = judge(Kind::Test, &format!("{said}{}", sum(4, 0)), false);
    assert_eq!((o.ok, o.pass, o.fail), (false, Some(6), Some(1)));
    // So is what stands above its first line, also when a test of its own failed as well.
    let starts = "    Starting 3 tests across 1 binary (2 tests skipped)\n";
    let green = "     Summary [   0.005s] 3 tests run: 3 passed, 0 skipped\n";
    let before = sum(4, 1);
    for (after, pass, fail) in [(green, 7, 1), (&said, 6, 2), (&sum(0, 1), 4, 2)] {
        let o = judge(Kind::Test, &format!("{before}{starts}{after}"), false);
        assert_eq!((o.ok, o.pass, o.fail), (false, Some(pass), Some(fail)));
    }
    // The same when `grep` put a number or a name before each line.
    for (first, last) in [("12:", "14:"), ("log:", "log:")] {
        let said = format!("{before}{first}{starts}{last}{green}");
        let o = judge(Kind::Test, &said, false);
        assert_eq!((o.ok, o.pass, o.fail), (false, Some(7), Some(1)), "{said}");
    }
    for line in [
        "Summary [x] 3 files run: 2 passed, 1 failed",
        "Summary [x] 3 tests run: all failed",
        "3 tests run: 1 failed",
    ] {
        assert_eq!(judge(Kind::Test, line, false).fail, None, "{line}");
    }
}
