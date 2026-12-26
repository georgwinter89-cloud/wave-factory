//! An answer in OPEN.md that somebody typed by hand, without a date. In SPEC.md the date stays required.

use super::*;

fn undated(text: &str) -> Reply {
    Reply {
        date: None,
        text: text.into(),
    }
}

/// The only point of a file whose group waits for the owner, below which these lines stand.
#[track_caller]
fn asked(below: &str) -> OpenPoint {
    let read = open(&format!("## Waiting for the owner\n- Keep it?\n{below}"));
    assert_eq!(read.wrong, [], "{below}");
    read.groups[0].points[0].clone()
}

#[test]
fn an_answer_without_a_date_counts_wherever_it_stands() {
    for (below, answer) in [
        ("  Answer: yes\n", "yes"),
        ("  Really.\n  Answer: yes\n", "yes"),
        ("  Options: a | b\n  Answer: yes\n", "yes"),
        (
            "  Options: a | b\n  For agents: x.rs\n  Answer: yes\n",
            "yes",
        ),
        ("  Answer:yes\n  Options: a | b\n", "yes"),
        (
            "  For agents: x.rs\n    Answer: yes,\n    all of it\n  Options: a | b\n",
            "yes, all of it",
        ),
    ] {
        let point = asked(below);
        assert_eq!(point.answer, Some(undated(answer)), "{below}");
        let has = |word: &str| below.contains(word);
        let options = if has("Options") { &["a", "b"][..] } else { &[] };
        assert_eq!(point.options, options, "{below}");
        let agents = has("For agents").then_some("x.rs");
        assert_eq!(point.for_agents.as_deref(), agents, "{below}");
        assert!(!point.text.contains("yes"), "{below}");
    }
    // A point has one answer, and nobody can say which of two counts.
    let twice = "## Waiting for the owner\n- Keep it?\n  Answer (2027-03-04): no\n  Answer: yes\n";
    let wrong = &open(twice).wrong[0];
    assert_eq!(wrong.line, 4);
    assert!(wrong.what.contains("at most one line `Answer`"));
}

/// The owner sees them in the text, and not as a part of a choice, of an answer or of what is folded away.
#[test]
fn what_only_looks_like_an_answer_stays_out_of_every_value() {
    for near in [
        "Answer yes",
        "Answer (yesterday): yes",
        "Answer:",
        "Answer: ",
        "Answer:\n  yes",
        "Answer (2027-03-04) yes",
    ] {
        for above in [
            "",
            "  Options: a | b\n",
            "  For agents: x.rs\n",
            "  Answer (2027-03-01): no\n",
            "  Answer: no\n",
        ] {
            let point = asked(&format!("{above}  {near}\n"));
            let shown = near.replace("\n  ", "\n");
            assert_eq!(
                point.text,
                format!("Keep it?\n{}", shown.trim_end()),
                "{above}"
            );
            // The value above it is the one that stands there without that line.
            let alone = asked(above);
            assert_eq!(point.options, alone.options, "{near}");
            assert_eq!(point.for_agents, alone.for_agents, "{near}");
            assert_eq!(point.answer, alone.answer, "{near}");
        }
    }
    // Words that begin alike are nobody's answer.
    let point = asked("  Options: a | b or\n  Answers.rs\n");
    assert_eq!(point.options, ["a", "b or Answers.rs"]);
}

#[test]
fn only_a_point_that_waits_for_the_owner_has_one() {
    for group in [
        "For the next wave",
        "Later",
        "To try by hand",
        "Ideas",
        "Proposed build rules",
    ] {
        let mark = match group {
            "To try by hand" => "[new] ",
            "Proposed build rules" => "**x** ",
            _ => "",
        };
        let read = open(&format!("## {group}\n- {mark}Keep it?\n  Answer: yes\n"));
        assert_eq!(read.wrong, [], "{group}");
        let point = &read.groups[0].points[0];
        assert!(point.text.ends_with("Keep it?\nAnswer: yes"), "{group}");
        assert_eq!(point.answer, None, "{group}");
    }
}

#[test]
fn the_specification_still_wants_the_date() {
    for near in ["Answer: yes", "Answer:", "Answer (yesterday): yes"] {
        let read = spec(&format!("## A\n- S1 [fixed] Keep it?\n  {near}\n"));
        assert!(read.points.is_empty(), "{near}");
        let want = Wrong {
            line: 3,
            what: "want `Answer (<yyyy-mm-dd>): <text>`".into(),
        };
        assert_eq!(read.wrong, [want], "{near}");
    }
    // There a line that goes on with such words is a part of the answer, as before.
    let read =
        spec("## A\n- S1 [fixed] Keep it?\n  Answer (2027-03-04): yes, the\n  Answer stays\n");
    let answer = read.points[0].answer.as_ref().unwrap();
    assert_eq!(answer.text, "yes, the Answer stays");
}

const TYPED: &str = "\
# Open

## Waiting for the owner
- Below the text?
  Answer: yes
- Below the choices?
  Options: yes | no
  <!-- a note -->
    Answer: yes
- Below the words for agents?
  For agents: x.rs
  Answer: yes

- Before the rest?
  Answer: yes
  Options: yes | no
- Without one?
  Options: yes | no

## Later
- z
";

#[test]
fn a_click_changes_it_and_takes_it_back_byte_for_byte() {
    for text in shapes(TYPED) {
        for start in [
            "- Below the t",
            "- Below the c",
            "- Below the w",
            "- Before",
        ] {
            let line = line_of(&text, start, 0);
            let its = text.match_indices("Answer: yes").map(|(at, _)| at);
            let after = text.find(start).unwrap();
            let at = its.into_iter().find(|at| *at > after).unwrap();
            let end = at + "Answer: yes".len();

            let new = set_answer(&text, line, Some(&on("2027-03-04", "no,  not\nyet"))).unwrap();
            let want = "Answer (2027-03-04): no, not yet";
            assert_eq!(new, format!("{}{want}{}", &text[..at], &text[end..]));

            // The whole line goes, with the end of the one above it.
            let without = set_answer(&text, line, None).unwrap();
            let above = text[..at].trim_end().len();
            assert_eq!(without, format!("{}{}", &text[..above], &text[end..]));
        }
        let line = line_of(&text, "- Without", 0);
        assert_eq!(set_answer(&text, line, None).unwrap(), text);
    }
}

/// Nobody has changed anything, so nobody has answered today, and no line is wrapped anew.
#[test]
fn the_same_words_write_nothing() {
    let long = "word ".repeat(600);
    for typed in ["yes,  all\n  of it", long.trim_end()] {
        for date in ["", " (2027-03-01)"] {
            let text = format!("## Waiting for the owner\n- Keep it?\n  Answer{date}: {typed}\n");
            let shown = open(&text).groups[0].points[0].answer.clone().unwrap().text;
            for same in [typed, &shown] {
                let new = set_answer(&text, 2, Some(&on("2027-03-04", same))).unwrap();
                assert_eq!(new, text);
            }
        }
    }
}
