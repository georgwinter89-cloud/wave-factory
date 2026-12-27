//! What the page gets to see of the notes.

use super::super::computer::Trouble;
use super::*;

#[test]
fn the_page_gets_every_entry_with_what_it_can_switch() {
    let v = Page::usual().state();
    let p = &v["spec"]["points"];
    assert_eq!(v["spec"]["file"], "factory/SPEC.md");
    let shown = |p: &Value| {
        let mut p = p.clone();
        assert_eq!(p["mark"].as_str().unwrap().len(), 16);
        p.as_object_mut().unwrap().remove("mark");
        p
    };
    assert_eq!(
        shown(&p[0]),
        json!({ "id": "S1", "area": "Goal", "text": "It keeps notes.", "fixed": true, "built": true, "question": false,
                "answer": null, "bin": "free", "wave": null, "more": false })
    );
    assert_eq!(
        shown(&p[3]),
        json!({ "id": "S4", "area": "Looks", "text": "May it blink?", "fixed": true, "built": false, "question": true,
                "answer": { "date": "2026-01-02", "text": "never" }, "bin": "free", "wave": null, "more": false })
    );
    assert_eq!(p[4]["text"], "Runs on •••.");
    let groups = v["open"]["groups"].as_array().unwrap();
    let kinds: Vec<_> = groups.iter().map(|g| g["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["next", "later", "waiting", "try", "other", "rules"]);
    let point = |group: usize, n: usize| shown(&groups[group]["points"][n]);
    let entry = |text: &str, with: Value| {
        let mut all = json!({ "text": text, "options": [], "answer": null, "state": null, "date": null, "how": null,
                              "says": null, "for_agents": null, "core": null, "was": null, "bin": "free", "more": false });
        for (key, value) in with.as_object().unwrap() {
            all[key] = value.clone();
        }
        all
    };
    assert_eq!(point(0, 0), entry("Titles get lost.", json!({})));
    assert_eq!(
        point(2, 0),
        entry(
            "Which font?",
            json!({ "options": ["Sans", "Serif", "that of •••"] })
        )
    );
    assert_eq!(
        point(3, 1),
        entry(
            "Delete it.",
            json!({ "state": "fails", "date": "2026-01-02", "says": "it stays" })
        )
    );
    assert_eq!(
        point(3, 0),
        entry(
            "Write a note.",
            json!({ "state": "new", "how": "`notes add`" })
        )
    );
    assert_eq!(point(5, 0)["core"], "Every error names its line.");
    assert_eq!(point(5, 0)["was"], Value::Null);
    // Build rules and a group of the project's own have none.
    assert_eq!(
        [4, 5].map(|group| point(group, 0)["bin"].clone()),
        [json!(null), json!(null)]
    );
    assert_eq!(
        [&v["spec"]["gone"], &v["open"]["gone"]],
        [&json!([]), &json!([])]
    );
    let held = OPEN.to_string() + "- **Old.** x\n  Was: rule 7\n";
    let held = Page::new(Trouble::default(), &[("factory/OPEN.md", &held)]).state();
    assert_eq!(held["open"]["groups"][5]["points"][1]["was"], 7);
    let rule = shown(&v["rules"]["rules"][1]);
    assert_eq!(
        rule,
        json!({ "n": 2, "group": null, "core": "Never weaken a test.",
                "text": "**Never weaken a test.** *Why: it told you something.*" })
    );
    assert_eq!(
        shown(&v["wave"]),
        json!({
            "name": "002-looks", "file": "factory/waves/002-looks.json",
            "goal": "It looks good.", "size": "small",
            "lanes": [
                { "id": "CO", "title": "Colors", "after": null, "in": true, "spec": ["S3", "S1"], "text": "x" },
                { "id": "DA", "title": "Dark", "after": "CO", "in": true, "spec": [], "text": "x" },
                { "id": "FO", "title": "Fonts", "after": null, "in": false, "spec": ["S2"], "text": "x" },
            ],
            "agents": { "small": null, "lean": [8, 16], "full": [22, 75] }, "blocked_by": ["S3"],
            "problems": ["size small has exactly one lane, this wave has 2: take size lean or full"],
        })
    );
    let rest = ["building", "changes", "wrong", "writable", "why_not"].map(|key| &v[key]);
    assert_eq!(
        rest,
        [
            &json!(null),
            &json!([]),
            &json!([]),
            &json!(true),
            &json!(null)
        ]
    );
}

/// A part of the entry of its own, in every group, with nothing in it that is to stay hidden; and a click leaves it where it is.
#[test]
fn the_words_for_agents_come_apart_from_the_rest_and_redacted() {
    let line = "  For agents: `src/title.rs`,\n  seen on internal-12\n";
    let mut open = OPEN.to_string();
    for entry in [
        "- Titles get lost.\n",
        "- A dark page.\n",
        "  Answer (2026-01-02): green\n",
        "- [new] Write a note.\n",
        "- A sound.\n",
    ] {
        assert!(open.contains(entry));
        open = open.replace(entry, &format!("{entry}{line}"));
    }
    let page = Page::new(Trouble::default(), &[("factory/OPEN.md", &open)]);
    let v = page.state();
    assert_eq!(v["wrong"], json!([]));
    let groups = &v["open"]["groups"];
    let point = |group: usize, n: usize| {
        let p = &groups[group]["points"][n];
        (p["text"].as_str().unwrap(), &p["for_agents"])
    };
    let hidden = json!("`src/title.rs`,\nseen on •••");
    assert_eq!(point(0, 0), ("Titles get lost.", &hidden));
    assert_eq!(point(1, 0), ("A dark page.", &hidden));
    assert_eq!(point(2, 0), ("Which font?", &Value::Null));
    assert_eq!(point(2, 1), ("Which color?", &hidden));
    assert_eq!(point(3, 0), ("Write a note.", &hidden));
    assert_eq!(groups[3]["points"][0]["how"], "`notes add`");
    assert_eq!(point(4, 0), ("A sound.", &hidden));

    let later = json!({ "do": "point", "mark": page.mark("Titles"), "to": "later" });
    let v = page.click(&later);
    assert_eq!(v["changes"][0]["text"], "Titles get lost.");
    let moved = format!("- A dark page.\n{line}- Titles get lost.\n{line}");
    assert!(page.c.text(&Note::Open).contains(&moved));
    page.click(&v["changes"][0]["undo"]);
    assert_eq!(page.c.text(&Note::Open), open);
}

#[test]
fn a_wrong_form_is_named_and_the_right_ones_still_work() {
    let spec = format!("{SPEC}- S8 [maybe] About internal-4711.\n");
    let open = OPEN.replace("- [new] Write", "- [soon] Write");
    let page = Page::new(
        Trouble::default(),
        &[
            ("factory/SPEC.md", &spec),
            ("factory/OPEN.md", &open),
            ("factory/BUILD-RULES.md", "1. no core\n"),
            ("factory/waves/9-x.json", "{"),
            ("factory/waves/10-x.json", "[]"),
        ],
    );
    let v = page.state();
    let wrong: Vec<&str> = v["wrong"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect();
    for (line, start) in wrong.iter().zip([
        "factory/SPEC.md:14: ",
        "factory/OPEN.md:16: ",
        "factory/BUILD-RULES.md:1: ",
        "factory/waves/",
    ]) {
        assert!(
            line.starts_with(start) && !line.contains("internal"),
            "{line}"
        );
    }
    assert_eq!(
        (wrong.len(), &v["wave"], &v["writable"]),
        (4, &json!(null), &json!(true))
    );
    page.click(&page.answer("S3", "blue"));
    assert!(
        page.c
            .text(&Note::Spec)
            .ends_with("- S8 [maybe] About internal-4711.\n")
    );
}

#[test]
fn a_project_without_notes_says_so() {
    let v = Page::new(Trouble::default(), &[]).state();
    assert_eq!(
        v,
        json!({ "spec": null, "open": null, "rules": null, "wave": null, "building": null, "changes": [], "wrong": [],
                "writable": true, "why_not": null })
    );
}

/// Only what both states have, and only what the page can switch.
#[test]
fn what_the_desk_writes_is_no_change_of_the_owner() {
    let page = Page::usual();
    page.c.change(&Note::Spec, |t| {
        t.replace(
            "- S2 [open] It has a search.",
            "- S2 [open] It finds words.\n- S9 [fixed] New.",
        )
        .replace("- S3 [open] Which color?", "- S3 [fixed] It is blue.")
        .replace("S1 [fixed, built]", "S1 [fixed]")
    });
    page.c.change(&Note::Open, |t| {
        t.replace("- A sound.\n", "")
            .replace("- A dark page.", "- A dark page.\n- One more.")
    });
    page.c
        .change(&wave(), |t| t.replace("Colors", "Many colors"));
    assert_eq!(page.state()["changes"], json!([]));
}
