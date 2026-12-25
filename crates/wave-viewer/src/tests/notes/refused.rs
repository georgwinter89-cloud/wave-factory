//! Clicks on what is another thing by now, on what cannot be, and beside somebody else who writes.

use super::super::computer::Trouble;
use super::*;

/// What the page has read may be old; the click goes to the entry and to nothing else.
#[test]
fn a_change_elsewhere_in_the_file_stays_and_one_at_the_entry_refuses_the_click() {
    let page = Page::usual();
    let clicks = [
        (page.answer("S3", "blue"), Note::Spec, "Which color?"),
        (
            json!({ "do": "answer", "mark": page.mark("Which font?"), "text": "Sans" }),
            Note::Open,
            "Which font?",
        ),
        (
            json!({ "do": "rule", "mark": page.mark("**Every"), "holds": true }),
            Note::Open,
            "**Every",
        ),
        (
            json!({ "do": "rule", "mark": page.mark("**Never"), "holds": false }),
            Note::Rules,
            "**Never",
        ),
    ];
    for (change, note, entry) in clicks {
        let page = Page::usual();
        page.c
            .change(&note, |t| t.replace("\n\n", "\n\nWritten meanwhile.\n\n"));
        page.click(&change);
        assert!(
            page.c.text(&note).contains("Written meanwhile."),
            "{change}"
        );

        let page = Page::usual();
        page.c
            .change(&note, |t| t.replace(entry, &format!("{entry} Or not?")));
        let before = page.texts();
        assert_eq!(
            page.refused(&change),
            (409, "this entry was changed or is gone".into()),
            "{change}"
        );
        assert_eq!(page.texts(), before);
    }
    // Of a wave the goal and the lanes' long texts may change, but nothing that is switched.
    let page = Page::usual();
    let change = page.lane("FO", true);
    page.c.change(&wave(), |t| t.replace("\"x\"", "\"y\""));
    page.click(&change);
    assert!(page.c.text(&wave()).contains("\"y\""));
    assert_eq!(page.refused(&change).0, 409, "the wave is another one now");
    let mut other = page.lane("FO", false);
    other["wave"] = json!("003-other");
    assert_eq!(page.refused(&other).0, 409);
}

#[test]
fn whoever_writes_at_the_same_moment_loses_nothing() {
    let page = Page::usual();
    let add = |note: Note, text: &'static str| {
        let new = move |t: &str| t.replacen("\n\n", &format!("\n\n{text}\n\n"), 1);
        page.c.meanwhile.lock().unwrap().push((note, Box::new(new)));
    };
    add(Note::Spec, "Second.");
    add(Note::Spec, "First.");
    page.click(&page.answer("S3", "blue"));
    let text = page.c.text(&Note::Spec);
    for part in ["First.", "Second.", "): blue\n"] {
        assert_eq!(text.matches(part).count(), 1, "{part}: {text}");
    }
    // The second file of a rule: the first one is taken back and then written anew.
    let rule = json!({ "do": "rule", "mark": page.mark("**Every"), "holds": true });
    // Taking back is a write as well, and nobody comes between that.
    let mut meanwhile = page.c.meanwhile.lock().unwrap();
    meanwhile.push((
        Note::Open,
        Box::new(|t: &str| t.replacen("\n\n", "\n\nThird.\n\n", 1)),
    ));
    meanwhile.push((Note::Spec, Box::new(str::to_string)));
    drop(meanwhile);
    page.click(&rule);
    assert!(
        page.c.text(&Note::Open).contains("Third.") && !page.c.text(&Note::Open).contains("Every")
    );
    assert_eq!(page.c.text(&Note::Rules).matches("Every error").count(), 1);

    // Somebody who never stops wins, and the owner hears of it.
    let click = page.answer("S3", "red");
    let writes = |_| {
        (
            Note::Spec,
            Box::new(|t: &str| format!("{t}\n")) as Box<dyn Fn(&str) -> String + Send>,
        )
    };
    *page.c.meanwhile.lock().unwrap() = (0..50).map(writes).collect();
    let (status, why) = page.refused(&click);
    assert!(
        status == 409 && why.contains("all the time"),
        "{status} {why}"
    );
    // What changes the entry itself at the last moment is not written over.
    let entry = |t: &str| t.replace("Which color?", "Which color, then?");
    *page.c.meanwhile.lock().unwrap() = vec![(Note::Spec, Box::new(entry))];
    assert_eq!(page.refused(&page.answer("S3", "red")).0, 409);
    assert!(page.c.text(&Note::Spec).contains("Which color, then?"));
}

#[test]
fn a_rule_is_never_in_one_file_only_by_half() {
    for (file, text, holds) in [
        ("factory/OPEN.md", "**Every", true),
        ("factory/BUILD-RULES.md", "**Every", true),
        ("factory/OPEN.md", "**Search", false),
        ("factory/BUILD-RULES.md", "**Search", false),
    ] {
        let page = Page::new(
            Trouble {
                no_note: Some(file),
                ..Trouble::default()
            },
            &ALL,
        );
        let change = json!({ "do": "rule", "mark": page.mark(text), "holds": holds });
        assert_eq!(page.refused(&change), (500, format!("cannot write {file}")));
        assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE], "{file} {holds}");
    }
    // The second file fails, and somebody changes the first one before it is taken back: what they wrote stays, and the
    // owner hears that the rule is in both.
    let page = Page::new(
        Trouble {
            no_note: Some("factory/OPEN.md"),
            ..Trouble::default()
        },
        &ALL,
    );
    let rule = json!({ "do": "rule", "mark": page.mark("**Every"), "holds": true });
    let others = |t: &str| format!("{t}\nOf somebody else.\n");
    let same = |note: Note| {
        (
            note,
            Box::new(str::to_string) as Box<dyn Fn(&str) -> String + Send>,
        )
    };
    // The first one last: nothing before the two writes, then the change.
    *page.c.meanwhile.lock().unwrap() = vec![
        (Note::Rules, Box::new(others)),
        same(Note::Spec),
        same(Note::Spec),
    ];
    let (status, why) = page.refused(&rule);
    assert_eq!(status, 500);
    for part in [
        "cannot write factory/OPEN.md",
        "what was written to factory/BUILD-RULES.md before it stays",
        "factory/BUILD-RULES.md was changed a moment ago",
    ] {
        assert!(why.contains(part), "{why}");
    }
    let rules = page.c.text(&Note::Rules);
    assert!(rules.contains("Of somebody else.") && rules.contains("3. **Every error"));
    assert_eq!(page.c.text(&Note::Open), OPEN);

    let page = Page::new(Trouble::default(), &ALL[..2]);
    let (status, why) =
        page.refused(&json!({ "do": "rule", "mark": page.mark("**Every"), "holds": true }));
    assert!(
        status == 422 && why.contains("there is no factory/BUILD-RULES.md"),
        "{why}"
    );
}

#[test]
fn of_two_entries_that_say_the_same_none_is_changed() {
    let spec = format!("{SPEC}- S7 [open] New.\n- S7 [open] New, too.\n");
    let open = OPEN.replace("- A dark page.\n", "- A dark page.\n- Titles get lost.\n");
    let rules =
        format!("{RULES}3. **Every error names its line.** *Why: nobody wants to search.*\n");
    let page = Page::new(
        Trouble::default(),
        &[
            ALL[3],
            ("factory/SPEC.md", &spec),
            ("factory/OPEN.md", &open),
            ("factory/BUILD-RULES.md", &rules),
        ],
    );
    let v = page.state();
    let groups = &v["open"]["groups"];
    let mark = &groups[0]["points"][0]["mark"];
    assert_eq!(mark, &groups[1]["points"][1]["mark"]);
    let (status, why) = page.refused(&json!({ "do": "point", "mark": mark, "to": "later" }));
    assert!(status == 409 && why.contains("two entries"), "{why}");
    // A rule that is proposed again while it holds: a click counts, but nobody can say what it changed.
    let v =
        page.click(&json!({ "do": "rule", "mark": groups[5]["points"][0]["mark"], "holds": true }));
    assert_eq!(v["changes"], json!([]));
    // The reader takes neither of two points with one number.
    assert!(
        v["wrong"][0]
            .as_str()
            .unwrap()
            .contains("S7 is there twice"),
        "{}",
        v["wrong"]
    );
}

#[test]
fn what_cannot_be_is_told_and_changes_nothing() {
    let page = Page::usual();
    let m = |text: &str| page.mark(text);
    for (change, status, part) in [
        (
            json!({ "do": "spec", "mark": m("S3"), "fixed": true }),
            422,
            "it gets fixed with an answer",
        ),
        (
            json!({ "do": "spec", "mark": m("S2"), "fixed": true, "answer": "x" }),
            422,
            "no question",
        ),
        (
            json!({ "do": "spec", "mark": m("S4"), "fixed": false, "answer": "x" }),
            422,
            "no answer",
        ),
        (
            json!({ "do": "point", "mark": m("Which font?"), "to": "next" }),
            422,
            "can be moved",
        ),
        (
            json!({ "do": "point", "mark": m("A sound."), "to": "next" }),
            422,
            "can be moved",
        ),
        (
            json!({ "do": "point", "mark": m("Titles"), "to": "waiting" }),
            422,
            "no change of the notes",
        ),
        (
            json!({ "do": "answer", "mark": m("Titles"), "text": "x" }),
            422,
            "waits for the owner",
        ),
        (
            json!({ "do": "try", "mark": m("Titles"), "state": "new" }),
            422,
            "to try by hand",
        ),
        (
            json!({ "do": "rule", "mark": m("Titles"), "holds": true }),
            422,
            "no proposed build rule",
        ),
        (
            json!({ "do": "rule", "mark": m("**Every"), "holds": false }),
            409,
            "changed or is gone",
        ),
        (
            json!({ "do": "spec", "mark": m("Titles"), "fixed": true }),
            409,
            "changed or is gone",
        ),
        (
            json!({ "do": "spec", "mark": "", "fixed": true }),
            409,
            "changed or is gone",
        ),
        (page.size(Some("huge")), 422, "no change of the notes"),
        (json!({ "do": "start" }), 422, "no change of the notes"),
        (
            json!({ "do": "spec", "mark": m("S2"), "fixed": true, "file": "/etc/passwd" }),
            422,
            "no change of the notes",
        ),
        (json!(null), 422, "no change of the notes"),
    ] {
        let (is, why) = page.refused(&change);
        assert!(is == status && why.contains(part), "{change}: {is} {why}");
    }
    assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE]);
    assert!(page.c.written.lock().unwrap().is_empty());
}

#[test]
fn an_agent_and_a_file_that_is_locked_change_nothing() {
    for (trouble, why) in [
        (
            Trouble {
                agent: true,
                ..Trouble::default()
            },
            "settings.agent",
        ),
        (
            Trouble {
                locked: true,
                ..Trouble::default()
            },
            "settings.file",
        ),
    ] {
        let page = Page::new(trouble, &ALL);
        let v = page.state();
        assert_eq!(
            (&v["writable"], &v["why_not"]),
            (&json!(false), &json!(why))
        );
        assert_eq!(page.refused(&page.answer("S3", "blue")), (403, why.into()));
        assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE]);
    }
}
