//! Words of the owner that would break out of their entry.

use super::super::words::LONGEST;
use super::*;

const LURES: [&str; 25] = [
    "## Later",
    "# x",
    "- x",
    "- S9 [fixed] x",
    "* x",
    "+ x",
    "1. x",
    "17) x",
    "> x",
    "| a | b |",
    "=== x",
    "---",
    "<!-- x",
    "-->",
    "``` x",
    "~~~ x",
    "Answer (2027-01-01): x",
    "Answer: x",
    "Options: a | b",
    "How: x",
    "Says: x",
    "Was: rule 7",
    "For agents: x",
    "**x** y",
    "_ _ _",
];

/// How a file says it must not depend on what the words are: read again they are the same, and nothing else has changed.
#[track_caller]
fn stays_inside(words: &str) {
    let want = words.split_whitespace().collect::<Vec<_>>().join(" ");
    for text in shapes(
        "## A\n- S1 [open] What?\n  And then?\n- S2 [open] Two.\n\n## B\n- S3 [open] Three.\n",
    ) {
        let line = line_of(&text, "- S1", 0);
        let new = set_point(&text, line, true, Some(&on("2027-03-04", words))).unwrap();
        let read = spec(&new);
        assert_eq!((read.points.len(), read.wrong.len()), (3, 0), "{new}");
        assert_eq!(read.points[0].answer.as_ref().unwrap().text, want);
        guarded(&new);
        assert_eq!(set_point(&new, line, false, None).unwrap(), text);
    }
    for text in shapes("## To try by hand\n- [new] Do it.\n- [new] And this.\n\n## Later\n- x\n") {
        let line = line_of(&text, "- [new]", 0);
        let fails = Tried::Fails("2027-03-04".into());
        let new = set_try(&text, line, &fails, Some(words)).unwrap();
        let read = open(&new);
        assert_eq!((read.groups.len(), read.wrong.len()), (2, 0), "{new}");
        assert_eq!(
            read.groups[0].points[0].says.as_deref(),
            Some(want.as_str())
        );
        guarded(&new);
        assert_eq!(set_try(&new, line, &Tried::New, None).unwrap(), text);
    }
    // Right below the words of the agents, which must stay theirs.
    for text in shapes(
        "## Waiting for the owner\n- Which?\n  For agents: src/a.rs\n- And this?\n\n## Later\n- x\n",
    ) {
        let line = line_of(&text, "- Which", 0);
        let new = set_answer(&text, line, Some(&on("2027-03-04", words))).unwrap();
        let read = open(&new);
        assert_eq!((read.groups.len(), read.wrong.len()), (2, 0), "{new}");
        let point = &read.groups[0].points[0];
        assert_eq!(point.answer.as_ref().unwrap().text, want);
        assert_eq!(point.for_agents.as_deref(), Some("src/a.rs"));
        guarded(&new);
        assert_eq!(set_answer(&new, line, None).unwrap(), text);
    }
}

/// Markdown gives a meaning to the first word of a line, also of one that is set in: none of ours may have one.
#[track_caller]
fn guarded(text: &str) {
    let own = [
        "Answer (2027-03-04):",
        "Says:",
        "And then?",
        "For agents: src/a.rs",
    ];
    for line in text.lines().filter(|line| line.starts_with("  ")) {
        let words = line.trim_start();
        if own.iter().any(|own| words.starts_with(own)) {
            continue;
        }
        let first = words.split(' ').next().unwrap();
        for lure in LURES {
            assert_ne!(first, lure.split(' ').next().unwrap(), "{line}");
        }
    }
}

#[test]
fn no_words_can_leave_their_entry() {
    for lure in LURES {
        stays_inside(lure);
        stays_inside(&format!(
            "yes\n{lure}\r\n\r\n{lure}\rand\u{2028}{lure}\u{85}{lure}"
        ));
        stays_inside(&format!("`{lure}` ```\n{lure}"));
        // Wherever the line is wrapped, the words come right behind it.
        for length in 60..120 {
            stays_inside(&format!(
                "{} {lure} {}",
                "x".repeat(length),
                "wort ".repeat(30)
            ));
        }
    }
}

#[test]
fn long_lines_are_wrapped() {
    let text = "## Waiting for the owner\n- What?\n";
    let words = "größer ".repeat(100);
    let new = set_answer(text, 2, Some(&on("2027-03-04", &words))).unwrap();
    let widths: Vec<usize> = new.lines().map(|l| l.chars().count()).collect();
    assert!(
        widths.len() > 6 && widths.iter().all(|w| *w <= 120),
        "{widths:?}"
    );
}

#[test]
fn the_length_has_an_end_and_there_must_be_words() {
    let text = "## Waiting for the owner\n- What?\n";
    let set = |words: &str| set_answer(text, 2, Some(&on("2027-03-04", words)));
    assert!(set(&"ö".repeat(LONGEST)).is_ok());
    for bad in [
        "ö".repeat(LONGEST + 1),
        String::new(),
        " \n\t".into(),
        "a\0b".into(),
        "\u{1b}[2J".into(),
    ] {
        assert!(matches!(set(&bad), Err(Refusal::Words(_))), "{bad:?}");
    }
    let tried = "## To try by hand\n- [new] x\n";
    let empty = set_try(tried, 2, &Tried::New, Some(" "));
    assert!(matches!(empty, Err(Refusal::Words(_))));
}
