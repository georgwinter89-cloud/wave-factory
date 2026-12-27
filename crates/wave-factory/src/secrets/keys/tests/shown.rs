//! What is hidden in a text that is shown: what the scan finds in it, and more.

mod texts;

use super::*;
use texts::{TEXTS, lines, written};

/// The lines that are hidden as a whole, and those that a key of the scan reaches over; one in a single line is not among them.
fn both(text: &str) -> (Vec<usize>, Vec<usize>) {
    let lines: Vec<&str> = text.split('\n').collect();
    let hidden = lines_to_hide(&lines).into_iter().enumerate();
    let hidden = hidden.filter_map(|(n, is_hidden)| is_hidden.then_some(n));
    let line_of = |at: usize| text[..at].matches('\n').count();
    let keys = Keys::new().find(text).into_iter();
    let found = keys.map(|key| line_of(key.at.start)..=line_of(key.at.end));
    let found = found.filter(|lines| lines.start() < lines.end()).flatten();
    (hidden.collect(), found.collect())
}

/// Nothing may be shown that would stop a release.
#[test]
fn every_line_of_a_key_that_the_scan_finds_is_hidden() {
    let mut keys = 0;
    for (name, above, body, below) in forms() {
        let whole = [above.clone(), body.clone(), below.clone()].concat();
        let cut = [above, body.clone()].concat();
        let rest = [body, below].concat();
        for lines in [whole, cut, rest] {
            for (before, after, between) in WRITTEN {
                let key = lines.iter().map(|l| format!("{before}{l}{after}"));
                let key = key.collect::<Vec<_>>().join(between);
                let text = format!("some text\n{key}\nand more");
                let (hidden, found) = both(&text);
                assert!(found.iter().all(|n| hidden.contains(n)), "{name}: {text}");
                keys += usize::from(!found.is_empty());
                let last = text.matches('\n').count();
                let is_around = |n: &usize| *n == 0 || *n == last;
                assert!(!hidden.iter().any(is_around), "{name}: {text}");
            }
        }
    }
    assert!(keys > 80, "{keys}");
}

/// The table says which, for keys that are whole, cut, or of a kind that the scan does not take for one.
#[test]
fn of_a_key_over_several_lines_every_line_is_hidden() {
    for (name, letters, hidden) in TEXTS {
        for written in written(letters) {
            let lines = lines(letters, *written);
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            let found = lines_to_hide(&lines).into_iter();
            let found: String = found.map(|h| if h { '#' } else { '.' }).collect();
            assert_eq!(found, hidden, "{name}, {written:?}");
        }
    }
}
