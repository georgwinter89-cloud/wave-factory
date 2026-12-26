//! `machine protect` and `unprotect`: one entry in somebody else's file, and the script it names.

mod failed;
mod lost_script;
mod taken_back;

use super::{PROGRAM, protected_in, ran, settings_file};
use crate::harness::{PLAIN, World, spawn, write};
use serde_json::Value;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

const SETTINGS: &str = ".claude/settings.local.json";
const KEY: &str = "CLAUDE_CODE_SHELL_PREFIX";
/// Odd order, nested keys of the same names, and texts that look like comments and brackets.
const ODD: &str = "{ \"z\": \"// no } comment\",\n\t\"env\" :{\"B\":\"/* \\\" */\" , \"A\": \"1\"},\n\n  \
                   \"hooks\": {\"env\": {\"CLAUDE_CODE_SHELL_PREFIX\": [1,{}]}}, \"a\":-1.0e2 }\n\n";

fn text(w: &World) -> String {
    std::fs::read_to_string(w.root.join(SETTINGS)).unwrap()
}

/// The script that the entry names.
fn script(w: &World) -> PathBuf {
    let json: Value = serde_json::from_str(&text(w)).unwrap();
    json["env"][KEY].as_str().unwrap().into()
}

fn protect(w: &World) -> crate::harness::Ran {
    w.run(&["machine", "protect", w.root.to_str().unwrap()])
}

fn unprotect(w: &World) -> crate::harness::Ran {
    w.run(&["machine", "unprotect", w.root.to_str().unwrap()])
}

fn is_listed(w: &World) -> bool {
    let text = std::fs::read_to_string(settings_file(w)).unwrap_or_default();
    text.contains(&format!("{:?}", w.root.display().to_string()))
}

#[test]
fn every_other_byte_and_the_mode_stay() {
    let w = World::named("My Project", PLAIN);
    w.write(SETTINGS, ODD);
    let file = w.root.join(SETTINGS);
    std::fs::set_permissions(&file, PermissionsExt::from_mode(0o666)).unwrap();
    protect(&w).expect(0, &["is protected from the next start"]);
    let new = text(&w);
    let value = Value::from(script(&w).to_str().unwrap());
    let piece = format!(", \"{KEY}\": {value}");
    assert_eq!(new.replacen(&piece, "", 1), ODD);
    assert!(is_listed(&w));
    protect(&w).expect(0, &["was protected already"]);
    assert_eq!(text(&w), new);
    unprotect(&w).expect(0, &["not protected any more"]);
    assert_eq!(text(&w), ODD);
    assert!(!is_listed(&w));
    unprotect(&w).expect(0, &["was not protected"]);
    let mode = file.metadata().unwrap().permissions().mode();
    assert_eq!(
        mode & 0o777,
        0o666,
        "whatever the umask takes from a new file"
    );
    let left: Vec<_> = std::fs::read_dir(file.parent().unwrap()).unwrap().collect();
    assert_eq!(left.len(), 1, "no helper file stays");
}

#[test]
fn without_a_file_one_is_made_that_git_does_not_see() {
    let w = World::new(PLAIN);
    protect(&w).expect(0, &[]);
    let json: Value = serde_json::from_str(&text(&w)).unwrap();
    assert_eq!(json.as_object().unwrap().len(), 1);
    assert_eq!(w.git(&w.root, &["status", "--porcelain"]), "");
    let known = w.run(&["machine"]).expect(0, &[]).out;
    assert!(known.contains("project: parser, protected"), "{known}");
}

/// The file comes with a cloned repository, and the project's name in it becomes part of a path.
#[test]
fn a_name_that_leads_elsewhere_or_cannot_be_read_is_refused() {
    let w = World::named("My Project", PLAIN);
    let absolute = w.dir.path().join("victim/x").display().to_string();
    for (config, why) in [
        (
            "[project]\nname = \"x/../../../victim/y\"\n",
            "want letters",
        ),
        (
            &format!("[project]\nname = \"{absolute}\"\n"),
            "want letters",
        ),
        ("[project]\nname = \"\"\n", "want letters"),
        ("[project]\nname = \"parser\"\n[gate\n", "wave-factory.toml"),
        ("[wave]\n", "wave-factory.toml"),
    ] {
        w.write("wave-factory.toml", config);
        refuses(&w, 2, why);
        assert!(!w.root.join(SETTINGS).exists() && !w.dir.path().join("victim").exists());
        let state = w.dir.path().join("state/wave-factory");
        let folders = std::fs::read_dir(&state).into_iter().flatten().flatten();
        assert_eq!(folders.filter(|f| f.path().is_dir()).count(), 0, "{config}");
    }
    // Its commands run all the same, under the folder's name.
    super::list(&w, "");
    ran(&mut super::shell(&w, "echo $RUSTC_WRAPPER")).expect(0, &["/rustc-slot"]);
    // Without the file a project is called like its folder.
    std::fs::remove_file(w.root.join("wave-factory.toml")).unwrap();
    protect(&w).expect(0, &["My-Project"]);
    assert!(script(&w).display().to_string().contains("/My-Project-"));
    // An entry that leads out of the state folder is not ours, so it is not taken for ours either.
    let state = w.dir.path().join("state/wave-factory");
    let foreign = format!(
        "{{\"env\": {{\"{KEY}\": \"{}/../claude-shell\"}}}}",
        state.display()
    );
    w.write(SETTINGS, &foreign);
    protect(&w).expect(1, &["something else already"]);
}

#[test]
fn a_file_of_the_owner_beside_the_settings_stays() {
    let w = World::new(PLAIN);
    w.write(SETTINGS, "{}\n");
    let beside = w.root.join(".claude/settings.local.new");
    write(&beside, "my own");
    protect(&w).expect(0, &[]);
    unprotect(&w).expect(0, &[]);
    assert_eq!(std::fs::read_to_string(&beside).unwrap(), "my own");
    assert_eq!(
        std::fs::read_dir(w.root.join(".claude")).unwrap().count(),
        2
    );
}

#[test]
fn a_project_stays_known_when_its_protection_ends() {
    let w = World::new(PLAIN);
    protect(&w).expect(0, &[]);
    unprotect(&w).expect(0, &[]);
    w.run(&["machine"])
        .expect(0, &["project: parser, not protected, "]);
}

#[test]
fn a_tracked_file_is_named() {
    let w = World::new(PLAIN);
    w.write(SETTINGS, "{}\n");
    w.commit("The settings");
    protect(&w).expect(0, &["git tracks .claude/settings.local.json"]);
}

/// Refused, and neither the file nor the list has changed.
#[track_caller]
fn refuses(w: &World, code: i32, why: &str) {
    let file = w.root.join(SETTINGS);
    let before = std::fs::read(&file).ok();
    protect(w).expect(code, &[why]);
    assert_eq!(std::fs::read(&file).ok(), before);
    assert!(!is_listed(w));
}

#[test]
fn what_it_cannot_change_safely_it_refuses() {
    let w = World::new(PLAIN);
    for (text, why) in [
        ("{\"env\": {},}", "no valid JSON"),
        ("{} // mine", "no valid JSON"),
        ("", "it is empty"),
        ("[1]", "no JSON object"),
        ("{\"env\": \"x\"}", "`env` is no object"),
        (
            "{\"env\": {\"CLAUDE_CODE_SHELL_PREFIX\": \"/usr/bin/nice\"}}",
            "something else already",
        ),
        (
            "{\"env\": {\"CLAUDE_CODE_SHELL_PREFIX\": 1}}",
            "something else already",
        ),
        ("{\"env\": {}, \"env\": {}}", "twice"),
    ] {
        w.write(SETTINGS, text);
        refuses(&w, 1, why);
    }
    // Links: out of the project, to nowhere, and as the folder itself.
    let (file, outside) = (w.root.join(SETTINGS), w.dir.path().join("outside"));
    std::fs::create_dir(&outside).unwrap();
    write(&outside.join("settings.local.json"), "{}");
    std::fs::remove_file(&file).unwrap();
    symlink(outside.join("settings.local.json"), &file).unwrap();
    refuses(&w, 1, "leads out of the project");
    std::fs::remove_file(&file).unwrap();
    symlink("nowhere", &file).unwrap();
    refuses(&w, 1, "leads out of the project");
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_dir(w.root.join(".claude")).unwrap();
    symlink(&outside, w.root.join(".claude")).unwrap();
    refuses(&w, 1, "leads out of the project");
    assert_eq!(
        std::fs::read_to_string(outside.join("settings.local.json")).unwrap(),
        "{}"
    );

    let plain = w.dir.path().join("outside");
    w.run(&["machine", "protect", plain.to_str().unwrap()])
        .expect(2, &["is no git project"]);
    w.run(&["machine", "protect", w.root.join("src").to_str().unwrap()])
        .expect(
            1,
            &["not the project's main checkout", w.root.to_str().unwrap()],
        );
    w.git(&w.root, &["worktree", "add", "--quiet", "../tree"]);
    let tree = w.root.parent().unwrap().join("tree");
    w.run(&["machine", "protect", tree.to_str().unwrap()])
        .expect(1, &["not the project's main checkout"]);
}

/// Whoever reads that it failed must be able to rely on that: neither the entry nor the list may have changed.
#[test]
fn a_protection_that_fails_in_the_middle_leaves_nothing_behind() {
    let w = World::new(PLAIN);
    let before = "{\"a\": 1}\n";
    w.write(SETTINGS, before);
    let config = settings_file(&w).parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&config).unwrap();
    let exclude = w.root.join(".git/info/exclude");
    write(&exclude, "");
    for (path, closed, open) in [(&exclude, 0o444, 0o644), (&config, 0o555, 0o755)] {
        let mode = |mode| std::fs::set_permissions(path, PermissionsExt::from_mode(mode)).unwrap();
        mode(closed);
        let ran = protect(&w);
        mode(open);
        ran.expect(2, &["cannot write", path.to_str().unwrap()]);
        let after = text(&w);
        assert!(!after.contains(KEY), "{}: {after}", path.display());
        assert!(path != &exclude || after == before, "{after}");
        assert!(!settings_file(&w).exists(), "{}", path.display());
    }
    protect(&w).expect(0, &["is protected from the next start"]);
    assert!(is_listed(&w) && text(&w).contains(KEY));
}

#[test]
fn a_link_inside_the_project_is_followed() {
    let w = World::new(PLAIN);
    w.write("kept/local.json", "{\"a\": 1}");
    std::fs::create_dir(w.root.join(".claude")).unwrap();
    let file = w.root.join(SETTINGS);
    symlink("../kept/local.json", &file).unwrap();
    protect(&w).expect(0, &[]);
    assert!(file.symlink_metadata().unwrap().is_symlink());
    let target = std::fs::read_to_string(w.root.join("kept/local.json")).unwrap();
    assert!(target.starts_with("{\"a\": 1") && target.contains(KEY));
}

#[test]
fn a_path_that_claude_code_would_take_apart_is_refused() {
    let w = World::new(PLAIN);
    let mut command = w.program(&w.root, &["machine", "protect", "."]);
    command.env("XDG_STATE_HOME", w.dir.path().join("my -state"));
    ran(&mut command).expect(1, &["a space before a dash"]);
    assert!(!is_listed(&w) && !w.root.join(".claude").exists());
}

#[test]
fn a_foreign_entry_stays_when_the_protection_ends() {
    let w = protected_in("parser", "");
    let foreign = "{\"env\": {\"CLAUDE_CODE_SHELL_PREFIX\": \"/usr/bin/nice\"}}";
    w.write(SETTINGS, foreign);
    unprotect(&w).expect(0, &["not protected any more"]);
    assert_eq!(text(&w), foreign);
    assert!(!is_listed(&w));

    // The list decides, so it is changed first; what stays in the file is said.
    super::list(&w, "");
    w.write(SETTINGS, "{,}");
    unprotect(&w).expect(
        1,
        &[
            "is not protected any more, but its entry stays",
            "no valid JSON",
        ],
    );
    assert!(!is_listed(&w));

    // Also for a project whose folder is gone.
    super::list(&w, "");
    let root = w.root.clone();
    std::fs::rename(&root, w.dir.path().join("moved")).unwrap();
    let mut command = w.program(
        w.dir.path(),
        &["machine", "unprotect", root.to_str().unwrap()],
    );
    ran(&mut command).expect(0, &["not protected any more"]);
    assert!(!is_listed(&w));
}

/// As Claude Code calls it: the path is one word, and the line is its one argument.
fn through(w: &World, script: &Path, folder: &Path, line: &str) -> Command {
    let mut command = Command::new(script);
    command.current_dir(folder).arg(line);
    w.prepare(&mut command);
    command
}

#[test]
fn the_script_protects_from_anywhere_and_outlives_the_program() {
    let w = World::named("My Project", PLAIN);
    protect(&w).expect(0, &[]);
    let script = script(&w);
    let line = "echo \"[${RUSTC_WRAPPER##*/}]\" 'a  \"b'; exit 3";
    ran(&mut through(&w, &script, &w.root, line)).expect(3, &["[rustc-slot] a  \"b\n"]);
    // A worktree or any other folder: the script knows the project.
    ran(&mut through(&w, &script, w.dir.path(), line)).expect(3, &["[rustc-slot]"]);
    ran(&mut through(&w, &script, &w.root, "-x")).expect(127, &["-x: "]);

    // The program is gone: once as it was named, once with an old one that has no `shell` on PATH.
    let text = std::fs::read_to_string(&script).unwrap();
    assert!(text.contains(PROGRAM), "{text}");
    std::fs::write(&script, text.replace(PROGRAM, "/nowhere/wave-factory")).unwrap();
    w.fake("wave-factory", "echo unrecognized subcommand >&2; exit 2");
    let ran = ran(&mut through(&w, &script, &w.root, line));
    assert_eq!(
        (ran.out.as_str(), ran.err.as_str(), ran.code),
        ("[] a  \"b\n", "", 3)
    );
}

#[test]
fn two_sessions_that_protect_at_once_lose_nothing() {
    let w = World::new(PLAIN);
    let roots: Vec<PathBuf> = (0..6)
        .map(|n| {
            let root = w.dir.path().canonicalize().unwrap().join(format!("p{n}"));
            std::fs::create_dir(&root).unwrap();
            w.git(&root, &["init", "--quiet"]);
            root
        })
        .collect();
    let all: Vec<_> = roots
        .iter()
        .map(|root| spawn(&mut w.program(root, &["machine", "protect", "."])))
        .collect();
    for child in all {
        crate::harness::finish(child).expect(0, &[]);
    }
    let list = w.run(&["machine"]).expect(0, &[]).out;
    for root in &roots {
        assert!(
            list.contains(&format!(", protected, {}", root.display())),
            "{list}"
        );
    }
}

#[test]
fn init_offers_the_protection_and_plan_remembers_the_project() {
    let w = World::new(PLAIN);
    let out = w.run(&["init"]).expect(0, &["after the owner's yes"]).out;
    assert!(
        out.contains(&format!(
            "wave-factory machine protect {}`",
            w.root.display()
        )),
        "{out}"
    );
    assert!(out.contains(&format!("\"{KEY}\": \"")), "{out}");
    assert!(
        !w.root.join(".claude").exists() && !settings_file(&w).exists(),
        "only offered"
    );
    let known = format!("project: parser, not protected, {}", w.root.display());
    let list = w.run(&["machine"]).expect(0, &[]).out;
    assert!(list.contains(&known), "{list}");

    let other = World::new(PLAIN);
    other
        .plan("001-parser", "small", &[("PA", "src/")])
        .expect(0, &[]);
    let list = other.run(&["machine"]).expect(0, &["not protected"]).out;
    // A project that is gone drops out.
    std::fs::rename(&other.root, other.dir.path().join("moved")).unwrap();
    let after = other
        .run_in(other.dir.path(), &["machine"])
        .expect(0, &[])
        .out;
    assert!(
        list.contains("project: ") && !after.contains("project: "),
        "{after}"
    );
}
