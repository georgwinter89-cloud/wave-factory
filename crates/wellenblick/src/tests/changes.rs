//! Who changed which file, from a real repository.

use super::{Agent, Disk, RUN, T0, agent, args, changed_at, git};
use crate::changes::Wave;
use crate::runs::{self, Ctx};
use crate::secrets::HIDDEN;
use crate::source::Files;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const WAVE: &str = "002-search";

/// Commits everything in `folder` at `t` seconds after `T0`; `by` is the agent the commit names.
pub fn commit(folder: &Path, t: i64, subject: &str, by: &str) -> String {
    let date = format!("@{} +0000", T0 / 1000 + t);
    git(folder, &["add", "-A"]);
    let trailer = if by.is_empty() {
        subject.to_string()
    } else {
        format!("{subject}\n\nWave-Agent: {by}")
    };
    at(
        folder,
        &date,
        &["commit", "-q", "--allow-empty", "-m", &trailer],
    );
    git(folder, &["rev-parse", "--short", "HEAD"])
}

/// Git with the time of the commit: `git` in the tests' own form has no place for it.
fn at(folder: &Path, date: &str, args: &[&str]) {
    let done = wave_factory::git::command(folder)
        .args([
            "-c",
            "user.name=alice",
            "-c",
            "user.email=alice@example.org",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .env("GIT_COMMITTER_DATE", date)
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&done.stderr)
    );
}

struct Made {
    d: Disk,
    base: String,
}

impl Made {
    /// The project with one commit, from which the wave starts.
    fn new() -> Made {
        let d = Disk::configured();
        d.write(&d.root().join("src/a.rs"), "one\ntwo\nthree\n");
        commit(&d.root(), -1000, "Start", "");
        let base = git(&d.root(), &["rev-parse", "HEAD"]);
        Made { d, base }
    }

    fn worktree(&self, branch: &str, from: &str) -> PathBuf {
        let path = self.d.base().join("wt").join(branch.replace('/', "-"));
        git(
            &self.d.root(),
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                path.to_str().unwrap(),
                from,
            ],
        );
        path
    }

    fn write(&self, folder: &Path, file: &str, text: &str) {
        self.d.write(&folder.join(file), text);
    }

    fn wave(&self, agents: &[Agent], live: bool) -> Ctx {
        let d = &self.d;
        let mut a = args("full", &d.root(), &[("PA", ""), ("HT", "PA")]);
        a["base"] = json!(self.base);
        d.launched(&d.root(), RUN, a);
        let dir = d.run(&d.root(), RUN, agents);
        if live {
            changed_at(&dir, crate::live::now_ms());
        } else {
            d.finished(&d.root(), RUN, 60);
        }
        d.ctx()
    }

    /// The answers for the list, and for a file or an agent.
    fn ask(&self, ctx: &Ctx, file: Option<&str>, id: Option<&str>) -> (Value, Value) {
        let rd = ctx.runs().remove(0);
        let src = Files { ctx, rd: &rd };
        let found = runs::describe(&ctx.rules.red, &src, crate::live::now_ms());
        let wave = Wave::read(
            &ctx.project,
            &src,
            &found.plan,
            &found.agents,
            found.run.live,
            T0,
        );
        let red = &ctx.rules.red;
        (
            serde_json::to_value(wave.files(red)).unwrap(),
            serde_json::to_value(wave.patches(red, &src, file, id)).unwrap(),
        )
    }
}

fn worker(n: usize, label: &str, from: i64, to: i64) -> Agent {
    agent(n, label, "", from, to)
}

fn at_work(n: usize, label: &str) -> Agent {
    Agent {
        answer: None,
        ..agent(n, label, "", 0, 60)
    }
}

fn file<'a>(list: &'a Value, path: &str) -> &'a Value {
    let files = list["files"].as_array().unwrap();
    files
        .iter()
        .find(|f| f["path"] == path)
        .unwrap_or_else(|| panic!("no {path} in {list}"))
}

#[test]
fn every_commit_has_its_files_and_who_made_it() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    m.write(&pa, "src/a.rs", "one\nTWO\nthree\n");
    m.write(&pa, "ein Name/größe.txt", "neu\n");
    let first = commit(&pa, 100, "Build it", "build PA");
    m.write(&pa, "src/a.rs", "one\nTWO\nTHREE\n");
    let second = commit(&pa, 200, "Mend it", "");
    m.write(&pa, "notes.md", "by hand\n");
    commit(&pa, 5000, "By hand", "");
    // Starts from the first lane's branch, whose commits stay with that lane.
    let ht = m.worktree("lane/HT-002-search", "lane/PA-002-search");
    m.write(&ht, "b.bin", "\0\u{1}");
    commit(&ht, 300, "Add a picture", "somebody new");
    let ctx = m.wave(
        &[
            worker(1, "build PA", 0, 150),
            worker(2, "fix PA", 160, 400),
            worker(3, "check PA safety", 0, 5000),
            worker(4, "build HT", 280, 290),
        ],
        false,
    );
    let (list, one) = m.ask(&ctx, Some("src/a.rs"), None);
    assert_eq!(list["cut"], false);
    assert_eq!(
        file(&list, "src/a.rs"),
        &json!({ "path": "src/a.rs", "added": 2, "removed": 2, "by": ["a0000001", "a0000002"], "open": false })
    );
    assert_eq!(file(&list, "ein Name/größe.txt")["by"], json!(["a0000001"]));
    assert_eq!(file(&list, "notes.md")["by"], json!([]));
    assert_eq!(file(&list, "b.bin")["added"], Value::Null);
    assert_eq!(list["files"].as_array().unwrap().len(), 4);
    let c = one["changes"].as_array().unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!(
        (
            &c[0]["agent"],
            &c[0]["who"],
            &c[0]["commit"],
            &c[0]["subject"]
        ),
        (
            &json!("a0000001"),
            &json!("build PA"),
            &json!(first),
            &json!("Build it")
        )
    );
    assert_eq!(
        (&c[1]["commit"], &c[1]["who"]),
        (&json!(second), &json!("fix PA"))
    );
    assert_eq!(c[0]["time"], T0 + 100_000);
    let patch = c[0]["patch"].as_str().unwrap();
    assert!(
        patch.starts_with("diff --git a/src/a.rs b/src/a.rs\n"),
        "{patch}"
    );
    assert!(
        patch.ends_with("@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n"),
        "{patch}"
    );
    // One agent's, and one agent's of one file.
    let paths = |v: &Value| -> Vec<String> {
        let all = v["changes"].as_array().unwrap().iter();
        all.map(|c| c["path"].as_str().unwrap().to_string())
            .collect()
    };
    let (_, hers) = m.ask(&ctx, None, Some("a0000001"));
    assert_eq!(paths(&hers), ["ein Name/größe.txt", "src/a.rs"]);
    let (_, none) = m.ask(&ctx, Some("notes.md"), Some("a0000001"));
    assert!(paths(&none).is_empty());
    let (_, spaced) = m.ask(&ctx, Some("ein Name/größe.txt"), None);
    assert!(
        spaced["changes"][0]["patch"]
            .as_str()
            .unwrap()
            .contains("+neu\n")
    );
    // By hand, by an agent nobody knows, and a file without lines.
    let (_, hand) = m.ask(&ctx, Some("notes.md"), None);
    assert_eq!(
        (&hand["changes"][0]["agent"], &hand["changes"][0]["who"]),
        (&Value::Null, &json!("desk"))
    );
    let (_, bin) = m.ask(&ctx, Some("b.bin"), None);
    assert_eq!(
        (&bin["changes"][0]["who"], &bin["changes"][0]["patch"]),
        (&json!("somebody new"), &Value::Null)
    );
}

#[test]
fn a_path_from_the_page_is_only_compared() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    m.write(&pa, "src/a.rs", "x\n");
    commit(&pa, 100, "Build it", "");
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    m.write(&m.d.base(), "outside", "nobody may see this");
    let outside = m.d.base().join("outside");
    for path in [
        "../outside",
        "../../outside",
        outside.to_str().unwrap(),
        "/etc/passwd",
        "src",
        ".",
        "",
        "*",
        ":(top)src/a.rs",
        "src/../src/a.rs",
        "--output=x",
        "a\0b",
    ] {
        let (_, v) = m.ask(&ctx, Some(path), None);
        assert_eq!(v["changes"], json!([]), "{path}");
    }
    let (_, v) = m.ask(&ctx, None, Some("../../x"));
    assert_eq!(v["changes"], json!([]));
}

#[test]
fn a_merge_shows_only_what_it_changed_itself() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    m.write(&pa, "src/a.rs", "one\nTWO\nthree\n");
    commit(&pa, 100, "Build it", "build PA");
    let ht = m.worktree("lane/HT-002-search", "main");
    m.write(&ht, "src/a.rs", "one\n2\nthree\n");
    commit(&ht, 110, "Build that", "build HT");
    let int = m.worktree("int/002-search", "main");
    let merge = |t: i64, from: &str| {
        let date = format!("@{} +0000", T0 / 1000 + t);
        at(
            &int,
            &date,
            &["merge", "-q", "--no-ff", "-m", "Merge a lane", from],
        );
    };
    merge(500, "lane/PA-002-search");
    // The second one needs a hand.
    let done = wave_factory::git::command(&int)
        .args([
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@example.org",
            "merge",
            "-q",
            "lane/HT-002-search",
        ])
        .output()
        .unwrap();
    assert!(
        !done.status.success(),
        "the two lanes changed the same line"
    );
    m.write(&int, "src/a.rs", "one\n2 and TWO\nthree\n");
    let by_hand = commit(&int, 510, "Merge the other", "build IN");
    let ctx = m.wave(
        &[
            worker(1, "build PA", 0, 105),
            worker(2, "build HT", 0, 115),
            worker(3, "build IN", 400, 600),
        ],
        false,
    );
    let (list, v) = m.ask(&ctx, Some("src/a.rs"), None);
    assert_eq!(
        file(&list, "src/a.rs")["by"],
        json!(["a0000001", "a0000002", "a0000003"])
    );
    let all = v["changes"].as_array().unwrap();
    let hashes: Vec<&Value> = all.iter().map(|c| &c["commit"]).collect();
    assert_eq!(
        hashes.len(),
        3,
        "the clean merge changed nothing itself: {hashes:?}"
    );
    assert_eq!(all[2]["commit"], json!(by_hand));
    let patch = all[2]["patch"].as_str().unwrap();
    assert!(
        patch.contains("+2 and TWO\n") && patch.contains("-<<<<<<<"),
        "{patch}"
    );
}

#[test]
fn what_is_not_committed_yet_shows_while_the_writer_works() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    m.write(&pa, "src/a.rs", "one\nTWO\nthree\n");
    commit(&pa, 100, "Build it", "build PA");
    m.write(&pa, "src/a.rs", "one\nTWO\nthree\nfour\n");
    m.write(&pa, "new.rs", "fn new() {}\nfn more() {}");
    m.write(&pa, ".gitignore", "target\n");
    m.write(&pa, "target/big", "ignored");
    m.write(&pa, "secrets/.env", "A=b\n");
    m.write(&pa, "bin", "\0");
    std::os::unix::fs::symlink("/etc/passwd", pa.join("link")).unwrap();
    let ctx = m.wave(&[at_work(1, "build PA")], true);
    let (list, v) = m.ask(&ctx, None, Some("a0000001"));
    let open: Vec<&str> = list["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["open"] == true)
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        open,
        [
            ".gitignore",
            "bin",
            "link",
            "new.rs",
            "secrets/.env",
            "src/a.rs"
        ]
    );
    assert_eq!(
        (
            &file(&list, "src/a.rs")["added"],
            &file(&list, "new.rs")["added"]
        ),
        (&json!(2), &json!(2))
    );
    let of = |path: &str| {
        let mut all = v["changes"].as_array().unwrap().iter();
        all.rfind(|c| c["path"] == path).unwrap().clone()
    };
    let a = of("src/a.rs");
    assert_eq!(
        (&a["commit"], &a["who"]),
        (&Value::Null, &json!("build PA"))
    );
    assert!(a["time"].as_i64().unwrap() > T0);
    assert!(a["patch"].as_str().unwrap().ends_with("+four\n"));
    assert!(
        of("new.rs")["patch"].as_str().unwrap().ends_with(
            "@@ -0,0 +1,2 @@\n+fn new() {}\n+fn more() {}\n\\ No newline at end of file\n"
        )
    );
    for path in ["bin", "link", "secrets/.env"] {
        assert_eq!(of(path)["patch"], Value::Null, "{path}");
    }
    // Once the agent has answered, the folder is nobody's.
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], true);
    let (list, _) = m.ask(&ctx, None, None);
    assert_eq!(list["files"].as_array().unwrap().len(), 1);
}

#[test]
fn a_secret_in_a_patch_is_hidden_and_a_long_one_is_cut() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    let token = ["ghp", "_", "A1b2C3d4E5f6G7h8I9j0K1l2"].concat();
    m.write(
        &pa,
        "src/a.rs",
        &format!("let x = \"{token}\";\n// internal-42\n"),
    );
    m.write(&pa, "long.txt", &"a line of words\n".repeat(20_000));
    m.write(&pa, "internal-7.txt", "x\n");
    commit(&pa, 100, &format!("Use {token}"), &format!("build {token}"));
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (list, v) = m.ask(&ctx, None, None);
    let all = format!("{list}{v}");
    assert!(
        !all.contains(&token) && !all.contains("internal-"),
        "{}",
        &all[..2000]
    );
    let (_, a) = m.ask(&ctx, Some("src/a.rs"), None);
    let patch = a["changes"][0]["patch"].as_str().unwrap();
    assert!(patch.contains(&format!("+// {HIDDEN}\n")), "{patch}");
    let (_, l) = m.ask(&ctx, Some("long.txt"), None);
    let long = &l["changes"][0];
    assert_eq!(long["cut"], true);
    let text = long["patch"].as_str().unwrap();
    assert!(text.len() <= 200 << 10 && text.ends_with("+a line of words\n"));
    // A hidden name is found by the name the page has.
    let (_, h) = m.ask(&ctx, Some(&format!("{HIDDEN}.txt")), None);
    assert_eq!(h["changes"].as_array().unwrap().len(), 1);
}

#[test]
fn all_patches_together_have_a_limit() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    for n in 0..14 {
        m.write(
            &pa,
            &format!("f{n:02}.txt"),
            &"a line of words\n".repeat(20_000),
        );
    }
    commit(&pa, 100, "Much", "");
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (list, v) = m.ask(&ctx, None, None);
    assert_eq!(
        (list["files"].as_array().unwrap().len(), &list["cut"]),
        (14, &json!(false))
    );
    assert_eq!(v["cut"], true);
    let size: usize = v["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["patch"].as_str().unwrap().len())
        .sum();
    assert!(size > 2 << 20 && size < (2 << 20) + (200 << 10), "{size}");
}

#[test]
fn a_wave_without_a_base_or_a_repository_does_no_harm() {
    let mut m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    m.write(&pa, "src/a.rs", "x\n");
    commit(&pa, 100, "Build it", "");
    m.base = "f".repeat(40);
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (list, _) = m.ask(&ctx, None, None);
    assert_eq!(
        list["files"].as_array().unwrap().len(),
        1,
        "the time bounds the log: {list}"
    );
    fs::remove_dir_all(m.d.root().join(".git")).unwrap();
    m.d.write(&m.d.root().join(".git"), "gitdir: /nowhere\n");
    let (list, _) = m.ask(&ctx, None, None);
    assert_eq!(list, json!({ "files": [], "cut": false }));
}

#[test]
fn a_project_inside_the_checkout_has_its_own_paths() {
    let d = Disk::new();
    let inner = d.root().join("tools/notes");
    d.write(&inner.join(wave_factory::config::FILE), super::CONFIG);
    commit(&d.root(), -1000, "Start", "");
    let base = git(&d.root(), &["rev-parse", "HEAD"]);
    git(
        &d.root(),
        &["checkout", "-q", "-b", &format!("lane/PA-{WAVE}")],
    );
    d.write(&inner.join("SPEC.md"), "own\n");
    d.write(&d.root().join("README.md"), "all\n");
    commit(&d.root(), 100, "Write", "");
    let mut a = args("small", &inner, &[("PA", "")]);
    a["base"] = json!(base);
    d.launched(&inner, RUN, a);
    d.run(&inner, RUN, &[worker(1, "build PA", 0, 150)]);
    d.finished(&inner, RUN, 60);
    let p = crate::project::Project::find(&inner, &d.base().join("state")).unwrap();
    let (rules, _) = crate::setup(&p, &d.base());
    let computer = std::sync::Arc::new(crate::demo::Invented::new(&p.root, super::CONFIG));
    let ctx = Ctx::new(p, rules, d.claude(), d.base(), computer);
    let m = Made { d, base };
    let (list, _) = m.ask(&ctx, None, None);
    file(&list, "SPEC.md");
    file(&list, "../../README.md");
    let (_, v) = m.ask(&ctx, Some("../../README.md"), None);
    assert!(v["changes"][0]["patch"].as_str().unwrap().contains("+all"));
}
