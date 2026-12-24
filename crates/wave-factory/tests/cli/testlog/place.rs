//! Which wave, agent and commit a record names.

use super::{WAVE, bare, folder, folder_in, only, records, slot};
use crate::harness::{PLAIN, World, write};
use crate::machine::{PROGRAM, ran};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn the_wave_comes_from_the_variable_the_worktree_or_the_branch() {
    let w = World::new(PLAIN);
    // Nobody knows a wave here, so nothing is written.
    ran(&mut bare(&w, &w.root, "echo x")).expect(0, &["x\n"]);
    assert!(!w.state().join("results").exists());

    w.plan(WAVE, "small", &[("PA", "src/")]).expect(0, &[]);
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
    let lane = w.worktree(WAVE, "PA");
    ran(&mut bare(&w, &lane.join("src"), "echo x")).expect(0, &[]);
    assert_eq!(only(&w)["agent"], "");
    std::fs::remove_file(lane.join(".lane")).unwrap();
    ran(&mut bare(&w, &lane, "echo x")).expect(0, &[]);
    w.git(&lane, &["checkout", "--quiet", "--detach"]);
    ran(&mut bare(&w, &lane, "echo x")).expect(0, &[]);
    assert_eq!(records(&w).len(), 2, "a copy without a branch is nobody's");
    ran(slot(&w, "echo x").current_dir(&lane)).expect(0, &[]);
    assert_eq!(records(&w).len(), 3);

    // It becomes a part of the path. That it is wrong is said once.
    let mut wrong = bare(&w, &w.root, "echo x");
    wrong.env("WAVE_FACTORY_WAVE", "../../x");
    let said = ran(&mut wrong).expect(0, &["the wave name", "../../x"]);
    assert_eq!(said.out, "x\n");
    assert_eq!(ran(&mut wrong).err, "");
    assert!(!w.state().join("x").exists() && !w.state().join("../x").exists());
}

#[test]
fn without_git_the_record_has_no_commit() {
    let w = World::new(PLAIN);
    let mut command = slot(&w, "echo x");
    command
        .current_dir(w.dir.path())
        .env("WAVE_FACTORY_PROJECT", &w.root);
    assert_eq!(ran(&mut command).expect(0, &["x\n"]).err, "");
    let record = only(&w);
    assert_eq!(
        (&record["commit"], &record["dirty"]),
        (&json!(""), &json!(true))
    );
}

/// How many records of the wave a state folder holds.
fn records_in(state: &Path) -> usize {
    std::fs::read_dir(folder_in(state)).map_or(0, |files| files.count())
}

/// The state folder of the project around `folder`, for programs that run as those of `w`.
fn state_in(w: &World, folder: &Path) -> PathBuf {
    let ran = w.run_in(folder, &["config", "--json"]).expect(0, &[]);
    let config: Value = serde_json::from_str(&ran.out).unwrap();
    config["state"].as_str().unwrap().into()
}

/// A program of the wave that runs in `folder`, in a session that was started for the project `w`.
fn started_for(w: &World, folder: &Path) -> Command {
    let mut command = bare(w, folder, "echo x");
    command
        .env("WAVE_FACTORY_PROJECT", &w.root)
        .env("WAVE_FACTORY_WAVE", WAVE);
    command
}

/// A session that was started for one project runs a wave of another. Both are called parser, so only the hash of the folder
/// tells their state folders apart.
#[test]
fn the_record_goes_to_the_project_the_program_runs_in() {
    let (first, second) = (World::new(PLAIN), World::new(PLAIN));
    let lane = second.dir.path().canonicalize().unwrap().join("lane");
    let branch = format!("lane/PA-{WAVE}");
    second.git(
        &second.root,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            &branch,
            lane.to_str().unwrap(),
        ],
    );
    let (of_first, of_second) = (state_in(&first, &first.root), state_in(&first, &lane));
    assert_ne!(of_first, of_second);
    let run = |folder: &Path| {
        let ran = ran(&mut started_for(&first, folder)).expect(0, &["x\n"]);
        assert_eq!(ran.err, "");
        (records_in(&of_first), records_in(&of_second))
    };
    assert_eq!(run(&lane.join("src")), (0, 1));
    // A repository inside that is no project of its own says nothing: the variable does.
    let nested = lane.join("vendor");
    std::fs::create_dir(&nested).unwrap();
    second.git(&nested, &["init", "--quiet"]);
    assert_eq!(run(&nested), (1, 1));
    // A submodule is a part of the project around it.
    let library = World::empty();
    library.git(&library.root, &["init", "--quiet"]);
    library.write("src/lib.rs", "");
    library.commit("A library");
    let allow = ["-c", "protocol.file.allow=always"];
    let add = ["submodule", "--quiet", "add"];
    let source = library.root.to_str().unwrap();
    second.git(&lane, &[&allow[..], &add, &[source, "part"]].concat());
    assert_eq!(run(&lane.join("part/src")), (1, 2));
}

/// The record must not go to the project of the session because git failed.
#[test]
fn where_git_cannot_tell_the_project_no_record_is_kept() {
    let (first, second) = (World::new(PLAIN), World::new(PLAIN));
    let (of_first, of_second) = (first.state(), state_in(&first, &second.root));
    let refused = |command: &mut Command| {
        let ran = ran(command).expect(0, &["no record of this test program is kept"]);
        assert_eq!(ran.out, "x\n");
        assert_eq!((records_in(&of_first), records_in(&of_second)), (0, 0));
    };
    // git's own switch for a checkout that belongs to another user.
    let mut foreign = started_for(&first, &second.root);
    refused(foreign.env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1"));
    // It is said once, so the other case needs a session of its own to be heard.
    let third = World::new(PLAIN);
    let broken = second.root.with_file_name("broken");
    write(&broken.join(".git"), "gitdir: /nowhere/at/all\n");
    write(
        &broken.join("wave-factory.toml"),
        "[project]\nname = \"x\"\n",
    );
    refused(&mut started_for(&third, &broken));
    assert_eq!(records_in(&third.state()), 0);
}

/// `init` was run in a lane, and nothing of it is on the main branch yet.
#[test]
fn a_config_that_only_the_worktree_has_names_the_project() {
    let w = World::named("tool", PLAIN);
    let lane = w.dir.path().canonicalize().unwrap().join("lane");
    w.git(
        &w.root,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            lane.to_str().unwrap(),
        ],
    );
    w.git(&w.root, &["rm", "--quiet", "wave-factory.toml"]);
    let state = state_in(&w, &lane);
    let mut command = bare(&w, &lane, "echo x");
    ran(command.env("WAVE_FACTORY_WAVE", WAVE)).expect(0, &[]);
    assert_eq!(records_in(&state), 1, "{}", state.display());
    // A name that is no good cannot name a folder, and a record beside the right one would be lost without a word.
    write(
        &lane.join("wave-factory.toml"),
        "[project]\nname = \"../x\"\n",
    );
    ran(&mut command).expect(0, &["no record of this test program is kept", "../x"]);
    assert_eq!(records_in(&state), 1);
}

/// A step may work in another project's folder: its records belong to the gate all the same.
#[test]
fn in_a_gate_the_record_goes_to_the_gate_s_project() {
    let other = World::new(PLAIN);
    let run = format!("cd '{}' && probe", other.root.display());
    let w = World::new(&format!("[[gate.a]]\nname = \"tests\"\nrun = \"{run}\"\n"));
    w.fake("probe", &format!("exec '{PROGRAM}' slot echo tested"));
    w.run(&["gate", "a", "--wave", WAVE]).expect(0, &["GREEN"]);
    assert_eq!(records_in(&w.state()), 1);
    assert_eq!(records_in(&state_in(&w, &other.root)), 0);
}

#[test]
fn in_a_gate_the_record_names_the_gate() {
    let step = |part: &str| format!("[[gate.{part}]]\nname = \"tests\"\nrun = \"probe\"\n");
    let w = World::new(&format!("{}{}", step("a"), step("b")));
    let agents = || -> Vec<String> {
        let all = records(&w);
        let agents = all
            .iter()
            .map(|r| r["agent"].as_str().unwrap().into())
            .collect();
        std::fs::remove_dir_all(folder(&w)).unwrap();
        agents
    };
    w.fake("probe", &format!("exec '{PROGRAM}' slot echo tested"));
    // No variable and no branch names the wave here.
    w.run(&["gate", "all", "--wave", WAVE])
        .expect(0, &["GREEN"]);
    assert_eq!(agents(), ["gate a", "gate b"]);
    w.run(&["gate", "b", "--wave", WAVE]).expect(0, &["GREEN"]);
    assert_eq!(agents(), ["gate b"]);

    // Of the integrator's own runs its gate is told apart, and a rerun is its own.
    let wave = "002-lexer";
    w.plan(wave, "small", &[("PA", "src/")]).expect(0, &[]);
    w.run(&["worktree", "add", "PA", wave, "main"])
        .expect(0, &[]);
    let lane = w.worktree(wave, "PA");
    w.run_as_agent(&lane, &["gate", "a", "--wave", wave])
        .expect(0, &["GREEN"]);
    w.run_as_agent(&lane, &["reds", "rerun", "probe"])
        .expect(0, &["load"]);
    let files = std::fs::read_dir(w.state().join("results").join(wave).join("tests")).unwrap();
    let mut files: Vec<PathBuf> = files.map(|f| f.unwrap().path()).collect();
    files.sort();
    let agent = |file: &PathBuf| -> Value {
        serde_json::from_slice::<Value>(&std::fs::read(file).unwrap()).unwrap()["agent"].take()
    };
    let agents: Vec<Value> = files.iter().map(agent).collect();
    assert_eq!(agents, ["gate a", "build PA", "build PA", "build PA"]);
}
