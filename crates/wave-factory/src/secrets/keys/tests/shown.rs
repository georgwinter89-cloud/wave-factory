//! What is hidden in a text that is shown, beside what the scan finds in it. Which lines more, the viewer's tests say.

use super::*;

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

/// Two marks in one line: each belongs to a key of its own, above and below.
#[test]
fn an_end_and_a_beginning_in_one_line_hide_both_ways() {
    let label = format!("PRIVATE {}", "KEY");
    let (begin, end) = (mark("BEGIN", &label), mark("END", &label));
    for both_marks in [
        format!("{end} {begin}"),
        format!("{end}{}", &begin[DASHES.len()..]),
    ] {
        // So short that the scan makes nothing of it.
        let text = format!("some text\nabc=\n{both_marks}\nabc=\nand more");
        assert_eq!(both(&text), (vec![1, 2, 3], vec![]), "{text}");
    }
}
