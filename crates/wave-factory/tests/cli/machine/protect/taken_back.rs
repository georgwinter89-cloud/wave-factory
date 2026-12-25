//! Taking a protection back: every project at once, and an `env` that only our entry needed.

use super::{KEY, SETTINGS, protect, settings_file, text, through, unprotect};
use crate::harness::{PLAIN, Ran, World, write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

const ALL: [&str; 3] = ["machine", "unprotect", "--all"];

/// Protected projects beside the world's own.
fn projects(w: &World, names: &[&str]) -> Vec<PathBuf> {
    let project = |name: &&str| {
        let root = w.dir.path().canonicalize().unwrap().join(name);
        std::fs::create_dir(&root).unwrap();
        w.git(&root, &["init", "--quiet"]);
        w.run_in(&root, &["machine", "protect", "."]).expect(0, &[]);
        root
    };
    names.iter().map(project).collect()
}

fn all(w: &World) -> Ran {
    w.run_in(w.dir.path(), &ALL)
}

fn listed(w: &World) -> usize {
    let text = std::fs::read_to_string(settings_file(w)).unwrap_or_default();
    text.matches("[[project]]").count()
}

fn state(w: &World) -> PathBuf {
    w.dir.path().join("state/wave-factory")
}

#[test]
fn every_project_is_taken_out_and_named() {
    let w = World::new(PLAIN);
    let roots = projects(&w, &["one", "two", "three"]);
    assert_eq!(listed(&w), 3);
    let words = roots.iter().map(|root| {
        let name = root.file_name().unwrap().to_str().unwrap();
        format!("{name}, {}: not protected any more", root.display())
    });
    let words: Vec<String> = words.collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    all(&w).expect(0, &words);
    assert_eq!(listed(&w), 0);
    for root in &roots {
        assert_eq!(
            std::fs::read_to_string(root.join(SETTINGS)).unwrap(),
            "{}\n"
        );
    }
    all(&w).expect(0, &["no project is protected"]);
}

/// One whose folder is gone and one that refuses keep nobody else from being free, and the one that is left is found again
/// though it is off the list.
#[test]
fn one_that_refuses_is_left_and_named_until_it_is_repaired() {
    let w = World::new(PLAIN);
    let roots = projects(&w, &["a-gone", "b-broken", "c-good"]);
    let [gone, broken, good] = &roots[..] else {
        unreachable!()
    };
    let away = w.dir.path().join("away");
    std::fs::rename(gone, &away).unwrap();
    let file = broken.join(SETTINGS);
    let whole = std::fs::read_to_string(&file).unwrap();
    let bad = whole.replacen('{', "{,", 1);
    write(&file, &bad);
    // Known, never protected, and as broken: that is none of our business.
    let other = w.dir.path().canonicalize().unwrap().join("other");
    std::fs::create_dir(&other).unwrap();
    w.git(&other, &["init", "--quiet"]);
    w.run_in(&other, &["machine", "protect", "."])
        .expect(0, &[]);
    w.run_in(&other, &["machine", "unprotect", "."])
        .expect(0, &[]);
    write(&other.join(SETTINGS), "{,}");

    let left = format!(
        "b-broken, {}: off the list, but its entry stays: ",
        broken.display()
    );
    let ran = all(&w).expect(
        1,
        &[
            &format!(
                "a-gone, {}: off the list; the folder is not there",
                gone.display()
            ),
            &left,
            "no valid JSON",
            &format!("c-good, {}: not protected any more", good.display()),
            "1 project left",
            state(&w).to_str().unwrap(),
        ],
    );
    assert!(!ran.out.contains("other"), "{}", ran.out);
    assert_eq!(listed(&w), 0);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), bad);
    let again = all(&w).expect(1, &[&left]);
    assert!(!again.out.contains("c-good"), "{}", again.out);
    write(&file, &whole);
    all(&w).expect(0, &["b-broken", "not protected any more"]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{}\n");

    // The folder is back, as a disk may be, and is found in the way that was said.
    std::fs::rename(&away, gone).unwrap();
    w.run(&["machine", "unprotect", gone.to_str().unwrap()])
        .expect(0, &["not protected any more"]);
    assert_eq!(
        std::fs::read_to_string(gone.join(SETTINGS)).unwrap(),
        "{}\n"
    );
}

/// Who deleted the state folder first has settings that name a script that is gone: this is the way out.
#[test]
fn it_works_without_the_state_folder() {
    let w = World::new(PLAIN);
    protect(&w).expect(0, &[]);
    std::fs::remove_dir_all(state(&w)).unwrap();
    all(&w).expect(0, &["not protected any more"]);
    assert!(!text(&w).contains(KEY));
}

#[test]
fn a_folder_or_all_and_not_both() {
    let w = World::new(PLAIN);
    protect(&w).expect(0, &[]);
    let before = text(&w);
    w.run(&["machine", "unprotect"]).expect(2, &["--all"]);
    w.run(&["machine", "unprotect", ".", "--all"])
        .expect(2, &["cannot be used with"]);
    w.run_as_agent(&w.root, &ALL)
        .expect(1, &["the desk's alone"]);
    assert_eq!((text(&w), listed(&w)), (before, 1));
}

#[test]
fn an_env_goes_when_the_protection_made_it_and_stays_else() {
    for (before, after) in [
        ("{\n  \"a\": 1\n}\n", "{\n  \"a\": 1\n}\n"),
        ("{\"a\": 1}", "{\"a\": 1}"),
        ("{\"env\": {}, \"a\": 1}", "{\"env\": {}, \"a\": 1}"),
        ("{\"env\": {\"A\": \"1\"}}", "{\"env\": {\"A\": \"1\"}}"),
    ] {
        let w = World::new(PLAIN);
        w.write(SETTINGS, before);
        protect(&w).expect(0, &[]);
        protect(&w).expect(0, &["was protected already"]);
        unprotect(&w).expect(0, &[]);
        assert_eq!(text(&w), after);
        // The other way round, a mark of the last time must not count.
        w.write(SETTINGS, "{\"env\": {}}");
        protect(&w).expect(0, &[]);
        unprotect(&w).expect(0, &[]);
        assert_eq!(text(&w), "{\"env\": {}}");
    }
    // Something came into it meanwhile.
    let w = World::new(PLAIN);
    protect(&w).expect(0, &[]);
    w.write(
        SETTINGS,
        &text(&w).replacen("\"env\": {", "\"env\": {\"A\": \"1\",", 1),
    );
    unprotect(&w).expect(0, &[]);
    let left: serde_json::Value = serde_json::from_str(&text(&w)).unwrap();
    assert_eq!(left, serde_json::json!({"env": {"A": "1"}}));
}

/// An earlier version took the entry out and knew no mark: the next protection asks the file again.
#[test]
fn a_mark_that_an_earlier_version_left_does_not_count() {
    let w = World::new(PLAIN);
    protect(&w).expect(0, &[]);
    w.write(SETTINGS, "{\"env\": {}}");
    protect(&w).expect(0, &[]);
    unprotect(&w).expect(0, &[]);
    assert_eq!(text(&w), "{\"env\": {}}");
}

/// The script as version 0.1.0 wrote it before this one: projects are protected by it, and nobody writes it anew.
#[test]
fn a_script_of_an_earlier_version_goes_on_working() {
    let w = World::named("My Project", PLAIN);
    let script = w
        .dir
        .path()
        .join("state/wave-factory/My-Project-0a1b2c3d/claude-shell");
    let program = super::PROGRAM;
    let old = format!(
        "#!/bin/sh\n\
         # Written by `wave-factory`. Claude Code runs every command of the project through this script, so that all\n\
         # sessions share one memory limit. `wave-factory machine unprotect <folder>` ends that.\n\
         export WAVE_FACTORY_PROJECT='{}'\n\
         for program in {program} wave-factory; do\n\
         \x20   if \"$program\" shell --help >/dev/null 2>&1; then\n\
         \x20       exec \"$program\" shell -- \"$1\"\n\
         \x20   fi\n\
         done\n\
         exec bash -c -- \"$1\"\n",
        w.root.display()
    );
    write(&script, &old);
    std::fs::set_permissions(&script, PermissionsExt::from_mode(0o700)).unwrap();
    super::super::list(&w, "");
    w.write(
        SETTINGS,
        &format!("{{\"env\": {{\"{KEY}\": \"{}\"}}}}", script.display()),
    );
    let line = "echo \"[${RUSTC_WRAPPER##*/}]\" 'a  \"b'; exit 3";
    super::ran(&mut through(&w, &script, &w.root, line)).expect(3, &["[rustc-slot] a  \"b\n"]);
    // It had no mark either: what is empty then stays.
    all(&w).expect(0, &["not protected any more"]);
    assert_eq!(text(&w), "{\"env\": {}}");
}
