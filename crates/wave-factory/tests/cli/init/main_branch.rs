//! Which branch `init` takes as the main one, and what it says about that.

use crate::harness::World;
use serde_json::Value;
use std::path::Path;

fn main_in_config(w: &World, folder: &Path) -> String {
    let config = w.run_in(folder, &["config", "--json"]).expect(0, &[]);
    let config: Value = serde_json::from_str(&config.out).unwrap();
    config["project"]["main"].as_str().unwrap().into()
}

#[test]
fn the_main_branch_is_the_one_that_origin_has() {
    let w = World::empty();
    w.git(
        &w.root,
        &["init", "--quiet", "--initial-branch=team/develop"],
    );
    w.write("notes.txt", "");
    w.commit("Before");
    w.git(&w.root, &["branch", "main"]);
    let clone = w.dir.path().canonicalize().unwrap().join("clone");
    let from = w.root.to_str().unwrap();
    w.git(
        w.dir.path(),
        &["clone", "--quiet", from, clone.to_str().unwrap()],
    );
    w.git(&clone, &["branch", "main"]);
    w.git(&clone, &["switch", "--quiet", "-c", "my-feature"]);
    let ran = w.run_in(&clone, &["init"]).expect(0, &[]);
    assert!(
        !ran.out.contains("the main branch is set to"),
        "{}",
        ran.out
    );
    assert_eq!(main_in_config(&w, &clone), "team/develop");

    // It may be there with origin alone.
    let remove = || std::fs::remove_file(clone.join("wave-factory.toml")).unwrap();
    remove();
    w.git(&clone, &["branch", "--quiet", "-D", "team/develop"]);
    w.run_in(&clone, &["init"])
        .expect(0, &["`git branch team/develop origin/team/develop`"]);
    w.git(&clone, &["branch", "team/develop", "origin/team/develop"]);
    assert_eq!(main_in_config(&w, &clone), "team/develop");

    // And the name may be old: then it says nothing.
    remove();
    w.git(
        &clone,
        &["update-ref", "-d", "refs/remotes/origin/team/develop"],
    );
    w.run_in(&clone, &["init"]).expect(0, &[]);
    assert_eq!(main_in_config(&w, &clone), "main");
}

#[test]
fn a_branch_that_is_only_checked_out_is_said_to_be_taken_as_the_main_one() {
    let said = "the main branch is set to \"my-feature\", the one checked out; change main in wave-factory.toml if that is \
                wrong";
    for (branch, is_said) in [("my-feature", true), ("master", false)] {
        let w = World::empty();
        w.git(
            &w.root,
            &["init", "--quiet", &format!("--initial-branch={branch}")],
        );
        w.write("notes.txt", "");
        w.commit("Before");
        let ran = w.run(&["init"]).expect(0, &[]);
        assert_eq!(ran.out.contains(said), is_said, "{}", ran.out);
        assert_eq!(
            ran.out.contains("main branch is set"),
            is_said,
            "{}",
            ran.out
        );
        assert_eq!(main_in_config(&w, &w.root), branch);
    }
    // As `cargo new` leaves it: without a commit there is no branch yet, and the usual name is no guess.
    for branch in ["main", "master"] {
        let w = World::empty();
        w.git(
            &w.root,
            &["init", "--quiet", &format!("--initial-branch={branch}")],
        );
        let ran = w.run(&["init"]).expect(0, &[]);
        assert!(!ran.out.contains("main branch is set"), "{}", ran.out);
        assert_eq!(main_in_config(&w, &w.root), branch);
    }
}

/// Whoever made the repository chose the name of its main branch, and the owner copies the command into a shell.
#[test]
fn a_branch_name_in_a_command_is_one_word_for_the_shell() {
    let w = World::empty();
    let odd = "x;touch${IFS}PWNED;y";
    w.git(
        &w.root,
        &["init", "--quiet", &format!("--initial-branch={odd}")],
    );
    w.write("notes.txt", "");
    w.commit("Before");
    let clone = w.dir.path().canonicalize().unwrap().join("clone");
    let (from, to) = (w.root.to_str().unwrap(), clone.to_str().unwrap());
    w.git(w.dir.path(), &["clone", "--quiet", "-b", odd, from, to]);
    w.git(&clone, &["switch", "--quiet", "-c", "work"]);
    w.git(&clone, &["branch", "--quiet", "-D", odd]);
    w.run_in(&clone, &["init"])
        .expect(0, &[&format!("`git branch '{odd}' 'origin/{odd}'`")]);
}
