//! Changes inside an entry. Each is made in a file of every shape, and taken back.

use super::*;

const SPEC: &str = "\
# Spec

<!--
- S1 [open] Not this one?
-->

## Seiten
- S1 [open] Für jede Datei eine Seite.
- S2 [open, built] Wohin?

  ```
- S3 [open] Nor this one?
  ```
  <!-- a note -->
- S3 [open] Wohin damit, größer als eine Zeile und
    weiter gesetzt?
- S4 [bad] Another form.

## Fehler
- S5 [open] Wohin damit, größer als eine Zeile und
    weiter gesetzt?
- S6 [fixed] Decided.
- S7 [open] The last one?
";

#[test]
fn a_question_gets_fixed_with_an_answer_and_open_takes_it_out() {
    // The one with code and a comment is asked last in its text, so its text does not end with a question mark.
    for text in shapes(SPEC) {
        for id in ["S3", "S5", "S7"] {
            // The first S3 stands in a block of code.
            let nth = usize::from(id == "S3");
            let line = line_of(&text, &format!("- {id} "), nth);
            let answer = on("2027-03-04", "in den Ordner,  der\n\nübrig ist");
            let new = set_point(&text, line, true, Some(&answer)).unwrap();
            let point = spec(&new).points.into_iter().find(|p| p.id() == id);
            let point = point.unwrap();
            assert!(point.fixed);
            let want = on("2027-03-04", "in den Ordner, der übrig ist");
            assert_eq!(point.answer, Some(want));
            let (went, came) = changed(&text, &new);
            // Its first line, and in a file without a last line end the one that got one.
            assert!(
                went.len() <= 2 && came.len() <= went.len() + 1,
                "{went:?} {came:?}"
            );
            assert_eq!(new.ends_with('\n'), text.ends_with('\n'));
            assert_eq!(set_point(&new, line, false, None).unwrap(), text, "{id}");
        }
    }
}

#[test]
fn a_proposal_gets_fixed_and_open_again_and_what_is_built_stays_so() {
    for text in shapes(SPEC) {
        let line = line_of(&text, "- S1 [open] F", 0);
        let new = set_point(&text, line, true, None).unwrap();
        assert_eq!(new, text.replace("S1 [open] F", "S1 [fixed] F"));
        assert_eq!(set_point(&new, line, false, None).unwrap(), text);
        assert_eq!(set_point(&text, line, false, None).unwrap(), text);
        let built = line_of(&text, "- S2 ", 0);
        let new = set_point(&text, built, true, None).unwrap();
        assert_eq!(new, text.replace("S2 [open, built]", "S2 [fixed, built]"));
    }
}

#[test]
fn an_answer_can_be_changed_and_is_kept_when_none_is_given() {
    let text = "## A\n- S1 [fixed] What?\n    Answer (2027-03-04): one,\n    long ago\n- S2 [open] Next.\n";
    assert_eq!(set_point(text, 2, true, None).unwrap(), text);
    let new = set_point(text, 2, true, Some(&on("2027-03-05", "two"))).unwrap();
    let want = "## A\n- S1 [fixed] What?\n    Answer (2027-03-05): two\n- S2 [open] Next.\n";
    assert_eq!(new, want);
}

#[test]
fn what_does_not_fit_is_refused() {
    let answer = on("2027-03-04", "yes");
    let at = |start| line_of(SPEC, start, 0);
    let refused = [
        set_point(SPEC, at("- S7 "), true, None),
        set_point(SPEC, at("- S7 "), false, Some(&answer)),
        set_point(SPEC, at("- S6 "), true, Some(&answer)),
        set_point(SPEC, at("- S7 "), true, Some(&on("4 March", "yes"))),
    ];
    for one in refused {
        assert!(matches!(one, Err(Refusal::Unfit(_))), "{one:?}");
    }
    let Err(Refusal::Entry(why)) = set_point(SPEC, at("- S4 "), true, None) else {
        panic!("an entry of another form is changed");
    };
    assert!(why.contains("want `- S<number>"), "{why}");
    for line in [0, 1, 4, 12, 999] {
        let none = set_point(SPEC, line, true, None);
        assert!(matches!(none, Err(Refusal::Entry(_))), "{line}: {none:?}");
    }
}

const OPEN: &str = "\
# Offen

## Waiting for the owner

- Gleich?
- Gleich?
  Options: ja | nein

  <!-- since Tuesday -->
- Keep it?
  Answer (2027-03-01): no
  Options: yes | no
- Gleich?

## Later
- Gleich?

## To try by hand
- [new] Starte es.
- [new] Starte es.
  How: `run`

  ```
  - [new] Starte es.
  ```
- [fails 2027-03-01] Größe ändern.
  Says: es flackert
  How: am Rand ziehen
- [new] Zuletzt.
";

#[test]
fn a_point_that_waits_gets_an_answer_and_loses_it() {
    for text in shapes(OPEN) {
        for nth in 0..3 {
            let line = line_of(&text, "- Gleich?", nth);
            let new = set_answer(&text, line, Some(&on("2027-03-04", "nein, größer"))).unwrap();
            let (went, came) = changed(&text, &new);
            assert_eq!((went.len(), came.len()), (0, 1), "{went:?} {came:?}");
            assert!(came[0].starts_with("  Answer (2027-03-04): nein, größer"));
            assert_eq!(set_answer(&new, line, None).unwrap(), text);
        }
        // In its place, before the options.
        let line = line_of(&text, "- Keep it?", 0);
        let new = set_answer(&text, line, Some(&on("2027-03-04", "yes"))).unwrap();
        assert_eq!(new, text.replace("(2027-03-01): no", "(2027-03-04): yes"));
        let without = set_answer(&text, line, None).unwrap();
        let (went, came) = changed(&text, &without);
        assert_eq!((went.len(), came.len()), (1, 0), "{went:?} {came:?}");
        let elsewhere = set_answer(&text, line_of(&text, "- Gleich?", 3), None);
        assert!(matches!(elsewhere, Err(Refusal::Unfit(_))));
    }
}

#[test]
fn a_try_gets_its_state_and_the_owner_s_words() {
    let works = Tried::Works("2027-03-04".into());
    let fails = Tried::Fails("2027-03-04".into());
    for text in shapes(OPEN) {
        for (start, nth) in [
            ("- [new] Starte", 0),
            ("- [new] Starte", 1),
            ("- [new] Zul", 0),
        ] {
            let line = line_of(&text, start, nth);
            let new = set_try(&text, line, &fails, Some("bleibt\nstehen")).unwrap();
            let read = open(&new);
            let mut points = read.groups.iter().flat_map(|g| &g.points);
            let point = points.find(|p| p.place.line == line).unwrap();
            assert_eq!(point.tried, Some(fails.clone()));
            assert_eq!(point.says.as_deref(), Some("bleibt stehen"));
            assert_eq!(set_try(&new, line, &Tried::New, None).unwrap(), text);
        }
        // No words take out those from before, and `How` stays.
        let line = line_of(&text, "- [fails", 0);
        let new = set_try(&text, line, &works, None).unwrap();
        let read = open(&new);
        let point = read.groups[2].points.iter().find(|p| p.place.line == line);
        let point = point.unwrap();
        assert_eq!(
            (point.says.as_ref(), point.tried.as_ref()),
            (None, Some(&works))
        );
        assert_eq!(point.how.as_deref(), Some("am Rand ziehen"));
        // With the date it had, the way back gives the same file.
        let back = set_try(
            &new,
            line,
            &Tried::Fails("2027-03-01".into()),
            Some("es flackert"),
        );
        assert_eq!(open(&back.unwrap()).groups[2].points.len(), 4);
        let undated = set_try(&text, line, &Tried::Works("today".into()), None);
        assert!(matches!(undated, Err(Refusal::Unfit(_))));
        let other = set_try(&text, line_of(&text, "- Keep", 0), &works, None);
        assert!(matches!(other, Err(Refusal::Unfit(_))));
    }
}

/// What comes behind a block that is never closed cannot be read, so nothing may be written there.
#[test]
fn a_change_that_cannot_be_read_again_is_none() {
    let text = "## Waiting for the owner\n- One\n  ```\n  never closed\n";
    let new = set_answer(text, 2, Some(&on("2027-03-04", "yes")));
    let Err(Refusal::Unfit(why)) = new else {
        panic!("{new:?}");
    };
    assert!(why.contains("by hand"), "{why}");
}
