//! The notes in `factory/`: their form, where it is only said and where it stops a wave, and the build rules that a wave gets.

use crate::harness::{PLAIN, World, commands_told, lane, wave_file};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::process::Command;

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

/// Somebody types it by hand and thinks of no date. In the specification it stays an error.
#[test]
fn an_answer_without_a_date_is_right_in_the_open_points_alone() {
    let w = World::new(PLAIN);
    let open = "## Waiting for the owner\n- Keep it?\n  Options: a | b\n  Answer: yes\n";
    w.write("factory/OPEN.md", open);
    w.run(&["notes"]).expect(0, &["GREEN: "]);
    let text = std::fs::read_to_string(w.root.join("factory/OPEN.md")).unwrap();
    assert_eq!(text, open, "nobody writes a date into it");
    w.write(
        "factory/SPEC.md",
        "## A\n- S1 [fixed] Keep it?\n  Answer: yes\n",
    );
    let hint = "factory/SPEC.md:3: want `Answer (<yyyy-mm-dd>): <text>`";
    w.run(&["notes"]).expect(1, &[hint]);
}

/// The numbers of the points that were taken out, which only git knew before there was the line.
#[test]
fn a_number_that_is_gone_is_not_given_again() {
    let w = World::new(PLAIN);
    let file = |gone: &str| format!("# Spec\n\n{gone}## A\n- S1 [open] a\n- S3 [open] b\n");
    for right in ["", "Gone: S2, S4\n\n"] {
        w.write("factory/SPEC.md", &file(right));
        w.run(&["notes"]).expect(0, &["GREEN: "]);
    }
    w.write("factory/SPEC.md", &file("Gone: S2, S3\n\n"));
    let hint =
        "factory/SPEC.md:7: S3 stands in the line `Gone:`, and a number is never given again";
    let ran = w.run(&["notes"]).expect(1, &[hint]);
    assert_eq!(ran.last_line(), "RED: 1 line in factory/ of another form");
    w.write("factory/SPEC.md", &file("Gone: S4, S2\n\n"));
    w.run(&["notes"]).expect(
        1,
        &["factory/SPEC.md:3: want one line `Gone: S<number>, S<number>`"],
    );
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

/// Everything below a comment or a block of code that is never closed is hidden, so its beginning is named everywhere.
#[test]
fn a_block_that_is_never_closed_is_named_with_its_line() {
    let w = World::new(PLAIN);
    let wave = wave_file(WAVE, "full", vec![lane("PA", "src/a.rs")]);
    for (file, head, entry) in [
        ("factory/OPEN.md", "## Later\n", "- a\n"),
        ("factory/BUILD-RULES.md", "**Code**\n", "1. **a.** x\n"),
        ("factory/SPEC.md", "## A\n", "- S1 [fixed] a\n"),
    ] {
        for (begin, end, what) in [
            ("<!-- b", "-->", "comment"),
            ("```", "```", "block of code"),
        ] {
            let hint =
                format!("{file}:4: this {what} is never closed, so nothing behind it can be read");
            let text = format!("{head}{entry}\n{begin}\n");
            w.write(file, &text);
            let ran = w.run(&["notes"]).expect(1, &[&hint]);
            assert_eq!(ran.last_line(), "RED: 1 line in factory/ of another form");
            let doctor = w.run(&["doctor"]);
            assert!(
                doctor.out.contains(&hint) || doctor.err.contains(&hint),
                "{}",
                doctor.out
            );
            w.plan_file(&wave).expect(1, &["cannot start", &hint]);
            w.write(file, &format!("{text}{end}\n"));
            w.run(&["notes"]).expect(0, &["GREEN"]);
        }
        std::fs::remove_file(w.root.join(file)).unwrap();
    }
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

const RULES: &str = "# Build rules\n\n**Code**\n\n1. **a.** x\n2. **b.** x\n3. **c.** x\n";

/// Plans a small wave from the last commit.
fn planned(w: &World) -> (Value, String) {
    let ran = w.plan(WAVE, "small", &[("PA", "src/")]);
    let ran = ran.expect(0, &[]);
    (serde_json::from_str(&ran.out).unwrap(), ran.err)
}

/// The wave gets the rules of its base. The desk hears what differs from those in its checkout, committed or not.
#[test]
fn the_rules_that_the_wave_does_not_get_are_named() {
    let w = World::new(PLAIN);
    let (args, err) = planned(&w);
    assert_eq!(args["has_build_rules"], false);
    assert!(
        err.contains("the project has no factory/BUILD-RULES.md"),
        "{err}"
    );
    w.write("factory/BUILD-RULES.md", RULES);
    let (args, err) = planned(&w);
    assert_eq!(args["has_build_rules"], false);
    assert!(
        err.contains("factory/BUILD-RULES.md is not in the base"),
        "{err}"
    );

    let base = w.commit("Agree on the rules");
    let (args, err) = planned(&w);
    assert_eq!(args["has_build_rules"], true);
    assert!(!err.contains("BUILD-RULES"), "they are the same: {err}");
    let here = |text: &str, what: &str| {
        w.write("factory/BUILD-RULES.md", text);
        let (args, err) = planned(&w);
        assert_eq!(
            (&args["has_build_rules"], &args["base"]),
            (&json!(true), &json!(base))
        );
        let note = format!(
            "factory/BUILD-RULES.md here is not the one of the base {}, which holds for the whole wave: {what}. What lies here \
             holds for this wave only when `base` is a commit that has it",
            &base[..12]
        );
        assert!(err.contains(&note), "{err}");
    };
    here(&RULES.replace("2. **b.** x\n", ""), "gone: rule 2");
    here(
        &format!("{RULES}4. **d.** x\n7. **e.** x\n"),
        "new: rules 4, 7",
    );
    let all = RULES
        .replace("1. **a.** x\n", "")
        .replace("3. **c.** x", "3. **c.** y\n5. **d.** x");
    here(&all, "new: rule 5; gone: rule 1; changed: rule 3");
    here(
        &RULES.replace("Code", "Tests"),
        "other words or groups around the same rules",
    );
    std::fs::remove_file(w.root.join("factory/BUILD-RULES.md")).unwrap();
    let (args, err) = planned(&w);
    assert_eq!(args["has_build_rules"], true);
    assert!(err.contains("gone: rules 1, 2, 3"), "{err}");
}

/// The command that agents are told prints the rules of the base, wherever the project lies and whatever lies in it by now, and
/// what `wave-factory permissions` shows lets it run without a question.
#[test]
fn the_command_for_the_rules_prints_those_of_the_base() {
    for folder in ["parser", "the parser"] {
        let w = World::named(folder, PLAIN);
        w.write("factory/BUILD-RULES.md", RULES);
        w.commit("Agree on the rules");
        let (args, _) = planned(&w);
        w.write("factory/BUILD-RULES.md", "# Build rules\n\n9. **z.** x\n");
        w.commit("Other rules");
        let told = commands_told(&args.to_string());
        let shows: BTreeSet<&String> = told.iter().filter(|c| c.contains("BUILD-RULES")).collect();
        let [command] = shows.into_iter().collect::<Vec<_>>()[..] else {
            panic!("one command: {told:?}");
        };
        let mut shell = Command::new("sh");
        shell.args(["-c", command]).current_dir("/");
        w.prepare(&mut shell);
        let out = shell.output().unwrap();
        assert!(out.status.success(), "{command}: {out:?}");
        assert_eq!(String::from_utf8(out.stdout).unwrap(), RULES);

        let proposed = w.run(&["permissions"]).expect(0, &[]);
        let (start, _) = command.split_once(" show ").unwrap();
        let rule = serde_json::to_string(&format!("Bash({start} show:*)")).unwrap();
        assert!(
            proposed.out.contains(&rule),
            "{rule} is not in {}",
            proposed.out
        );
    }
}

/// git would print the name that a link leads to, and no rules.
#[test]
fn a_link_in_the_place_of_the_rules_is_no_file() {
    let w = World::new(PLAIN);
    w.write("docs/rules.md", RULES);
    std::os::unix::fs::symlink("../docs/rules.md", w.root.join("factory/BUILD-RULES.md")).unwrap();
    w.commit("Keep the rules elsewhere");
    let (args, err) = planned(&w);
    assert_eq!(args["has_build_rules"], false);
    assert!(
        err.contains("factory/BUILD-RULES.md is not in the base"),
        "{err}"
    );
}
