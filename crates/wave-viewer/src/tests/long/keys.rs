//! Private keys in texts of every kind: no line is shown that is hidden, or that the secret scan would find.

// One table for both programs. `lines_to_hide` is held to it in its own crate, and here what the page makes of that.
#[path = "../../../../wave-factory/src/secrets/keys/tests/shown/texts.rs"]
mod texts;

use super::rules;
use crate::secrets::HIDDEN;
use texts::{TEXTS, line, lines, written};
use wave_factory::secrets::{Patterns, Writing};

#[test]
fn of_a_key_over_several_lines_no_line_is_shown() {
    let r = rules();
    for (name, letters, hidden) in TEXTS {
        for written in written(letters) {
            let lines = lines(letters, *written);
            let case = format!("{name}, {written:?}");
            // In a patch each line has a sign, and that stays.
            for (sign, writing) in [
                ("", Writing::Text),
                ("+", Writing::Code),
                ("-", Writing::Code),
            ] {
                let signed: Vec<String> = lines.iter().map(|l| format!("{sign}{l}")).collect();
                let signed = signed.join("\n");
                let shown = if sign.is_empty() {
                    r.red.text(&signed)
                } else {
                    r.red.patch(&signed, writing)
                };
                // What is no line of a key is shown as it would be alone.
                let alone = lines.iter().zip(hidden.chars()).map(|(line, is_hidden)| {
                    let line = r.red.redact_as(line, writing);
                    let line = if is_hidden == '#' { HIDDEN } else { &line };
                    format!("{sign}{line}")
                });
                let expected: Vec<String> = alone.collect();
                assert_eq!(shown, expected.join("\n"), "{case}, {sign:?}");
            }
        }
    }
}

/// So the name before it can stay.
#[test]
fn a_key_in_one_line_is_hidden_inside_the_line() {
    let r = rules();
    for (letter, shown) in [('W', "it = \"•••\""), ('U', "it = \"•••"), ('w', "after")]
    {
        assert_eq!(r.red.redact(&line(letter)), shown, "{letter}");
    }
}

/// The scan and the page must never disagree about what a key is: this holds also for a row that somebody adds above.
#[test]
fn whatever_the_scan_finds_is_hidden() {
    let r = rules();
    let scan = Patterns::new(&[], &[]).unwrap();
    let mut found = 0;
    for (name, letters, _) in TEXTS {
        for written in written(letters) {
            let text = lines(letters, *written).join("\n");
            let shown = r.red.text(&text);
            let shown: Vec<&str> = shown.split('\n').collect();
            for key in scan.keys(&text) {
                let first = text[..key.at.start].matches('\n').count();
                let last = first + text[key.at.clone()].matches('\n').count();
                let is_one = first == last && shown[first].contains(HIDDEN);
                let all = &shown[first..=last];
                assert!(
                    is_one || all.iter().all(|l| *l == HIDDEN),
                    "{name}, {written:?}: {all:?}"
                );
                found += 1;
            }
            assert!(
                scan.keys(&shown.join("\n")).is_empty(),
                "{name}, {written:?}"
            );
        }
    }
    assert!(found > 300, "{found}");
}
