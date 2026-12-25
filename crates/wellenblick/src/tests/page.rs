//! The page's scripts: what can be read from their text, and the tests that run in node.

use super::post::{JSON, own};
use super::server::of_demo;
use crate::demo;
use crate::labels::LENSES;
use crate::say::Key;
use serde_json::json;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::Command;

fn web() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web");
    let mut out = Vec::new();
    for dir in [dir.clone(), dir.join("lang")] {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.file_type().unwrap().is_file() {
                let name = e.file_name().to_string_lossy().into_owned();
                out.push((name, std::fs::read_to_string(e.path()).unwrap()));
            }
        }
    }
    out
}

#[test]
fn text_never_becomes_html_or_code() {
    for (name, text) in web() {
        for bad in [
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "document.write",
            "eval(",
            "new Function",
            "srcdoc",
            "http://",
            "https://",
        ] {
            assert!(!text.contains(bad), "{name} has {bad}");
        }
    }
}

#[test]
fn the_page_knows_the_lenses_of_the_labels() {
    let files = web();
    let util = &files.iter().find(|(n, _)| n == "util.js").unwrap().1;
    let list = LENSES.map(|l| format!("'{l}'")).join(", ");
    assert!(util.contains(&format!("WB.LENSES = [{list}];")));
}

#[test]
fn the_page_and_the_server_have_the_same_banks() {
    let files = web();
    let layout = &files.iter().find(|(n, _)| n == "layout.js").unwrap().1;
    let start = layout.find("WB.BANKS = [").unwrap();
    let list = &layout[start..start + layout[start..].find("];").unwrap()];
    for (part, file) in crate::documents::BANKS {
        assert!(
            list.contains(&format!("['{}', '{file}']", &part[2..])),
            "{part}"
        );
    }
    assert_eq!(list.matches("['").count(), crate::documents::BANKS.len());
}

#[test]
fn every_file_of_the_page_is_built_in_and_loaded() {
    let files = web();
    let index = &files.iter().find(|(n, _)| n == "index.html").unwrap().1;
    for (name, _) in files.iter().filter(|(n, _)| n != "index.html") {
        assert!(
            index.contains(&format!("{name}\"")),
            "index.html does not load {name}"
        );
        let built_in = crate::page::FILES
            .iter()
            .any(|(n, _, _)| n.ends_with(name.as_str()));
        assert!(built_in, "{name} is not built in");
    }
}

#[test]
fn the_pages_own_tests_run_in_node() {
    let dir = tempfile::tempdir().unwrap();
    let keys: Vec<&str> = Key::ALL.iter().map(|k| k.text()).collect();
    let ctx = demo::ctx();
    let snap = demo::wave(ctx.computer.clone()).snapshot(&ctx.rules);
    // The rest of what the page's hand-made answers must have the form of.
    let s = of_demo();
    let notes = s.json("/api/notes");
    let points = notes["spec"]["points"].as_array().unwrap().iter();
    let mark = |id: &str| points.clone().find(|p| p["id"] == id).unwrap()["mark"].clone();
    let change = json!({ "do": "spec", "mark": mark("S9"), "fixed": true, "answer": null });
    let sent = json!({ "change": change }).to_string();
    let headers = format!("{}{JSON}", own(&s));
    let (status, saved) = s.post("/api/notes", &headers, &sent);
    assert_eq!(status, 200, "{saved}");
    for (name, text) in [
        ("keys.json", serde_json::to_string(&keys).unwrap()),
        ("demo.json", serde_json::to_string(&snap).unwrap()),
        ("notes.json", notes.to_string()),
        ("saved.json", saved),
        ("info.json", s.json("/api/info").to_string()),
    ] {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/web");
    let mut files: Vec<PathBuf> = std::fs::read_dir(tests)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".test.mjs"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let out = Command::new("node")
        .arg("--test")
        .args(files)
        .env("WELLENBLICK_FIXTURES", dir.path())
        .env_remove("NODE_OPTIONS")
        .output();
    let out = match out {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            panic!(
                "node is not installed: the tests of the page need Node.js 20 or newer in the PATH"
            )
        }
        other => other.unwrap(),
    };
    assert!(
        out.status.success(),
        "the page's tests failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
