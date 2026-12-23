//! The settings page on real files: machine.toml and the project's wave-factory.toml.

use crate::harness::{Running, git, program, write};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const CONFIG: &str =
    "# Notes.\n[project]\nname = \"notes\"\n\n[wave]\njobs = 2   # it is a small computer\n";

fn project(home: &Path) -> PathBuf {
    let root = home.join("notes");
    write(&root.join("wave-factory.toml"), CONFIG);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "Start"]);
    root
}

fn settings(p: &Running) -> Value {
    let answer = p.get("/api/settings");
    serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap()
}

#[test]
fn the_page_s_settings_land_in_both_files_and_nowhere_else() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let root = project(&home);
    let p = Running::start(&mut program(&home, &["--port", "0", "--project", "notes"]));
    let v = settings(&p);
    assert_eq!(v["writable"], true, "{v}");
    assert_eq!(
        v["machine"]["values"],
        json!({ "memory_gb": 0, "slots": 0, "reserve_gb": null })
    );
    let known = &v["machine"]["projects"][0];
    assert_eq!(
        (&known["name"], &known["path"], &known["protected"]),
        (&json!("notes"), &json!("~/notes"), &json!(false))
    );

    let change = json!({ "seen": v["seen"], "machine": { "slots": 1 }, "project": { "jobs": 3 }, "protect": ["~/notes"] });
    let (status, answer) = p.save(&change.to_string());
    assert_eq!(status, 200, "{answer}");
    let config = fs::read_to_string(root.join("wave-factory.toml")).unwrap();
    assert_eq!(config, CONFIG.replace("jobs = 2 ", "jobs = 3 "));
    let machine = fs::read_to_string(home.join("config/wave-factory/machine.toml")).unwrap();
    assert!(
        machine.contains("slots = 1") && machine.contains(root.to_str().unwrap()),
        "{machine}"
    );
    let now = settings(&p);
    assert_eq!(
        (
            &now["machine"]["values"]["slots"],
            &now["machine"]["projects"][0]["protected"]
        ),
        (&json!(1), &json!(true))
    );

    assert_eq!(
        p.save(&change.to_string()).0,
        409,
        "the files have changed since"
    );
    let wrong =
        json!({ "seen": now["seen"], "machine": { "slots": 2 }, "project": { "size": "huge" } });
    assert_eq!(p.save(&wrong.to_string()).0, 422);
    assert_eq!(
        fs::read_to_string(home.join("config/wave-factory/machine.toml")).unwrap(),
        machine
    );
    assert_eq!(
        fs::read_to_string(root.join("wave-factory.toml")).unwrap(),
        config
    );
}

#[test]
fn started_by_an_agent_the_program_leaves_every_file_alone() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let root = project(&home);
    let mut command = program(&home, &["--port", "0", "--project", "notes"]);
    let p = Running::start(command.env("WAVE_FACTORY_AGENT", "build PA"));
    let v = settings(&p);
    assert_eq!(
        (&v["writable"], &v["why_not"]),
        (&json!(false), &json!("settings.agent"))
    );
    let change = json!({ "seen": v["seen"], "machine": { "slots": 1 }, "project": { "jobs": 3 } });
    assert_eq!(p.save(&change.to_string()).0, 403);
    assert_eq!(
        fs::read_to_string(root.join("wave-factory.toml")).unwrap(),
        CONFIG
    );
    assert!(!home.join("config").exists());
}
