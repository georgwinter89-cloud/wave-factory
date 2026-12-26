//! The switches on real files: the project's notes in its main checkout.

use crate::harness::{Running, git, program, write};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const FILES: [(&str, &str); 5] = [
    (
        "wave-factory.toml",
        "[project]\nname = \"notes\"\n[areas.core]\npaths = [\"src/\", \"css/\"]\n",
    ),
    (
        "factory/SPEC.md",
        "# Notes\n\n## Goal\n- S1 [open] It has a search.\n- S2 [open] Which color?\n",
    ),
    (
        "factory/OPEN.md",
        "# Open\n\n## For the next wave\n- Titles get lost.\n\n## Later\n- A dark page.\n\n## Proposed build rules\n- **Search first.** *Why: it saves time.*\n",
    ),
    (
        "factory/BUILD-RULES.md",
        "# Rules\n\n1. **Test it.** *Why: nobody else does.*\n",
    ),
    (
        "factory/waves/001-search.json",
        r#"{ "wave": "001-search", "goal": "g", "base": "main", "size": "lean", "lanes": [
  { "id": "SE", "title": "Search", "areas": ["core"], "owned": ["src/"], "text": "x", "spec": ["S1"] },
  { "id": "CO", "title": "Colors", "areas": ["core"], "owned": ["css/"], "text": "x" }
] }
"#,
    ),
];

struct Project {
    root: PathBuf,
    p: Running,
    // Dropped last, so that the program is gone before its files are.
    _home: tempfile::TempDir,
}

impl Project {
    fn new(start: impl Fn(&Path) -> Running) -> Project {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let root = home.join("notes");
        for (file, text) in FILES {
            write(&root.join(file), text);
        }
        git(&root, &["init", "-q", "-b", "main"]);
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "Start"]);
        let p = start(&home);
        Project {
            root,
            p,
            _home: dir,
        }
    }

    fn usual() -> Project {
        Project::new(|home| {
            Running::start(&mut program(home, &["--port", "0", "--project", "notes"]))
        })
    }

    fn click(&self, change: &Value) -> (u16, Value) {
        let body = json!({ "change": change }).to_string();
        let (status, answer) = self.p.post("/api/notes", &body);
        (status, serde_json::from_str(&answer).unwrap())
    }

    /// Every file of the checkout, git's own ones aside.
    fn files(&self) -> BTreeMap<PathBuf, String> {
        let (mut all, mut folders) = (BTreeMap::new(), vec![self.root.clone()]);
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.ends_with(".git") {
                } else if path.is_dir() {
                    folders.push(path);
                } else {
                    let text = fs::read_to_string(&path).unwrap();
                    all.insert(path.strip_prefix(&self.root).unwrap().into(), text);
                }
            }
        }
        all
    }
}

fn notes(p: &Running) -> Value {
    let answer = p.get("/api/notes");
    serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap()
}

/// One click of each kind that needs no other, and the files it changes.
fn clicks(v: &Value) -> Vec<(Value, &'static str)> {
    let mark = |v: &Value| v["mark"].clone();
    let (points, groups) = (&v["spec"]["points"], &v["open"]["groups"]);
    let wave = |mut change: Value| {
        change["wave"] = json!("001-search");
        change["mark"] = mark(&v["wave"]);
        change
    };
    let waves = "factory/waves/001-search.json";
    vec![
        (
            json!({ "do": "spec", "mark": mark(&points[0]), "fixed": true, "answer": null }),
            "factory/SPEC.md",
        ),
        (
            json!({ "do": "spec", "mark": mark(&points[1]), "fixed": true, "answer": "blue" }),
            "factory/SPEC.md",
        ),
        (
            json!({ "do": "point", "mark": mark(&groups[1]["points"][0]), "to": "next" }),
            "factory/OPEN.md",
        ),
        (
            json!({ "do": "rule", "mark": mark(&groups[2]["points"][0]), "holds": true }),
            "factory/BUILD-RULES.md factory/OPEN.md",
        ),
        (
            json!({ "do": "rule", "mark": mark(&v["rules"]["rules"][0]), "holds": false }),
            "factory/BUILD-RULES.md factory/OPEN.md",
        ),
        (
            wave(json!({ "do": "lane", "id": "CO", "in": false })),
            waves,
        ),
        (wave(json!({ "do": "size", "size": "full" })), waves),
        (
            json!({ "do": "take", "file": "spec", "mark": mark(&points[1]), "lose": false, "program": null }),
            "factory/SPEC.md",
        ),
        (
            json!({ "do": "take", "file": "open", "mark": mark(&groups[0]["points"][0]), "lose": false, "program": null }),
            "factory/OPEN.md",
        ),
    ]
}

#[test]
fn a_click_changes_its_file_and_no_other_one() {
    let project = Project::usual();
    let v = notes(&project.p);
    assert_eq!(
        (&v["writable"], &v["wrong"], &v["wave"]["blocked_by"]),
        (&json!(true), &json!([]), &json!(["S1"]))
    );
    assert_eq!(v["wave"]["problems"], json!([]));
    for (change, files) in clicks(&v) {
        let mut before = project.files();
        let (status, now) = project.click(&change);
        assert_eq!(status, 200, "{change}: {now}");
        let after = project.files();
        let changed = after
            .iter()
            .filter(|(path, text)| before.get(*path) != Some(text));
        let changed: Vec<&str> = changed.map(|(path, _)| path.to_str().unwrap()).collect();
        assert_eq!(
            (changed, after.len()),
            (files.split(' ').collect(), before.len()),
            "{change}"
        );
        let undo = &now["changes"][0]["undo"];
        assert_eq!(project.click(undo).1["changes"], json!([]), "{change}");
        if change["do"] == "rule" && change["holds"] == true {
            // It keeps the number that it had for a moment.
            *before.get_mut(Path::new("factory/OPEN.md")).unwrap() += "  Was: rule 2\n";
        }
        assert_eq!(project.files(), before, "{change}");
    }
}

/// Two windows that click on the same bin: one of them hears that the point is gone, and it is gone once.
#[test]
fn of_two_clicks_at_the_same_moment_one_takes_the_point_out() {
    let project = Project::usual();
    let v = notes(&project.p);
    let mark = |n: usize| v["spec"]["points"][n]["mark"].clone();
    let take = |n: usize| json!({ "do": "take", "file": "spec", "mark": mark(n), "lose": false, "program": null });
    let both = |changes: [Value; 2]| {
        let project = &project;
        std::thread::scope(|s| {
            let sent = changes.map(|change| s.spawn(move || project.click(&change).0));
            let mut statuses = sent.map(|thread| thread.join().unwrap());
            statuses.sort();
            statuses
        })
    };
    assert_eq!(both([take(0), take(0)]), [200, 409]);
    let v = notes(&project.p);
    assert_eq!(v["spec"]["gone"].as_array().unwrap().len(), 1);
    let before = project.files();
    assert!(before[Path::new("factory/SPEC.md")].contains("\n\nGone: S1\n\n"));
    // Two neighbours: both count.
    let undo = &v["changes"][0]["undo"];
    assert_eq!(both([undo.clone(), take(1)]), [200, 200]);
    let gone = notes(&project.p)["spec"]["gone"].clone();
    assert_eq!((&gone[0]["id"], &gone[1]), (&json!("S2"), &json!(null)));
}

#[test]
fn a_wave_that_has_started_meanwhile_is_left_alone() {
    let project = Project::usual();
    let v = notes(&project.p);
    git(&project.root, &["branch", "lane/SE-001-search"]);
    let before = project.files();
    for (change, _) in clicks(&v)
        .into_iter()
        .filter(|(c, _)| c["wave"].is_string())
    {
        let (status, answer) = project.click(&change);
        assert_eq!(status, 409, "{answer}");
    }
    // Nor does a point go that it builds, also from a page that was read before.
    let point = &v["spec"]["points"][0];
    let take = json!({ "do": "take", "file": "spec", "mark": point["mark"], "lose": false, "program": null });
    let (status, answer) = project.click(&take);
    assert_eq!((point["bin"].as_str(), status), (Some("free"), 422));
    let why = answer["errors"][0]["text"].as_str().unwrap();
    assert!(why.contains("wave 001-search builds this point"), "{why}");
    assert_eq!(project.files(), before);
    let v = notes(&project.p);
    assert_eq!(v["spec"]["points"][0]["bin"], "building");
    assert_eq!(
        v["building"],
        json!({ "wave": "001-search", "file": "factory/waves/001-search.json", "goal": "g", "size": "lean",
            "points": ["S1"], "lanes": [
                { "id": "SE", "title": "Search", "after": null, "in": true, "spec": ["S1"], "text": "x" },
                { "id": "CO", "title": "Colors", "after": null, "in": true, "spec": [], "text": "x" },
            ] })
    );
    assert_eq!(v["wave"], json!(null));
}

/// A wave runs, and its settings cannot be read: it could build any of the points.
#[test]
fn no_point_goes_while_nobody_can_tell_which_waves_have_begun() {
    let project = Project::usual();
    let v = notes(&project.p);
    git(&project.root, &["branch", "lane/SE-001-search"]);
    write(&project.root.join("wave-factory.toml"), "[broken");
    let before = project.files();
    for point in v["spec"]["points"].as_array().unwrap() {
        let take = json!({ "do": "take", "file": "spec", "mark": point["mark"], "lose": true, "program": null });
        let (status, answer) = project.click(&take);
        let why = answer["errors"][0]["text"].as_str().unwrap();
        assert!(
            status == 422 && why.contains("have come is not known"),
            "{status} {why}"
        );
    }
    assert_eq!(project.files(), before);
}

/// It may hold the open point by which the program loses what comes back.
#[test]
fn a_point_does_not_come_back_past_open_points_that_cannot_be_read() {
    let project = Project::usual();
    let [spec, open] = ["factory/SPEC.md", "factory/OPEN.md"].map(|file| project.root.join(file));
    let text = FILES[1].1.replace("S1 [open]", "S1 [open, built]");
    write(&spec, &text);
    git(&project.root, &["commit", "-q", "-a", "-m", "Built"]);
    let mark = &notes(&project.p)["spec"]["points"][0]["mark"];
    let take =
        json!({ "do": "take", "file": "spec", "mark": mark, "lose": false, "program": true });
    let (status, v) = project.click(&take);
    assert_eq!(status, 200, "{v}");
    let undo = &v["changes"][0]["undo"];
    let whole = fs::read(&open).unwrap();
    fs::write(&open, [&whole[..], b"\xff"].concat()).unwrap();
    let before = fs::read(&spec).unwrap();
    let (status, answer) = project.click(undo);
    let why = answer["errors"][0]["text"].as_str().unwrap();
    assert!(
        status == 422 && why.contains("shall lose S1: factory/OPEN.md: "),
        "{status} {why}"
    );
    assert_eq!(fs::read(&spec).unwrap(), before);
    fs::write(&open, whole).unwrap();
    assert_eq!(project.click(undo).0, 200);
    assert_eq!(fs::read_to_string(&spec).unwrap(), text);
    assert_eq!(fs::read_to_string(&open).unwrap(), FILES[2].1);
}

#[test]
fn an_agent_s_page_switches_nothing() {
    let project = Project::new(|home| {
        let mut command = program(home, &["--port", "0", "--project", "notes"]);
        Running::start(command.env("WAVE_FACTORY_AGENT", "build PA"))
    });
    let before = project.files();
    let v = notes(&project.p);
    assert_eq!(
        (&v["writable"], &v["why_not"]),
        (&json!(false), &json!("settings.agent"))
    );
    for (change, _) in clicks(&v) {
        assert_eq!(project.click(&change).0, 403, "{change}");
    }
    assert_eq!(project.files(), before);
}

#[test]
fn a_file_that_cannot_be_written_locks_the_switches() {
    let project = Project::usual();
    let before = project.files();
    let file = project.root.join("factory/BUILD-RULES.md");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
    let v = notes(&project.p);
    assert_eq!(
        (&v["writable"], &v["why_not"]),
        (&json!(false), &json!("settings.file"))
    );
    for (change, _) in clicks(&v) {
        assert_eq!(project.click(&change).0, 403, "{change}");
    }
    assert_eq!(project.files(), before);
}

/// Neither a run nor any of the files is needed, and nothing is made.
#[test]
fn a_folder_without_anything_has_no_notes() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let folder = home.join("plain");
    fs::create_dir(&folder).unwrap();
    // No folder above the test's may count as a project.
    write(&folder.join(".git"), "gitdir: /nowhere\n");
    let p = Running::start(&mut program(&home, &["--port", "0", "--project", "plain"]));
    let v = notes(&p);
    for key in ["spec", "open", "rules", "wave", "building"] {
        assert_eq!(v[key], json!(null), "{key}");
    }
    assert_eq!((&v["changes"], &v["wrong"]), (&json!([]), &json!([])));
    let change = json!({ "change": { "do": "spec", "mark": "x", "fixed": true } });
    assert_eq!(p.post("/api/notes", &change.to_string()).0, 409);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}

/// The page asks every four seconds. A stand-in for git counts how often it is started.
#[test]
fn a_question_without_a_change_starts_no_git() {
    let home = |home: &Path| home.join("started");
    let project = Project::new(|dir| {
        let double = dir.join("bin/git");
        let real = std::env::var("PATH").unwrap();
        let script = format!(
            "#!/bin/sh\necho x >> '{}'\nPATH='{real}' exec git \"$@\"\n",
            home(dir).display()
        );
        write(&double, &script);
        fs::set_permissions(&double, fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!("{}:{real}", dir.join("bin").display());
        let mut command = program(dir, &["--port", "0", "--project", "notes"]);
        Running::start(command.env("PATH", path))
    });
    let started = || {
        let file = home(project.root.parent().unwrap());
        fs::read_to_string(file).unwrap().lines().count()
    };
    let first = notes(&project.p);
    let before = started();
    assert!(before > 0);
    for _ in 0..3 {
        assert_eq!(notes(&project.p), first);
    }
    assert_eq!(started(), before);

    // The next answer after a click has it, and is made anew.
    let (change, _) = &clicks(&first)[0];
    let (_, clicked) = project.click(change);
    let made = started();
    let second = notes(&project.p);
    assert_eq!(second["changes"], clicked["changes"]);
    assert_eq!(second["spec"], clicked["spec"]);
    assert!(started() > made);
    let made = started();
    assert_eq!(notes(&project.p), second);
    assert_eq!(started(), made);

    // So does one after a change that no click made.
    git(&project.root, &["commit", "-q", "-a", "-m", "Fixed"]);
    assert_eq!(notes(&project.p)["changes"], json!([]));
}
