//! Which bins are on, and what the page is told of a point that is not as the last commit has it.

use super::super::computer::Trouble;
use super::taken::{back, bin, take};
use super::*;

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

/// The page tells of the values that a switch changes one by one. Of anything else it has to know that there is something.
#[test]
fn what_no_switch_changes_is_told_beside_what_one_does() {
    let page = Page::usual();
    page.click(&page.answer("S4", "always"));
    page.click(&page.answer("S6", "at home"));
    page.click(&json!({ "do": "point", "mark": page.mark("Titles"), "to": "later" }));
    page.click(&json!({ "do": "answer", "mark": page.mark("Which font?"), "text": "Sans" }));
    page.c.change(&Note::Spec, |t| {
        let line = "- S2 [open] It has a search.\n";
        t.replace(line, "")
            .replace("## Looks\n", &format!("## Looks\n{line}"))
            .replace(
                "- S1 [fixed, built] It keeps",
                "- S1 [open, built] It never loses",
            )
            .replace("- S4 [fixed] May it", "- S4 [fixed] Shall it")
    });
    page.c.change(&Note::Open, |t| {
        t.replace("  Options: Sans | Serif", "  Options: Serif")
            .replace("- A dark page.\n", "")
            .replace(
                "## Waiting for the owner\n",
                "## Waiting for the owner\n- A dark page.\n",
            )
            .replace("  How: `notes add`\n", "  How: `notes new`\n")
            .replace("  Says: it stays\n", "  Says: it goes\n")
    });
    let v = page.state();
    let groups = v["open"]["groups"].as_array().unwrap().iter();
    let points = groups.flat_map(|g| g["points"].as_array().unwrap());
    let all: Vec<&Value> = points
        .chain(v["spec"]["points"].as_array().unwrap())
        .collect();
    for (text, more) in [
        ("It never", true),
        // It stands below another heading, and `Undo` would put it below the old one.
        ("It has a search.", true),
        ("Shall it", true),
        ("Where does it run?", false),
        ("Titles", false),
        ("Which font?", true),
        ("A dark page.", true),
        ("Write a note.", true),
        ("Delete it.", false),
    ] {
        let its = |p: &&&Value| p["text"].as_str().unwrap().starts_with(text);
        let p = all.iter().find(its).expect(text);
        assert_eq!(
            (&p["bin"], &p["more"]),
            (&json!("changed"), &json!(more)),
            "{text}"
        );
    }
    // The move alone is asked about, too.
    let (status, why) = page.refused(&take(&page, "spec", "S2"));
    assert!(
        status == 422 && why.contains("changed since the last commit"),
        "{why}"
    );
}

/// What `changes` tells already is not hinted at a second time.
#[test]
fn a_switch_alone_leaves_nothing_more_to_tell() {
    let page = Page::usual();
    page.click(&json!({ "do": "answer", "mark": page.mark("Which font?"), "text": "Sans" }));
    page.click(
        &json!({ "do": "try", "mark": page.mark("Write a note."), "state": "works", "says": null }),
    );
    page.c.change(&Note::Spec, |t| {
        t.replace("S1 [fixed, built]", "S1 [open, built]")
    });
    let v = page.state();
    let groups = v["open"]["groups"].as_array().unwrap().iter();
    let points = groups.flat_map(|g| g["points"].as_array().unwrap());
    let all = points.chain(v["spec"]["points"].as_array().unwrap());
    let changed = all.filter(|p| p["bin"] == "changed");
    let changed: Vec<_> = changed.map(|p| (&p["text"], &p["more"])).collect();
    let texts = ["Which font?", "Write a note.", "It keeps notes."].map(|text| json!(text));
    assert_eq!(changed, texts.each_ref().map(|text| (text, &json!(false))));
}

/// It has a group of the project's own in the commit, and none could be put back there.
#[test]
fn a_point_that_the_commit_has_only_in_a_group_without_bins_stays() {
    let page = Page::usual();
    page.c.change(&Note::Open, |t| {
        t.replace("- A sound.\n", "")
            .replace("- A dark page.\n", "- A dark page.\n- A sound.\n")
    });
    assert_eq!(bin(&page.state(), "A sound."), "new");
    let mut click = take(&page, "open", "A sound.");
    click["lose"] = json!(true);
    let (status, why) = page.refused(&click);
    assert!(
        status == 422 && why.contains("the desk has to commit it first"),
        "{why}"
    );
}

/// No switch moves a point from what waits to what comes later, so none is offered to take it back.
#[test]
fn a_move_that_no_switch_makes_has_no_way_back_among_the_changes() {
    let open = "# Open\n\n## Later\n- A sound.\n\n## Waiting for the owner\n- A name?\n";
    let page = Page::new(Trouble::default(), &[("factory/OPEN.md", open)]);
    page.c.change(&Note::Open, |t| {
        t.replace("- A name?\n", "")
            .replace("- A sound.\n", "- A sound.\n- A name?\n")
    });
    let v = page.state();
    // The move did happen, and the page knows of it.
    let moved = &v["open"]["groups"][0]["points"][1];
    assert_eq!([&moved["text"], &moved["bin"]], ["A name?", "changed"]);
    assert_eq!(v["changes"], json!([]));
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
