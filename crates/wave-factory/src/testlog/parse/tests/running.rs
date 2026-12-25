//! Which test ran when the program ended before its time, and how many it had announced.

use super::*;

/// The names, and the number that was announced.
fn left(call: Call, text: &str, exit: i32) -> (Vec<String>, Option<usize>) {
    let mut parser = Parser::new(call);
    parser.feed(text.as_bytes());
    let found = parser.finish(exit);
    (found.running, found.total)
}

const ONE: Call = Call {
    is_quiet: false,
    has_one_thread: true,
};

#[track_caller]
fn runs(text: &str, name: Option<&str>) {
    let text = format!("\nrunning 5 tests\n{text}");
    let names: Vec<String> = name.into_iter().map(String::from).collect();
    assert_eq!(left(ONE, &text, 134), (names, Some(5)), "{text}");
}

#[test]
fn with_one_thread_the_test_that_had_begun_is_named() {
    runs("test a ... ok\ntest b ... ", Some("b"));
    runs("test a - should panic ... ", Some("a"));
    runs("test a ... hello\nok\ntest b ... words\nmore\n", Some("b"));
    // libtest ends the line behind an outcome, so this is the test's own word.
    runs("test a ... it is ok", Some("a"));
    runs("test a ... ok\ntest b ... ignored, slow\n", None);
    runs("", None);
}

/// Another program's line stands among them when a test starts one, and it writes past libtest.
#[test]
fn with_more_threads_or_dots_nobody_can_say_it() {
    let text = "\nrunning 5 tests\ntest a ... ok\ntest x ... something\n";
    let many = Call::default();
    assert_eq!(left(many, text, 134), (vec![], Some(5)));
    let quiet = Call {
        is_quiet: true,
        ..ONE
    };
    assert_eq!(left(quiet, text, 134), (vec![], Some(5)));
}

#[test]
fn an_outcome_that_may_be_the_test_s_own_word_names_nobody() {
    runs("test a ... hello\nok\n", None);
    runs("test a ... hello\nthis FAILED\n", None);
}

#[test]
fn a_name_that_comes_too_early_is_not_believed() {
    // A program that test `a` ran printed the second line.
    runs("test a ... \ntest x ... something\n", None);
    runs("test a ... \ntest x ... something\nok\ntest b ... ", None);
}

/// A thread that test `a` has left behind writes in front of the next name, or behind the outcome.
#[test]
fn a_test_that_has_ended_is_not_named_when_the_next_name_is_hidden() {
    runs("test a ... hi\nok\n.test b ... ", None);
    runs("test a ... hi\nok\n.test b ... ok\n.", None);
    runs("test a ... hi\nok.\n.test b ... ", None);
    runs("test a ... hi\nok.\n.test b ... ok\n.", None);
    // The next test prints the word itself.
    runs("test a ... hi\nok\n.test b ... my test here", None);
    runs(
        "test a ... hi\nok\n.test b ... starting test \nmore\n",
        None,
    );
}

/// The outcome of a test may stand in any line since its name, not only in the last one: a thread that it has left behind
/// goes on printing.
#[test]
fn a_test_that_may_have_ended_is_not_named_whatever_comes_after() {
    runs("test a ... hi\nok\nmore\n", None);
    runs("test a ... hi ok\nmore\nand more", None);
    // `lo`, printed without a line end, and the outcome.
    runs("test a ... look\nmore\n", None);
    runs("test a ... hi\nFAILED\nmore\nok", None);
    // The next one has its own lines.
    runs("test a ... it is\nok\nok\ntest b ... words\n", Some("b"));
    runs(
        "test a ... it is\nok\nmore\nok\ntest b ... words\nit is ok",
        Some("b"),
    );
}

/// Behind the kept part of an endless line can stand an outcome and the next name.
#[test]
fn a_line_that_was_cut_names_nobody() {
    let long = "x".repeat(LINE);
    runs(&format!("test a ... {long}ok\n"), None);
    runs(
        &format!("test a ... hi\nok\n{long}test b ... words\n"),
        None,
    );
    // What is kept ends like an outcome, by chance: it is none.
    let ok = &format!("test a ... {}ok", &long[..LINE - 13]);
    assert_eq!(ok.len(), LINE);
    runs(&format!("{ok}{long}\ntest b ... words\n"), None);
    runs(&format!("test a ... {}\n", &long[..LINE - 20]), Some("a"));
}

/// libtest ends the line behind an outcome, so an endless line holds none until it ends.
#[test]
fn a_cut_line_without_an_end_is_the_test_s_own() {
    let long = "x".repeat(LINE);
    runs(&format!("test a ... {long}ok"), Some("a"));
    runs(&format!("test a ... hi\n{long}ok"), Some("a"));
    runs(&format!("test a ... hi\nok\n{long}"), None);
}

/// A thread of the test before it printed the word right in front of the next name.
#[test]
fn a_name_that_is_not_one_word_is_not_given() {
    runs("test a ... hi\nok\ntest test b ... ", None);
    runs("test a ... hi\nok\ntest my words test b ... look\n", None);
}

#[test]
fn behind_the_program_s_own_sums_no_test_runs() {
    let end = end(1, 0, 0);
    // The program ran into something after its last test.
    runs(&format!("test a ... hello\nok\n{end}more\n"), None);
    runs(
        "test a ... hello\nFAILED\n\nfailures:\n\n---- a stdout ----\nwords\n",
        None,
    );
}

#[test]
fn another_test_program_inside_does_not_hide_the_one_that_ran_it() {
    let inner = "\nrunning 2 tests\ntest x ... ok\ntest y ... ";
    let whole = format!("{inner}ok\n{}", end(2, 0, 0));
    runs(&format!("test a ... {whole}"), Some("a"));
    runs(&format!("test a ... {whole}ok\ntest b ... "), Some("b"));
    // Cut off itself, it is still open, and nobody can tell whose the next names are.
    runs(&format!("test a ... {inner}"), None);
    runs(&format!("test a ... {inner}\nok\ntest b ... "), None);
}

#[test]
fn a_program_that_got_through_has_none_and_still_says_how_many() {
    let text = format!(
        "\nrunning 2 tests\ntest a ... x\nok\ntest b ... ok\n{}",
        end(2, 0, 0)
    );
    assert_eq!(left(ONE, &text, 0), (vec![], Some(2)));
    // The harness is not libtest.
    assert_eq!(left(ONE, "test a ... look\n", 134), (vec![], None));
}
