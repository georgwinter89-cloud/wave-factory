//! The knowledge files: a fixed list from the project's own checkout.

use super::{Disk, RUN, agent};
use crate::documents::{file_of, opened, read};
use crate::secrets::HIDDEN;
use crate::source::Files;
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;

fn ask(d: &Disk, key: &str) -> Value {
    let ctx = d.ctx();
    let rd = ctx.runs().remove(0);
    let src = Files { ctx: &ctx, rd: &rd };
    let file = file_of(key, "002-search").unwrap();
    serde_json::to_value(read(&ctx.rules.red, &src, file)).unwrap()
}

fn disk() -> Disk {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "", 0, 9)]);
    d
}

#[test]
fn only_the_list_s_words_name_a_file() {
    for (key, file) in [
        ("spec", "SPEC.md"),
        ("agents", "AGENTS.md"),
        ("decisions", "factory/DECISIONS.md"),
        ("reds", "factory/KNOWN-REDS.md"),
        ("wave", "factory/waves/002-search.json"),
        ("waves", "factory/waves/002-search.json"),
    ] {
        assert_eq!(file_of(key, "002-search").as_deref(), Some(file));
    }
    for key in [
        "",
        "../x",
        "/etc/passwd",
        "AGENTS.md",
        "b:agents",
        "factory/OPEN.md",
        "größe x",
    ] {
        assert_eq!(file_of(key, "002-search"), None, "{key}");
    }
    assert_eq!(file_of("wave", "../../x"), None);
    assert_eq!(file_of("wave", ""), None);
}

/// A project from before the switches has only the text at its root.
#[test]
fn the_specification_is_the_one_with_points_where_there_is_one() {
    let d = disk();
    let file = || {
        let ctx = d.ctx();
        let rd = ctx.runs().remove(0);
        opened(&Files { ctx: &ctx, rd: &rd }, "spec", "002-search").unwrap()
    };
    assert_eq!(file(), "SPEC.md", "none is there");
    d.write(&d.root().join("SPEC.md"), "# Spec\n");
    assert_eq!(file(), "SPEC.md");
    d.write(&d.root().join("factory/SPEC.md"), "# Points\n");
    assert_eq!(file(), "factory/SPEC.md");
}

#[test]
fn a_document_comes_whole_and_redacted() {
    let d = disk();
    let token = ["ghp", "_", "A1b2C3d4E5f6G7h8I9j0K1l2"].concat();
    d.write(
        &d.root().join("SPEC.md"),
        &format!("# Spec\n\n- uses {token}\n- internal-3\n"),
    );
    let v = ask(&d, "spec");
    assert_eq!(
        v["text"],
        format!("# Spec\n\n- uses {HIDDEN}\n- {HIDDEN}\n")
    );
    assert_eq!(
        (&v["file"], &v["missing"], &v["cut"]),
        (&json!("SPEC.md"), &json!(false), &json!(false))
    );
    assert!(v["changed"].as_i64().unwrap() > super::T0);
    // A wave's file stays JSON.
    let wave = json!({ "wave": "002-search", "goal": format!("say \"{token}\""), "lanes": [] });
    d.write(
        &d.root().join("factory/waves/002-search.json"),
        &wave.to_string(),
    );
    let v = ask(&d, "wave");
    let text: Value = serde_json::from_str(v["text"].as_str().unwrap()).unwrap();
    assert_eq!(text["goal"], format!("say \"{HIDDEN}\""));
    d.write(&d.root().join("factory/waves/002-search.json"), "{ broken");
    assert_eq!(ask(&d, "wave")["text"], "{ broken");
    d.write(&d.root().join("SPEC.md"), &"some words\n".repeat(200_000));
    let v = ask(&d, "spec");
    assert_eq!(v["cut"], true);
    assert!(v["text"].as_str().unwrap().len() <= 1 << 20);
}

#[test]
fn what_is_no_file_of_the_project_is_missing() {
    let d = disk();
    let missing =
        json!({ "file": "SPEC.md", "text": "", "changed": null, "missing": true, "cut": false });
    assert_eq!(ask(&d, "spec"), missing);
    let spec = d.root().join("SPEC.md");
    d.write(&d.base().join("outside.md"), "not yours");
    symlink(d.base().join("outside.md"), &spec).unwrap();
    assert_eq!(ask(&d, "spec"), missing, "a link that leads out");
    fs::remove_file(&spec).unwrap();
    for secret in [".env", "01-ca.key"] {
        d.write(&d.root().join(secret), "A=b");
        symlink(secret, &spec).unwrap();
        assert_eq!(ask(&d, "spec"), missing, "a link to {secret}");
        fs::remove_file(&spec).unwrap();
    }
    fs::create_dir(&spec).unwrap();
    assert_eq!(ask(&d, "spec"), missing);
    d.write(&d.root().join("CLAUDE.md"), "rules\n");
    symlink("CLAUDE.md", d.root().join("AGENTS.md")).unwrap();
    assert_eq!(
        ask(&d, "agents")["text"],
        "rules\n",
        "a link inside the project is fine"
    );
}
