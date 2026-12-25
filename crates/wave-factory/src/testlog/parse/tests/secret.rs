//! What a test printed is kept without secrets, and with an end.

use super::super::super::hide::NAME;
use super::*;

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

/// A full line of a private key's body.
fn full_line() -> String {
    format!("{}\n", "a1B2c3D4".repeat(8))
}

/// The key's first or last line, put together at run time, or the scan finds the key in this file.
fn mark(word: &str) -> String {
    format!("{0}{word} PRIVATE {1}{0}", "-----", "KEY")
}

/// Its lines have no shape of their own, and only the end says what they were.
#[test]
fn a_private_key_without_its_first_line_is_not_kept() {
    let (end, full) = (mark("END"), full_line());
    let key = |lines: usize| format!("{}MIIEshort==\n{end}", full.repeat(lines));
    assert_eq!(message(&format!("a\n{}\nb", key(4))), "a\n•••\nb");
    // Its end lies behind what is kept.
    assert_eq!(message(&format!("a\n{}\nb", key(60))), "a\n•••\nb");
    let left = MESSAGE - 5;
    let said = message(&format!("{}\n{}", "x".repeat(left), key(4)));
    assert_eq!(said.trim_end_matches(|c| c != 'x').len(), left);
    assert!(said.len() <= MESSAGE, "{}", said.len());
    // Without that end they may be anything.
    let sums = key(4).replace(&end, "the end");
    assert_eq!(message(&sums), sums);
}

/// Hiding the first one makes the text shorter: the place of the next one is counted from then on.
#[test]
fn a_key_that_begins_in_the_line_where_another_one_ends_is_not_kept_either() {
    let (end, full) = (mark("END"), full_line());
    let first = full.repeat(3);
    let next = full.repeat(2);
    let said = message(&format!("a\n{first}{end} {full}{next}{end}\nb"));
    assert_eq!(said, "a\n•••\n•••\nb");
    // Set in with characters of three bytes, so that a wrong place lies in the middle of one.
    for short in ["MIIE==\n", "MIIEs==\n", "MIIEsh==\n"] {
        let next = format!("\u{2003}{full}").repeat(6);
        let said = message(&format!("a\n{first}{short}{end} {full}{next}{end}\nb"));
        assert_eq!(said, "a\n•••\n•••\nb");
    }
    // With its first line and no end nothing behind it is kept.
    let begin = mark("BEGIN");
    let said = message(&format!("a\n{first}{end} {begin}\nMIIabc\nMIIdef"));
    assert_eq!(said, "a\n•••");
}

/// Full lines in what one test said and an end in what the next one said are no key.
#[test]
fn no_key_goes_on_from_one_test_to_the_next() {
    let (last, full) = (mark("END"), full_line().repeat(4));
    let text = format!(
        "\nrunning 2 tests\ntest a ... FAILED\ntest b ... FAILED\n\nfailures:\n\n---- a stdout ----\n{full}\n\
         ---- b stdout ----\n{last}\nwords\n\n\nfailures:\n    a\n    b\n{}",
        end(0, 2, 0)
    );
    let found = read(&text, 101);
    assert_eq!(found.tests[0].message, full.trim_end());
    assert_eq!(found.tests[1].message, format!("{last}\nwords"));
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
