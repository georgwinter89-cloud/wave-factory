//! Reports, patches and documents: what holds for a line holds for each of theirs, and for what reaches over several.

mod keys;

use super::rules;
use crate::long::{LONG, cut};
use crate::secrets::HIDDEN;
use serde_json::json;
use wave_factory::secrets::Writing;

/// Put together at run time, or the scan finds it in this repository.
fn token() -> String {
    format!("gh{}_{}", "p", "a1B2c3D4".repeat(5))
}

fn begin(what: &str) -> String {
    format!("{0}{what} RSA PRIVATE {1}{0}", "-".repeat(5), "KEY")
}

/// A line as a key file has it.
fn key_line(n: usize) -> String {
    format!("MIIEpAIBAAKCAQEA{n:04}{}", "xYz9".repeat(11))
}

#[test]
fn a_long_text_keeps_its_lines() {
    let r = rules();
    let said = format!("# One\n\nToken: {}\n  indented\nend\n", token());
    let shown = r.red.text(&said);
    assert!(!shown.contains(&token()));
    assert_eq!(
        shown,
        format!("# One\n\nToken: {HIDDEN}\n  indented\nend\n")
    );
    assert_eq!(r.red.text(""), "");
}

#[test]
fn a_key_over_several_lines_is_hidden_whole() {
    let r = rules();
    let body = [key_line(1), key_line(2), "c2hvcnQ=".into()].join("\n");
    let whole = format!(
        "before\n{}\n{body}\n{}\nafter",
        begin("BEGIN"),
        begin("END")
    );
    let shown = r.red.text(&whole);
    assert_eq!(
        shown,
        format!("before\n{}after", format!("{HIDDEN}\n").repeat(5))
    );
    // Cut in the middle, or only named.
    let half = r
        .red
        .text(&format!("{}\n{body}\nand then prose", begin("BEGIN")));
    assert_eq!(
        half,
        format!("{}and then prose", format!("{HIDDEN}\n").repeat(4))
    );
    // A patch may begin inside a key.
    let patch = format!(
        "@@ -4,3 +4,3 @@ x\n {}\n-{}\n+{}\n {}\n+next()",
        key_line(1),
        key_line(2),
        key_line(3),
        begin("END")
    );
    let shown = r.red.patch(&patch, Writing::Code);
    assert_eq!(
        shown,
        format!("@@ -4,3 +4,3 @@ x\n {HIDDEN}\n-{HIDDEN}\n+{HIDDEN}\n {HIDDEN}\n+next()")
    );
}

/// The end of a key looks like a line of one. If each looks back over all before it, a text of 1 MB, as any knowledge
/// file may be, takes minutes.
#[test]
fn a_text_of_nothing_but_ends_of_keys_takes_no_longer_than_another_one() {
    let r = rules();
    let end = |word: &str| format!("{0}{word} {0}\n", "-".repeat(5));
    let time = |text: &str| {
        let start = std::time::Instant::now();
        (r.red.text(text), start.elapsed())
    };
    let n = 5_000;
    let (_, other) = time(&end("MIDDLE").repeat(n));
    let (shown, took) = time(&format!("prose, and\n{}after", end("END").repeat(n)));
    let hidden = format!("{HIDDEN}\n").repeat(n);
    assert!(shown == format!("prose, and\n{hidden}after"));
    // Compared with each other, both are as slow as this computer is right now.
    assert!(took < other * 5, "{took:?}, and the other one {other:?}");
    // What looks like a key's line above an end is hidden, also when other ends stand between.
    let shown = r
        .red
        .text(&format!("so\n\n{0}\n{1}{0}\n{1}!", key_line(1), end("END")));
    assert_eq!(shown, format!("{}!", format!("{HIDDEN}\n").repeat(6)));
}

#[test]
fn a_value_on_the_line_after_its_name_is_hidden() {
    let r = rules();
    assert_eq!(
        r.red.text("password:\n  hunter2hunter\nx"),
        format!("password:\n{HIDDEN}\nx")
    );
    assert_eq!(
        r.red.text("The password:\nask the owner"),
        "The password:\nask the owner"
    );
}

#[test]
fn a_patch_of_source_code_stays_readable() {
    let r = rules();
    let patch = "@@ -1,2 +1,3 @@\n fn open(key: String, token: &Token) {\n-    let token = next_token(key);\n+    let secret = store.secret();\n+    let cookie = jar.cookie();";
    assert_eq!(r.red.patch(patch, Writing::Code), patch);
    let word = ["hunter2", "hunter2"].concat();
    let told = format!(
        "+    let password = \"{word}\";\n+    get(\"https://bob:{word}@host/\");\n+    // {} internal-42",
        token()
    );
    let shown = r.red.patch(&told, Writing::Code);
    assert!(
        !shown.contains(&word) && !shown.contains(&token()) && !shown.contains("internal-42"),
        "{shown}"
    );
    assert!(shown.starts_with("+    let password = "), "{shown}");
}

#[test]
fn a_value_of_any_shape_is_hidden_text_by_text() {
    let r = rules();
    let v = json!({
        "summary": format!("done\nwith {}", token()),
        "files": ["/home/alice/notes/src/a.rs"],
        "n": 7, "ok": true, "none": null,
        "db": { "password": "abc", "port": 12 },
        token(): "a",
    });
    let shown = r.red.value(v);
    assert_eq!(shown["summary"], format!("done\nwith {HIDDEN}"));
    assert_eq!(shown["files"][0], "src/a.rs");
    assert_eq!(
        (&shown["n"], &shown["ok"], &shown["none"]),
        (&json!(7), &json!(true), &json!(null))
    );
    assert_eq!(shown["db"], json!({ "password": HIDDEN, "port": 12 }));
    assert_eq!(shown[HIDDEN], "a");
    let long = r.red.value(json!("word ".repeat(LONG)));
    assert!(long.as_str().unwrap().len() <= LONG + 4);
}

#[test]
fn a_cut_never_leaves_half_a_word() {
    assert_eq!(cut("abc", 3), ("abc", false));
    assert_eq!(cut("one\ntwo\nthree", 9), ("one\ntwo\n", true));
    assert_eq!(cut("one two", 5), ("one ", true));
    assert_eq!(cut("ääääää", 5), ("", true));
}

#[test]
fn every_pattern_has_its_word_in_the_quick_check() {
    use crate::secrets::{NAMES, may_hold};
    // One text for each pattern of this program, and what they all have in common.
    for s in [
        "pwd=x",
        "PASS=x",
        "psk: x",
        "credentials: x",
        "key = x",
        "Authorization: x",
        "Cookie: x",
        "a://b:c@d",
        "sshpass -p x",
        "cargo login x",
        "docker login -p x",
        "mysql -px",
        "mariadb -px",
        "curl -u a:b x",
        "curl -b a x",
        "Bearer x",
        "printf x | gh secret set A",
        &begin("BEGIN"),
        &token(),
    ] {
        assert!(may_hold(s), "{s}");
    }
    for name in NAMES.split('|') {
        assert!(may_hold(&name.replace('?', "")), "{name}");
    }
    assert!(!may_hold("fn main() { println!(\"hello\"); }"));
}

/// The scan of `wave-factory` is another crate's. Whoever teaches it a new shape or name is told here that the quick check has
/// to let it through.
#[test]
fn the_quick_check_lets_everything_through_that_the_scan_knows() {
    use crate::secrets::may_hold;
    use wave_factory::secrets::Patterns;
    let source = include_str!("../../../wave-factory/src/secrets.rs");
    let part = |from: &str, to: &str| -> &str {
        let rest = source.split_once(from).unwrap().1;
        rest.split_once(to).unwrap().0
    };
    // The first letters of what each shape finds, without a digit: that alone would pass.
    let letters = |n: usize| "aBcDeFgH".chars().cycle().take(n).collect::<String>();
    let known = [
        (
            r"\bgh[pousr]_[A-Za-z0-9]{36,}",
            vec!["ghp_", "gho_", "ghu_", "ghs_", "ghr_"],
        ),
        (r"\bgithub_pat_[A-Za-z0-9_]{40,}", vec!["github_pat_"]),
        (r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b", vec!["AKIA", "ASIA"]),
        (r"\bsk-ant-[A-Za-z0-9_-]{20,}", vec!["sk-ant-"]),
        (
            r"\bsk-(?:proj-|svcacct-|admin-)?[A-Za-z0-9_-]{32,}",
            vec!["sk-", "sk-proj-"],
        ),
        (
            r"\bxox[abeoprs]-[A-Za-z0-9-]{10,}",
            vec!["xoxa-", "xoxb-", "xoxs-"],
        ),
        (
            r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----",
            vec!["-----BEGIN PRIVATE"],
        ),
        (
            r"-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----",
            vec!["-----END PRIVATE"],
        ),
    ];
    let keys = include_str!("../../../wave-factory/src/secrets/keys.rs");
    let (_, keys) = keys.split_once("const BEGIN: ").unwrap();
    let shapes = format!(
        "{}{}",
        part("const SHAPES", "];"),
        keys.split_once("#[derive").unwrap().0
    );
    let named: Vec<&str> = shapes
        .split("r\"")
        .skip(1)
        .map(|s| s.split('"').next().unwrap())
        .collect();
    assert_eq!(named, known.each_ref().map(|(shape, _)| *shape));
    for start in known.iter().flat_map(|(_, starts)| starts) {
        assert!(may_hold(&format!("{start}{}", letters(12))), "{start}");
    }
    let names = part("const SECRET_NAME: &str = r\"(?:", ")\"");
    let scan = Patterns::new(&[], &[]).unwrap();
    for name in names.split('|') {
        for between in ["", "_"] {
            let name = name.replace("[_-]?", between).replace("[_-]", "_");
            let value = "aB1".repeat(4);
            let line = format!("{name} = \"{value}\"");
            assert_eq!(scan.secrets(&line, Writing::Code).len(), 1, "{line}");
            assert!(may_hold(&format!("{name} = x")), "{name}");
        }
    }
}
