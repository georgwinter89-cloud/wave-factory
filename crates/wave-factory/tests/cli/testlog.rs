//! The records of test programs that ran in a slot, and the agent that a merge keeps.

mod output;

use crate::harness::{PLAIN, Ran, World, finish, pid_in, send, spawn, write};
use crate::machine::{PROGRAM, cargo, package, protected, ran};
use serde_json::{Value, json};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use wave_factory::git::wave_agent;

const WAVE: &str = "001-parser";

fn folder(w: &World) -> PathBuf {
    w.state().join("results").join(WAVE).join("tests")
}

/// The wave's records, the oldest first.
fn records(w: &World) -> Vec<Value> {
    let Ok(files) = std::fs::read_dir(folder(w)) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = files.map(|f| f.unwrap().path()).collect();
    files.sort();
    let read = |file: &PathBuf| serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    files.iter().map(read).collect()
}

#[track_caller]
fn only(w: &World) -> Value {
    let mut all = records(w);
    assert_eq!(all.len(), 1, "{all:?}");
    all.remove(0)
}

/// A shell script in a slot, for the wave.
fn slot(w: &World, script: &str) -> Command {
    let mut command = bare(w, &w.root, script);
    command.env("WAVE_FACTORY_WAVE", WAVE);
    command
}

/// The same without a word about the wave.
fn bare(w: &World, folder: &Path, script: &str) -> Command {
    w.program(folder, &["slot", "sh", "-c", script])
}

/// Name, outcome and message of each test.
fn tests(record: &Value) -> Vec<(&str, &str, &str)> {
    let all = record["tests"].as_array().unwrap().iter();
    all.map(|t| {
        let text = |key: &str| t[key].as_str().unwrap();
        (text("name"), text("outcome"), text("message"))
    })
    .collect()
}

fn sums(record: &Value) -> Value {
    json!([
        record["passed"],
        record["failed"],
        record["ignored"],
        record["names"],
        record["exit"]
    ])
}

const LIB: &str = "/// ```\n/// assert_eq!(tiny::two(), 2);\n/// ```\n/// ```standalone_crate\n/// tiny::two();\n/// ```\n\
                   pub fn two() -> u8 {\n    2\n}\n\n#[test]\nfn good() {\n    println!(\"test fake ... ok\");\n}\n\n\
                   #[test]\n#[ignore]\nfn slow() {}\n\n#[test]\nfn bad() {\n    println!(\"test fake ... ok\");\n    \
                   assert_eq!(two(), 3, \"one is missing\");\n}\n";

#[test]
fn cargo_test_leaves_a_record_of_each_test_program() {
    let w = protected("");
    package(
        &w.root,
        &[
            ("src/lib.rs", LIB),
            (
                "tests/own.rs",
                "fn main() {\n    println!(\"test a ... ok\");\n    std::process::exit(3);\n}\n",
            ),
        ],
    );
    let manifest = std::fs::read_to_string(w.root.join("Cargo.toml")).unwrap();
    w.write(
        "Cargo.toml",
        &format!("{manifest}[[test]]\nname = \"own\"\nharness = false\n"),
    );
    w.commit("A crate");
    let test = |line: &str, code: i32| {
        let mut command = cargo(&w, line);
        command
            .env("WAVE_FACTORY_WAVE", WAVE)
            .env("WAVE_FACTORY_AGENT", "build PA");
        let ran = finish(spawn(&mut command)).expect(code, &[]);
        let record = only(&w);
        std::fs::remove_dir_all(folder(&w)).unwrap();
        (ran, record)
    };
    // The first run writes Cargo.lock.
    let (_, record) = test("cargo test --lib good", 0);
    assert_eq!(sums(&record), json!([1, 0, 0, true, 0]));
    let head = w.commit("Its lock");

    let (ran, record) = test("cargo test --lib -- --test-threads=2", 101);
    assert!(
        ran.out
            .contains("test result: FAILED. 1 passed; 1 failed; 1 ignored")
    );
    assert_eq!(sums(&record), json!([1, 1, 1, true, 101]));
    let mut found = tests(&record);
    found.sort();
    assert_eq!(
        (found[1], found[2]),
        (("good", "ok", ""), ("slow", "ignored", ""))
    );
    assert_eq!((found[0].0, found[0].1), ("bad", "failed"));
    for words in [
        "test fake ... ok",
        "panicked at src/lib.rs",
        "one is missing",
    ] {
        assert!(found[0].2.contains(words), "{}", found[0].2);
    }
    let want = json!({
        "format": "wave-factory/tests/1", "wave": WAVE, "agent": "build PA", "commit": head, "dirty": false,
        "crate": "tiny", "target": "tiny", "args": ["--test-threads=2"],
    });
    for (key, value) in want.as_object().unwrap() {
        assert_eq!(&record[key], value, "{key}");
    }
    assert!(record["start"].as_u64().unwrap() <= record["end"].as_u64().unwrap());

    w.write("notes", "");
    let (_, record) = test("cargo test -q --lib", 101);
    assert_eq!(sums(&record), json!([1, 1, 1, false, 101]));
    assert_eq!(record["dirty"], true);
    let found = tests(&record);
    assert!(found.len() == 1 && found[0].0 == "bad" && found[0].2.contains("one is missing"));

    let (_, record) = test("cargo test --test own", 3);
    assert_eq!(
        (record["target"].as_str(), tests(&record)),
        (Some("own"), vec![])
    );
    assert_eq!(sums(&record), json!([null, null, null, false, 3]));

    // The one that is a program of its own has no record.
    let (_, record) = test("cargo test --doc", 0);
    assert_eq!(
        (record["target"].as_str(), sums(&record)),
        (Some("documentation"), json!([1, 0, 0, true, 0]))
    );
    assert!(tests(&record)[0].0.starts_with("src/lib.rs - two (line "));
}

const BEGUN: &str = "printf '\\nrunning 3 tests\\ntest a ... ok\\ntest b ... FAILED\\n'; ";

#[test]
fn a_program_that_is_killed_leaves_what_was_seen() {
    let w = World::new(PLAIN);
    let killed = slot(&w, &format!("{BEGUN}kill -KILL $$")).output().unwrap();
    assert_eq!(killed.status.signal(), Some(libc::SIGKILL));
    let record = only(&w);
    assert_eq!(sums(&record), json!([1, 1, 0, true, 137]));
    assert_eq!(tests(&record), [("a", "ok", ""), ("b", "failed", "")]);
    std::fs::remove_dir_all(folder(&w)).unwrap();

    let pid = w.dir.path().join("pid");
    let child = spawn(&mut slot(
        &w,
        &format!("{BEGUN}echo $$ > '{}'; exec sleep 30", pid.display()),
    ));
    pid_in(&pid);
    send(child.id(), "TERM");
    finish(child);
    assert_eq!(sums(&only(&w)), json!([1, 1, 0, true, 143]));
}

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
fn programs_side_by_side_have_a_record_each() {
    let w = World::new(PLAIN);
    let all: Vec<_> = (0..6)
        .map(|n| spawn(&mut slot(&w, &format!("exit {n}"))))
        .collect();
    for (n, child) in all.into_iter().enumerate() {
        finish(child).expect(n as i32, &[]);
    }
    let mut ends: Vec<i64> = records(&w)
        .iter()
        .map(|r| r["exit"].as_i64().unwrap())
        .collect();
    ends.sort();
    assert_eq!(ends, [0, 1, 2, 3, 4, 5]);
}

#[test]
fn a_record_that_cannot_be_written_changes_nothing() {
    let w = World::new(PLAIN);
    write(&folder(&w), "in the way");
    let ended =
        ran(&mut slot(&w, "echo x; exit 7")).expect(7, &["no record of this test program is kept"]);
    assert_eq!(ended.out, "x\n");
    assert_eq!(
        ran(&mut slot(&w, "exit 7")).expect(7, &[]).err,
        "",
        "said once"
    );
}

#[test]
fn old_records_make_room_and_a_question_leaves_none() {
    let w = World::new(PLAIN);
    for n in 1..=500 {
        write(&folder(&w).join(format!("{n}-1.json")), "{}");
    }
    ran(&mut slot(&w, "exit 7")).expect(7, &[]);
    let all = records(&w);
    assert_eq!(all.len(), 500);
    assert!(!folder(&w).join("1-1.json").exists());
    assert_eq!(all.iter().filter(|r| r["exit"] == 7).count(), 1);
    std::fs::remove_dir_all(folder(&w)).unwrap();
    let list = w
        .program(&w.root, &["slot", "echo", "--list"])
        .env("WAVE_FACTORY_WAVE", WAVE)
        .output();
    Ran::of(list.unwrap()).expect(0, &["--list"]);
    ran(slot(&w, "echo x").env("NEXTEST", "1")).expect(0, &[]);
    assert!(records(&w).is_empty());
}

/// Put together at run time: written out here, it would be a hit of the scan itself.
#[test]
fn a_secret_that_a_test_prints_is_not_kept() {
    let w = World::new(PLAIN);
    let token = format!("gh{}_{}", "p", "a1B2c3D4".repeat(5));
    let script = "printf '\\nrunning 1 test\\ntest a ... FAILED\\n\\nfailures:\\n\\n---- a stdout ----\\nsent %s\\n\\n\\n\
                  failures:\\n    a\\n\\ntest result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\\n' \
                  $1; exit 101";
    let mut command = w.program(&w.root, &["slot", "sh", "-c", script, "sh", &token]);
    ran(command.env("WAVE_FACTORY_WAVE", WAVE)).expect(101, &[&token]);
    let record = only(&w);
    assert_eq!(tests(&record), [("a", "failed", "sent •••")]);
    assert!(
        !record.to_string().contains(&token),
        "not in the arguments either"
    );
}

#[test]
fn in_a_gate_the_record_names_the_gate() {
    let step = |part: &str| format!("[[gate.{part}]]\nname = \"tests\"\nrun = \"probe\"\n");
    let w = World::new(&format!("{}{}", step("a"), step("b")));
    w.fake("probe", &format!("exec '{PROGRAM}' slot echo tested"));
    let agents = || -> Vec<String> {
        let all = records(&w);
        let agents = all
            .iter()
            .map(|r| r["agent"].as_str().unwrap().into())
            .collect();
        std::fs::remove_dir_all(folder(&w)).unwrap();
        agents
    };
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

/// As the integrator is told to merge.
#[test]
fn a_merge_with_a_conflict_keeps_its_agent() {
    let w = World::new(PLAIN);
    w.git(
        &w.root,
        &["checkout", "--quiet", "-b", "lane/PA-001-parser"],
    );
    w.write("src/lib.rs", "pub fn theirs() {}\n");
    w.commit("PA: theirs");
    w.git(&w.root, &["checkout", "--quiet", "main"]);
    w.write("src/lib.rs", "pub fn ours() {}\n");
    w.commit("Ours");
    let merge = [
        "merge",
        "--no-ff",
        "-m",
        "Merge lane/PA-001-parser",
        "-m",
        "Wave-Agent: build IN",
    ];
    let ran = w.git_ran(&w.root, &[&merge[..], &["lane/PA-001-parser"]].concat());
    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
    w.write("src/lib.rs", "pub fn both() {}\n");
    w.git(&w.root, &["add", "src/lib.rs"]);
    w.git(&w.root, &["commit", "--quiet", "--no-edit"]);
    let message = w.git(&w.root, &["log", "-1", "--format=%B"]);
    assert_eq!(message.lines().next(), Some("Merge lane/PA-001-parser"));
    assert_eq!(wave_agent(&message).as_deref(), Some("build IN"));
}
