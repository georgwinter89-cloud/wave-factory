//! Which wave, agent and commit a record names.

use super::{WAVE, bare, folder, only, records, slot};
use crate::harness::{PLAIN, World, write};
use crate::machine::{PROGRAM, ran};
use serde_json::{Value, json};
use std::path::PathBuf;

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
    // Killed runs of both parts left theirs without an end. A folder lists the oldest or the newest file first, so some are
    // there before the gate's own and some come after it.
    let results = w.state().join("results").join(WAVE);
    let mut later = String::new();
    for part in ["a", "b"] {
        let open = json!({
            "part": part, "commit": "aa11", "branch": null, "dirty": false, "wave": WAVE, "start": 1,
            "end": null, "exit": null, "steps": [],
        });
        let run = |n: usize| results.join(format!("gate-{part}-{n}"));
        write(&run(8).join("run.json"), &open.to_string());
        let (old, new) = (run(8), run(9));
        later += &format!("cp -r '{}' '{}'; ", old.display(), new.display());
    }
    w.fake(
        "probe",
        &format!(
            "[ -e '{}/gate-b-9' ] || {{ {later}}}; exec '{PROGRAM}' slot echo tested",
            results.display()
        ),
    );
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

    // A lock that names no gate: a record would pass for one of a person.
    write(
        &w.state().join("locks/gate.lock"),
        "pid=1\nwho=somebody\nsince=1\n",
    );
    ran(slot(&w, "echo x").env("WAVE_FACTORY_GATE", w.state()))
        .expect(0, &["x\n", "gate.lock does not say which gate runs"]);
    assert!(records(&w).is_empty());
}
