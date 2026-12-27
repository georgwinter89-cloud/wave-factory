//! Points of the specification that are built, or that a wave is building.

use super::super::computer::Trouble;
use super::super::git;
use super::disk::{disk, named, state};
use super::taken::take;
use super::*;
use crate::computer::Computer;
use crate::demo::Invented;
use std::fs;

const DROPPED: &str = "- The program shall no longer do this, S1:\n  It keeps notes.\n  For agents: it was point S1 of factory/SPEC.md\n";

fn built(page: &Page, program: bool) -> Value {
    let mut change = take(page, "spec", "S1");
    change["program"] = json!(program);
    change
}

fn undo(v: &Value) -> Value {
    json!({ "do": "back", "file": "spec", "mark": v["spec"]["gone"][0]["mark"] })
}

#[test]
fn of_a_built_point_the_owner_says_what_the_program_shall_do() {
    let page = Page::usual();
    let (status, why) = page.refused(&take(&page, "spec", "S1"));
    assert!(
        status == 422 && why.contains("say whether it shall lose it"),
        "{why}"
    );
    page.click(&built(&page, false));
    assert_eq!(page.c.text(&Note::Open), OPEN);
    let v = page.click(&undo(&page.state()));
    assert_eq!(
        (page.texts(), &v["said"]),
        (
            vec![SPEC.into(), OPEN.into(), RULES.into(), WAVE.into()],
            &json!([])
        )
    );

    let v = page.click(&built(&page, true));
    let with = OPEN.replace(
        "- Titles get lost.\n",
        &format!("- Titles get lost.\n{DROPPED}"),
    );
    assert_eq!(page.c.text(&Note::Open), with);
    assert!(page.c.text(&Note::Spec).contains("\n\nGone: S1\n\n"));
    assert_eq!(v["changes"].as_array().unwrap().len(), 1);
    // The open point has no commit, so it goes with `Undo` of the other one alone.
    assert_eq!(v["open"]["groups"][0]["points"][1]["bin"], "new");
    let v = page.click(&undo(&v));
    assert_eq!(
        (page.texts(), &v["said"]),
        (
            vec![SPEC.into(), OPEN.into(), RULES.into(), WAVE.into()],
            &json!([])
        )
    );
}

/// It is somebody's words by then.
#[test]
fn an_open_point_that_was_changed_stays_when_the_other_comes_back() {
    let page = Page::usual();
    page.click(&built(&page, true));
    page.c.change(&Note::Open, |t| {
        t.replace("It keeps notes.", "It keeps notes, but not mine.")
    });
    let with = page.c.text(&Note::Open);
    let v = page.click(&undo(&page.state()));
    assert!(
        v["said"][0]
            .as_str()
            .unwrap()
            .contains("says something else than this point, so it stays"),
        "{}",
        v["said"]
    );
    assert!(is_still_lost(&v), "{}", v["said"]);
    assert_eq!(
        (page.c.text(&Note::Spec), page.c.text(&Note::Open)),
        (SPEC.into(), with)
    );

    // One that the owner moved is still the same.
    let page = Page::usual();
    page.click(&built(&page, true));
    page.click(&json!({ "do": "point", "mark": page.mark("The program shall"), "to": "later" }));
    page.click(&undo(&page.state()));
    assert_eq!(page.c.text(&Note::Open), OPEN);

    // Nor does one go that the commit has, and it is not made a second time.
    let open = OPEN.replace("- Titles get lost.\n", DROPPED);
    let page = Page::new(Trouble::default(), &[ALL[0], ("factory/OPEN.md", &open)]);
    page.click(&built(&page, true));
    assert_eq!(page.c.text(&Note::Open), open);
    let v = page.click(&undo(&page.state()));
    assert!(
        v["said"][0]
            .as_str()
            .unwrap()
            .contains("is committed already"),
        "{}",
        v["said"]
    );
    assert!(is_still_lost(&v), "{}", v["said"]);
    assert_eq!(page.c.text(&Note::Open), open);
}

/// Whether the owner hears that the next wave would remove what just came back.
fn is_still_lost(v: &Value) -> bool {
    let said = v["said"][0].as_str().unwrap_or_default();
    said.contains("the program shall still lose S1.")
}

/// Whatever its form is by then, somebody can still read it there and do it.
#[test]
fn an_open_point_that_cannot_be_read_any_more_is_not_passed_over() {
    let first = "- The program shall no longer do this, S1:\n";
    let agents = "  For agents: it was point S1 of factory/SPEC.md\n";
    for (old, new) in [
        (agents, format!("{agents}  For agents: src/a.rs\n")),
        (agents, format!("{agents}see a.rs\n")),
        (first, format!("<!-- never closed\n{first}")),
        ("## For the next wave\n", "## Some day\n".into()),
    ] {
        let page = Page::usual();
        page.click(&built(&page, true));
        page.c.change(&Note::Open, |t| t.replace(old, &new));
        let with = page.c.text(&Note::Open);
        assert!(with.contains(&new), "{with}");
        let v = page.click(&undo(&page.state()));
        let said = v["said"][0].as_str().unwrap_or_default();
        assert!(
            said.contains("cannot be read as a point for the next wave or for later, so it stays")
                && is_still_lost(&v),
            "{new}: {}",
            v["said"]
        );
        assert_eq!(
            (page.c.text(&Note::Spec), page.c.text(&Note::Open)),
            (SPEC.into(), with)
        );
    }
}

/// `Undo` finds the open point by the words of the commit. With others the program would be told to lose what is there again.
#[test]
fn a_built_point_with_other_words_than_the_commit_is_not_taken_out_of_the_program() {
    let spec = SPEC.replace("- S4 [fixed]", "- S4 [fixed, built]");
    let page = Page::new(Trouble::default(), &[("factory/SPEC.md", &spec), ALL[1]]);
    page.click(&page.answer("S4", "always"));
    let before = [Note::Spec, Note::Open].map(|n| page.c.text(&n));
    let mut click = take(&page, "spec", "S4");
    (click["lose"], click["program"]) = (json!(true), json!(true));
    let (status, why) = page.refused(&click);
    assert!(
        status == 422 && why.contains("take that change back first, or take only the point out"),
        "{status} {why}"
    );
    assert_eq!([Note::Spec, Note::Open].map(|n| page.c.text(&n)), before);
    // Each of the two ways that it names.
    click["program"] = json!(false);
    page.click(&click);
    page.click(&undo(&page.state()));
    assert_eq!(
        [Note::Spec, Note::Open].map(|n| page.c.text(&n)),
        [spec, OPEN.into()]
    );
    let mut click = take(&page, "spec", "S4");
    click["program"] = json!(true);
    page.click(&click);
    assert!(
        page.c
            .text(&Note::Open)
            .contains("shall no longer do this, S4:")
    );
    page.click(&undo(&page.state()));
    assert_eq!(page.c.text(&Note::Open), OPEN);

    // Whether it is fixed is no part of its words.
    let page = Page::usual();
    page.c.change(&Note::Spec, |t| {
        t.replace("S1 [fixed, built]", "S1 [open, built]")
    });
    let mut click = built(&page, true);
    click["lose"] = json!(true);
    page.click(&click);
    page.click(&undo(&page.state()));
    assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE]);
}

#[test]
fn the_open_point_speaks_the_language_of_the_project() {
    let of = |language: &str| {
        CONFIG.replacen(
            "[project]\n",
            &format!("[project]\nlanguage = \"{language}\"\n"),
            1,
        )
    };
    for (language, begin) in [
        ("de", "- Das soll das Programm nicht mehr tun, S1:\n"),
        ("en", "- The program shall no longer do this, S1:\n"),
        ("fr", "- The program shall no longer do this, S1:\n"),
    ] {
        let page = Page::configured(&of(language), Trouble::default(), &ALL);
        page.click(&built(&page, true));
        assert!(page.c.text(&Note::Open).contains(begin), "{language}");
        page.click(&undo(&page.state()));
        assert_eq!(page.c.text(&Note::Open), OPEN);
    }
    // Where nobody can say which one, nothing is guessed.
    let trouble = Trouble {
        no_text: true,
        ..Trouble::default()
    };
    let page = Page::new(trouble, &ALL);
    let (status, why) = page.refused(&built(&page, true));
    assert!(
        status == 422 && why.contains("the language of the project is not known"),
        "{why}"
    );
    assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE]);
}

/// OPEN.md first: nothing that the owner said is lost, whichever of the two cannot be written.
#[test]
fn both_files_change_or_none() {
    for file in ["factory/OPEN.md", "factory/SPEC.md"] {
        let trouble = Trouble {
            no_note: Some(file),
            ..Trouble::default()
        };
        let page = Page::new(trouble, &ALL);
        assert_eq!(
            page.refused(&built(&page, true)),
            (500, format!("cannot write {file}"))
        );
        assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE], "{file}");
        let wrote = page.c.written.lock().unwrap().len();
        assert_eq!(
            wrote,
            if file == "factory/SPEC.md" { 2 } else { 0 },
            "{file}"
        );
    }
    let page = Page::new(Trouble::default(), &ALL[..1]);
    let (status, why) = page.refused(&built(&page, true));
    assert!(
        status == 422 && why.contains("there is no factory/OPEN.md"),
        "{why}"
    );
    // Without it the point alone can go, and come back.
    let v = page.click(&built(&page, false));
    page.click(&undo(&v));
    assert_eq!(page.c.text(&Note::Spec), SPEC);
}

/// A computer on which the wave of this name has begun.
fn begun(notes: &[(&str, &str)], wave: &'static str) -> Invented {
    let root = Path::new("/home/alice/notes");
    Invented::new(root, CONFIG).with_notes(notes).building(wave)
}

fn on<T>(computer: &dyn Computer, work: impl Fn(&Desk) -> T) -> T {
    let red = &rules().red;
    work(&Desk { computer, red })
}

fn shown(computer: &dyn Computer) -> Value {
    on(computer, |desk| {
        serde_json::to_value(desk.answer()).unwrap()
    })
}

fn click(computer: &dyn Computer, id: &str) -> Result<(), String> {
    let v = shown(computer);
    let mut points = v["spec"]["points"].as_array().unwrap().iter();
    let point = points.find(|p| p["id"] == id).unwrap();
    let program = point["built"].as_bool().unwrap().then_some(false);
    let change = json!({ "do": "take", "file": "spec", "mark": point["mark"], "lose": true, "program": program });
    let body = json!({ "change": change }).to_string();
    match on(computer, |desk| save(desk, body.as_bytes())) {
        Ok(_) => Ok(()),
        Err(Refusal::Wrong(why)) => Err(why[0].text.clone()),
        Err(other) => panic!("{other:?}"),
    }
}

fn bins(v: &Value) -> Vec<(&str, &Value)> {
    let points = v["spec"]["points"].as_array().unwrap().iter();
    points
        .map(|p| (p["bin"].as_str().unwrap(), &p["wave"]))
        .collect()
}

#[test]
fn a_point_that_a_wave_is_building_stays() {
    let c = begun(&ALL, "002-looks");
    let v = shown(&c);
    let (free, looks) = (json!(null), json!("002-looks"));
    let (free, building) = (("free", &free), ("building", &looks));
    // S2 stands at a lane that is off.
    assert_eq!(bins(&v), [building, free, building, free, free, free]);
    for id in ["S1", "S3"] {
        let why = click(&c, id).unwrap_err();
        assert!(why.contains("wave 002-looks builds this point"), "{why}");
    }
    assert_eq!(c.note(&Note::Spec).unwrap().unwrap(), SPEC);
    click(&c, "S2").unwrap();
    // As long as it is only planned a point may go, and the wave says so.
    let page = Page::usual();
    page.click(&take(&page, "spec", "S3"));
    let problems = page.state()["wave"]["problems"].to_string();
    let part = "S3, which was taken out of factory/SPEC.md";
    assert!(problems.contains(part), "{problems}");
}

/// Every wave that has begun and is not merged, not only the newest one.
#[test]
fn an_earlier_wave_that_waits_for_its_merge_keeps_its_points() {
    let d = disk();
    named(&d, "001-first");
    let file = d.root().join("factory/waves/001-first.json");
    let text = fs::read_to_string(&file).unwrap();
    d.write(&file, &text.replace("\"S3\", \"S1\"", "\"S4\""));
    let free = json!(null);
    assert_eq!(bins(&state(&d)), vec![("free", &free); 6]);
    git(&d.root(), &["branch", "lane/CO-002-looks"]);
    git(&d.root(), &["branch", "lane/CO-001-first"]);
    let v = state(&d);
    let names = bins(&v).into_iter().map(|(_, wave)| wave.clone());
    let names: Vec<Value> = names.collect();
    let want = json!(["002-looks", null, "002-looks", "001-first", null, null]);
    assert_eq!(json!(names), want);
    // One that cannot be read could build any of them.
    d.write(&file, "{");
    let v = state(&d);
    assert_eq!(bins(&v)[1].0, "unsure");
    assert_eq!(v["building"]["wave"], "002-looks");
    let wrong = v["wrong"].as_array().unwrap();
    let start = "factory/waves/001-first.json: ";
    assert!(
        wrong.len() == 1 && wrong[0].as_str().unwrap().starts_with(start),
        "{wrong:?}"
    );
}

#[test]
fn where_nobody_can_tell_what_a_wave_builds_no_point_goes() {
    let notes = [ALL[0], ALL[1], ("factory/waves/001-first.json", "{")];
    let c = begun(&notes, "001-first");
    let why = click(&c, "S2").unwrap_err();
    assert!(
        why.contains("nobody can tell whether a wave builds this point: factory/waves/001"),
        "{why}"
    );
    let v = shown(&c);
    assert_eq!(v["wrong"].as_array().unwrap().len(), 1, "{}", v["wrong"]);
    // The open points are no part of a wave.
    assert_eq!(v["open"]["groups"][0]["points"][0]["bin"], "free");

    // Nor where nobody can tell which waves have begun.
    let d = disk();
    git(&d.root(), &["branch", "lane/CO-002-looks"]);
    d.write(&d.root().join("wave-factory.toml"), "[broken");
    assert_eq!(bins(&state(&d)), vec![("unsure", &json!(null)); 6]);
}
