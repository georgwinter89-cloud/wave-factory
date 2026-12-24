//! Which wave, agent and commit a record names.

use super::{WAVE, bare, folder, only, records, slot};
use crate::harness::{PLAIN, World, write};
use crate::machine::{PROGRAM, ran};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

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

/// The names of the wave's records in a state folder.
fn records_in(state: &Path) -> usize {
    let folder = state.join("results").join(WAVE).join("tests");
    std::fs::read_dir(folder).map_or(0, |files| files.count())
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
    let state = |folder: &Path| -> PathBuf {
        let ran = first.run_in(folder, &["config", "--json"]).expect(0, &[]);
        let config: Value = serde_json::from_str(&ran.out).unwrap();
        config["state"].as_str().unwrap().into()
    };
    let (of_first, of_second) = (state(&first.root), state(&lane));
    assert_ne!(of_first, of_second);
    let run = |folder: &Path| {
        let mut command = bare(&first, folder, "echo x");
        command
            .env("WAVE_FACTORY_PROJECT", &first.root)
            .env("WAVE_FACTORY_WAVE", WAVE);
        assert_eq!(ran(&mut command).expect(0, &["x\n"]).err, "");
        (records_in(&of_first), records_in(&of_second))
    };
    assert_eq!(run(&lane.join("src")), (0, 1));
    // A repository inside that is no project of its own says nothing: the variable does.
    let nested = lane.join("vendor");
    std::fs::create_dir(&nested).unwrap();
    second.git(&nested, &["init", "--quiet"]);
    assert_eq!(run(&nested), (1, 1));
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
    let ran_config = w.run_in(&lane, &["config", "--json"]).expect(0, &[]);
    let config: Value = serde_json::from_str(&ran_config.out).unwrap();
    let state = PathBuf::from(config["state"].as_str().unwrap());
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
