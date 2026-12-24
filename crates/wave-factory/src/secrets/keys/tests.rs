use super::*;
use crate::secrets::{HIDDEN, HeadlessKey, Patterns, Writing};

// Every key is put together at run time: written out here, it would be a hit of the scan itself.
fn mark(word: &str, label: &str) -> String {
    let dashes = "-".repeat(5);
    format!("{dashes}{word} {label}{dashes}")
}

/// A line of base64 with this many characters, another one for each `n`.
fn line(n: usize, long: usize) -> String {
    let all = "MIIEpAIBAAKCAQEA7+x9/Zq3".chars().cycle();
    all.skip(n * 5).take(long).collect()
}

fn body(lines: usize, long: usize) -> Vec<String> {
    let mut all: Vec<String> = (0..lines).map(|n| line(n, long)).collect();
    all.push(format!("{}==", line(lines, 30)));
    all
}

/// A name, the lines above the body, the body, and the lines below it.
type Form = (&'static str, Vec<String>, Vec<String>, Vec<String>);

fn forms() -> Vec<Form> {
    let of = |label: &str| {
        let label = format!("{label}PRIVATE {}", "KEY");
        (vec![mark("BEGIN", &label)], vec![mark("END", &label)])
    };
    let (rsa, rsa_end) = of("RSA ");
    let (openssh, openssh_end) = of("OPENSSH ");
    let (plain, plain_end) = of("");
    let label = format!("PGP PRIVATE {} BLOCK", "KEY");
    let mut old = rsa.clone();
    old.extend(["Proc-Type: 4,ENCRYPTED", "DEK-Info: AES-128-CBC,0A1B2C", ""].map(String::from));
    let pgp = vec![
        mark("BEGIN", &label),
        "Comment: alice at home".into(),
        String::new(),
    ];
    vec![
        ("RSA", rsa, body(12, 64), rsa_end.clone()),
        ("an older one with a password", old, body(12, 64), rsa_end),
        ("OpenSSH", openssh, body(5, 70), openssh_end),
        ("PKCS 8", plain, body(3, 64), plain_end),
        (
            "PGP",
            pgp,
            body(8, 64),
            vec!["=aB1x".into(), mark("END", &label)],
        ),
    ]
}

/// How a line of a key may be written: what stands before it, what behind it, and what between two of them.
const WRITTEN: [(&str, &str, &str); 8] = [
    ("", "", "\n"),
    ("", "", "\r\n"),
    ("", "", "\\n"),
    ("", "", " "),
    ("  ", "", "\n"),
    ("// ", "", "\n"),
    (" * ", "", "\n"),
    ("    \"", "\\n\" +", "\n"),
];

/// The text as a reader shows it that hides what the scan finds.
fn hidden(text: &str) -> String {
    let patterns = Patterns::new(&[], &[]).unwrap();
    let mut shown = text.to_string();
    for hit in patterns.secrets(text, Writing::Text).iter().rev() {
        assert_eq!(hit.name, HeadlessKey::NAME);
        shown.replace_range(hit.at.clone(), HIDDEN);
    }
    shown
}

/// Nothing of the body is left, wherever a line ends and whatever a language puts around it.
#[test]
fn the_whole_key_is_one_finding_in_every_form() {
    for (name, above, body, below) in forms() {
        let all = [above, body, below].concat();
        for (before, after, between) in WRITTEN {
            let lines: Vec<String> = all.iter().map(|l| format!("{before}{l}{after}")).collect();
            let key = lines.join(between);
            let text = format!("a = 1{between}{key}{between}b = 2");
            let shown = hidden(&text);
            let expected = format!("a = 1{between}{before}{HIDDEN}{after}{between}b = 2");
            assert_eq!(shown, expected, "{name}, {between:?}");
        }
    }
}

/// A text that ends in the middle of a key, or was cut out of one.
#[test]
fn without_an_end_what_looks_like_the_body_belongs_to_it() {
    for (name, above, body, below) in forms() {
        let whole = [above.clone(), body.clone()].concat().join("\n");
        assert_eq!(hidden(&whole), HIDDEN, "{name}");
        assert_eq!(
            hidden(&format!("{whole}\nthe end")),
            format!("{HIDDEN}\nthe end")
        );
        let comment = format!("// {}", whole.replace('\n', "\n// "));
        assert_eq!(hidden(&comment), format!("// {HIDDEN}"), "{name}");
        let spaced = whole.replace('\n', " ");
        assert_eq!(
            hidden(&format!("{spaced} is it")),
            format!("{HIDDEN} is it"),
            "{name}"
        );
        // The end of another one is not the end of this one.
        let other = mark("END", &format!("EC PRIVATE {}", "KEY"));
        assert_eq!(
            hidden(&format!("{whole}\nx y\n{other}")),
            format!("{HIDDEN}\nx y\n{other}")
        );
        // Two on end, the first one cut.
        let next = [above.clone(), body.clone(), below].concat().join("\n");
        assert_eq!(
            hidden(&format!("{whole}\n{next}")),
            format!("{HIDDEN}\n{HIDDEN}")
        );
        // A text that only names the line goes on.
        let named = format!("{} is how it begins\nand then text", above[0]);
        assert_eq!(
            hidden(&named),
            format!("{HIDDEN} is how it begins\nand then text")
        );
    }
}

#[test]
fn a_text_that_begins_in_the_middle_of_a_key_shows_nothing_of_it() {
    for (name, _, body, below) in forms() {
        let rest = [body.clone(), below.clone()].concat().join("\n");
        assert_eq!(hidden(&rest), HIDDEN, "{name}");
        assert_eq!(
            hidden(&format!("a b\n{rest}\nc")),
            format!("a b\n{HIDDEN}\nc")
        );
        assert_eq!(
            hidden(&rest[11..]),
            if body.len() > 4 { HIDDEN } else { &rest[11..] }
        );
        for (before, after, between) in WRITTEN {
            let lines = [body.clone(), below.clone()].concat();
            let lines = lines.iter().map(|l| format!("{before}{l}{after}"));
            let rest = lines.collect::<Vec<_>>().join(between);
            assert_eq!(
                hidden(&format!("a b{between}{rest}{between}c")),
                format!("a b{between}{before}{HIDDEN}{after}{between}c"),
                "{name}, {between:?}"
            );
        }
        // Two full lines could be anything.
        let two = [&body[body.len() - 3..], &below[..]].concat().join("\n");
        assert_eq!(hidden(&two), two, "{name}");
    }
}

/// The lines that are no key, whatever they look like.
fn harmless() -> Vec<String> {
    let block = |label: &str| {
        let all = [
            vec![mark("BEGIN", label)],
            body(12, 64),
            vec![mark("END", label)],
        ];
        all.concat().join("\n")
    };
    let sums: Vec<String> = (0..8).map(|n| format!("{n}a1b2c3d").repeat(8)).collect();
    let picture = body(40, 64).join("\n");
    vec![
        block("CERTIFICATE"),
        block("RSA PUBLIC KEY"),
        block("PGP PUBLIC KEY BLOCK"),
        sums.join("\n"),
        format!("<img src=\"data:image/png;base64,\n{picture}\">"),
        // An end far below, or named in a text, is none of theirs.
        format!(
            "{}\nan example\n{}",
            sums.join("\n"),
            mark("END", &format!("PRIVATE {}", "KEY"))
        ),
    ]
}

#[test]
fn other_blocks_of_base64_are_none() {
    for text in harmless() {
        assert_eq!(hidden(&text), text);
        assert_eq!(trailed(&text), None, "{text}");
    }
}

/// The numbers of the lines at which a reader of single lines finds a key: in the line itself, or as the first of several.
fn by_line(patterns: &Patterns, text: &str) -> Vec<usize> {
    let mut trail = Trail::default();
    let mut found = Vec::new();
    for (number, line) in text.split('\n').enumerate() {
        found.extend(patterns.secrets(line, Writing::Code).iter().map(|_| number));
        let key = patterns.end_of_key(&mut trail, line, || number.to_string());
        found.extend(key.map(|key| key.place.parse::<usize>().unwrap()));
    }
    found
}

/// The numbers of the lines at which the keys begin that are found in the text as a whole.
fn as_a_whole(patterns: &Patterns, text: &str) -> Vec<usize> {
    let hits = patterns.secrets(text, Writing::Code);
    let line = |at: usize| text[..at].matches('\n').count();
    hits.iter().map(|hit| line(hit.at.start)).collect()
}

/// A file is read line by line and a message as a whole: nobody may have to know which one finds more.
#[test]
fn line_by_line_the_same_keys_without_a_first_line_are_found_as_in_the_whole_text() {
    let patterns = Patterns::new(&[], &[]).unwrap();
    for (name, _, body, below) in forms() {
        for (before, after, between) in WRITTEN {
            let lines = [body.clone(), below.clone()].concat();
            let lines = lines.iter().map(|l| format!("{before}{l}{after}"));
            let text = format!("a b\n{}\nc", lines.collect::<Vec<_>>().join(between));
            assert_eq!(by_line(&patterns, &text), [1], "{name}, {between:?}");
            assert_eq!(as_a_whole(&patterns, &text), [1], "{name}, {between:?}");
        }
    }
    // And whatever else may stand above an end: every row of up to three of these lines.
    let (full, last) = (line(1, 64), format!("{}==", line(2, 30)));
    let kinds = [
        full.clone(),
        format!("{full}\\n{full}"),
        format!("// {full} {full}"),
        last.clone(),
        "=aB1x".into(),
        "//".into(),
        "some text".into(),
    ];
    let end = mark("END", &format!("PRIVATE {}", "KEY"));
    let ends = [
        end.clone(),
        format!("{full}\\n{end}"),
        format!("// {last} {end}"),
        format!("not so: {end}"),
        format!("{end}\\n{full}\n{full}\n{full}\n{end}"),
    ];
    let mut rows = vec![String::from("a b\n")];
    let mut keys = 0;
    for _ in 0..3 {
        rows = rows
            .iter()
            .flat_map(|row| kinds.iter().map(move |kind| format!("{row}{kind}\n")))
            .collect();
        for text in rows
            .iter()
            .flat_map(|row| ends.iter().map(move |end| format!("{row}{end}")))
        {
            let found = as_a_whole(&patterns, &text);
            assert_eq!(by_line(&patterns, &text), found, "{text}");
            keys += found.len();
        }
    }
    assert!(keys > 300, "{keys}");
}

/// Text from outside: two marks may share their dashes, in either order.
#[test]
fn marks_that_share_their_dashes_are_read_without_a_panic() {
    let patterns = Patterns::new(&[], &[]).unwrap();
    let rest = body(3, 64).join("\n");
    for (one, other) in [("", ""), ("", "RSA "), ("RSA ", "")] {
        let begin = mark("BEGIN", &format!("{one}PRIVATE {}", "KEY"));
        let end = mark("END", &format!("{other}PRIVATE {}", "KEY"));
        for (first, second) in [(&begin, &end), (&end, &begin)] {
            let glued = format!("{first}{}", &second[DASHES.len()..]);
            for text in [
                glued.clone(),
                format!("{glued}{}", &first[DASHES.len()..]),
                format!("{rest}\n{glued}\n{rest}"),
            ] {
                let shown = hidden(&text);
                assert!(!shown.contains("BEGIN"), "{shown}");
                by_line(&patterns, &text);
            }
        }
    }
    let glued = |label: &str| {
        let end = mark("END", &format!("{label}PRIVATE {}", "KEY"));
        let begin = mark("BEGIN", &format!("PRIVATE {}", "KEY"));
        format!("{begin}{}", &end[DASHES.len()..])
    };
    assert_eq!(hidden(&glued("")), HIDDEN);
    let left = &glued("RSA ")[mark("BEGIN", &format!("PRIVATE {}", "KEY")).len()..];
    assert_eq!(hidden(&glued("RSA ")), format!("{HIDDEN}{left}"));
}

/// Whoever hides a key keeps what stands behind it only when the key is over.
#[test]
fn only_a_key_without_its_end_goes_on() {
    let patterns = Patterns::new(&[], &[]).unwrap();
    for (name, above, body, below) in forms() {
        let opens = |parts: &[Vec<String>]| -> Vec<bool> {
            let hits = patterns.secrets(&parts.concat().join("\\n"), Writing::Text);
            hits.iter().map(|hit| hit.opens_a_key()).collect()
        };
        assert_eq!(opens(&[above.clone(), body.clone()]), [true], "{name}");
        assert_eq!(opens(&[body.clone(), below.clone()]), [false], "{name}");
        assert_eq!(opens(&[above, body, below]), [false], "{name}");
    }
}

/// The number of the line that the reader of single lines names for a key without a first line.
fn trailed(text: &str) -> Option<usize> {
    let patterns = Patterns::new(&[], &[]).unwrap();
    let mut trail = Trail::default();
    let mut found = None;
    for (number, line) in text.lines().enumerate() {
        if let Some(key) = patterns.end_of_key(&mut trail, line, || number.to_string()) {
            assert_eq!(found, None, "each only once");
            found = Some(key.place.parse().unwrap());
        }
    }
    found
}

#[test]
fn line_by_line_a_key_without_a_first_line_is_named_by_its_first_full_one() {
    for (name, above, body, below) in forms() {
        let rest = [body.clone(), below.clone()].concat().join("\n");
        assert_eq!(trailed(&format!("a b\n{rest}\nc")), Some(1), "{name}");
        assert_eq!(
            trailed(&format!("a b\n{}", &rest[11..])),
            (body.len() > 4).then_some(2)
        );
        // With its first line it is found by that one.
        let whole = [above, body].concat().join("\n");
        assert_eq!(
            trailed(&format!("{whole}\n{}", below.join("\n"))),
            None,
            "{name}"
        );
        // One that only names the first line does not cover another key further below.
        assert_eq!(
            trailed(&format!(
                "{}\nsome text\n{rest}",
                whole.lines().next().unwrap()
            )),
            Some(2),
            "{name}"
        );
    }
}

/// A list of check sums in one line has thousands of places where a key may begin. A copy of the line for each of them would
/// take minutes.
#[test]
fn a_long_line_is_kept_once() {
    let patterns = Patterns::new(&[], &[]).unwrap();
    let entry = format!("{}  name\\n", "0a1b2c3d".repeat(8));
    let end = mark("END", &format!("PRIVATE {}", "KEY"));
    for text in [entry.repeat(500), format!("{entry}{end} ").repeat(500)] {
        let kept = std::cell::Cell::new(0);
        let mut trail = Trail::default();
        for text in [&text, &line(1, 64)] {
            let place = || {
                kept.set(kept.get() + 1);
                String::new()
            };
            assert_eq!(patterns.end_of_key(&mut trail, text, place), None);
        }
        // The full line below it is one more place.
        assert!(kept.get() <= 2, "{}", kept.get());
    }
}
