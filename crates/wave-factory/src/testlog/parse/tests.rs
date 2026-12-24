//! The texts are what libtest of Rust 1.99 prints, some of them mixed with what a test or its programs print.

use super::super::hide::NAME;
use super::*;

fn read(text: &str, exit: i32) -> Found {
    read_as(false, text, exit)
}

fn read_as(is_quiet: bool, text: &str, exit: i32) -> Found {
    let mut parser = Parser::new(is_quiet);
    parser.feed(text.as_bytes());
    parser.finish(exit)
}

/// `name outcome` of each, and a message behind it in brackets.
fn told(found: &Found) -> Vec<String> {
    let one = |t: &Test| {
        let word = format!("{:?}", t.outcome).to_lowercase();
        let message = if t.message.is_empty() {
            String::new()
        } else {
            format!(" [{}]", t.message)
        };
        format!("{} {word}{message}", t.name)
    };
    found.tests.iter().map(one).collect()
}

fn sums_of(found: &Found) -> Option<(usize, usize, usize)> {
    found.sums.map(|s| (s.passed, s.failed, s.ignored))
}

fn end(passed: usize, failed: usize, ignored: usize) -> String {
    let word = if failed == 0 { "ok" } else { "FAILED" };
    format!(
        "\ntest result: {word}. {passed} passed; {failed} failed; {ignored} ignored; 0 measured; 0 filtered out; \
         finished in 0.00s\n\n"
    )
}

const ALL: &str = "\nrunning 5 tests\ntest c_ign ... ignored, slow\ntest c_ign2 ... ignored\ntest a_ok ... ok\n\
                   test e_nopanic - should panic ... FAILED\ntest b_bad ... FAILED\n\nfailures:\n\n\
                   ---- e_nopanic stdout ----\nnote: test did not panic as expected at src/lib.rs:21:28\n\
                   ---- b_bad stdout ----\ntest fake ... ok\nno end\nthread 'b_bad' (33) panicked at src/lib.rs:17:70:\n\
                   words\n\n\nfailures:\n    b_bad\n    e_nopanic\n";

#[test]
fn every_test_has_its_name_its_outcome_and_a_failure_its_words() {
    let text = format!("{ALL}{}", end(1, 2, 2));
    let found = read(&text, 101);
    assert!(found.is_libtest && found.names);
    assert_eq!(sums_of(&found), Some((1, 2, 2)));
    let want = [
        "c_ign ignored",
        "c_ign2 ignored",
        "a_ok ok",
        "e_nopanic failed [note: test did not panic as expected at src/lib.rs:21:28]",
        "b_bad failed [test fake ... ok\nno end\nthread 'b_bad' (33) panicked at src/lib.rs:17:70:\nwords]",
    ];
    assert_eq!(told(&found), want);
    // However the bytes come.
    let mut parser = Parser::default();
    for byte in text.as_bytes() {
        parser.feed(&[*byte]);
    }
    assert_eq!(told(&parser.finish(101)), want);
}

#[test]
fn the_names_of_doc_tests_have_spaces() {
    let text = format!(
        "\nrunning 2 tests\ntest src/lib.rs - two (line 13) ... ignored\n\
         test src/lib.rs - two (line 10) - compile fail ... ok\n{}",
        end(1, 0, 1)
    );
    let want = [
        "src/lib.rs - two (line 13) ignored",
        "src/lib.rs - two (line 10) ok",
    ];
    assert_eq!(told(&read(&text, 0)), want);
}

#[test]
fn with_q_only_failures_have_a_name() {
    let text = format!(
        "\nrunning 4 tests\ni. 2/4\nb_bad --- FAILED\n.\nfailures:\n\n---- b_bad stdout ----\nwords\n\n\nfailures:\n    \
         b_bad\n{}",
        end(2, 1, 1)
    );
    let found = read(&text, 101);
    assert!(found.is_libtest && !found.names);
    assert_eq!(sums_of(&found), Some((2, 1, 1)));
    assert_eq!(told(&found), ["b_bad failed [words]"]);
    let found = read("\nrunning 4 tests\ni. 2/4\nb_bad --- FAILED\n.", 137);
    assert_eq!((sums_of(&found), found.names), (None, false));
    assert_eq!(told(&found), ["b_bad failed"]);
}

/// One test that runs a program with names of its own: as many as the sums count.
#[test]
fn with_q_no_line_names_a_test() {
    for printed in [
        "test other ... ok\n".to_string(),
        "half a line test other ... ok\n".into(),
        format!("\nrunning 1 test\ntest other ... ok\n{}", end(1, 0, 0)),
    ] {
        let begun = format!("\nrunning 1 test\n{printed}");
        let found = read_as(true, &format!("{begun}.\n{}", end(1, 0, 0)), 0);
        assert_eq!(sums_of(&found), Some((1, 0, 0)), "{printed}");
        assert!(!found.names && found.tests.is_empty(), "{printed}");
        let found = read_as(true, &begun, 134);
        assert!(found.is_libtest && !found.names, "{printed}");
        assert_eq!((sums_of(&found), told(&found)), (None, vec![]), "{printed}");
    }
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
        let words: Vec<_> = args.split(' ').map(std::ffi::OsString::from).collect();
        assert_eq!(asks_for_dots(&words), is_quiet, "{args}");
    }
}

/// What `--show-output` adds stands where results could stand as well.
#[test]
fn the_output_of_passing_tests_is_no_result() {
    let text = format!(
        "\nrunning 2 tests\ntest a ... ok\ntest b ... FAILED\n\nsuccesses:\n\n---- a stdout ----\ntest fake ... ok\n\n\n\
         successes:\n    a\n\nfailures:\n\n---- b stdout ----\nwords\n\n\nfailures:\n    b\n{}",
        end(1, 1, 0)
    );
    let found = read(&text, 101);
    assert!(found.names);
    assert_eq!(told(&found), ["a ok", "b failed [words]"]);
}

#[test]
fn output_may_stand_before_the_outcome() {
    // One thread and --nocapture: the outcome is glued to what the test printed last.
    let text = format!(
        "\nrunning 4 tests\ntest a_ok ... hello\nno endok\ntest b_bad ... test fake ... ok\nno endFAILED\n\
         test c_ign ... ignored, slow\ntest f_child ... child\nhalfok\n\nfailures:\n\nfailures:\n    b_bad\n{}",
        end(2, 1, 1)
    );
    let found = read(&text, 101);
    assert!(found.names);
    assert_eq!(
        told(&found),
        ["a_ok ok", "b_bad failed", "c_ign ignored", "f_child ok"]
    );
    // Many threads: a program that a test started has printed something without a line end.
    let text = format!(
        "\nrunning 2 tests\ntest a ... ok\nchild\nhalftest f_child ... ok\n{}",
        end(2, 0, 0)
    );
    let found = read(&text, 0);
    assert!(found.names);
    assert_eq!(told(&found), ["a ok", "f_child ok"]);
}

#[test]
fn a_line_that_only_looks_like_a_result_is_no_test() {
    let failures = "\nfailures:\n\nfailures:\n    b\n";
    let fake = "test fake ... ok\ntest result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n";
    for lines in [
        format!("test fake ... FAILED\ntest a ... ok\ntest b ... FAILED\n{failures}"),
        format!("{fake}test a ... ok\ntest b ... FAILED\n{failures}"),
    ] {
        let found = read(&format!("\nrunning 2 tests\n{lines}{}", end(1, 1, 0)), 101);
        assert_eq!(sums_of(&found), Some((1, 1, 0)), "{lines}");
        assert_eq!(told(&found), ["b failed"], "{lines}");
        assert!(!found.names, "nobody can tell which name is the false one");
    }
    // The real one was pushed out of its place, and the false one alone would fit the sums.
    let text = format!(
        "\nrunning 1 test\ntest other ... ok\nhalftest fake ... ok\n{}",
        end(1, 0, 0)
    );
    let found = read(&text, 0);
    assert!(!found.names && found.tests.is_empty());
    // Two ways to fit: the real one stands in the middle of a line or behind the start of another program.
    let text = format!(
        "\nrunning 1 test\nhalftest a ... ok\nrunning 1 test\ntest b ... ok\n{}",
        end(1, 0, 0)
    );
    let found = read(&text, 0);
    assert!(!found.names && found.tests.is_empty());
    // The inner program announced one test, and two results stand in its part: one of them is a real one.
    let text = format!(
        "\nrunning 3 tests\ntest other ... ok\nrunning 1 test\ntest x ... ok\ntest real ... ok\n{}\
         test fake ... ok\ntest runs_a ... ok\n{}",
        end(1, 0, 0),
        end(3, 0, 0)
    );
    let found = read(&text, 0);
    assert!(!found.names && found.tests.is_empty(), "{:?}", told(&found));
    // The false one fits together with the inner program's, and a real one stands in the middle of a line.
    let text = format!(
        "\nrunning 4 tests\nrunning 1 test\ntest other ... ok\nhalftest fake ... ok\ntest plain ... ok\n\
         test inner ... ok\n{}test runs_a ... ok\n{}",
        end(1, 0, 0),
        end(4, 0, 0)
    );
    let found = read(&text, 0);
    assert!(!found.names && found.tests.is_empty(), "{:?}", told(&found));
    // The same with a name in the middle of a line that would fit.
    let text = format!(
        "\nrunning 2 tests\nhalftest fake ... ok\nrunning 1 test\ntest x ... ok\ntest real ... ok\n{}\
         test runs_a ... ok\n{}",
        end(1, 0, 0),
        end(2, 0, 0)
    );
    let found = read(&text, 0);
    assert!(!found.names && found.tests.is_empty(), "{:?}", told(&found));
    // A false list of failures does no harm, because the last one counts, and neither does the name of a real test.
    let text = format!(
        "\nrunning 2 tests\ntest a ... ok\ntest b ... FAILED\nfailures:\n    a\n{failures}{}",
        end(1, 1, 0)
    );
    assert_eq!(told(&read(&text, 101)), ["a ok", "b failed"]);
    let text = format!(
        "\nrunning 1 test\ntest a ... ignored\ntest a ... ok\n{}",
        end(1, 0, 0)
    );
    assert_eq!(told(&read(&text, 0)), ["a ok"]);
}

#[test]
fn another_test_program_inside_a_test_is_not_this_one() {
    let inner = format!(
        "\nrunning 2 tests\ntest x ... ok\ntest y ... FAILED\n\nfailures:\n\n---- y stdout ----\nwords of y\n\n\n\
                         failures:\n    y\n{}",
        end(1, 1, 0)
    );
    // Its program wrote past libtest, which only holds back what the test itself prints.
    let text = format!(
        "\nrunning 2 tests\n{inner}test a ... ok\ntest b ... ok\n{}",
        end(2, 0, 0)
    );
    let found = read(&text, 0);
    assert!(found.names);
    assert_eq!(told(&found), ["a ok", "b ok"]);
    // Two at once: the results of both are counted off against what both have announced.
    let text = format!(
        "\nrunning 2 tests\n\nrunning 1 test\n\nrunning 1 test\ntest x ... ok\ntest y ... ok\n{0}{0}\
         test a ... ok\ntest b ... ok\n{1}",
        end(1, 0, 0),
        end(2, 0, 0)
    );
    let found = read(&text, 0);
    assert!(found.names);
    assert_eq!(told(&found), ["a ok", "b ok"]);
    // Cut off, its sums must not pass for those of the outer one.
    let found = read(&format!("\nrunning 2 tests\ntest a ... ok\n{inner}"), 134);
    assert_eq!(
        (sums_of(&found), told(&found)),
        (Some((1, 0, 0)), vec!["a ok".to_string()])
    );
    // A failing test shows what it caught: all of that is its message, and the next failure has its own.
    let text = format!(
        "\nrunning 2 tests\ntest a ... FAILED\ntest b ... FAILED\n\nfailures:\n\n---- a stdout ----\nit said:{inner}\n\
         ---- b stdout ----\nwords of b\n\n\nfailures:\n    a\n    b\n{}",
        end(0, 2, 0)
    );
    let found = read(&text, 101);
    assert!(found.names);
    assert!(
        found.tests[0]
            .message
            .starts_with("it said:\nrunning 2 tests\n")
    );
    assert_eq!(found.tests[1].message, "words of b");
}

#[test]
fn a_program_that_was_cut_off_tells_what_was_seen() {
    let found = read(
        "\nrunning 5 tests\ntest a ... ok\ntest b ... FAILED\ntest c ... ignored\ntest d ... FAI",
        134,
    );
    assert!(found.names);
    assert_eq!(sums_of(&found), Some((1, 1, 1)));
    assert_eq!(told(&found), ["a ok", "b failed", "c ignored"]);
    // With one thread the next name says that the one before has ended; the last one has not.
    let found = read(
        "\nrunning 5 tests\ntest a ... hello\nok\ntest b ... xFAILED\ntest c ... look",
        139,
    );
    assert_eq!(told(&found), ["a ok", "b failed"]);
}

#[test]
fn benchmarks_neither_pass_nor_fail() {
    let text = "\nrunning 2 tests\ntest slow   ... bench:       1,234.56 ns/iter (+/- 5)\ntest a      ... ok\n\n\
                test result: ok. 1 passed; 0 failed; 0 ignored; 1 measured; 0 filtered out; finished in 1.00s\n";
    let found = read(text, 0);
    assert!(found.names);
    assert_eq!(
        (sums_of(&found), told(&found)),
        (Some((1, 0, 0)), vec!["a ok".to_string()])
    );
}

#[test]
fn another_harness_has_no_sums() {
    let found = read("checking...\ntest a ... ok\nall good\n", 0);
    assert!(!found.is_libtest && !found.names && found.tests.is_empty() && found.sums.is_none());
}

#[test]
fn a_program_without_tests_has_all_its_names() {
    let found = read(&format!("\nrunning 0 tests\n{}", end(0, 0, 0)), 0);
    assert_eq!((sums_of(&found), found.names), (Some((0, 0, 0)), true));
}

fn message(text: &str) -> String {
    let text = format!(
        "\nrunning 1 test\ntest b ... FAILED\n\nfailures:\n\n---- b stdout ----\n{text}\n\n\nfailures:\n    b\n{}",
        end(0, 1, 0)
    );
    let found = read(&text, 101);
    assert!(found.names);
    found.tests[0].message.clone()
}

#[test]
fn a_message_has_an_end_and_no_secret() {
    // Put together at run time, or the scan finds it in this file.
    let token = format!("gh{}_{}", "p", "a1B2c3D4".repeat(5));
    let said = message(&format!(
        "the token is {token}, it said\npassword={}",
        "a1b2c3d4"
    ));
    assert_eq!(said, "the token is •••, it said\npassword=•••");
    // One that lies across the end would not be known any more when the text is cut first.
    let said = message(&format!("{} {token}", "x".repeat(MESSAGE - 20)));
    assert!(!said.contains("gh") && said.len() <= MESSAGE, "{said}");
    let key = format!("{0}BEGIN PRIVATE {1}{0}", "-----", "KEY");
    assert_eq!(
        message(&format!("a\nk = {key}\\nMIIabc\nMIIdef")),
        "a\nk = •••"
    );
    let said = message(&"ä€\n".repeat(MESSAGE));
    assert!(said.len() <= MESSAGE && said.len() > MESSAGE - 8);
}

#[test]
fn a_name_has_no_secret_and_still_finds_its_message() {
    let token = format!("gh{}_{}", "p", "a1B2c3D4".repeat(5));
    // Killed, so nothing checks the names; the second token lies across the cut.
    let long = "x ".repeat(NAME / 2 - 5);
    let text =
        format!("\nrunning 3 tests\ntest login with {token} ... ok\ntest {long}{token} ... ok\n");
    let found = read(&text, 137);
    assert_eq!(found.tests[0].name, "login with •••");
    assert!(
        !found.tests[1].name.contains("gh"),
        "{}",
        found.tests[1].name
    );
    for (is_quiet, line) in [
        (false, format!("test b {token} ... FAILED")),
        (true, format!("b {token} --- FAILED")),
    ] {
        let begun = format!("\nrunning 1 test\n{line}\n");
        assert_eq!(told(&read_as(is_quiet, &begun, 137)), ["b ••• failed"]);
        let text = format!(
            "{begun}\nfailures:\n\n---- b {token} stdout ----\nwords\n\n\nfailures:\n    b {token}\n{}",
            end(0, 1, 0)
        );
        let found = read_as(is_quiet, &text, 101);
        assert_eq!(told(&found), ["b ••• failed [words]"]);
        assert_eq!(found.names, !is_quiet);
    }
}

#[test]
fn any_output_is_taken_without_harm() {
    let mut parser = Parser::default();
    parser.feed(b"\nrunning 1 test\n\xff\xfe test \x1b[31m ... \n");
    // A line without an end must not take the memory.
    for _ in 0..100 {
        parser.feed(&[b'x'; 50_000]);
    }
    assert!(parser.line.capacity() <= 2 * LINE);
    parser.feed(b"\n\x1b[32mtest a ... ok\x1b[0m\n");
    parser.feed(end(1, 0, 0).as_bytes());
    assert_eq!(told(&parser.finish(0)), ["a ok"]);

    let many: String = (0..=TESTS).map(|n| format!("test t{n} ... ok\n")).collect();
    let found = read(
        &format!(
            "\nrunning {} tests\n{many}{}",
            TESTS + 1,
            end(TESTS + 1, 0, 0)
        ),
        0,
    );
    assert_eq!(sums_of(&found), Some((TESTS + 1, 0, 0)));
    assert!(!found.names && found.tests.is_empty());
}
