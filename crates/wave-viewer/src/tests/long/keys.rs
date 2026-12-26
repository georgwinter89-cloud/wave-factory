//! Private keys in texts of every kind: which lines are hidden, and that none is shown that the secret scan would find.

use super::{key_line, rules};
use crate::secrets::HIDDEN;
use wave_factory::secrets::{Patterns, Writing, lines_to_hide};

/// Texts line by line, one letter for each as [`line`] has it, and behind that `#` for each line that is hidden as a whole.
const TEXTS: [(&str, &str, &str); 44] = [
    ("RSA", "tBkksEt", ".#####."),
    ("PGP", "tPv_kks=Qt", ".########."),
    ("OpenSSH", "tOkkot", ".####."),
    ("with a password", "tBh_kksEt", ".#######."),
    ("a certificate", "tCkksct", ".#####."),
    ("only its first and last line", "tBEt", ".##."),
    ("prose inside", "tBktkEt", ".#####."),
    ("two keys", "tBksEBksEt", ".########."),
    ("two keys, prose between", "tBksEtBksEt", ".####.####."),
    ("without its end", "tBkkst", ".####."),
    ("without its end, at the end", "tBkk", ".###"),
    (
        "without its end, another one below",
        "tBkkBkkEt",
        ".#######.",
    ),
    ("only named", "tBt", ".#."),
    ("named, and a word", "tBwt", ".##."),
    ("the end of another one", "tBkkQt", ".####."),
    ("its last lines", "kksEt", "####."),
    ("its last lines, PGP", "kks=Qt", "#####."),
    ("its last lines, headers", "h_kkEt", "#####."),
    ("an end alone", "tEt", ".#."),
    ("an end below a word", "twEt", ".##."),
    ("ends", "tEEkEt", ".####."),
    ("two in a line", "tB2Et", ".###."),
    ("written line ends", "tBnEt", ".###."),
    ("dashes in common", "tGt", ".#."),
    ("dashes in common, the key goes on", "tGkkst", ".####."),
    ("end and beginning", "tBkgkEt", ".#####."),
    ("apart", "tBkxkEt", ".#####."),
    ("in one line", "tWt", "..."),
    ("in one line, a key below", "tWBkEt", "..###."),
    ("in one line, cut", "tUkkst", ".####."),
    ("in one line, its last lines", "tTt", ".#."),
    ("in one line, its last lines, more above", "kkTt", "###."),
    ("no key at all", "tkkkst", "......"),
    ("words", "twwt", "...."),
    // Here the scan finds a key where only some of its lines looked like one before.
    ("PGP without its end", "tPv_kks=t", ".#######."),
    ("its last lines, PGP's header", "v_kkkQt", "######."),
    ("two in a line, cut", "tB2st", ".###."),
    ("two in a line, its last lines", "2kEt", "###."),
    ("two in a line, three full ones", "2kkEt", "####."),
    ("written line ends, cut", "tBnst", ".###."),
    ("written line ends, its last lines", "nkEt", "###."),
    ("end and beginning, cut", "tBkgkst", ".#####."),
    ("end and beginning, its last lines", "kkkgkkEt", "#######."),
    ("apart, its last lines", "kkkxkkEt", "#######."),
];

/// How a line may be written: what stands before it, and what behind it.
const WRITTEN: [(&str, &str); 9] = [
    ("", ""),
    ("", "\r"),
    ("  \"", "\\n\" +"),
    ("// ", ""),
    (" * ", ""),
    ("> ", ""),
    ("[", "],"),
    // To the scan these can be words of the line. Of several words in one line neither reading makes a key then.
    ("- ", ""),
    ("+", ""),
];

fn written(letters: &str) -> &'static [(&'static str, &'static str)] {
    let most = if letters.contains('2') {
        7
    } else {
        WRITTEN.len()
    };
    &WRITTEN[..most]
}

/// The first or the last line of a block. Put together at run time, or the scan finds it in this repository.
fn mark(word: &str, label: &str) -> String {
    let label = label.replace('*', &format!("PRIVATE {}", "KEY"));
    format!("{0}{word} {label}{0}", "-".repeat(5))
}

fn line(letter: char) -> String {
    let (begin, end, key) = (mark("BEGIN", "RSA *"), mark("END", "RSA *"), key_line(1));
    match letter {
        'B' => begin,
        'E' => end,
        'P' => mark("BEGIN", "PGP * BLOCK"),
        'Q' => mark("END", "PGP * BLOCK"),
        'O' => mark("BEGIN", "OPENSSH *"),
        'o' => mark("END", "OPENSSH *"),
        'C' => mark("BEGIN", "CERTIFICATE"),
        'c' => mark("END", "CERTIFICATE"),
        // The body: a full line, two with other line ends, the last one, and PGP's checksum.
        'k' => key,
        '2' => format!("{key} {key}"),
        'n' => format!("{key}\\n{key}"),
        's' => "c2hvcnQ=".into(),
        '=' => "=aB1x".into(),
        // What may stand above it.
        'h' => "Proc-Type: 4,ENCRYPTED".into(),
        'v' => "Version: 2".into(),
        '_' => String::new(),
        // Two marks in one line, with their dashes in common or not.
        'G' => format!("{begin}{}", &end[5..]),
        'g' => format!("{end}{}", &begin[5..]),
        'x' => format!("{end} {begin}"),
        // A key in one line: whole, without its end, and without its beginning.
        'W' => format!("it = \"{begin}\\n{key}\\n{end}\""),
        'U' => format!("it = \"{begin}\\n{key}\\n"),
        'T' => format!("it = \"{key}\\n{key}\\n{key}\\n{end}\""),
        'w' => "after".into(),
        't' => "a line of prose".into(),
        _ => unreachable!("{letter}"),
    }
}

fn lines(letters: &str, (before, behind): (&str, &str)) -> Vec<String> {
    let all = letters.chars().map(line);
    all.map(|line| format!("{before}{line}{behind}")).collect()
}

#[test]
fn of_a_key_over_several_lines_no_line_is_shown() {
    let r = rules();
    for (name, letters, hidden) in TEXTS {
        for written in written(letters) {
            let lines = lines(letters, *written);
            let case = format!("{name}, {written:?}");
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            let found = lines_to_hide(&refs).into_iter();
            let found: String = found.map(|h| if h { '#' } else { '.' }).collect();
            assert_eq!(found, hidden, "{case}");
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
