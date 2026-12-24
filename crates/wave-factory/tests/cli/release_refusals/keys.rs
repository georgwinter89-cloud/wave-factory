//! A private key is one finding, at its first line, also when that is missing.

use super::{Site, gated, refused};
use crate::harness::write;
use crate::release::RELEASE;
use crate::stopped::{RUN, Stopped, WAVE, started};
use serde_json::json;

/// A line of the body, put together here so that this file itself is clean.
fn full(n: usize) -> String {
    "MIIEpAIBAAKCAQEA7x9Zq3"
        .chars()
        .cycle()
        .skip(n)
        .take(64)
        .collect()
}

/// The lines of a key: the first one, five full ones, the last of the body, and the end.
fn key() -> Vec<String> {
    let dashes = "-".repeat(5);
    let mark = |word: &str| format!("{dashes}{word} RSA PRIVATE {}{dashes}", "KEY");
    let mut lines = vec![mark("BEGIN")];
    lines.extend((0..5).map(full));
    lines.extend([format!("{}=", &full(9)[..31]), mark("END")]);
    lines
}

/// Exactly these places, and nothing of a line of the key.
fn finds(s: &Site, places: &[&str]) {
    let ran = refused(s, "0.2.0", places);
    let found = ran.out.lines().filter(|l| l.ends_with(": private key"));
    assert_eq!(found.count(), places.len(), "{}", ran.out);
    for line in &key()[1..7] {
        let said = format!("{}{}", ran.out, ran.err);
        assert!(!said.contains(&line[..12]), "{said}");
    }
}

#[test]
fn a_key_is_one_finding_in_a_file_and_one_in_the_history() {
    for (from, place) in [
        (0, "deploy/id:2: "),
        (1, "deploy/id:2: "),
        (3, "deploy/id:2: "),
    ] {
        let s = Site::new(RELEASE);
        let text = format!("# one\n{}\n", key()[from..].join("\n"));
        s.w.write("deploy/id", &text);
        let commit = s.w.commit("Deploy");
        gated(&s.w);
        let history = format!("commit {} {place}", &commit[..12]);
        finds(&s, &[&format!("  {place}"), &history]);
    }
}

#[test]
fn a_key_without_a_first_line_is_found_in_a_message_and_once_in_a_merge() {
    let s = Site::new(RELEASE);
    let root = s.w.root.clone();
    let rest = key()[1..].join("\n");
    s.w.git(&root, &["switch", "--quiet", "--create", "side"]);
    s.w.write("src/id", &rest);
    s.w.commit("Side");
    s.w.git(&root, &["switch", "--quiet", "main"]);
    s.w.git(
        &root,
        &[
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            &format!("Merge\n\n{rest}"),
            "side",
        ],
    );
    s.w.git(&root, &["rm", "--quiet", "src/id"]);
    s.w.git(&root, &["commit", "--quiet", "-m", "Not here"]);
    gated(&s.w);
    finds(&s, &["its message: private key", " src/id:1: private key"]);
}

/// Lines that stand together only in the patch, and are apart in the file.
#[test]
fn lines_of_two_places_are_no_key() {
    let s = Site::new(RELEASE);
    let sums: Vec<String> = (0..4).map(full).collect();
    let mut lines = ["first".to_string(), "second".into(), "third".into()];
    s.w.write("list", &lines.join("\n"));
    s.w.commit("A list");
    lines[0] += &format!("\n{}", sums.join("\n"));
    lines[2] += &format!("\n{}", key()[7]);
    s.w.write("list", &lines.join("\n"));
    s.w.commit("Sums, and how a key ends");
    gated(&s.w);
    s.w.run(&["release", "dry", "0.2.0"])
        .expect(0, &["nothing found"]);
}

/// `resume` commits what lies in the worktrees, and asks the same scan before.
#[test]
fn the_rest_of_a_key_in_the_uncommitted_work_is_not_committed() {
    let s = Stopped::small();
    let lane = s.w.worktree(WAVE, "PA");
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA")]);
    let head = || s.w.git(&lane, &["rev-parse", "HEAD"]);
    let before = head();
    // In a file that git tracks, and in a new one.
    let text = format!("pub fn parse() {{}}\n{}\n", key()[3..].join("\n"));
    for (file, place) in [("src/lib.rs", "src/lib.rs:2: "), ("src/id", "src/id:2: ")] {
        write(&lane.join(file), &text);
        let words = ["must not get into the history", place, "private key"];
        let said = s.resume(1, &words);
        assert!(!said.contains(&key()[3][..12]), "{said}");
        assert_eq!(head(), before);
        s.w.git(&lane, &["checkout", "--quiet", "--", "src/lib.rs"]);
    }
    std::fs::remove_file(lane.join("src/id")).unwrap();
    write(&lane.join("src/new.rs"), "// half\n");
    s.resume(0, &["committed what build PA left"]);
}

/// The first line that is there decides, or the last one: nobody can write a comment into a key.
#[test]
fn a_key_that_is_allowed_is_skipped_and_counted() {
    for allow in ["END RSA PRIVATE", "^MIIEpAIBAAKCAQEA"] {
        let s = Site::new(&format!("{RELEASE}allow = [\"{allow}\"]\n"));
        s.w.write("tests/id", &key()[1..].join("\n"));
        s.w.commit("A key for the tests");
        gated(&s.w);
        s.w.run(&["release", "dry", "0.2.0"])
            .expect(0, &["2 lines skipped", "nothing found"]);
    }
}
