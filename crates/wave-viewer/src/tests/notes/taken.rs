//! Points that the owner takes out and brings back.

use super::super::computer::Trouble;
use super::*;

pub fn take(page: &Page, file: &str, text: &str) -> Value {
    json!({ "do": "take", "file": file, "mark": page.mark(text), "lose": false, "program": null })
}

/// The points that were taken out, as the page gets them.
fn gone(v: &Value, file: &str) -> Vec<(String, u64)> {
    let all = v[file]["gone"].as_array().unwrap().iter();
    all.map(|p| {
        (
            p["text"].as_str().unwrap().into(),
            p["at"].as_u64().unwrap(),
        )
    })
    .collect()
}

/// Its way back, by the beginning of its text.
fn back(v: &Value, file: &str, text: &str) -> Value {
    let mut all = v[file]["gone"].as_array().unwrap().iter();
    let its = all.find(|p| p["text"].as_str().unwrap().starts_with(text));
    json!({ "do": "back", "file": file, "mark": its.expect(text)["mark"] })
}

fn bin(v: &Value, text: &str) -> Value {
    let groups = v["open"]["groups"].as_array().unwrap().iter();
    let points = groups.flat_map(|g| g["points"].as_array().unwrap());
    let mut all = points.chain(v["spec"]["points"].as_array().unwrap());
    let its = all.find(|p| p["text"].as_str().unwrap().starts_with(text));
    its.expect(text)["bin"].clone()
}

#[test]
fn a_point_goes_and_comes_back_and_is_a_change_until_then() {
    for (file, note, text, at) in [
        ("open", Note::Open, "Titles", 0),
        ("open", Note::Open, "A dark page.", 0),
        ("open", Note::Open, "Which font?", 0),
        ("open", Note::Open, "Which color?", 1),
        ("open", Note::Open, "Delete it.", 1),
        ("spec", Note::Spec, "It has a search.", 1),
        ("spec", Note::Spec, "Which color", 2),
        ("spec", Note::Spec, "May it", 3),
        ("spec", Note::Spec, "Where does", 5),
    ] {
        // Alone, because the same words stand in both files.
        let file_of = if file == "open" { ALL[1] } else { ALL[0] };
        let page = Page::new(Trouble::default(), &[file_of]);
        let before = page.c.text(&note);
        let v = page.click(&take(&page, file, text));
        assert!(!page.c.text(&note).contains(&format!("] {text}")), "{text}");
        let [(its, place)] = &gone(&v, file)[..] else {
            panic!("{}", v[file]["gone"]);
        };
        assert!(its.starts_with(text) && *place == at, "{its} {place}");
        assert_eq!(v["wrong"], json!([]));
        let change = &v["changes"][0];
        assert_eq!(
            (&change["kind"], &change["from"], &change["to"]),
            (
                &json!("gone"),
                &json!({ "out": false }),
                &json!({ "out": true })
            )
        );
        let undo = back(&v, file, text);
        assert_eq!(change["undo"], undo);
        assert_eq!(v["changes"].as_array().unwrap().len(), 1);
        // Also from a page that was loaded anew.
        assert_eq!(page.state()[file], v[file]);
        let v = page.click(&undo);
        assert_eq!((page.c.text(&note), &v["changes"]), (before, &json!([])));
        assert_eq!(page.refused(&undo).0, 409, "it is there again");
    }
}

/// Neighbours one after another, each at its old place.
#[test]
fn several_that_are_gone_stand_where_they_stood() {
    let page = Page::usual();
    for id in ["S4", "S3", "S5"] {
        page.click(&take(&page, "spec", id));
    }
    let v = page.state();
    assert!(
        page.c
            .text(&Note::Spec)
            .contains("\n\nGone: S3, S4, S5\n\n")
    );
    let places: Vec<u64> = gone(&v, "spec").into_iter().map(|(_, at)| at).collect();
    assert_eq!(
        places,
        [2, 2, 2],
        "before S6, the only one left in its area"
    );
    let v = page.click(&take(&page, "spec", "S6"));
    let places: Vec<u64> = gone(&v, "spec").into_iter().map(|(_, at)| at).collect();
    assert_eq!(
        places,
        [2, 2, 2, 2],
        "behind the last one of the area above"
    );
    let gone = v["spec"]["gone"][2].clone();
    assert_eq!(
        (&gone["id"], &gone["area"], &gone["fixed"], &gone["text"]),
        (
            &json!("S5"),
            &json!("Looks"),
            &json!(true),
            &json!("Runs on •••.")
        )
    );
    for text in ["Runs", "Which", "Where", "May"] {
        page.click(&back(&page.state(), "spec", text));
    }
    assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE]);
}

/// What the commit cannot give back is asked about, and what nothing can give back stays.
#[test]
fn what_would_be_lost_is_said_before_and_what_cannot_come_back_stays() {
    let page = Page::new(Trouble::default(), &ALL[..2]);
    page.click(&page.answer("S3", "blue"));
    page.click(&json!({ "do": "point", "mark": page.mark("Titles"), "to": "later" }));
    page.c.change(&Note::Open, |t| {
        t.replace(
            "- Titles",
            "- Twice.\n- Twice.\n- Of today.\n- A sound.\n- Titles",
        )
    });
    page.c
        .change(&Note::Spec, |t| format!("{t}- S7 [open] Of today, too.\n"));
    let v = page.state();
    for (text, want) in [
        ("Which color?", "changed"),
        ("Titles", "changed"),
        ("A dark page.", "free"),
        ("Of today.", "new"),
        // It has a group of the project's own in the commit, and none could be put back there.
        ("A sound.", "twice"),
        ("Twice.", "twice"),
        ("Of today, too", "new"),
        ("It has", "free"),
    ] {
        let of_spec = v["spec"]["points"].as_array().unwrap().iter();
        let mut of_spec = of_spec.filter(|p| p["text"].as_str().unwrap().starts_with(text));
        let is = of_spec
            .next()
            .map_or_else(|| bin(&v, text), |p| p["bin"].clone());
        assert_eq!(is, want, "{text}");
    }
    let before = [Note::Spec, Note::Open].map(|n| page.c.text(&n));
    for (file, text, part) in [
        ("spec", "S3", "changed since the last commit"),
        ("open", "Titles", "changed since the last commit"),
        ("open", "Of today.", "the desk has to commit it first"),
        ("spec", "S7", "the desk has to commit it first"),
    ] {
        let mut click = take(&page, file, text);
        let (status, why) = page.refused(&click);
        assert!(status == 422 && why.contains(part), "{status} {why}");
        click["lose"] = json!(true);
        if part.contains("desk") {
            assert_eq!(page.refused(&click), (422, why));
        }
    }
    let twice = &v["open"]["groups"][1]["points"][1];
    assert_eq!(twice["text"], "Twice.");
    let click = json!({ "do": "take", "file": "open", "mark": twice["mark"], "lose": true, "program": null });
    assert!(page.refused(&click).1.contains("two entries"));
    assert_eq!([Note::Spec, Note::Open].map(|n| page.c.text(&n)), before);

    // Said and done: it comes back as the commit has it.
    for (file, text) in [("spec", "S3"), ("open", "Titles")] {
        let mut click = take(&page, file, text);
        click["lose"] = json!(true);
        page.click(&click);
    }
    let v = page.state();
    page.click(&back(&v, "spec", "Which color?"));
    page.click(&back(&v, "open", "Titles"));
    assert!(
        page.c
            .text(&Note::Spec)
            .contains("- S3 [open] Which color?\n- S4")
    );
    assert!(
        page.c
            .text(&Note::Open)
            .contains("## For the next wave\n- Titles get lost.\n")
    );
}

#[test]
fn a_twin_in_the_other_group_or_only_in_the_commit_has_its_bin_off() {
    let open = OPEN.replace("- A dark page.\n", "- A dark page.\n- Titles get lost.\n");
    let page = Page::new(Trouble::default(), &[("factory/OPEN.md", &open)]);
    page.c
        .change(&Note::Open, |t| t.replacen("- Titles get lost.\n", "", 1));
    let (status, why) = page.refused(&take(&page, "open", "Titles"));
    assert!(
        status == 422 && why.contains("another point says exactly this"),
        "{why}"
    );
}

/// Without a commit nothing could come back.
#[test]
fn without_a_commit_there_is_no_bin_that_works() {
    let page = Page::new(Trouble::default(), &[]);
    let v = page.state();
    assert_eq!([&v["spec"], &v["open"]], [&json!(null), &json!(null)]);
    let d = super::super::Disk::configured();
    d.write(&d.root().join("factory/SPEC.md"), SPEC);
    d.write(&d.root().join("factory/OPEN.md"), OPEN);
    let v = super::disk::state(&d);
    for text in ["It keeps", "Titles", "Delete"] {
        assert_eq!(bin(&v, text), "new", "{text}");
    }
    assert_eq!(
        [&v["spec"]["gone"], &v["open"]["gone"]],
        [&json!([]), &json!([])]
    );
}

/// The mark is that of what the page read; the file may say something else by now.
#[test]
fn a_file_that_was_changed_meanwhile_keeps_what_the_others_wrote() {
    for (file, note, text, id) in [
        ("spec", Note::Spec, "It has a search.", "S2"),
        ("open", Note::Open, "Titles", "Titles"),
    ] {
        let page = Page::usual();
        let click = take(&page, file, id);
        page.c.change(&note, |t| {
            t.replacen("\n\n", "\n\nWritten meanwhile.\n\n", 1)
        });
        let with = page.c.text(&note);
        page.click(&click);
        // Again while the point is away: it comes back between its neighbours, and all else stays.
        page.c.change(&note, |t| format!("{t}\nAnd below.\n"));
        page.click(&back(&page.state(), file, text));
        assert_eq!(page.c.text(&note), format!("{with}\nAnd below.\n"));

        let page = Page::usual();
        let click = take(&page, file, id);
        page.c
            .change(&note, |t| t.replace(text, &format!("Not so: {text}")));
        let before = page.texts();
        assert_eq!(
            page.refused(&click),
            (409, "this entry was changed or is gone".into())
        );
        assert_eq!(page.texts(), before);
    }
}

/// Two windows, or the owner and the desk.
#[test]
fn of_two_clicks_at_once_none_is_lost_and_none_is_done_twice() {
    let without = |line: &'static str| {
        let new = move |t: &str| t.replace(line, "");
        Box::new(new) as Box<dyn Fn(&str) -> String + Send>
    };
    // The same point: the second click finds nothing any more.
    let page = Page::usual();
    let click = take(&page, "open", "Titles");
    *page.c.meanwhile.lock().unwrap() = vec![(Note::Open, without("- Titles get lost.\n"))];
    assert_eq!(page.refused(&click).0, 409);
    assert_eq!(
        page.c.text(&Note::Open),
        OPEN.replace("- Titles get lost.\n", "")
    );
    // Its neighbour: both are gone, and both come back.
    let page = Page::usual();
    let click = take(&page, "open", "Which font?");
    let other = "- Which color?\n  Answer (2026-01-02): green\n";
    *page.c.meanwhile.lock().unwrap() = vec![(Note::Open, without(other))];
    let v = page.click(&click);
    assert_eq!(gone(&v, "open").len(), 2);
    for text in ["Which font?", "Which color?"] {
        page.click(&back(&v, "open", text));
    }
    assert_eq!(page.c.text(&Note::Open), OPEN);
    // Two ways back.
    let v = page.click(&take(&page, "open", "Titles"));
    let undo = back(&v, "open", "Titles");
    page.click(&undo);
    assert_eq!(page.refused(&undo).0, 409);
    assert_eq!(page.c.text(&Note::Open), OPEN);
}

#[test]
fn what_has_no_bin_is_not_taken_out() {
    let open = OPEN.replace(
        "  How: `notes add`\n",
        "  How: `notes add`\n  <!-- of the desk -->\n",
    );
    let page = Page::new(Trouble::default(), &[ALL[0], ("factory/OPEN.md", &open)]);
    let mark = |text: &str| page.mark(text);
    let taking = |file: &str, mark: String| json!({ "do": "take", "file": file, "mark": mark, "lose": true, "program": null });
    for (change, status, part) in [
        (taking("open", mark("A sound.")), 422, "not taken out here"),
        (taking("open", mark("**Every")), 422, "not taken out here"),
        (taking("open", mark("Write a")), 422, "is a comment"),
        (taking("open", mark("S2")), 409, "changed or is gone"),
        (
            taking("rules", mark("Titles")),
            422,
            "no change of the notes",
        ),
        (
            json!({ "do": "take", "file": "open", "mark": mark("Titles") }),
            422,
            "no change of the notes",
        ),
        (
            json!({ "do": "back", "file": "open", "mark": mark("Titles") }),
            409,
            "is there again",
        ),
        (
            json!({ "do": "back", "file": "spec", "mark": mark("S2") }),
            409,
            "is there again",
        ),
        (
            json!({ "do": "take", "file": "open", "mark": mark("Titles"), "lose": false, "program": true }),
            422,
            "no part of the program",
        ),
        (
            json!({ "do": "take", "file": "spec", "mark": mark("S2"), "lose": false, "program": true }),
            422,
            "nothing for it to lose",
        ),
        (
            json!({ "do": "take", "file": "spec", "mark": mark("S2"), "lose": false, "program": false }),
            422,
            "nothing for it to lose",
        ),
    ] {
        let (is, why) = page.refused(&change);
        assert!(is == status && why.contains(part), "{change}: {is} {why}");
    }
    assert!(page.c.written.lock().unwrap().is_empty());
    // Neither by an agent, nor in a file that is locked.
    for trouble in [
        Trouble {
            agent: true,
            ..Trouble::default()
        },
        Trouble {
            locked: true,
            ..Trouble::default()
        },
    ] {
        let page = Page::new(trouble, &ALL);
        assert_eq!(page.refused(&take(&page, "open", "Titles")).0, 403);
        assert_eq!(page.refused(&take(&page, "spec", "S2")).0, 403);
        assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE]);
    }
}

/// The commit has the point, and yet nothing could be put back from it: in its file a comment is never closed.
#[test]
fn a_point_stays_when_the_way_back_would_be_refused() {
    let open = format!("{OPEN}\n<!-- never closed\n");
    let page = Page::new(Trouble::default(), &[("factory/OPEN.md", &open)]);
    page.c
        .change(&Note::Open, |t| t.replace("\n<!-- never closed\n", ""));
    let (status, why) = page.refused(&take(&page, "open", "Titles"));
    assert!(
        status == 422 && why.contains("could not be brought back from the last commit"),
        "{status} {why}"
    );
    assert_eq!(page.c.text(&Note::Open), OPEN);
}
