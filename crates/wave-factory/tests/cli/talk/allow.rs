//! `talk allow` and `talk allowed`: what the desk can let a lane edit, and what the program refuses. How the lane learns of it
//! is in `told`, what other lanes have changed in `changed`.

mod changed;
mod told;

use super::{WAVE, command, file, record, talk};
use crate::harness::{PLAIN, Ran, World, finish, lane, spawn, wait_for, wave_file, write};
use serde_json::json;

/// PA and PB side by side, and RE that starts from the finished branch of PA.
fn world() -> World {
    let w = World::new(PLAIN);
    plan(&w);
    w
}

fn plan(w: &World) {
    let mut pa = lane("PA", "src/a/");
    pa["shared"] = json!(["src/mod.rs"]);
    let mut pb = lane("PB", "src/b.rs");
    pb["shared"] = json!(["src/mod.rs", "src/both.rs"]);
    pb["owned"] = json!(["src/b.rs", "src/new/deep.rs"]);
    let mut re = lane("RE", "src/r.rs");
    re["after"] = json!("PA");
    w.plan_file(&wave_file(WAVE, "lean", vec![pa, pb, re]))
        .expect(0, &[]);
}

fn allow(w: &World, to: &str, files: &[&str]) -> Ran {
    talk(w, "desk", &[&["allow", "--to", to], files].concat())
}

fn allowed(w: &World, who: &str, more: &[&str]) -> String {
    let ran = talk(w, who, &[&["allowed"], more].concat()).expect(0, &[]);
    assert_eq!(ran.err, "");
    ran.out
}

fn bytes(w: &World) -> Vec<u8> {
    std::fs::read(file(w)).unwrap_or_default()
}

/// Refused with these words, and with nothing written, although a good file stands before and behind the bad one.
#[track_caller]
fn refused(w: &World, to: &str, bad: &str, code: i32, words: &[&str]) {
    let before = bytes(w);
    allow(w, to, &["src/good.rs", bad, "src/fine.rs"]).expect(code, words);
    assert_eq!(bytes(w), before, "{bad}");
}

#[test]
fn a_leave_is_one_line_of_the_record_and_everybody_can_list_it() {
    let w = world();
    assert_eq!(allowed(&w, "desk", &[]), "");
    let ran = allow(&w, "PA", &["./tests/common/mod.rs", "src/both.rs"]).expect(0, &[]);
    assert_eq!(
        ran.out,
        "factory: message 1: lane PA may edit `tests/common/mod.rs`, `src/both.rs` from now on, until the wave is over\n",
        "a file that others only share, and one that is not there yet"
    );
    talk(&w, "build PB", &["ask", "--to", "desk", "And lib.rs?"]).expect(0, &[]);
    let why = "No other lane\nhas touched it.";
    let args = ["allow", "--re", "2", "--why", why, "--to", "PB"];
    talk(
        &w,
        "desk",
        &[&args[..], &["src/lib.rs", "src//lib.rs", "./src/lib.rs"]].concat(),
    )
    .expect(0, &["message 3: lane PB", "answers question 2"]);
    let mut lines = record(&w);
    for line in &mut lines {
        line.as_object_mut().unwrap().remove("at");
    }
    assert_eq!(
        [&lines[0], &lines[2]],
        [
            &json!({ "n": 1, "kind": "allow", "from": "desk", "to": "PA", "re": null, "text": "",
                "files": ["tests/common/mod.rs", "src/both.rs"] }),
            &json!({ "n": 3, "kind": "allow", "from": "desk", "to": "PB", "re": 2, "text": why,
                "files": ["src/lib.rs"] }),
        ]
    );
    assert!(
        lines[1].get("files").is_none(),
        "only a leave has the field"
    );
    talk(&w, "desk", &["show", "--open"]).expect(0, &["no question without an answer"]);

    allow(&w, "PA", &["docs/a.md"]).expect(0, &[]);
    let of_pa = "PA\ttests/common/mod.rs\nPA\tsrc/both.rs\n";
    for who in ["desk", "build PA", "check PA safety", "scope IN"] {
        let all = format!("{of_pa}PB\tsrc/lib.rs\nPA\tdocs/a.md\n");
        assert_eq!(allowed(&w, who, &[]), all, "{who}");
    }
    assert_eq!(allowed(&w, "fix PB", &["--to", "PB"]), "PB\tsrc/lib.rs\n");
    let own = allowed(&w, "second PA tests", &["--to", "PA"]);
    assert_eq!(own, format!("{of_pa}PA\tdocs/a.md\n"));
    for nobody in ["RE", "IN", "desk"] {
        assert_eq!(allowed(&w, "desk", &["--to", nobody]), "");
    }
    talk(&w, "desk", &["allowed", "--to", "XX"]).expect(2, &["PA, PB, RE, IN, desk"]);
}

#[test]
fn a_path_that_names_no_single_file_of_the_repository_is_refused() {
    let w = world();
    std::os::unix::fs::symlink("/etc", w.root.join("out")).unwrap();
    std::os::unix::fs::symlink("../AGENTS.md", w.root.join("src/rules.md")).unwrap();
    allow(&w, "RE", &["docs/before.md"]).expect(0, &[]);
    for (bad, code, words) in [
        ("/etc/passwd", 2, "\"/etc/passwd\" leaves the project"),
        ("../other/a.rs", 2, "\"../other/a.rs\" leaves the project"),
        ("src/../../a.rs", 2, "leaves the project"),
        (".", 2, "the whole project"),
        ("", 2, "the whole project"),
        ("src", 2, "`src` is a folder"),
        ("docs/", 2, "`docs` is a folder"),
        ("docs/.", 2, "`docs` is a folder"),
        // Not there yet, but the plan has a file in it.
        ("src/new", 2, "`src/new` is a folder"),
        ("docs/a\nb.md", 2, "\"docs/a\\nb.md\" holds '\\n'"),
        ("docs/a\tb.md", 2, "holds '\\t'"),
        ("docs/`a`.md", 2, "holds '`'"),
        (".git/config", 2, "no file of the repository"),
        (".lane", 2, "no file of the repository"),
        ("out/passwd", 1, "`out/passwd`: "),
        ("out/passwd", 1, "is a link"),
        ("src/rules.md", 1, "is a link"),
    ] {
        refused(&w, "PA", bad, code, &[words, "Nothing was allowed"]);
    }
    // The lane's own worktree counts as well.
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
    let lane = w.worktree(WAVE, "PA");
    std::fs::create_dir(lane.join("notes")).unwrap();
    refused(&w, "PA", "notes", 2, &["`notes` is a folder"]);
}

#[test]
fn a_file_that_the_lane_cannot_get_is_refused_with_its_reason() {
    let w = world();
    allow(&w, "PA", &["docs/of-pa.md"]).expect(0, &[]);
    allow(&w, "PB", &["docs/of-pb.md"]).expect(0, &[]);
    for (bad, words) in [
        ("AGENTS.md", "one of the desk's files"),
        ("./wave-factory.toml", "one of the desk's files"),
        ("src/.cargo/config.toml", "one of the desk's files"),
        ("factory/SPEC.md", "one of the desk's files"),
        ("Cargo.lock", "every lane commits what cargo writes there"),
        ("src/a/deep/x.rs", "lane PA has it by the plan and needs no"),
        ("src/mod.rs", "lane PA has it by the plan and needs no"),
        (
            "docs/of-pa.md",
            "lane PA was allowed it before and needs no",
        ),
        ("src/b.rs", "lane PB owns it"),
        ("docs/of-pb.md", "lane PB was allowed it"),
    ] {
        let name = format!("`{}`: ", bad.trim_start_matches("./"));
        refused(&w, "PA", bad, 1, &[&name, words, "Nothing was allowed"]);
    }
    // By whole names: src/a/ is not the beginning of src/ab.rs.
    allow(&w, "PB", &["src/ab.rs"]).expect(0, &[]);
}

#[test]
fn a_wrong_lane_question_or_reason_is_refused() {
    let w = world();
    let before = |w: &World| {
        talk(w, "build PB", &["ask", "--to", "PA", "x"]).expect(0, &[]);
        talk(w, "build PA", &["tell", "--to", "PB", "x"]).expect(0, &[]);
        talk(w, "desk", &["ask", "--to", "PA", "x"]).expect(0, &[]);
    };
    before(&w);
    let long = "x".repeat(2001);
    for (args, code, words) in [
        (
            &["--to", "IN"][..],
            2,
            "the integrator may edit every file but the desk's already",
        ),
        (&["--to", "desk"], 2, "the lanes PA, PB, RE"),
        (&["--to", "all"], 2, "the lanes PA, PB, RE"),
        (&["--to", "XX"], 2, "the lanes PA, PB, RE"),
        (
            &["--to", "PA", "--re", "1"],
            1,
            "question 1 is from lane PB",
        ),
        (&["--to", "PA", "--re", "2"], 2, "message 2 is no question"),
        (
            &["--to", "PA", "--re", "3"],
            1,
            "question 3 is from the desk",
        ),
        (&["--to", "PA", "--re", "9"], 2, "message 9 is not there"),
        (&["--to", "PA", "--why", &long], 2, "more than 2000"),
        (&["--to", "PA", "--why", " "], 2, "empty"),
        (
            &["--to", "PA", "--why", "a\u{1b}[2J"],
            2,
            "control character",
        ),
    ] {
        let args = [&["allow"], args, &["docs/a.md"]].concat();
        talk(&w, "desk", &args).expect(code, &[words]);
        assert_eq!(record(&w).len(), 3, "{args:?}");
    }
    talk(&w, "desk", &["allow", "--to", "PA"]).expect(2, &["required"]);
}

/// The lane would never get what does not fit into one text of the hook, nor any message behind it.
#[test]
fn a_list_of_files_that_is_too_long_is_refused() {
    let w = world();
    let files: Vec<String> = (0..40)
        .map(|n| format!("docs/{n:02}-{}.md", "x".repeat(30)))
        .collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    allow(&w, "PA", &files).expect(2, &["at most 1500 characters", "several commands"]);
    assert!(record(&w).is_empty());
    allow(&w, "PA", &files[..20]).expect(0, &[]);
    allow(&w, "PA", &files[20..]).expect(0, &[]);
    assert_eq!(allowed(&w, "desk", &[]).lines().count(), 40);

    // Counted as the hook counts: such a character is two.
    let wide = "\u{1F600}".repeat(55);
    let files: Vec<String> = (0..14).map(|n| format!("d{n}/docs/{wide}.md")).collect();
    assert!(files.concat().chars().count() < 1400);
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let before = bytes(&w);
    allow(&w, "PA", &files).expect(2, &["at most 1500 characters"]);
    assert_eq!(bytes(&w), before);
}

/// Or a leave would be gone without a word, and the edit that it allowed would look like a fault of the lane.
#[test]
fn the_list_names_a_line_of_the_record_that_cannot_be_read() {
    let w = world();
    allow(&w, "PA", &["docs/a.md"]).expect(0, &[]);
    let mut lines = bytes(&w);
    lines.extend(b"half\n");
    std::fs::write(file(&w), lines).unwrap();
    let ran = talk(&w, "build PA", &["allowed"]).expect(0, &["line 2 of"]);
    assert_eq!(ran.out, "PA\tdocs/a.md\n");
}

#[test]
fn a_secret_in_the_reason_or_in_a_path_is_refused_and_not_said_again() {
    let w = world();
    let token = format!("ghp_{}", "a1B2".repeat(10));
    let path = format!("docs/{token}.md");
    let why = format!("Take {token}");
    for args in [
        &["allow", "--to", "PA", "--why", &why, "docs/a.md"][..],
        &["allow", "--to", "PA", "docs/a.md", &path],
    ] {
        let ran = talk(&w, "desk", args).expect(1, &["GitHub token"]);
        assert!(!(ran.out + &ran.err).contains(&token));
    }
    assert!(record(&w).is_empty());
}

#[test]
fn an_agent_can_allow_nothing() {
    let w = world();
    let args = ["allow", "--to", "PA", "docs/a.md"];
    for who in ["build PA", "build PB", "fix IN", "check PA safety", "alice"] {
        talk(&w, who, &args).expect(1, &["`wave-factory talk allow` is the desk's alone"]);
    }
    assert!(!file(&w).exists());
}

/// Both have looked at the record before either can write: without another look under the lock both would get the file.
#[test]
fn two_leaves_at_the_same_moment_give_a_file_to_one_lane() {
    let w = world();
    let file = file(&w);
    write(&file, "");
    let held = std::fs::File::open(&file).unwrap();
    held.lock().unwrap();
    let real = file.canonicalize().unwrap();
    let both = ["PA", "PB"].map(|to| {
        let args = ["allow", "--to", to, "docs/a.md"];
        spawn(&mut command(&w, "desk", &args))
    });
    for one in &both {
        let fds = format!("/proc/{}/fd", one.id());
        wait_for("the command at the record", || {
            let mut open = std::fs::read_dir(&fds).ok()?.flatten();
            let is_it = |target| target == real;
            open.any(|fd| std::fs::read_link(fd.path()).is_ok_and(is_it))
                .then_some(())
        });
    }
    drop(held);
    let ran = both.map(finish);
    let mut codes = [ran[0].code, ran[1].code];
    codes.sort();
    assert_eq!(codes, [0, 1], "{}{}", ran[0].err, ran[1].err);
    let lost = ran.iter().find(|r| r.code == 1).unwrap();
    assert!(lost.err.contains("was allowed it"), "{}", lost.err);
    assert_eq!(record(&w).len(), 1);
}

/// It is asked before the wave has an integrator, too: a small one has none.
#[test]
fn the_only_lane_of_a_small_wave_can_get_a_file() {
    let w = World::new(PLAIN);
    w.plan(WAVE, "small", &[("PA", "src/")]).expect(0, &[]);
    allow(&w, "PA", &["docs/a.md"]).expect(0, &["lane PA may edit `docs/a.md`"]);
    allow(&w, "IN", &["docs/b.md"]).expect(2, &["the lanes PA"]);
}

#[test]
fn the_help_says_how_long_a_leave_holds() {
    let help = World::empty().run(&["talk", "allow", "--help"]);
    help.expect(0, &["until the wave is over", "no command takes it back"]);
}
