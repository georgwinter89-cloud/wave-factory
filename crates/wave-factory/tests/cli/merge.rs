use crate::harness::{PLAIN, World, write};
use std::path::Path;

const WAVE: &str = "001-parser";

pub fn merge(w: &World) -> crate::harness::Ran {
    w.run(&["merge", WAVE, "--owner-said", "Yes, merge the parser wave"])
}

/// The checkout as a refusal must leave it.
pub fn state(w: &World) -> (String, String, bool) {
    let merging = w.root.join(".git/MERGE_HEAD").exists();
    (
        w.git(&w.root, &["rev-parse", "main"]),
        w.git(&w.root, &["status", "--porcelain", "--branch"]),
        merging,
    )
}

#[track_caller]
pub fn refused(w: &World, words: &[&str]) {
    let before = state(w);
    merge(w).expect(1, words);
    assert_eq!(state(w), before);
}

#[test]
fn a_green_wave_is_merged_with_the_owner_s_words() {
    let w = World::new(PLAIN);
    let lane = w.finished_wave(WAVE, "src/new.rs");
    let (main, head) = (
        w.git(&w.root, &["rev-parse", "main"]),
        w.git(&lane, &["rev-parse", "HEAD"]),
    );
    merge(&w).expect(0, &["merged lane/PA-001-parser"]);
    assert_eq!(
        w.git(&w.root, &["log", "-1", "--format=%P"]),
        format!("{main} {head}"),
        "a merge commit, no fast-forward"
    );
    let message = w.git(&w.root, &["log", "-1", "--format=%B"]);
    assert!(
        message.starts_with(&format!("Merge wave {WAVE}\n")),
        "{message}"
    );
    assert!(
        message.contains("The owner said: \"Yes, merge the parser wave\""),
        "{message}"
    );
    assert_eq!(
        w.git(
            &w.root,
            &["log", "-1", "--format=%(trailers:key=Wave,valueonly)"]
        ),
        WAVE
    );
    assert_eq!(w.git(&w.root, &["status", "--porcelain"]), "");
    refused(&w, &["nothing to merge"]);
    w.run(&["worktree", "remove", WAVE]).expect(0, &["removed"]);
    assert!(!lane.exists());
}

#[test]
fn the_integration_branch_is_the_result_when_there_is_one() {
    let w = World::new(PLAIN);
    w.plan(WAVE, "lean", &[("PA", "src/a.rs"), ("PB", "src/b.rs")])
        .expect(0, &[]);
    refused(&w, &["no branch int/001-parser"]);
    w.run(&["worktree", "add", "IN", WAVE, "main", "--integrator"])
        .expect(0, &[]);
    let joined = w.worktree(WAVE, "IN");
    write(&joined.join("src/a.rs"), "");
    w.commit_in(&joined, "Joined");
    refused(&w, &["gate part a never ran"]);
    w.run_in(&joined, &["gate", "a", "--wave", WAVE])
        .expect(0, &[]);
    merge(&w).expect(0, &["merged int/001-parser"]);
}

#[test]
fn without_the_owner_s_words_nothing_happens() {
    let w = World::new(PLAIN);
    w.finished_wave(WAVE, "src/new.rs");
    w.run(&["merge", WAVE]).expect(2, &["--owner-said"]);
    w.run(&["merge", WAVE, "--owner-said", "  "])
        .expect(1, &["the owner's yes"]);
}

#[test]
fn only_the_desk_merges_on_a_clean_main_in_the_main_checkout() {
    let w = World::new(PLAIN);
    let lane = w.finished_wave(WAVE, "src/new.rs");
    let args = ["merge", WAVE, "--owner-said", "yes"];
    w.run_as_agent(&w.root, &args)
        .expect(1, &["the desk's alone", "build PA"]);
    w.run_in(&lane, &args).expect(1, &["worktree of lane PA"]);
    w.write("notes.txt", "");
    refused(&w, &["uncommitted changes", "notes.txt"]);
    std::fs::remove_file(w.root.join("notes.txt")).unwrap();
    w.git(&w.root, &["switch", "--quiet", "--create", "side"]);
    refused(&w, &["the branch side, not on main"]);
    let other = w.dir.path().join("other");
    w.git(
        &w.root,
        &[
            "worktree",
            "add",
            "--quiet",
            other.to_str().unwrap(),
            "main",
        ],
    );
    w.run_in(&other, &args).expect(1, &["in the main checkout"]);
}

#[test]
fn a_wave_that_was_never_planned_is_refused() {
    refused(&World::new(PLAIN), &["never planned"]);
}

#[test]
fn the_newest_run_on_exactly_the_head_decides() {
    let w = World::new("[[gate.a]]\nname = \"tests\"\nrun = \"test ! -e target/red\"\n");
    let lane = w.finished_wave(WAVE, "src/new.rs");
    let gate = |code| {
        w.run_in(&lane, &["gate", "a", "--wave", WAVE])
            .expect(code, &[])
    };
    write(&lane.join("target/red"), "");
    gate(1);
    refused(&w, &["newest run of gate part a", "is red"]);
    std::fs::remove_file(lane.join("target/red")).unwrap();
    gate(0);
    write(&lane.join("src/late.rs"), "");
    w.commit_in(&lane, "One more thing");
    refused(&w, &["gate part a never ran"]);
    gate(0);
    merge(&w).expect(0, &[]);
}

#[test]
fn a_part_the_wave_drops_or_adds_is_still_wanted() {
    let slow = "[[gate.b]]\nname = \"slow\"\nrun = \"true\"\n";
    let config = |w: &World, lane: &Path, change: &dyn Fn(&str) -> String| {
        let file = lane.join("wave-factory.toml");
        write(&file, &change(&std::fs::read_to_string(&file).unwrap()));
        w.commit_in(lane, "Another gate");
        w.run_in(lane, &["gate", "a", "--wave", WAVE])
            .expect(0, &[]);
    };
    let w = World::new(&format!("{PLAIN}{slow}"));
    let lane = w.finished_wave(WAVE, "src/new.rs");
    config(&w, &lane, &|text| text.replace(slow, ""));
    refused(
        &w,
        &[
            "the wave changes wave-factory.toml: the desk's own files",
            "gate part b never ran",
        ],
    );

    let w = World::new(PLAIN);
    let lane = w.finished_wave(WAVE, "src/new.rs");
    config(&w, &lane, &|text| format!("{text}{slow}"));
    let there = format!("gate all --wave {WAVE}` in {}", lane.display());
    refused(&w, &["gate part b never ran", &there]);
}

#[test]
fn a_project_without_a_gate_cannot_merge() {
    let w = World::new("");
    w.plan(WAVE, "small", &[("PA", "src/")]).expect(0, &[]);
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
    let lane = w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "");
    w.commit_in(&lane, "Work");
    refused(&w, &["no gate step"]);
}

#[test]
fn a_conflict_is_taken_back() {
    let w = World::new(PLAIN);
    w.finished_wave(WAVE, "src/new.rs");
    w.write("src/new.rs", "pub fn other() {}\n");
    w.commit("The same file on main");
    refused(
        &w,
        &[
            "main moved on",
            "conflicts in src/new.rs",
            "the checkout is as it was",
        ],
    );
}

#[test]
fn notes_on_main_ask_for_no_other_gate() {
    for (file, asks) in [("factory/OPEN.md", false), ("src/other.rs", true)] {
        let w = World::new(PLAIN);
        w.finished_wave(WAVE, "src/new.rs");
        w.write(file, "// more\n");
        w.commit("After the wave began");
        let ran = merge(&w).expect(0, &["merged lane/PA-001-parser"]);
        assert_eq!(ran.out.contains("main moved on"), asks, "{}", ran.out);
    }
}

#[test]
fn a_hook_that_says_no_is_taken_back() {
    let w = World::new(PLAIN);
    w.finished_wave(WAVE, "src/new.rs");
    w.hook("pre-merge-commit", "echo the hook says no >&2\nexit 1");
    refused(&w, &["git refused the merge", "the hook says no"]);
}
