//! The settings page on real files: machine.toml and the project's wave-factory.toml.

use crate::harness::{Running, git, program, write};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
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

/// Whether the project was noted in Wave Factory's state folder.
fn is_known(home: &Path) -> bool {
    home.join("state/wave-factory/projects.json").exists()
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
    assert!(is_known(&home), "the settings offer it from now on");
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
    assert!(!is_known(&home));
}

/// The machine's and the project's file as they are, and the entry for Claude Code in a project's settings.
fn files(home: &Path) -> Vec<Option<String>> {
    [
        "config/wave-factory/machine.toml",
        "notes/wave-factory.toml",
        "notes/.claude/settings.local.json",
    ]
    .iter()
    .map(|f| fs::read_to_string(home.join(f)).ok())
    .collect()
}

#[test]
fn a_save_that_fails_leaves_an_older_protection_alone() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    project(&home);
    let [other, third] = ["other", "third"].map(|name| {
        let folder = home.join(name);
        fs::create_dir(&folder).unwrap();
        git(&folder, &["init", "-q", "-b", "main"]);
        folder
    });
    let own = json!({ "env": { "CLAUDE_CODE_SHELL_PREFIX": "/bin/own" } });
    write(&other.join(".claude/settings.local.json"), &own.to_string());
    std::os::unix::fs::symlink(home.join("notes"), home.join("link")).unwrap();
    let p = Running::start(&mut program(&home, &["--port", "0", "--project", "notes"]));
    let protect =
        |all: &[&str]| p.save(&json!({ "seen": settings(&p)["seen"], "protect": all }).to_string());
    assert_eq!(protect(&["~/notes"]).0, 200);
    let before = files(&home);
    assert!(before[2].as_ref().unwrap().contains("claude-shell"));

    // The link leads to what is protected already, so there is nothing to do and nothing to take back.
    let (status, answer) = protect(&["~/link", "~/other"]);
    assert_eq!(status, 422, "{answer}");
    assert!(answer.contains("protected already"), "{answer}");
    // What only the library knows is told with its reason, before anything is written.
    let (status, answer) = protect(&["~/third", "~/other"]);
    assert_eq!(status, 422, "{answer}");
    assert!(answer.contains("CLAUDE_CODE_SHELL_PREFIX"), "{answer}");
    let entry = third.join(".claude/settings.local.json");
    assert!(!entry.exists());

    // A folder that cannot be written is only noticed in the middle: what was done before it is taken back.
    let full = home.join("full");
    fs::create_dir_all(full.join(".claude")).unwrap();
    git(&full, &["init", "-q", "-b", "main"]);
    let mode = |mode| fs::set_permissions(full.join(".claude"), fs::Permissions::from_mode(mode));
    mode(0o555).unwrap();
    let (status, answer) = protect(&["~/third", "~/full"]);
    mode(0o755).unwrap();
    assert_eq!(status, 500, "{answer}");
    assert!(answer.contains("~/full"), "{answer}");
    let left = fs::read_to_string(entry).unwrap();
    assert!(!left.contains("claude-shell"), "{left}");
    assert_eq!(files(&home), before);
    assert_eq!(
        fs::read_to_string(other.join(".claude/settings.local.json")).unwrap(),
        own.to_string()
    );
}

#[test]
fn only_a_project_s_main_checkout_can_be_protected() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let root = project(&home);
    git(&root, &["worktree", "add", "-q", "../tree"]);
    fs::create_dir(root.join("src")).unwrap();
    fs::create_dir(home.join("plain")).unwrap();
    // No folder above the test's may count as a project.
    write(&home.join("plain/.git"), "gitdir: /nowhere\n");
    let p = Running::start(&mut program(&home, &["--port", "0", "--project", "notes"]));
    let before = files(&home);
    for path in [
        "~/notes/src",
        "~/tree",
        "~/plain",
        "~/nothing",
        "~/notes/wave-factory.toml",
    ] {
        let body = json!({ "seen": settings(&p)["seen"], "protect": [path] });
        let (status, answer) = p.save(&body.to_string());
        assert_eq!(status, 422, "{path}: {answer}");
        assert!(answer.contains(path), "{answer}");
    }
    assert_eq!(files(&home), before);
}

/// The library's own words name the value that is wrong; the page shows them beside it.
#[test]
fn a_value_this_computer_cannot_have_is_told_at_its_key() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    project(&home);
    let p = Running::start(&mut program(&home, &["--port", "0", "--project", "notes"]));
    for (key, others) in [
        ("memory_gb", json!({ "slots": 1 })),
        ("reserve_gb", json!({ "slots": 1 })),
        ("slots", json!({ "reserve_gb": 0 })),
    ] {
        let mut machine = others;
        machine[key] = json!(9_999_999);
        let body = json!({ "seen": settings(&p)["seen"], "machine": machine });
        let (status, answer) = p.save(&body.to_string());
        assert_eq!(status, 422, "{answer}");
        let v: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(v["errors"][0]["key"], key, "{answer}");
    }
    assert!(files(&home)[0].is_none());
}

#[test]
fn a_file_that_cannot_be_written_is_known_before() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let file = project(&home).join("wave-factory.toml");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
    let p = Running::start(&mut program(&home, &["--port", "0", "--project", "notes"]));
    let v = settings(&p);
    assert_eq!(
        (&v["writable"], &v["why_not"]),
        (&json!(false), &json!("settings.file"))
    );
    let change = json!({ "seen": v["seen"], "machine": { "slots": 1 }, "project": { "jobs": 3 } });
    assert_eq!(p.save(&change.to_string()).0, 403);
    assert_eq!(files(&home), [None, Some(CONFIG.to_string()), None]);
}

#[test]
fn the_board_hears_of_the_real_computer() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    project(&home);
    let p = Running::start(&mut program(&home, &["--port", "0", "--project", "notes"]));
    p.live("this computer's memory", |said| {
        let of = said
            .split("\"machine\":{")
            .nth(1)
            .or(said.split("event: machine").nth(1));
        of.is_some_and(|m| {
            let total = m.split("\"total\":").nth(1);
            total.is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
        })
    });
}
