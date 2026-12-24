use super::*;
use crate::secrets::{HIDDEN, Patterns, Writing};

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

/// The text as a reader shows it that hides what the scan finds.
fn hidden(text: &str) -> String {
    let patterns = Patterns::new(&[], &[]).unwrap();
    let mut shown = text.to_string();
    for hit in patterns.secrets(text, Writing::Text).iter().rev() {
        assert!(hit.opens_a_key(), "{}", hit.name);
        shown.replace_range(hit.at.clone(), HIDDEN);
    }
    shown
}

/// Nothing of the body is left, wherever a line ends and whatever a language puts around it.
#[test]
fn the_whole_key_is_one_finding_in_every_form() {
    for (name, above, body, below) in forms() {
        let all = [above, body, below].concat();
        for (before, after, between) in [
            ("", "", "\n"),
            ("", "", "\r\n"),
            ("", "", "\\n"),
            ("", "", " "),
            ("  ", "", "\n"),
            ("// ", "", "\n"),
            (" * ", "", "\n"),
            ("    \"", "\\n\" +", "\n"),
        ] {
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
        assert_eq!(hidden(&rest.replace('\n', "\\n")), HIDDEN, "{name}");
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

/// The number of the line that the reader of single lines names.
fn trailed(text: &str) -> Option<usize> {
    let patterns = Patterns::new(&[], &[]).unwrap();
    let mut trail = Trail::default();
    let mut found = None;
    for (number, line) in text.lines().enumerate() {
        if let Some(key) = patterns.end_of_key(&mut trail, line, || number) {
            assert_eq!(found, None, "each only once");
            found = Some(key.place);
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
