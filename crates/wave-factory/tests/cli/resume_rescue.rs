//! `resume`: what cut agents left in the worktrees.

use crate::harness::write;
use crate::stopped::{RUN, Stopped, WAVE, a_finding, answered, built, started};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

#[test]
fn what_a_cut_agent_left_is_committed_and_told_to_the_next() {
    let s = Stopped::small();
    let lane = s.w.worktree(WAVE, "PA");
    s.launched(RUN, json!({ "name": "wave", "args": s.args }));
    s.journal(
        RUN,
        &[
            json!({ "type": "launched" }),
            started("a1", "build PA"),
            answered("a1", built()),
            started("a2", "check PA all"),
            answered("a2", a_finding()),
            json!({ "type": "news" }),
            started("a3", "fix PA"),
        ],
    );
    write(&lane.join("src/lib.rs"), "pub fn parse() {\n");
    write(&lane.join("src/new.rs"), "// half\n");
    // Every lane has built something, and git ignores it.
    write(&lane.join("target/debug/parser"), "large");
    // Neither a hook nor a signature may stop it.
    s.w.hook("pre-commit", "exit 1");
    // This one also runs with --no-verify.
    s.w.hook("prepare-commit-msg", "exit 1");
    s.w.git(&s.w.root, &["config", "commit.gpgSign", "true"]);
    s.w.git(&s.w.root, &["config", "gpg.program", "/bin/false"]);

    let said = s.resume(
        0,
        &[
            "2 answers taken over: build PA, check PA all",
            "starts again: fix PA (it was cut off)",
            "committed what fix PA left",
            "1 line of the run's journal could not be read",
        ],
    );
    let path = s.script().display().to_string();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "it holds what agents said");
    assert!(
        said.ends_with(&format!("Workflow({{ scriptPath: \"{path}\" }})\n")),
        "{said}"
    );
    assert_eq!(s.w.git(&lane, &["status", "--porcelain"]), "");
    assert_eq!(
        s.w.git(&lane, &["log", "-1", "--format=%s"]),
        format!("WIP: fix PA of wave {WAVE} was cut off")
    );
    let changed =
        s.w.git(&lane, &["show", "--name-only", "--format=", "HEAD"]);
    assert_eq!(changed, "src/lib.rs\nsrc/new.rs");
    assert_eq!(s.w.agent_of_head(&lane), "fix PA");
    let wip = s.w.git(&lane, &["rev-parse", "HEAD"]);

    let args = s.written();
    assert_eq!(
        args["have"],
        json!({ "build PA": built(), "check PA all": a_finding() })
    );
    let note = args["notes"]["fix PA"].as_str().unwrap();
    for word in [
        &wip[..12],
        "Read that commit first",
        "may be half done",
        "Do not start over",
    ] {
        assert!(note.contains(word), "{word}: {note}");
    }
    assert_eq!(
        (&args["wave"], &args["base"]),
        (&s.args["wave"], &s.args["base"])
    );
    assert_eq!(s.starts(), ["fix PA"]);
    assert_eq!(
        s.w.git(&s.w.root, &["status", "--porcelain"]),
        "",
        "the script stays out of git"
    );

    // Asked twice, it says the same and commits nothing more.
    s.resume(0, &["2 answers taken over"]);
    assert_eq!(s.w.git(&lane, &["rev-parse", "HEAD"]), wip);
    assert_eq!(s.written(), args);
    let exclude = std::fs::read_to_string(s.w.root.join(".git/info/exclude")).unwrap();
    assert_eq!(exclude.matches("resume.js").count(), 1);
}

#[test]
fn only_the_work_of_a_cut_agent_is_touched() {
    let s = Stopped::new("lean", &[("PA", "src/"), ("FE", "docs/")]);
    for id in ["PA", "FE"] {
        s.w.run(&["worktree", "add", id, WAVE, "main"])
            .expect(0, &[]);
    }
    let (pa, fe) = (s.w.worktree(WAVE, "PA"), s.w.worktree(WAVE, "FE"));
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(
        RUN,
        &[
            started("a1", "build PA"),
            answered("a1", built()),
            started("a2", "build FE"),
            started("a3", "check PA all"),
        ],
    );
    // Nobody was writing in PA; in FE a merge stopped at a conflict.
    write(&pa.join("src/stray.rs"), "");
    write(&fe.join("src/lib.rs"), "pub fn parse(x: u8) {}\n");
    s.w.commit_in(&fe, "FE: a parameter");
    s.w.write("src/lib.rs", "pub fn parse(y: u16) {}\n");
    s.w.commit("another parameter");
    let conflict = s.w.git_ran(&fe, &["merge", "--quiet", "main"]);
    assert_ne!(conflict.code, 0);
    let before = s.w.git(&fe, &["rev-parse", "HEAD"]);

    s.resume(
        0,
        &[
            "nobody was at work there",
            "src/stray.rs",
            "a merge is half done",
        ],
    );
    assert_eq!(s.w.git(&pa, &["status", "--porcelain"]), "?? src/stray.rs");
    assert_eq!(s.w.git(&fe, &["rev-parse", "HEAD"]), before);
    let notes = s.written()["notes"].clone();
    assert!(
        notes["build FE"]
            .as_str()
            .unwrap()
            .contains("A merge is half done"),
        "{notes}"
    );
    assert_eq!(notes.as_object().unwrap().len(), 1);

    s.w.git(&fe, &["merge", "--abort"]);
    s.resume(0, &[]);
    let note = s.written()["notes"]["build FE"].clone();
    assert!(
        note.as_str().unwrap().contains("nothing uncommitted"),
        "{note}"
    );

    // Somebody else's branch is no place to commit to.
    write(&fe.join("docs/half.md"), "half");
    s.w.git(&fe, &["switch", "--quiet", "-c", "alice"]);
    s.resume(1, &["the branch alice", "look at it first"]);
    assert_eq!(s.w.git(&fe, &["status", "--porcelain"]), "?? docs/");
}

#[test]
fn the_folder_of_builds_is_no_work_even_when_git_does_not_ignore_it() {
    let s = Stopped::small();
    let lane = s.w.worktree(WAVE, "PA");
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA")]);
    write(&lane.join(".gitignore"), "");
    s.w.commit_in(&lane, "PA: ignore nothing");
    write(&s.w.root.join(".git/info/exclude"), ".lane\n");
    write(&lane.join("target/debug/parser"), "large");
    s.resume(0, &[]);
    let note = s.written()["notes"]["build PA"].clone();
    assert!(
        note.as_str().unwrap().contains("nothing uncommitted"),
        "{note}"
    );
    write(&lane.join("src/new.rs"), "// half\n");
    s.resume(0, &["committed what build PA left"]);
    let changed =
        s.w.git(&lane, &["show", "--name-only", "--format=", "HEAD"]);
    assert_eq!(changed, "src/new.rs");
}

/// A lean wave whose lanes are done and whose integrator has a worktree.
fn joined() -> (Stopped, PathBuf) {
    let s = Stopped::new("lean", &[("PA", "src/"), ("FE", "docs/")]);
    s.w.run(&["worktree", "add", "IN", WAVE, "main", "--integrator"])
        .expect(0, &[]);
    s.launched(RUN, json!({ "args": s.args }));
    let lane = s.w.worktree(WAVE, "IN");
    (s, lane)
}

#[test]
fn the_fixer_of_the_whole_is_told_of_its_own_half_done_work() {
    let (s, lane) = joined();
    s.journal(
        RUN,
        &[
            started("a1", "build IN"),
            answered("a1", built()),
            started("a2", "check IN post post"),
            answered("a2", a_finding()),
            started("a3", "fix IN post"),
        ],
    );
    write(&lane.join("src/new.rs"), "// half\n");
    s.resume(0, &["committed what fix IN post left"]);
    let notes = s.written()["notes"].clone();
    let labels: Vec<&String> = notes.as_object().unwrap().keys().collect();
    assert_eq!(labels, ["fix IN post"]);
}

#[test]
fn the_last_fixer_of_a_lane_is_told_of_its_own_half_done_work() {
    let s = Stopped::new("full", &[("PA", "src/"), ("FE", "docs/")]);
    s.w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
    let mut fixed = built();
    fixed["head"] = json!("b".repeat(40));
    fixed["verdicts"] = json!([{ "n": 1, "verdict": "fixed", "reason": "" }]);
    let lane = s.w.worktree(WAVE, "PA");
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(
        RUN,
        &[
            started("a1", "build PA"),
            answered("a1", built()),
            started("a2", "check PA tests"),
            answered("a2", a_finding()),
            started("a3", "fix PA"),
            answered("a3", fixed),
            started("a4", "second PA tests"),
            answered("a4", a_finding()),
            started("a5", "fix PA last"),
        ],
    );
    write(&lane.join("src/new.rs"), "// half\n");
    s.resume(
        0,
        &[
            "starts again: fix PA last (it was cut off)",
            "committed what fix PA last left",
        ],
    );
    let notes = s.written()["notes"].clone();
    let labels: Vec<&String> = notes.as_object().unwrap().keys().collect();
    assert_eq!(labels, ["fix PA last"]);
    assert_eq!(
        s.w.git(
            &lane,
            &["log", "-1", "--format=%(trailers:key=Wave-Agent,valueonly)"]
        ),
        "fix PA last"
    );
    assert!(s.starts().contains(&"fix PA last".to_string()));
}

#[test]
fn the_next_writer_is_told_when_an_earlier_answer_of_the_cut_one_counts() {
    let s = Stopped::small();
    let lane = s.w.worktree(WAVE, "PA");
    s.launched(RUN, json!({ "args": s.args }));
    // As the tool's own resume leaves it: the builder had answered, and was started once more.
    s.journal(
        RUN,
        &[
            started("a1", "build PA"),
            answered("a1", built()),
            started("a2", "check PA all"),
            answered("a2", a_finding()),
            started("a3", "build PA"),
        ],
    );
    write(&lane.join("src/new.rs"), "// half\n");
    s.resume(0, &["committed what build PA left"]);
    let notes = s.written()["notes"].clone();
    let note = notes["fix PA"].as_str().unwrap();
    assert!(note.starts_with("build PA was at work in"), "{note}");
    assert_eq!(notes.as_object().unwrap().len(), 1, "{notes}");
    assert_eq!(s.starts(), ["fix PA"]);
}

#[test]
fn nobody_is_told_of_work_that_everybody_went_on_without() {
    let (s, _) = joined();
    s.w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
    let lane = s.w.worktree(WAVE, "PA");
    s.journal(
        RUN,
        &[
            started("a1", "build PA"),
            started("a2", "scope IN"),
            answered("a2", json!({ "lanes": [] })),
            started("a3", "build IN"),
        ],
    );
    write(&lane.join("src/new.rs"), "// half\n");
    let said = s.resume(
        0,
        &[
            "nobody takes over what build PA left",
            "look at it yourself",
        ],
    );
    let head = s.w.git(&lane, &["rev-parse", "HEAD"]);
    assert!(
        said.contains(&format!("the commit {}:", &head[..12])),
        "{said}"
    );
    let notes = s.written()["notes"].clone();
    let labels: Vec<&String> = notes.as_object().unwrap().keys().collect();
    assert_eq!(labels, ["build IN"]);
}

#[test]
fn what_is_half_done_in_git_is_left_for_the_next() {
    for (how, what) in [
        (&["merge", "--quiet", "main"][..], "merge"),
        (&["rebase", "--quiet", "main"], "rebase"),
        (&["rebase", "--quiet", "--apply", "main"], "rebase"),
        (&["cherry-pick", "main"], "cherry-pick"),
        (&["revert", "--no-edit", "HEAD~1"], "revert"),
    ] {
        let s = Stopped::small();
        let lane = s.w.worktree(WAVE, "PA");
        s.launched(RUN, json!({ "args": s.args }));
        s.journal(RUN, &[started("a1", "build PA")]);
        for text in ["x: u8", "x: u32"] {
            write(
                &lane.join("src/lib.rs"),
                &format!("pub fn parse({text}) {{}}\n"),
            );
            s.w.commit_in(&lane, "PA: a parameter");
        }
        s.w.write("src/lib.rs", "pub fn parse(y: u16) {}\n");
        s.w.commit("another parameter");
        assert_ne!(s.w.git_ran(&lane, how).code, 0, "{how:?}");
        s.resume(0, &[&format!("a {what} is half done in it")]);
        let note = s.written()["notes"]["build PA"].clone();
        let note = note.as_str().unwrap();
        assert!(
            note.contains(&format!("A {what} is half done there")),
            "{note}"
        );
        let open = ["diff", "--name-only", "--diff-filter=U"];
        assert!(!s.w.git(&lane, &open).is_empty(), "{how:?}");
    }
}

#[test]
fn a_secret_in_the_uncommitted_work_stops_it_before_anything_is_committed() {
    let s = Stopped::new("lean", &[("PA", "src/"), ("FE", "docs/")]);
    let mut lines = Vec::new();
    for id in ["PA", "FE"] {
        s.w.run(&["worktree", "add", id, WAVE, "main"])
            .expect(0, &[]);
        lines.push(started(&format!("a{id}"), &format!("build {id}")));
    }
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &lines);
    let (pa, fe) = (s.w.worktree(WAVE, "PA"), s.w.worktree(WAVE, "FE"));
    write(&pa.join("src/new.rs"), "// half\n");
    // Put together here, so that no scan takes this file for a leak.
    let token = format!("{}{}", "ghp_", "a1B2".repeat(9));
    let heads = || {
        (
            s.w.git(&pa, &["rev-parse", "HEAD"]),
            s.w.git(&fe, &["rev-parse", "HEAD"]),
        )
    };
    let before = heads();
    let refused = |place: &str| {
        let said = s.resume(
            1,
            &["must not get into the history", place, "[release] allow"],
        );
        assert!(!said.contains(&token), "{said}");
        assert_eq!(heads(), before);
        assert!(!s.script().exists());
    };
    // A new file, then a line in one that git tracks.
    write(
        &fe.join("docs/notes.md"),
        &format!("# Notes\nthe key {token}\n"),
    );
    refused("docs/notes.md:2: ");
    std::fs::remove_file(fe.join("docs/notes.md")).unwrap();
    write(
        &fe.join("src/lib.rs"),
        &format!("pub fn parse() {{}}\n// {token}\n"),
    );
    refused("src/lib.rs:2: ");
    // What lies in the folder of builds is not committed.
    write(&fe.join("src/lib.rs"), "pub fn parse() {}\n");
    write(&fe.join("target/log"), &token);
    s.resume(0, &["committed what build PA left"]);
}
