//! What git can make of a change: other settings of its user, odd names and times, and parts it cannot read.

use super::changes::*;
use super::{Disk, RUN, T0, git};
use crate::changes::Wave;
use crate::runs;
use crate::source::Files;
use serde_json::{Value, json};
use std::fs::{self, Permissions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::Stdio;

fn patches(v: &Value) -> Vec<&str> {
    let all = v["changes"].as_array().unwrap().iter();
    all.map(|c| c["patch"].as_str().unwrap()).collect()
}

#[test]
fn the_user_s_git_settings_change_no_answer_and_start_nothing() {
    let m = Made::new();
    m.write(&m.d.root(), "old.rs", &"a line of it\n".repeat(20));
    let base = commit(&m.d.root(), -900, "More", "");
    let m = Made { base, ..m };
    let pa = m.worktree("lane/PA-002-search", "main");
    git(&pa, &["mv", "old.rs", "new.rs"]);
    m.write(&pa, ":x.rs", "colon\n");
    m.write(&pa, "x.rs", "plain\n");
    commit(&pa, 100, "Rename it", "build PA");
    m.write(&pa, "src/a.rs", "one\nTWO\nthree\n");
    m.write(&pa, ":x.rs", "open\n");
    let mark = m.d.base().join("started");
    let script = m.d.base().join("script");
    let text = format!("#!/bin/sh\necho \"$@\" >> '{}'\n", mark.display());
    fs::write(&script, text).unwrap();
    fs::set_permissions(&script, Permissions::from_mode(0o755)).unwrap();
    let script = script.to_str().unwrap();
    for (key, value) in [
        ("diff.noprefix", "true"),
        ("diff.renames", "true"),
        ("diff.external", script),
        ("diff.own.textconv", script),
        ("core.fsmonitor", script),
    ] {
        git(&m.d.root(), &["config", key, value]);
    }
    m.write(&m.d.root(), ".git/info/attributes", "*.rs diff=own\n");
    let ctx = m.wave(&[at_work(1, "build PA")], true);
    // Setting it up may have started the script.
    let _ = fs::remove_file(&mark);

    let (list, a) = m.ask(&ctx, Some("src/a.rs"), None);
    let of = |path: &str| {
        let f = file(&list, path);
        (f["added"].clone(), f["removed"].clone())
    };
    assert_eq!(of("old.rs"), (json!(0), json!(20)), "the old name went");
    assert_eq!(of("new.rs"), (json!(20), json!(0)), "and a new one came");
    assert_eq!(file(&list, "src/a.rs")["open"], true);
    let open = patches(&a)[0];
    assert!(open.starts_with("diff --git a/src/a.rs b/src/a.rs\n"));
    assert!(open.contains("--- a/src/a.rs\n+++ b/src/a.rs\n") && open.contains("+TWO\n"));
    let (_, new) = m.ask(&ctx, Some("new.rs"), None);
    assert!(patches(&new)[0].contains("+++ b/new.rs\n"));
    let (_, colon) = m.ask(&ctx, Some(":x.rs"), None);
    let colon = patches(&colon);
    assert!(colon[1].ends_with("+open\n"), "{colon:?}");
    assert!(colon[0].ends_with("+colon\n"), "{colon:?}");
    let told = fs::read_to_string(&mark).unwrap_or_default();
    assert!(!mark.exists(), "a program of the settings ran: {told}");
}

/// The commits lie in a lane where no agent worked at that time: whom git does not name there, the desk made.
#[test]
fn the_agent_of_a_commit_is_read_from_its_last_paragraph() {
    let long = format!(
        "Long\n\n{}\nWave-Agent: build PA\n",
        "words and words\n".repeat(20_000)
    );
    let cases = [
        ("Read links\n\nWords.\n\nWave-Agent: build PA\n", "build PA"),
        (
            "Read links\n\nWave-Agent: fix IN post\nCo-Authored-By: Alice <alice@example.com>\n",
            "fix IN post",
        ),
        (
            "Read links\n\nCo-Authored-By: Alice <alice@example.com>\nwave-agent:  build PA ",
            "build PA",
        ),
        (
            "Two in one\n\nWave-Agent: build PA\nWave-Agent: fix PA\n",
            "fix PA",
        ),
        (
            "With a line of dashes\n\n---\n\nWave-Agent: build PA\n",
            "build PA",
        ),
        (
            "Cut off\n\nWave-Agent: build PA\n\nCo-Authored-By: Alice <alice@example.com>\n",
            "desk",
        ),
        ("Glued\nWave-Agent: build PA\n", "desk"),
        (
            "Prose\n\nThe line Wave-Agent: build PA is missing.\n",
            "desk",
        ),
        ("Merge wave 001\n\nWave: 001-parser\n", "desk"),
        ("Nobody\n\nWave-Agent:\n", "desk"),
        ("", "desk"),
        (&long, "build PA"),
    ];
    let m = Made::new();
    let root = m.d.root();
    // Git's own answer is the same whatever its user has set.
    git(&root, &["config", "trailer.separators", "#"]);
    let pa = m.worktree("lane/PA-002-search", "main");
    let said = m.d.base().join("message");
    for (n, (message, _)) in cases.iter().enumerate() {
        m.write(&pa, &format!("{n:02}"), "x\n");
        fs::write(&said, message).unwrap();
        git(&pa, &["add", "-A"]);
        let file = said.to_str().unwrap();
        let how = [
            "commit",
            "-q",
            "--allow-empty-message",
            "--cleanup=verbatim",
        ];
        git(&pa, &[&how[..], &["-F", file]].concat());
    }
    let ctx = m.wave(&[], false);
    let (_, v) = m.ask(&ctx, None, None);
    let changes = v["changes"].as_array().unwrap();
    assert_eq!(changes.len(), cases.len());
    for (n, (message, who)) in cases.iter().enumerate() {
        let path = format!("{n:02}");
        let c = changes.iter().find(|c| c["path"] == *path).unwrap();
        assert_eq!(c["who"], *who, "{:?}", &message[..message.len().min(80)]);
    }
}

#[test]
fn a_file_that_became_a_link_has_both_parts() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    fs::remove_file(pa.join("src/a.rs")).unwrap();
    std::os::unix::fs::symlink("b.rs", pa.join("src/a.rs")).unwrap();
    commit(&pa, 100, "Link it", "build PA");
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (list, v) = m.ask(&ctx, Some("src/a.rs"), None);
    let f = file(&list, "src/a.rs");
    assert_eq!((&f["added"], &f["removed"]), (&json!(1), &json!(3)));
    let patch = patches(&v)[0];
    assert!(patch.contains("deleted file mode 100644\n") && patch.contains("-three\n"));
    assert!(patch.contains("new file mode 120000\n") && patch.contains("+b.rs\n"));
}

#[test]
fn a_time_that_cannot_be_is_none() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    m.write(&pa, "src/a.rs", "x\n");
    commit(
        &pa,
        99_999_999_999_999_999 - T0 / 1000,
        "Far away",
        "build PA",
    );
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (_, v) = m.ask(&ctx, Some("src/a.rs"), None);
    let c = &v["changes"][0];
    assert_eq!(
        (&c["subject"], &c["time"]),
        (&json!("Far away"), &Value::Null)
    );
}

#[test]
fn a_run_that_nothing_names_the_start_of_begins_with_its_agents() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    m.write(&pa, "src/a.rs", "x\n");
    commit(&pa, 100, "Build it", "build PA");
    // Neither a record nor a launch nor a stored plan: only a label that names the wave.
    let mut one = worker(1, "build PA", 0, 150);
    one.lines[0]["message"]["content"] = json!(format!("You work in {}.", pa.display()));
    let two = worker(2, "branch int/002-search", 0, 5);
    let d: &Disk = &m.d;
    d.run(&d.root(), RUN, &[one, two]);
    let ctx = d.ctx();
    let rd = ctx.runs().remove(0);
    let src = Files { ctx: &ctx, rd: &rd };
    let found = runs::describe(&ctx.rules.red, &src, crate::live::now_ms());
    assert_eq!((found.run.start, &*found.plan.wave), (0, WAVE));
    let wave = Wave::read(&ctx.project, &src, &found);
    let list = serde_json::to_value(wave.files(&ctx.rules.red)).unwrap();
    assert_eq!(file(&list, "src/a.rs")["by"], json!(["a0000001"]));
}

#[test]
fn a_merge_that_git_cannot_read_leaves_a_list_that_is_not_whole() {
    let m = Made::new();
    let root = m.d.root();
    git(&root, &["checkout", "-q", "-b", "aside"]);
    m.write(&root, "aside.rs", "x\n");
    commit(&root, 50, "Aside", "");
    let tree = git(&root, &["rev-parse", "HEAD^{tree}"]);
    git(&root, &["checkout", "-q", "main"]);
    let int = m.worktree("int/002-search", "main");
    m.write(&int, "src/a.rs", "x\n");
    commit(&int, 100, "Join", "build IN");
    git(&int, &["merge", "-q", "--no-ff", "-m", "Merge it", "aside"]);
    let ctx = m.wave(&[worker(1, "build IN", 0, 150)], false);
    assert_eq!(m.ask(&ctx, None, None).0["cut"], false);
    let (folder, name) = tree.split_at(2);
    fs::remove_file(root.join(".git/objects").join(folder).join(name)).unwrap();
    let (list, v) = m.ask(&ctx, None, None);
    file(&list, "src/a.rs");
    assert_eq!((&list["cut"], &v["cut"]), (&json!(true), &json!(true)));
}

#[test]
fn a_list_that_stops_at_a_limit_says_so() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    for n in 0..501 {
        m.write(&pa, &format!("new/{n:03}"), "x\n");
    }
    let ctx = m.wave(&[at_work(1, "build PA")], true);
    let (list, v) = m.ask(&ctx, None, None);
    assert_eq!(list["files"].as_array().unwrap().len(), 500);
    assert_eq!(v["changes"].as_array().unwrap().len(), 500);
    assert_eq!((&list["cut"], &v["cut"]), (&json!(true), &json!(true)));
    fs::remove_dir_all(pa.join("new")).unwrap();
    assert_eq!(m.ask(&ctx, None, None).0["cut"], false);

    // The newest 500 commits, of one more.
    let mut stream = String::new();
    for n in 0..501 {
        let from = if n == 0 {
            format!("from {}\n", m.base)
        } else {
            String::new()
        };
        let t = T0 / 1000 + n;
        stream += &format!(
            "commit refs/heads/lane/HT-002-search\ncommitter a <a@example.org> {t} +0000\ndata 1\nx\n{from}\
             M 644 inline f{n:03}\ndata 1\nx\n\n"
        );
    }
    let mut import = wave_factory::git::command(&m.d.root())
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = import.stdin.take().unwrap();
    to.write_all(stream.as_bytes()).unwrap();
    drop(to);
    assert!(import.wait().unwrap().success());
    let (list, _) = m.ask(&ctx, None, None);
    let names = list["files"].as_array().unwrap();
    assert_eq!((names.len(), &list["cut"]), (500, &json!(true)));
    assert_eq!(names[0]["path"], "f001", "the oldest one is left out");
}

/// All answers share one place, so one that waited for a git that stands still would hold up the whole page.
#[test]
fn a_git_that_makes_a_worktree_holds_no_answer_up() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    m.write(&pa, "new.rs", "new\n");
    let ctx = m.wave(&[at_work(1, "build PA")], true);
    let s = super::server::of_ctx(&m.d, ctx);
    let changes = || s.json(&format!("/api/changes?run={RUN}"));
    assert_eq!(file(&changes(), "new.rs")["open"], true);

    let entry = m.d.root().join(".git/worktrees/half");
    let half = m.d.base().join("wt/half");
    m.write(&entry, "gitdir", &format!("{}/.git\n", half.display()));
    m.write(&entry, "HEAD", "ref: refs/heads/half\n");
    // Open as that git has it. Closed before the server ends, or a red test would wait with it for ever.
    let mut making = fs::File::create(entry.join("commondir")).unwrap();
    assert_eq!(changes()["files"], json!([]), "git cannot tell it now");
    assert_eq!(s.get("/api/runs").0, 200);
    making.write_all(b"../..\n").unwrap();
    drop(making);
    assert_eq!(file(&changes(), "new.rs")["open"], true);
}
