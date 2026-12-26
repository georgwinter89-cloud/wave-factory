//! `wave-factory permissions` against a settings file that is there already: what it shows, and what `--add` leaves alone.

use super::BOARD;
use crate::harness::{PLAIN, Ran, World, write};
use serde_json::{Value, json};
use std::os::unix::fs::{PermissionsExt, symlink};

const SETTINGS: &str = ".claude/settings.local.json";
/// Odd order and spaces, lists of three layouts, and texts that look like brackets and comments.
const ODD: &str = "{ \"z\": \"// no ] comment\",\n\t\"env\" :{\"CLAUDE_CODE_SHELL_PREFIX\":\"/x/claude-shell\"},\n\
                   \t\"permissions\" : {\n\t\t\"deny\": [\"Bash(sudo:*)\"],\n\t\t\"allow\":[ \"Bash(ls:*)\",\n\t\t\t\"Read(//x/[a]\\\"/**)\"\n\t\t],\n\
                   \t\t\"defaultMode\": \"acceptEdits\", \"ask\": [ ]},\n\n  \"a\":-1.0e2 }\n\n";

fn text(w: &World) -> String {
    std::fs::read_to_string(w.root.join(SETTINGS)).unwrap()
}

fn shown(ran: &Ran) -> Value {
    serde_json::from_str(&ran.out).unwrap_or_else(|e| panic!("{e}: {}", ran.out))
}

fn list(json: &Value, key: &str) -> Vec<String> {
    let list = json["permissions"][key].as_array();
    let texts = list.into_iter().flatten();
    texts.map(|t| t.as_str().unwrap().to_string()).collect()
}

fn missing(w: &World) -> Value {
    shown(&w.run(&["permissions"]).expect(0, &[]))
}

fn add(w: &World) -> Ran {
    w.run(&["permissions", "--add"])
}

#[test]
fn without_a_file_all_is_missing_and_adding_makes_one() {
    let w = World::new(PLAIN);
    let ran = w.run(&["permissions"]).expect(0, &[]);
    let all = shown(&ran);
    assert!(
        ran.err.contains("`wave-factory permissions --add`"),
        "{}",
        ran.err
    );
    assert!(!w.root.join(".claude").exists(), "only shown");
    let folder = w.root.parent().unwrap().join("parser-wt");
    assert_eq!(
        list(&all, "additionalDirectories"),
        [folder.to_str().unwrap()]
    );

    let numbers = format!(
        "{} to `allow`, {} to `ask`, 1 to `additionalDirectories`",
        list(&all, "allow").len(),
        list(&all, "ask").len()
    );
    add(&w).expect(0, &[&numbers, "start a new Claude Code session"]);
    let new = text(&w);
    assert_eq!(serde_json::from_str::<Value>(&new).unwrap(), all);
    assert!(
        new.starts_with("{\n  \"permissions\": {\n    \"allow\": [\n      \"Bash("),
        "{new}"
    );
    assert!(new.ends_with("-wt\"\n    ]\n  }\n}\n"), "{new}");
    let mode = w
        .root
        .join(SETTINGS)
        .metadata()
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);

    // Nothing is missing any more: standard output is an empty object, and the word is on the other one.
    let ran = w.run(&["permissions"]).expect(0, &[]);
    assert_eq!(ran.out, "{}\n");
    assert!(ran.err.contains("nothing is missing"), "{}", ran.err);
    add(&w).expect(0, &["nothing was changed"]);
    assert_eq!(text(&w), new);
    w.run(&["doctor"]).expect(0, &["ok      permissions: "]);
}

/// A clone has no line of `init` that keeps the file out of git, and the gate refuses a checkout with a file more.
#[test]
fn git_does_not_see_the_file_and_a_tracked_one_is_named() {
    let w = World::new(PLAIN);
    add(&w).expect(0, &[]);
    assert_eq!(w.git(&w.root, &["status", "--porcelain"]), "");
    let w = World::new(PLAIN);
    w.write(SETTINGS, "{}\n");
    w.commit("The settings");
    add(&w).expect(
        0,
        &["git tracks .claude/settings.local.json", "do not commit it"],
    );
}

#[test]
fn every_byte_that_was_there_stays() {
    let w = World::new(PLAIN);
    w.write(SETTINGS, ODD);
    let file = w.root.join(SETTINGS);
    std::fs::set_permissions(&file, PermissionsExt::from_mode(0o666)).unwrap();
    let more = missing(&w);
    add(&w).expect(0, &[]);
    let new = text(&w);
    let entries = |key: &str, between: &str| -> String {
        let all = list(&more, key).into_iter();
        let all: Vec<String> = all.map(|entry| Value::from(entry).to_string()).collect();
        all.join(between)
    };
    // Taken out again, each list in the layout that it has, the old text is there.
    let old = new
        .replacen(
            &format!(",\n\t\t\t{}", entries("allow", ",\n\t\t\t")),
            "",
            1,
        )
        .replacen(&entries("ask", ", "), " ", 1)
        .replacen(
            &format!(
                ", \"additionalDirectories\": [{}]",
                entries("additionalDirectories", "")
            ),
            "",
            1,
        );
    assert_eq!(old, ODD, "{new}");
    let mode = file.metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o666);
    let left = std::fs::read_dir(file.parent().unwrap()).unwrap().count();
    assert_eq!(left, 1, "no helper file stays");
}

#[test]
fn only_what_is_missing_is_shown_and_added() {
    let w = World::new(PLAIN);
    let all = missing(&w);
    // The folder as an owner may write it, from the project on.
    let some = json!({"permissions": {
        "allow": ["Bash(ls:*)", "Bash(cat:*)"],
        "ask": list(&all, "ask"),
        "additionalDirectories": ["../parser-wt/"],
    }});
    w.write(SETTINGS, &some.to_string());
    let now = missing(&w);
    let mut want = list(&all, "allow");
    want.retain(|rule| rule != "Bash(cat:*)");
    assert_eq!(now, json!({"permissions": {"allow": want}}));
    w.run(&["doctor"]).expect(
        0,
        &[
            &format!("note    permissions: {} permissions that", want.len()),
            "`wave-factory permissions --add`",
        ],
    );
    add(&w).expect(0, &["0 to `ask`, 0 to `additionalDirectories`"]);
    let allow = list(&serde_json::from_str(&text(&w)).unwrap(), "allow");
    assert_eq!(allow[..2], ["Bash(ls:*)", "Bash(cat:*)"]);
    assert_eq!(allow[2..], want);

    // Or through a link.
    let beside = w.root.parent().unwrap();
    std::fs::create_dir(beside.join("parser-wt")).unwrap();
    symlink("parser-wt", beside.join("lanes")).unwrap();
    let linked = json!({"permissions": {"additionalDirectories": [beside.join("lanes")]}});
    w.write(SETTINGS, &linked.to_string());
    assert!(list(&missing(&w), "additionalDirectories").is_empty());
}

/// The owner's own decision stands: it is named each time, and is not missing.
#[test]
fn what_the_owner_decided_otherwise_is_named_and_stays() {
    let w = World::new(PLAIN);
    let (cat, echo) = ("Bash(cat:*)", "Bash(echo:*)");
    let (push, gh) = ("Bash(git push:*)", "Bash(gh:*)");
    let own = json!({"permissions": {"allow": [push], "ask": [echo], "deny": [cat, gh]}});
    w.write(SETTINGS, &own.to_string());
    let named = [
        format!("{cat} stands in your `deny`"),
        format!("{gh} stands in your `deny`"),
        format!("{echo} stands in your `ask`"),
        format!("{push} stands in your `allow`"),
    ];
    let named: Vec<&str> = named.iter().map(String::as_str).collect();
    let ran = w.run(&["permissions"]).expect(0, &named);
    for rule in [cat, echo, push, gh] {
        assert!(!ran.out.contains(rule), "{rule}: {}", ran.out);
    }
    add(&w).expect(0, &named);
    let new: Value = serde_json::from_str(&text(&w)).unwrap();
    assert_eq!(list(&new, "deny"), [cat, gh]);
    assert_eq!(list(&new, "ask")[0], echo);
    assert_eq!(list(&new, "allow")[0], push);
    let all = text(&w);
    for rule in [cat, echo, push, gh] {
        assert_eq!(all.matches(rule).count(), 1, "{rule}: {all}");
    }
    let ran = w.run(&["permissions"]).expect(0, &named);
    assert_eq!(ran.out, "{}\n");
    // Nothing is missing, and a wave may stop all the same.
    let decided = "note    permissions: 4 rules of the proposal are decided otherwise";
    w.run(&["doctor"])
        .expect(0, &[decided, "`wave-factory permissions`"]);

    // In both lists `ask` wins, so there the owner is asked as proposed.
    let both = json!({"permissions": {"allow": [gh], "ask": [gh], "deny": [cat]}});
    w.write(SETTINGS, &both.to_string());
    let ran = w.run(&["permissions"]).expect(0, &[named[0]]);
    assert!(
        !ran.err.contains(gh) && !ran.out.contains(gh),
        "{}{}",
        ran.out,
        ran.err
    );
    w.run(&["doctor"]).expect(
        0,
        &[
            "not in .claude/settings.local.json",
            "; 1 rule of the proposal is decided otherwise",
        ],
    );
}

#[test]
fn a_file_that_cannot_be_changed_safely_is_refused_and_stays() {
    let w = World::new(PLAIN);
    let exclude = w.root.join(".git/info/exclude");
    write(&exclude, "/other\n");
    for (settings, why) in [
        ("{\"a\": 1,\n}", "no valid JSON (trailing comma at line 2"),
        ("{} // mine", "no valid JSON"),
        ("", "it is empty"),
        ("[]", "no JSON object"),
        (
            "{\n\"permissions\": 1}",
            "`permissions` is no object (line 2)",
        ),
        (
            "{\"permissions\":\n{\n\"allow\": {}}}",
            "`permissions.allow` is no list (line 3)",
        ),
        (
            "{\"permissions\": {\"deny\": [\"a\", 1]}}",
            "an entry of its `permissions.deny` is no text (line 1)",
        ),
        (
            "{\"permissions\": {\"ask\": [], \"ask\": []}}",
            "\"ask\" twice",
        ),
        ("{\"permissions\": {}, \"permissions\": {}}", "twice"),
    ] {
        w.write(SETTINGS, settings);
        for args in [&["permissions"][..], &["permissions", "--add"]] {
            let ran = w.run(args).expect(1, &[SETTINGS, why]);
            assert_eq!(ran.out, "");
        }
        assert_eq!(text(&w), settings);
        // What is wrong with a file of the owner's is no reason to call the project broken.
        w.run(&["doctor"])
            .expect(0, &["note    permissions: ", why]);
    }
    assert_eq!(std::fs::read_to_string(&exclude).unwrap(), "/other\n");
}

#[test]
fn a_link_is_followed_inside_the_project_and_refused_out_of_it() {
    let w = World::new(PLAIN);
    w.write("kept/local.json", "{\"a\": 1}");
    std::fs::create_dir(w.root.join(".claude")).unwrap();
    let file = w.root.join(SETTINGS);
    symlink("../kept/local.json", &file).unwrap();
    add(&w).expect(0, &[]);
    assert!(file.is_symlink());
    let kept = std::fs::read_to_string(w.root.join("kept/local.json")).unwrap();
    assert!(
        kept.starts_with("{\"a\": 1") && kept.contains("Bash("),
        "{kept}"
    );

    let outside = w.dir.path().join("outside.json");
    write(&outside, "{}");
    std::fs::remove_file(&file).unwrap();
    symlink(&outside, &file).unwrap();
    add(&w).expect(1, &["leads out of the project"]);
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "{}");
}

/// Whoever reads that it failed must be able to rely on that.
#[test]
fn an_addition_that_fails_leaves_nothing_behind() {
    let w = World::new(PLAIN);
    let exclude = w.root.join(".git/info/exclude");
    write(&exclude, "/other\n");
    let mode = |mode| std::fs::set_permissions(&w.root, PermissionsExt::from_mode(mode)).unwrap();
    mode(0o555);
    let ran = add(&w);
    mode(0o755);
    ran.expect(2, &["cannot make", ".claude"]);
    assert_eq!(std::fs::read_to_string(&exclude).unwrap(), "/other\n");
}

#[test]
fn adding_is_the_owner_s_and_happens_in_the_main_checkout() {
    let w = World::new(PLAIN);
    w.run_as_agent(&w.root, &["permissions", "--add"])
        .expect(1, &["the desk's alone", "build PA"]);
    w.run_as_agent(&w.root, &["permissions"]).expect(0, &[]);
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(0, &[]);
    let lane = w.worktree("001-parser", "PA");
    w.run_in(&lane, &["permissions", "--add"])
        .expect(1, &["the worktree of lane PA"]);
    assert!(!w.root.join(".claude").exists() && !lane.join(".claude").exists());
    // There it shows what the main checkout has: a session's settings are those.
    add(&w).expect(0, &[]);
    assert_eq!(w.run_in(&lane, &["permissions"]).expect(0, &[]).out, "{}\n");
}

/// These rules allow everything, so only the owner who asks for them gets them, and they are said to.
#[test]
fn what_runs_any_command_comes_only_when_asked_for() {
    let rules = [
        if cfg!(target_os = "macos") {
            "Bash(wave-factory detach:*)"
        } else {
            "Bash(setsid:*)"
        },
        "Bash(kill -- -*)",
        "Bash(wave-factory reds rerun:*)",
    ];
    let device = "Bash(wave-factory device hold:*)";
    for (config, has_device) in [
        (PLAIN.to_string(), false),
        (format!("{PLAIN}{BOARD}"), true),
    ] {
        let w = World::new(&config);
        let mut rules = rules.to_vec();
        rules.extend(has_device.then_some(device));
        add(&w).expect(0, &[]);
        assert!(rules.iter().all(|rule| !text(&w).contains(rule)));
        let ran = w
            .run(&["permissions", "--unattended"])
            .expect(0, &["any command without a question", "--unattended --add"]);
        assert_eq!(shown(&ran), json!({"permissions": {"allow": rules}}));
        w.run(&["permissions", "--unattended", "--add"])
            .expect(0, &[&format!("{} to `allow`", rules.len())]);
        assert!(rules.iter().all(|rule| text(&w).contains(rule)));
        assert_eq!(w.run(&["permissions", "--unattended"]).out, "{}\n");
    }
    let help = World::empty()
        .run(&["permissions", "--help"])
        .expect(0, &[]);
    assert!(help.out.contains("this allows everything"), "{}", help.out);
}
