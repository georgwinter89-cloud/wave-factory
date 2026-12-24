//! The form of the notes in `factory/`: where it is only said, and where it stops a wave.

use crate::harness::{PLAIN, World, lane, wave_file};

const WAVE: &str = "001-parser";
const GOOD: &str = "# Decisions\n\n## Storage (2027-03-04)\n- One file.\n";
const BAD: &str = "# Decisions\n\n## Storage (2027-03-04, changed 2027-03-05)\n- One file.\n";
const HINT: &str = "factory/DECISIONS.md:3: want `## <title> (<yyyy-mm-dd>)`";

#[test]
fn they_are_checked_by_a_command_of_their_own() {
    let w = World::new(PLAIN);
    w.write("factory/DECISIONS.md", GOOD);
    let ran = w.run(&["notes"]).expect(0, &[]);
    assert!(ran.last_line().starts_with("GREEN: "), "{}", ran.out);
    w.write("factory/DECISIONS.md", BAD);
    let ran = w.run(&["notes"]).expect(1, &[HINT]);
    assert_eq!(ran.last_line(), "RED: 1 line in factory/ of another form");
}

#[test]
fn no_wave_starts_beside_an_entry_of_another_form() {
    let w = World::new(PLAIN);
    // Not committed yet: the desk hears it before it commits.
    w.write("factory/DECISIONS.md", BAD);
    let wave = wave_file(WAVE, "full", vec![lane("PA", "src/a.rs")]);
    let ran = w.plan_file(&wave).expect(1, &["cannot start", HINT]);
    assert!(ran.out.is_empty(), "no arguments: {}", ran.out);
    w.write("factory/DECISIONS.md", GOOD);
    w.plan_file(&wave).expect(0, &[]);
    // Hundreds of them in an old project are not all named.
    w.write("factory/OPEN.md", &"- Nowhere\n".repeat(30));
    w.plan_file(&wave)
        .expect(1, &["factory/OPEN.md:10: ", "20 more entries"]);
}

/// The agents of a wave may not touch the owner's decisions, so an old entry there must not make their gate red.
#[test]
fn the_gate_is_red_for_what_the_wave_changed_and_only_for_that() {
    let w = World::new(PLAIN);
    w.write("factory/DECISIONS.md", BAD);
    let base = w.commit("Decide on the storage");
    w.run(&["gate", "a", "--wave", WAVE])
        .expect(0, &["1 line in factory/ of another form stood there"]);
    w.run(&["worktree", "add", "IN", WAVE, &base, "--integrator"])
        .expect(0, &[]);
    let folder = w.root.parent().unwrap().join("parser-wt/001-parser-IN");
    let gate = ["gate", "a", "--wave", WAVE];
    w.run_in(&folder, &gate)
        .expect(0, &["1 line in factory/ of another form stood there"]);
    std::fs::write(folder.join("factory/CONTRACTS.md"), "# Contracts\n").unwrap();
    w.commit_in(&folder, "Note the interfaces");
    let ran = w
        .run_in(&folder, &gate)
        .expect(1, &["factory/CONTRACTS.md:1: no table"]);
    assert!(
        ran.last_line()
            .starts_with("RED: gate part a: notes (exit 1)"),
        "{}",
        ran.out
    );
    assert!(!ran.out.contains(HINT), "{}", ran.out);
}

#[test]
fn what_cannot_be_read_counts_as_changed_too() {
    let w = World::new(PLAIN);
    let base = w.git(&w.root, &["rev-parse", "HEAD"]);
    w.run(&["worktree", "add", "IN", WAVE, &base, "--integrator"])
        .expect(0, &[]);
    let folder = w.root.parent().unwrap().join("parser-wt/001-parser-IN");
    std::fs::write(folder.join("factory/CONTRACTS.md"), b"\xff\xfe").unwrap();
    w.commit_in(&folder, "Spoil the file");
    w.run_in(&folder, &["gate", "a", "--wave", WAVE])
        .expect(1, &["notes (exit 1)"]);
}
