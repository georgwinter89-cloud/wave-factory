//! Points that are taken out, and come back from the last commit.

use super::super::lines::{Span, scan};
use super::numbers::orders;
use super::*;

const OPEN: &str = "\
# Open

Words above. <!-- in the line -->

## For the next wave

- Titles get lost,
  größer als vorher.

  - a list

  ```
  # code
  ```
  For agents: a.rs,
  b.rs
- Two files.

## Later
- A search.
- A dark page.
- A sound.
<!-- of the group -->

## Waiting for the owner
- Which font?
  Options: Sans | Serif
  Answer: yes

## To try by hand

- [fails 2027-03-04] Delete it.
  How: `rm`
  Says: it stays

## Ideas
- A sound of rain.

## Proposed build rules
- **Every error.** *Why: x.*
";

const LOOSE: &str =
    "# O\n\n## Later\n\n- One.\n\n- Two.\n\n- Three.\n\n- Four.\n\n## Other\n\n- x\n";

const SPEC: &str = "\
# Spec

Words.

## Goal
- S1 [fixed, built] It keeps notes.
- S3 [open] Which color?

  More of it.

## Looks

- S2 [fixed] May it blink?
  Answer (2027-01-02): never,
  not once
- S7 [open] Four.
- S5 [fixed] Five.
";

/// One kind of file, so that every test goes through both.
struct File {
    take: fn(&str, usize) -> Result<String, Refusal>,
    back: fn(&str, &str, usize) -> Result<String, Refusal>,
    /// The lines on which points begin that can be taken out, and what each of them is known by.
    points: fn(&str) -> Vec<(usize, String)>,
    /// What went since the commit, by the same.
    gone: fn(&str, &str) -> Vec<(usize, String)>,
}

const OF_SPEC: File = File {
    take: take_out_point,
    back: bring_back_point,
    points: |text| {
        let points = spec(text).points.into_iter();
        points.map(|p| (p.place.line, p.id())).collect()
    },
    gone: |now, then| {
        let points = gone_points(now, then).into_iter();
        points.map(|p| (p.place.line, p.id())).collect()
    },
};

const OF_OPEN: File = File {
    take: take_out_open,
    back: bring_back_open,
    points: |text| {
        use GroupKind::*;
        let groups = open(text).groups.into_iter();
        let groups = groups.filter(|g| matches!(g.kind, Next | Later | Waiting | Try));
        let points = groups.flat_map(|g| g.points);
        points.map(|p| (p.place.line, p.text)).collect()
    },
    gone: |now, then| {
        let points = gone_open(now, then).into_iter();
        points.map(|(_, p)| (p.place.line, p.text)).collect()
    },
};

impl File {
    #[track_caller]
    fn out(&self, now: &str, key: &str) -> String {
        let points = (self.points)(now);
        let (line, _) = points.iter().find(|(_, k)| k == key).expect(key);
        (self.take)(now, *line).unwrap_or_else(|e| panic!("{key}: {e}\n{now}"))
    }

    #[track_caller]
    fn undo(&self, now: &str, then: &str, key: &str) -> String {
        let gone = (self.gone)(now, then);
        let (line, _) = gone.iter().find(|(_, k)| k == key).expect(key);
        (self.back)(now, then, *line).unwrap_or_else(|e| panic!("{key}: {e}\n{now}"))
    }
}

/// Each point alone: the first, one in the middle, the last and the only one of its group, in every shape of a file.
#[test]
fn a_point_goes_with_all_its_lines_and_comes_back_byte_for_byte() {
    let tight = "## A\n- S1 [fixed] One.\n- S4 [open] Two.\n";
    let above = "Words\n<!-- c -->\n## A\n- S1 [fixed] One.\n## B\n- S4 [open] Two.\n\nGone.\n";
    let bare = "## A\n- S1 [open] a\n";
    let noted =
        "# S\n\nGone: S6, S9\n\n## A\n- S1 [fixed] One.\n- S7 [open] Two.\n- S12 [open] Three.\n";
    for (kind, files) in [
        (OF_OPEN, vec![OPEN, LOOSE]),
        (OF_SPEC, vec![SPEC, tight, above, bare, noted]),
    ] {
        for text in files.into_iter().flat_map(shapes) {
            for (line, key) in (kind.points)(&text) {
                let bytes = Span::from(&scan(&text), line - 1).bytes(&scan(&text));
                let entry = &text[bytes];
                let new = kind.out(&text, &key);
                assert!(!new.contains(entry), "{new}");
                let (went, came) = changed(&text, &new);
                // Empty lines count nowhere: the line of the numbers brings some.
                let filled = |lines: Vec<&str>| -> Vec<String> {
                    let lines = lines
                        .into_iter()
                        .map(|l| l.trim_end().trim_start_matches('\u{feff}').to_string());
                    lines.filter(|l| !l.is_empty()).collect()
                };
                let (went, mut came) = (filled(went), filled(came));
                came.retain(|l| !l.starts_with("Gone: "));
                // Without a last line end, the line above the entry loses its own.
                let is_right = |line: &String| {
                    line.starts_with("Gone: ")
                        || entry.contains(line.as_str())
                        || came.contains(line)
                };
                assert!(
                    went.iter().all(is_right) && came.len() <= 1,
                    "{went:?} {came:?}"
                );
                assert_eq!((kind.gone)(&new, &text), [(line, key.clone())]);
                assert_eq!(kind.undo(&new, &text, &key), text, "over\n{new}");
            }
        }
    }
}

/// Neighbours too, and all of a group: whatever goes first and whatever comes back first, the file is the same.
#[test]
fn several_points_go_and_come_back_in_any_order() {
    for (kind, file, keys) in [
        (OF_OPEN, OPEN, ["A search.", "A dark page.", "A sound."]),
        (OF_OPEN, LOOSE, ["One.", "Two.", "Three."]),
        (OF_OPEN, LOOSE, ["Two.", "Three.", "Four."]),
        (OF_SPEC, SPEC, ["S2", "S7", "S5"]),
        (OF_SPEC, SPEC, ["S1", "S3", "S5"]),
    ] {
        for text in shapes(file) {
            for down in orders(&keys) {
                let mut gone = text.clone();
                for key in &down {
                    gone = kind.out(&gone, key);
                }
                for up in orders(&keys) {
                    let mut now = gone.clone();
                    for key in &up {
                        now = kind.undo(&now, &text, key);
                    }
                    assert_eq!(now, text, "{down:?} {up:?} over\n{gone}");
                }
            }
        }
    }
}

#[test]
fn the_group_stays_when_its_last_point_goes() {
    let new = take_out_open("## Later\n- a\n\n## Other\n", 2).unwrap();
    assert_eq!(new, "## Later\n\n## Other\n");
    let new = take_out_point("# S\n\n## A\n- S1 [fixed] a\n", 4).unwrap();
    assert_eq!(new, "# S\n\nGone: S1\n\n## A\n");
}

/// Somebody wrote there meanwhile: then it stands beside the neighbour that is left.
#[test]
fn a_point_comes_back_beside_its_neighbour_when_others_came_or_moved() {
    let then = "## For the next wave\n- x\n\n## Later\n- a\n- b\n- c\n\n## Other\n";
    let out = |text: &str, key: &str| OF_OPEN.out(text, key);
    let back = |now: &str, key: &str| OF_OPEN.undo(now, then, key);
    let came = out(then, "b").replace("- a\n", "- a\n- new\n");
    assert_eq!(
        back(&came, "b"),
        "## For the next wave\n- x\n\n## Later\n- a\n- b\n- new\n- c\n\n## Other\n"
    );
    // The one above it is gone as well: before the one below it.
    let came = out(&out(then, "a"), "b").replace("- c\n", "- new\n- c\n");
    assert_eq!(texts(&back(&came, "b"), "Later"), ["new", "b", "c"]);
    // The switch moved the one above it: the file is as if only that had happened.
    let moved = move_point(then, 5, Target::Next).unwrap();
    assert_eq!(back(&out(&moved, "b"), "b"), moved);
    // Nothing of the group is left but something new.
    let mut now = then.to_string();
    for key in ["a", "b", "c"] {
        now = out(&now, key);
    }
    let now = now.replace("## Later\n", "## Later\n- new\n");
    assert_eq!(texts(&back(&now, "b"), "Later"), ["new", "b"]);
    // Nor the group: it is made, as for a point that moves.
    let now = "## For the next wave\n- x\n\n## Other\n";
    let new = back(now, "b");
    assert_eq!(
        new,
        "## For the next wave\n- x\n\n## Other\n\n## Later\n- b\n"
    );
    // Nobody knows where the area of a specification belongs.
    let then = "# S\n\n## A\n- S1 [open] a\n\n## B\n- S2 [open] b\n";
    let now = "# S\n\nGone: S1\n\n## B\n- S2 [open] b\n";
    let why = bring_back_point(now, then, 4).unwrap_err().to_string();
    assert!(why.contains("`## A`, below which S1 stood"), "{why}");
}

/// Two switches or an editor can turn the neighbours round. The point stands behind the one that was above it, and the bin of
/// one that is still there works, too.
#[test]
fn a_point_comes_back_when_its_neighbours_changed_places() {
    let then = "## For the next wave\n- a\n- x\n- b\n\n## Later\n- c\n";
    let moved = |text: &str| {
        let line = line_of(text, "- a", 0);
        let later = move_point(text, line, Target::Later).unwrap();
        move_point(&later, line_of(&later, "- a", 0), Target::Next).unwrap()
    };
    for then in shapes(then) {
        let back = OF_OPEN.undo(&moved(&OF_OPEN.out(&then, "x")), &then, "x");
        assert_eq!(texts(&back, "For the next wave"), ["b", "a", "x"]);
        let now = moved(&then);
        assert_eq!(texts(&now, "For the next wave"), ["x", "b", "a"]);
        let back = OF_OPEN.undo(&OF_OPEN.out(&now, "x"), &then, "x");
        assert_eq!(texts(&back, "For the next wave"), ["b", "a", "x"]);
    }
    let then = "# S\n\n## A\n- S1 [open] a\n- S2 [open] b\n- S3 [open] c\n\n## B\n- S4 [open] d\n";
    let now = "# S\n\nGone: S2\n\n## A\n- S3 [open] c\n- S1 [open] a\n\n## B\n- S4 [open] d\n";
    assert_eq!(
        OF_SPEC.undo(now, then, "S2"),
        "# S\n\n## A\n- S3 [open] c\n- S1 [open] a\n- S2 [open] b\n\n## B\n- S4 [open] d\n"
    );
}

#[test]
fn a_file_with_other_line_ends_than_the_commit_keeps_its_own() {
    for (kind, then, key) in [(OF_OPEN, OPEN, "Which font?"), (OF_SPEC, SPEC, "S2")] {
        let now = then.replace('\n', "\r\n");
        assert_eq!(kind.undo(&kind.out(&now, key), then, key), now);
        assert_eq!(kind.undo(&kind.out(then, key), &now, key), then);
    }
    assert!(is_same_entry("- a\r\n  b", "- a\n  b") && !is_same_entry("- a\n  b", "- a b"));
}

#[test]
fn what_does_not_belong_to_the_point_makes_it_stay() {
    let refused = |text: &str, line: usize| {
        let why = match text.starts_with("## A") {
            true => take_out_point(text, line),
            false => take_out_open(text, line),
        };
        why.unwrap_err().to_string()
    };
    for (text, part) in [
        ("## Later\n- a\n  <!-- c -->\n- b\n", "line 3 is a comment"),
        (
            "## Later\n- a\n  <!-- c\n  d -->\n  e\n",
            "line 3 is a comment",
        ),
        ("## Later\n- a\n<!-- c -->\n  b\n", "line 3 is a comment"),
        (
            "## A\n- S1 [open] a\n\n<!-- c -->\n\n  b\n",
            "line 4 is a comment",
        ),
        (
            "## Later\n- a\n  ```\n- S1 x\n  ```\n",
            "line 4 stands inside",
        ),
        ("## Later\n- a\n```\nx\n```\n  b\n", "line 3 stands inside"),
        ("## Later\n- a\n\n<!-- c\n", "never closed"),
        ("## A\n- S1 [open] a\n\n```\n", "never closed"),
        ("## Ideas\n- a\n", "are not taken out here"),
        (
            "## Proposed build rules\n- **a.** b\n",
            "are not taken out here",
        ),
        ("## Later\n- a\nb\n", "no entry"),
        ("## To try by hand\n- [soon] a\n", "another form"),
        ("## A\n- S1 [maybe] a\n", "another form"),
        ("## Later\n\n- a\n", "no entry"),
    ] {
        let why = refused(text, 2);
        assert!(why.contains(part), "{text}: {why}");
    }
    // Below the point it belongs to nobody, and stays.
    let new = take_out_open("## Later\n- a\n<!-- c -->\n- b\n", 2).unwrap();
    assert_eq!(new, "## Later\n<!-- c -->\n- b\n");
}

/// Else the page would offer to bring it back, and it would be there twice.
#[test]
fn a_point_that_is_there_in_another_form_or_group_is_not_gone() {
    for (old, new) in [
        ("- S7 [open] Four.", "- S7 [opn] Four."),
        ("- S7 [open] Four.", "- S 7 [open] Four."),
        ("- S7 [open] Four.", "S7 [open] Four."),
        ("- S7 [open] Four.", "  - S7 [open] Four."),
        (
            "- S7 [open] Four.",
            "- S7 [open] Another.\n- S7 [open] Four.",
        ),
        ("- S7 [open] Four.", "- S7 [fixed, built] In other words."),
        ("- S5 [fixed] Five.\n", "- S5 [fixed] Five.\n<!-- never\n"),
    ] {
        let now = SPEC.replace(old, new);
        assert_ne!(now, SPEC);
        assert_eq!(gone_points(&now, SPEC), [], "{new}");
    }
    for (old, new) in [
        ("- [fails 2027-03-04] Delete it.", "- [broken] Delete it."),
        ("- A dark page.", "A dark page."),
        (
            "- A search.\n- A dark page.\n",
            "- A dark page.\n- A search.\n",
        ),
        ("- A sound of rain.", "- A sound of rain.\n- A search."),
    ] {
        let now = OPEN.replace(old, new);
        assert_ne!(now, OPEN);
        assert_eq!(gone_open(&now, OPEN), [], "{new}");
    }
    // It moved into a group of the project's own.
    let now = OPEN
        .replace("- A search.\n", "")
        .replace("## Ideas\n", "## Ideas\n- A search.\n");
    assert_eq!(gone_open(&now, OPEN), []);
    // Taken out by hand, without a word about its number, it can come back all the same.
    let now = SPEC.replace("- S7 [open] Four.\n", "");
    assert_eq!(OF_SPEC.undo(&now, SPEC, "S7"), SPEC);
    // Of two that say the same nobody can tell which one went.
    let then = "## Later\n- a\n\n## For the next wave\n- a\n";
    assert_eq!(gone_open("## Later\n\n## For the next wave\n", then), []);
    // Neither those that have no bin.
    assert_eq!(
        gone_open("", "## Ideas\n- a\n\n## Proposed build rules\n- **b.** c\n"),
        []
    );
}

#[test]
fn only_what_is_gone_comes_back() {
    for now in [SPEC, "# S\n"] {
        let why = bring_back_point(now, SPEC, 3).unwrap_err();
        assert!(matches!(why, Refusal::Entry(_)), "{why}");
    }
    assert!(bring_back_point(SPEC, SPEC, 6).is_err());
    assert!(bring_back_open(OPEN, OPEN, 17).is_err());
    let open_end = format!("{OPEN}<!--\n");
    assert!(bring_back_open("## Later\n", &open_end, 17).is_err());
    assert!(bring_back_open(&open_end.replace("- Two files.\n", ""), OPEN, 17).is_err());
}

/// Words that look like something else, wherever they stand in the entry.
#[test]
fn hostile_words_stay_whole() {
    for lure in [
        "## Later",
        "- x",
        "Gone: S1",
        "Answer: x",
        "-->",
        "> x",
        "Options: a | b",
        "| a |",
    ] {
        let then = format!("## Later\n- first\n- a\n  {lure}\n  b\n- last\n");
        for text in shapes(&then) {
            let line = line_of(&text, "- a", 0);
            let new = take_out_open(&text, line).unwrap();
            assert!(!new.contains(lure) || lure == "## Later", "{new}");
            assert_eq!(bring_back_open(&new, &text, line).unwrap(), text);
        }
        let then = format!("# S\n\n## A\n- S1 [open] first\n- S2 [open] a\n  {lure}\n  b\n");
        // One that is set in is a point of another form, and that stands in the answer.
        for text in shapes(&then)
            .into_iter()
            .filter(|_| !lure.starts_with("Answer"))
        {
            let line = line_of(&text, "- S2", 0);
            let new = take_out_point(&text, line).unwrap();
            assert_eq!(bring_back_point(&new, &text, line).unwrap(), text);
        }
    }
}
