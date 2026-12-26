//! When `resume` leaves a wave as it is.

use crate::harness::{spawn, wait_for, write};
use crate::stopped::{RUN, Stopped, WAVE, a_finding, answered, built, started};
use serde_json::json;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};

/// Writes the task of an agent as the workflow begins it, for the project at `root`.
fn told(s: &Stopped, root: &Path) {
    let task = format!(
        "You are the builder in wave {WAVE} of the Rust project parser, repository {} (the desk's checkout",
        root.display()
    );
    let told = json!({ "type": "user", "message": { "role": "user", "content": task } });
    write(&s.run_dir(RUN).join("agent-a2.jsonl"), &format!("{told}\n"));
    s.age(RUN, 60);
}

#[test]
fn a_run_without_its_script_is_not_taken_for_a_whole_one() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "scriptPath": s.script() }));
    s.journal(RUN, &[started("a2", "fix PA")]);
    told(&s, &s.w.root);
    s.resume(1, &["cannot be read any more", "--run"]);
    // Without a script, the words of the task and the stored plan are enough.
    s.launched(RUN, json!({ "name": "wave" }));
    s.resume(
        0,
        &["0 answers taken over: none", "fix PA (it was cut off)"],
    );
    assert_eq!(s.written()["goal"], s.args["goal"]);
}

#[test]
fn a_run_that_may_still_be_at_work_is_left_alone() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA")]);
    s.age(RUN, 3);
    let lane = s.w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "// half\n");
    s.resume(1, &["still changes", "try again in 7 minutes"]);
    assert_ne!(
        s.w.git(&lane, &["status", "--porcelain"]),
        "",
        "nothing was committed"
    );
    assert!(!s.script().exists());
    // Once its record is written, it has ended, however short ago.
    s.record(RUN, json!({ "status": "killed", "args": s.args }));

    s.resume(0, &["committed what build PA left"]);
}

/// A program of this name that the kernel shows the environment of, which it does not for Apple's own.
#[cfg(target_os = "macos")]
fn compiled(scratch: &Path, name: &str, source: &str) -> std::path::PathBuf {
    let file = scratch.join(format!("{name}.rs"));
    write(&file, source);
    let program = scratch.join(name);
    let made = Command::new("rustc")
        .args(["--edition", "2024", "-o"])
        .args([&program, &file])
        .status()
        .unwrap();
    assert!(made.success());
    program
}

#[cfg(target_os = "macos")]
fn sleeper(scratch: &Path) -> std::path::PathBuf {
    let source = "fn main() { std::thread::sleep(std::time::Duration::from_secs(60)); }";
    compiled(scratch, "sleep", source)
}

#[cfg(target_os = "linux")]
fn sleeper(_scratch: &Path) -> std::path::PathBuf {
    "sleep".into()
}

/// A command that runs in this folder, as the agent of this label or as nobody's. It heads a group of its own.
fn sleeping(program: &Path, folder: &Path, agent: Option<&str>) -> Child {
    let mut sleep = Command::new(program);
    sleep.arg("60").current_dir(folder).process_group(0);
    sleep.env_remove("WAVE_FACTORY_AGENT");
    if let Some(label) = agent {
        sleep.env("WAVE_FACTORY_AGENT", label);
    }
    let sleep = spawn(&mut sleep);
    wait_for("the command", || {
        let said = Command::new("ps")
            .args(["-o", "comm=", "-p", &sleep.id().to_string()])
            .output()
            .ok()?;
        let said = String::from_utf8_lossy(&said.stdout);
        (said.trim().rsplit('/').next() == Some("sleep")).then_some(())
    });
    sleep
}

#[test]
fn commands_that_outlive_their_agent_are_named_with_their_group() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA")]);
    let lane = s.w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "// half\n");
    let program = sleeper(s.w.dir.path());
    let mut agents = sleeping(&program, &lane.join("src"), Some("build PA"));
    // The owner's own editor is no agent's.
    let mut owners = sleeping(&program, &lane, None);
    let refused = |s: &Stopped| {
        let group = format!("group {}: sleep of build PA", agents.id());
        s.resume(
            1,
            &[
                "still run in the wave's worktrees",
                &group,
                "kill -- -<group>",
            ],
        )
    };
    let said = refused(&s);
    assert!(!said.contains(&owners.id().to_string()), "{said}");

    // The kernel names a process's folder without links, and the worktrees may lie behind one.
    let (link, real) = (
        s.w.root.parent().unwrap().join("parser-wt"),
        s.w.dir.path().join("elsewhere"),
    );
    std::fs::rename(&link, &real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    refused(&s);

    agents.kill().unwrap();
    agents.wait().unwrap();
    s.resume(0, &["committed what build PA left"]);
    owners.kill().unwrap();
    owners.wait().unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn a_command_of_apple_whose_environment_is_hidden_has_the_label_of_its_parent() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA")]);
    let lane = s.w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "// half\n");
    let source =
        "fn main() { std::process::Command::new(\"sleep\").arg(\"60\").status().unwrap(); }";
    let parent = compiled(s.w.dir.path(), "wrapper", source);
    let mut wrapper = Command::new(parent);
    wrapper.current_dir(&lane).process_group(0);
    wrapper.env("WAVE_FACTORY_AGENT", "build PA");
    let mut wrapper = spawn(&mut wrapper);
    let group = format!("group {}:", wrapper.id());
    let claude = s.claude().display().to_string();
    wait_for("the sleeping child", || {
        let said = s.w.run(&s.args(&claude, &[]));
        let said = format!("{}{}", said.out, said.err);
        (said.contains(&group) && said.contains("sleep of build PA")).then_some(())
    });
    wrapper.kill().unwrap();
    wrapper.wait().unwrap();
}

#[test]
fn what_cannot_be_read_is_said_and_not_taken_for_nothing() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA"), answered("a1", built())]);
    let record = s.sessions().join(format!("s1/workflows/{RUN}.json"));
    write(&record, "{ \"status\": \"compl");
    s.resume(1, &["cannot be read", record.to_str().unwrap(), "EOF"]);
    // Nor does it prove that the run has ended.
    s.age(RUN, 3);
    s.resume(1, &["still changes"]);
    s.age(RUN, 60);
    std::fs::remove_file(record).unwrap();
    let journal = s.run_dir(RUN).join("journal.jsonl");
    // Not by its mode, which root would read past.
    std::fs::remove_file(&journal).unwrap();
    std::fs::create_dir(&journal).unwrap();
    s.age(RUN, 60);
    s.resume(2, &["cannot read", journal.to_str().unwrap()]);
    assert!(!s.script().exists());
}

#[test]
fn a_run_that_came_to_its_end_has_nothing_to_take_up() {
    let s = Stopped::small();
    let lines = [
        started("a1", "build PA"),
        answered("a1", built()),
        started("a2", "check PA all"),
        answered("a2", a_finding()),
        started("a3", "fix PA"),
        json!({ "type": "failed", "agentId": "a3" }),
    ];
    s.journal(RUN, &lines);
    let record =
        |done: bool| json!({ "status": "completed", "args": s.args, "result": { "done": done } });
    s.record(RUN, record(true));
    s.resume(1, &["came to its end", &format!("{RUN}.json")]);
    // A fixer was lost at the very end: that is worth another run.
    s.record(RUN, record(false));
    s.resume(0, &["fix PA (it gave no answer)"]);
    assert_eq!(s.starts(), ["fix PA"]);
    s.journal(RUN, &lines[..4]);
    s.resume(1, &["came to its end"]);
}

#[test]
fn what_nobody_understands_ends_with_a_plain_message() {
    let s = Stopped::small();
    let plan = s.w.state().join(format!("results/{WAVE}/wave.json"));
    s.resume(
        1,
        &[
            "no run of the wave",
            "was found in",
            "--claude-dir",
            "stored arguments",
            plan.to_str().unwrap(),
        ],
    );
    let claude = s.claude().display().to_string();
    s.w.run(&["resume", "parsre", "--claude-dir", &claude])
        .expect(
            1,
            &["no plan of a wave parsre", "Planned waves: 001-parser"],
        );
    s.journal(
        RUN,
        &[json!({ "type": "launched" }), json!([1, 2]), json!("?")],
    );
    s.resume(1, &["no run of the wave"]);
    // A run of another wave, and one of another project.
    s.journal(RUN, &[started("a1", "build PA")]);
    let mut other = s.args.clone();
    other["wave"] = "000-lexer".into();
    s.launched(RUN, json!({ "args": other }));
    s.resume(1, &["no run of the wave"]);
    s.resume_with(&["--run", RUN], 2, &["is no run of the wave"]);
    let mut other = s.args.clone();
    other["project"]["root"] = "/home/alice/other".into();
    s.launched(RUN, json!({ "args": other }));
    s.resume(1, &["no run of the wave"]);
    // One of another project with a wave of the same name, whose arguments nobody knows.
    s.launched(RUN, json!({ "name": "wave" }));
    told(&s, Path::new("/home/alice/other"));
    s.resume(1, &["no run of the wave"]);

    s.resume_with(&["--run", "../x"], 2, &["--run wants"]);
    s.w.run(&["resume", WAVE, "--claude-dir", "/nowhere"])
        .expect(2, &["is no folder"]);
    s.w.run(&["resume", "Parser"]).expect(2, &["Parser"]);
}

#[test]
fn it_is_the_desk_s_alone_and_only_before_the_merge() {
    let s = Stopped::small();
    s.w.run_as_agent(&s.w.root, &["resume", WAVE])
        .expect(1, &["the desk's alone"]);
    let lane = s.w.worktree(WAVE, "PA");
    s.w.run_in(&lane, &["resume", WAVE])
        .expect(1, &["the desk's alone"]);
    s.w.git(
        &s.w.root,
        &[
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "Merge",
            "-m",
            &format!("Wave: {WAVE}"),
        ],
    );
    s.resume(1, &["merged already"]);
}
