//! The open point that says what the program shall lose.

use super::*;

const OPEN: &str = "# O\n\n## For the next wave\n- x\n\n## Later\n- y\n";

fn point(entry: &str) -> Point {
    let read = spec(&format!("## A\n{entry}"));
    assert_eq!(read.wrong, []);
    read.points.into_iter().next().unwrap()
}

#[test]
fn it_holds_the_whole_point_in_the_language_of_the_project() {
    let asked = point(
        "- S6 [fixed, built] What happens\n  at the end?\n\n  - this\n    or that\n\n  ```\n  x\n    y\n  ```\n  Or not?\n  Answer (2027-01-02): a line,\n  no more\n",
    );
    for (language, first) in [
        ("de", "- Das soll das Programm nicht mehr tun, S6:"),
        ("en", "- The program shall no longer do this, S6:"),
        ("fr", "- The program shall no longer do this, S6:"),
    ] {
        for text in shapes(OPEN) {
            let new = drop_from_program(&text, &asked, language).unwrap();
            let (went, _) = changed(&text, &new);
            assert!(went.is_empty() && new.contains(first), "{new}");
            let read = open(&new);
            let made = &read.groups[0].points[1];
            assert_eq!(made.text, format!("{}\n{}", &first[2..], asked.whole()));
            assert_eq!(
                made.for_agents.as_deref(),
                Some("it was point S6 of factory/SPEC.md")
            );
            assert_eq!(dropped(&new, &asked), Dropped::Same(made.place.line));
            // Taken out again, nothing of it is left.
            assert_eq!(take_out_open(&new, made.place.line).unwrap(), text);
        }
    }
}

#[test]
fn it_is_known_again_as_long_as_nobody_changed_it() {
    let its = point("- S6 [fixed, built] One\n  two.\n");
    let new = drop_from_program(OPEN, &its, "de").unwrap();
    assert_eq!(dropped(OPEN, &its), Dropped::Never);
    assert_eq!(
        dropped(&new, &point("- S7 [fixed, built] One\n  two.\n")),
        Dropped::Never
    );
    assert_eq!(dropped(&new.replace("two.", "2."), &its), Dropped::Changed);
    assert_eq!(
        dropped(&new.replace("  For agents", "  More.\n  For agents"), &its),
        Dropped::Changed
    );
    // A switch is no change of its words.
    let line = line_of(&new, "- Das soll", 0);
    let later = move_point(&new, line, Target::Later).unwrap();
    assert!(matches!(dropped(&later, &its), Dropped::Same(_)));
}

/// Nobody may take such a one for gone: it still says that the program shall lose the point.
#[test]
fn one_that_cannot_be_read_as_an_open_point_is_told_from_none() {
    let its = point("- S6 [fixed, built] One.\n");
    let new = drop_from_program(OPEN, &its, "de").unwrap();
    for (old, with) in [
        ("factory/SPEC.md\n", "factory/SPEC.md\n  For agents: a.rs\n"),
        ("factory/SPEC.md\n", "factory/SPEC.md\nsee a.rs\n"),
        ("- Das soll", "<!-- never closed\n- Das soll"),
        ("- Das soll", "* Das soll"),
        ("## For the next wave", "## Some day"),
    ] {
        let text = new.replace(old, with);
        assert!(
            text != new && dropped(&text, &its) == Dropped::Unread,
            "{text}"
        );
        assert_eq!(
            dropped(&text, &point("- S7 [fixed, built] One.\n")),
            Dropped::Never
        );
    }
}

/// Better none than one that says something else.
#[test]
fn a_point_that_cannot_be_told_there_is_refused() {
    for (entry, part) in [
        (
            "- S6 [fixed, built] One\n  For agents: a.rs\n",
            "a line `For agents:` of its own",
        ),
        ("- S6 [fixed, built] ``` x\n  ```\n  y\n  ```\n", "by hand"),
        ("- S6 [fixed, built] <!-- x\n  y\n", "by hand"),
    ] {
        let why = drop_from_program(OPEN, &point(entry), "en")
            .unwrap_err()
            .to_string();
        assert!(why.contains(part), "{entry}: {why}");
    }
    assert!(
        drop_from_program(
            "## Later\n<!--\n",
            &point("- S6 [fixed, built] One\n"),
            "en"
        )
        .is_err()
    );
    let made = drop_from_program("# O\n", &point("- S6 [fixed, built] One\n"), "en").unwrap();
    assert_eq!(
        made,
        "# O\n\n## For the next wave\n\n- The program shall no longer do this, S6:\n  One\n  For agents: it was point S6 of factory/SPEC.md\n"
    );
}
