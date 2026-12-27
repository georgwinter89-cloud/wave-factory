//! Notes with something to hide in every place that the page gets to see.

use super::super::computer::Trouble;
use super::super::{Disk, git};
use super::disk::{commit, here, state};
use super::*;
use crate::computer::Computer;

const NAME: &str = "003-internal-40";

/// Each place has a number of its own, so that a red test names it.
fn notes() -> Vec<(String, String)> {
    let spec = "\
# Notes

## Goal internal-10
- S1 [open] It runs on internal-11.
- S3 [fixed] Where from?
  Answer (2026-01-02): from internal-12
- S9 [internal-13] Odd.
";
    let open = "\
# Open

## For the next wave
- Titles of internal-20.

## Later
- More.

## Waiting for the owner
- Which of internal-21?
  Options: a | that of internal-22
  Answer (2026-01-02): internal-23

## To try by hand
- [fails 2026-01-02] Start internal-24.
  How: run internal-25
  Says: internal-26 is gone

## Ideas of internal-27
- One.

## Proposed build rules
- **Never call internal-28.** *Why: internal-29.*
";
    let rules = "\
# Rules

**About internal-30**

1. **Ask internal-31.** *Why: internal-32.*
";
    let wave = format!(
        r#"{{
  "wave": "{NAME}", "goal": "For internal-46", "base": "main", "size": "lean",
  "lanes": [
    {{ "id": "internal-41", "title": "Look of internal-42", "areas": ["internal-43"], "owned": ["src/a"], "text": "As internal-47\nsays.", "spec": ["S1", "internal-44"] }},
    {{ "id": "DA", "title": "Dark", "areas": ["a"], "owned": ["src/b"], "text": "x", "after": "internal-41" }}
  ]
}}
"#
    );
    let named = |file: &str, text: &str| (file.to_string(), text.to_string());
    vec![
        named("factory/SPEC.md", spec),
        named("factory/OPEN.md", open),
        named("factory/BUILD-RULES.md", rules),
        named(&format!("factory/waves/{NAME}.json"), &wave),
    ]
}

fn page() -> Page {
    let notes = notes();
    let all: Vec<(&str, &str)> = notes.iter().map(|(f, t)| (&**f, &**t)).collect();
    Page::new(Trouble::default(), &all)
}

fn texts(page: &Page) -> Vec<String> {
    let wave = Note::Wave(NAME.into());
    let notes = [Note::Spec, Note::Open, Note::Rules, wave];
    notes.iter().map(|n| page.c.text(n)).collect()
}

#[track_caller]
fn is_clean(v: &Value) {
    let text = v.to_string();
    let at = text.find("internal");
    assert_eq!(at.map(|at| &text[at..text.len().min(at + 60)]), None);
}

/// Everything the page gets of a real project, which has a wave that is being built and problems with the next one, too.
#[test]
fn no_place_of_the_answer_shows_what_is_hidden() {
    let d = Disk::configured();
    for (file, text) in notes() {
        d.write(&d.root().join(&file), &text);
        // The one that is being built.
        let old = d.root().join("factory/waves/002-internal-50.json");
        d.write(&old, &text.replace(NAME, "002-internal-50"));
    }
    commit(&d);
    git(&d.root(), &["branch", "lane/DA-002-internal-50"]);
    let v = state(&d);
    is_clean(&v);
    // Each of them is there, with the sign in it.
    for place in [
        "/spec/points/0/area",
        "/spec/points/0/text",
        "/spec/points/1/answer/text",
        "/open/groups/0/points/0/text",
        "/open/groups/2/points/0/text",
        "/open/groups/2/points/0/options/1",
        "/open/groups/2/points/0/answer/text",
        "/open/groups/3/points/0/text",
        "/open/groups/3/points/0/how",
        "/open/groups/3/points/0/says",
        "/open/groups/4/name",
        "/open/groups/5/points/0/text",
        "/open/groups/5/points/0/core",
        "/rules/rules/0/group",
        "/rules/rules/0/core",
        "/rules/rules/0/text",
        "/wave/name",
        "/wave/file",
        "/wave/lanes/0/id",
        "/wave/lanes/0/title",
        "/wave/lanes/0/spec/1",
        "/wave/lanes/1/after",
        "/wave/goal",
        "/wave/lanes/0/text",
        "/building/wave",
        "/building/file",
        "/building/goal",
        "/building/lanes/0/id",
        "/building/lanes/0/title",
        "/building/lanes/0/spec/1",
        "/building/lanes/0/text",
        "/building/lanes/1/after",
        "/building/points/1",
    ] {
        let shown = v.pointer(place).and_then(Value::as_str);
        assert!(
            shown.is_some_and(|s| s.contains("•••")),
            "{place}: {shown:?}"
        );
    }
    let problems = v["wave"]["problems"].to_string();
    assert!(problems.contains("•••"), "{problems}");
    // What differs from the last commit, of the wave's file as well.
    let note = Note::Wave(NAME.into());
    let here = here(&d);
    let old = here.note(&note).unwrap().unwrap();
    let new = old.replace("\"lean\"", "\"full\"");
    here.write_note(&note, &old, &new).unwrap();
    let v = state(&d);
    is_clean(&v);
    assert_eq!(v["changes"][0]["file"], "factory/waves/003-•••.json");
    // One that cannot be read is named by its file.
    let broken = d.root().join("factory/waves/004-internal-60.json");
    d.write(&broken, r#"{ "internal-61": 1 }"#);
    let v = state(&d);
    is_clean(&v);
    let wrong = v["wrong"].to_string();
    assert!(wrong.contains("factory/waves/004-•••.json: "), "{wrong}");
}

#[test]
fn every_switch_works_beside_what_is_hidden_and_shows_none_of_it() {
    let page = page();
    let mut before = texts(&page);
    let v = page.state();
    let mark = |place: &str| v.pointer(place).unwrap()["mark"].clone();
    let wave = |word: &str, with: Value| {
        let mut all = json!({ "do": word, "wave": v["wave"]["name"], "mark": v["wave"]["mark"] });
        for (key, value) in with.as_object().unwrap() {
            all[key] = value.clone();
        }
        all
    };
    let take = |file: &str, place: &str| json!({ "do": "take", "file": file, "mark": mark(place), "lose": false, "program": null });
    let (_, why) = page.refused(&json!({ "do": "internal-70" }));
    assert!(why.contains("•••"), "{why}");
    let id = &v["wave"]["lanes"][0]["id"];
    for (change, count) in [
        (
            json!({ "do": "spec", "mark": mark("/spec/points/0"), "fixed": true }),
            1,
        ),
        (
            json!({ "do": "spec", "mark": mark("/spec/points/1"), "fixed": false }),
            1,
        ),
        (
            json!({ "do": "point", "mark": mark("/open/groups/0/points/0"), "to": "later" }),
            1,
        ),
        (
            json!({ "do": "answer", "mark": mark("/open/groups/2/points/0"), "text": "a" }),
            1,
        ),
        (
            json!({ "do": "try", "mark": mark("/open/groups/3/points/0"), "state": "works", "says": null }),
            1,
        ),
        (
            json!({ "do": "rule", "mark": mark("/open/groups/5/points/0"), "holds": true }),
            1,
        ),
        (take("spec", "/spec/points/0"), 1),
        (take("open", "/open/groups/0/points/0"), 1),
        (wave("lane", json!({ "id": id, "in": false })), 2),
        (wave("size", json!({ "size": "full" })), 1),
    ] {
        let mut v = page.click(&change);
        is_clean(&v);
        assert_eq!(v["changes"].as_array().unwrap().len(), count, "{change}");
        if count == 2 {
            assert_eq!(
                v["said"],
                json!(["Lane DA builds on lane •••, so it is out as well."])
            );
            // The refusal names the lane.
            let mut back = v["changes"][1]["undo"].clone();
            assert_eq!(back["id"], "DA");
            back["in"] = json!(true);
            let (status, why) = page.refused(&back);
            assert!(status == 422 && why.contains("comes after •••"), "{why}");
        }
        for _ in 0..count {
            v = page.click(&v["changes"][0]["undo"]);
            is_clean(&v);
        }
        if change["do"] == "rule" {
            // It keeps the number that it had for a moment.
            before[1] += "  Was: rule 2\n";
        }
        assert_eq!((&v["changes"], texts(&page)), (&json!([]), before.clone()));
    }
}

/// The page can only send what it was shown.
#[test]
fn of_two_lanes_that_look_the_same_none_is_switched() {
    let mut notes = notes();
    let text = &mut notes[3].1;
    *text = text.replace("\"DA\"", "\"internal-45\"");
    let all: Vec<(&str, &str)> = notes.iter().map(|(f, t)| (&**f, &**t)).collect();
    let page = Page::new(Trouble::default(), &all);
    let wave = &page.state()["wave"];
    let (status, why) = page.refused(
        &json!({ "do": "lane", "wave": wave["name"], "mark": wave["mark"], "id": wave["lanes"][1]["id"], "in": false }),
    );
    assert!(
        status == 409 && why.contains("two lanes look alike"),
        "{why}"
    );
    assert_eq!(texts(&page)[3], notes[3].1);
}
