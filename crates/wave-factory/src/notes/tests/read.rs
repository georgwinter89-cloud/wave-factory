//! What the reader takes for an entry, and what it names.

use super::*;

fn lines(wrong: &[Wrong]) -> Vec<usize> {
    wrong.iter().map(|w| w.line).collect()
}

#[test]
fn a_point_has_a_number_a_state_and_a_text() {
    let text = "# Spec\n\nWords.\n\n## Seiten\n- S1 [fixed, built] Für jede Datei\n  eine Seite.\n\
                - S12 [open] In `site`.\n\n## Fehler\n- S3 [fixed] Was dann?\n  Answer (2027-03-04): fragen,\n  \
                nicht raten\n- S4 [open, built] Und dann?\n\n## Later on\n";
    let read = spec(text);
    assert_eq!(read.wrong, []);
    let [one, two, three, four] = &read.points[..] else {
        panic!("{read:?}");
    };
    assert_eq!((one.id().as_str(), one.area.as_str()), ("S1", "Seiten"));
    assert_eq!(one.text, "Für jede Datei\neine Seite.");
    assert!(one.fixed && one.built && !one.is_question());
    assert_eq!(one.place.line, 6);
    let bytes = &text[one.place.bytes.clone()];
    assert_eq!(bytes, "- S1 [fixed, built] Für jede Datei\n  eine Seite.");
    assert!((two.number, two.fixed, two.built) == (12, false, false));
    assert_eq!(three.answer, Some(on("2027-03-04", "fragen, nicht raten")));
    assert_eq!(
        (three.text.as_str(), three.is_question()),
        ("Was dann?", true)
    );
    assert_eq!(
        three.whole(),
        "Was dann?\nAnswer (2027-03-04): fragen, nicht raten"
    );
    assert!(!four.fixed && four.built && four.answer.is_none());
}

#[test]
fn a_point_of_another_form_is_named_and_the_others_are_read() {
    for bad in [
        "- [open] No number.",
        "- S0 [open] Nought.",
        "- S07 [open] A zero in front.",
        "- S99999999999 [open] Too large.",
        "- S7 No state.",
        "- S7 [done] Another word.",
        "- S7 [built] Only that.",
        "- S7 [fixed,built] No space.",
        "- S7 [open]",
        "- S7 [open]No space.",
        "- S7 open [open] Something between.",
        "- S7 [fixed] Never answered?",
        "- S7 [open] Answered?\n  Answer (2027-03-04): yes",
        "- S7 [fixed] No question.\n  Answer (2027-03-04): yes",
        "- S7 [fixed] Twice?\n  Answer (2027-03-04): yes\n  Answer (2027-03-05): no",
        "- S7 [fixed] When?\n  Answer (2027-02-30): then",
        "- S7 [open] When?\n  Answer: then",
        "- S7 [fixed] What?\n  Answer (2027-03-04):",
        "- S7 [open] Goes on\nwithout being set in.",
        "- S1 [open] The number of another.",
        " - S7 [open] Set in.",
        "  words\n\n  * S7 [fixed] Set in further down.",
        "\n## B\n - S7 [open] Right below a heading.\n",
    ] {
        let text =
            format!("## A\n- S1 [open] One.\n- S2 [open] Two.\n{bad}\n- S3 [fixed] Three.\n");
        let read = spec(&text);
        assert_eq!(read.wrong.len(), 1, "{bad}: {:?}", read.wrong);
        assert!(read.wrong[0].line >= 4, "{bad}");
        let ids: Vec<u32> = read.points.iter().map(|p| p.number).collect();
        let want: &[u32] = if bad.contains("S1 ") {
            &[2, 3]
        } else {
            &[1, 2, 3]
        };
        assert_eq!(ids, want, "{bad}");
        let is_named = bad.contains(" S7") || bad.contains(" S1 ");
        assert_eq!(!read.unread.is_empty(), is_named, "{bad}");
    }
}

/// A number that is set in counts like any other, or the point it hides behind would pass for the only one.
#[test]
fn a_point_that_is_set_in_is_seen_twice_as_well() {
    let read = spec("## A\n- S1 [fixed] a\n- S2 [fixed] b\n  - S1 [open] c\n");
    assert_eq!(lines(&read.wrong), [4, 4]);
    let ids: Vec<u32> = read.points.iter().map(|p| p.number).collect();
    assert_eq!(ids, [2]);
}

/// Markdown ends a block that is set in with its entry, so nobody sees that the points below it are not read.
#[test]
fn a_block_that_is_never_closed_is_named_in_every_file() {
    for open_block in ["<!-- a\n  -- b", "```\n  ~~~", "~~~ rust\n  ```"] {
        let text = format!("## A\n- S1 [open] a\n  <!-- x -->\n  {open_block}\n- S2 [open] b\n");
        assert_eq!(lines(&spec(&text).wrong), [4], "{open_block}");
        let text = text.replace("S1 [open]", "**x**");
        assert_eq!(lines(&open(&text).wrong), [4], "{open_block}");
        let text = text.replace("## A\n- ", "**A**\n1. ").replace("- S2", "2.");
        assert_eq!(lines(&rules(&text).wrong), [4], "{open_block}");
    }
}

/// Agents get the text word for word, so nothing of it may be lost.
#[test]
fn lists_and_code_stay_in_the_text_and_comments_do_not() {
    let text = "## A\n- S1 [fixed] It takes:\n  - a file\n    or two\n\n  <!-- S9 is\n  gone -->\n  ```\n  run  a\n\n    b\n  ```\n\
                <!-- not of S1 -->\n- S2 [open] Next.\n";
    let read = spec(text);
    assert_eq!(read.wrong, []);
    let want = "It takes:\n- a file\n  or two\n\n```\nrun  a\n\n  b\n```";
    assert_eq!(read.points[0].text, want);
    assert!(text[read.points[0].place.bytes.clone()].ends_with("  ```"));
}

#[test]
fn the_groups_of_open_have_a_meaning() {
    let text = "# Open\n\n## For the next wave\n- [new] No state here.\n\n## Waiting for the owner\n- Keep it?\n  \
                Options: yes | no | a\n    setting\n  Answer (2027-03-04): no\n- Plain,\n  Options: open\n  Answer (soon): a word\n\n\
                ## To try by hand\n- [new] Start it.\n- [fails 2027-03-05] Stop it.\n  How: Ctrl-C\n  Says: it\n  goes on\n\n\
                ## Proposed build rules\n- **Name the\n  file.** Always. *Why: x.*\n  Was: rule 7\n\n## later\n- A group of its own.\n";
    let read = open(text);
    assert_eq!(read.wrong, []);
    let kinds: Vec<GroupKind> = read.groups.iter().map(|g| g.kind).collect();
    use GroupKind::*;
    assert_eq!(kinds, [Next, Waiting, Try, Rules, Other]);
    assert_eq!(
        (read.groups[4].line, read.groups[4].name.as_str()),
        (27, "later")
    );
    let plain = &read.groups[0].points[0];
    assert_eq!(
        (plain.text.as_str(), &plain.tried),
        ("[new] No state here.", &None)
    );
    let [asked, words] = &read.groups[1].points[..] else {
        panic!("{read:?}");
    };
    assert_eq!(asked.text, "Keep it?");
    assert_eq!(asked.options, ["yes", "no", "a setting"]);
    assert_eq!(asked.answer, Some(on("2027-03-04", "no").into()));
    // The group is older than these lines: words that only look like them are nobody's mistake.
    assert_eq!(words.text, "Plain,\nOptions: open\nAnswer (soon): a word");
    assert!(words.options.is_empty() && words.answer.is_none());
    let [new, fails] = &read.groups[2].points[..] else {
        panic!("{read:?}");
    };
    assert_eq!((new.tried.as_ref(), &new.how), (Some(&Tried::New), &None));
    assert_eq!(fails.tried, Some(Tried::Fails("2027-03-05".into())));
    let said = (fails.how.as_deref(), fails.says.as_deref());
    assert_eq!(said, (Some("Ctrl-C"), Some("it goes on")));
    let rule = &read.groups[3].points[0];
    assert_eq!(rule.core.as_deref(), Some("Name the file."));
    assert_eq!(rule.text, "**Name the\nfile.** Always. *Why: x.*");
    assert_eq!((rule.was, plain.was), (Some(7), None));
}

/// The owner reads the rest alone, so nothing of these words may be left in it, and nothing of the rest in them.
#[test]
fn the_words_for_agents_are_a_value_of_their_own() {
    let text = "## For the next wave\n- Titles get lost,\n  all of them.\n  For agents: src/title.rs,\n  since wave 3\n- Plain.\n\n\
                ## Later\n- A search.\n  For agents:\n  - `src/find.rs`\n    or two\n\n  ```\n  For agents: code\n  ```\n\n\
                ## Waiting for the owner\n- Which?\n  Options: a |\n  b\n  For agents: x.rs\n  Answer (2027-03-04): a\n  or so\n\
                - Which?\n  Answer (2027-03-04): b\n  For agents: y.rs\n  Options: only this\n\n\
                ## To try by hand\n- [new] Start it.\n  How: run\n  it\n  For agents: z.rs\n  Says: fine\n\n\
                ## Ideas\n- Dark.\n  For agents: w.rs\n\n\
                ## Proposed build rules\n- **Short.** x\n  For agents: v.rs\n";
    let read = open(text);
    assert_eq!(read.wrong, []);
    let points: Vec<&OpenPoint> = read.groups.iter().flat_map(|g| &g.points).collect();
    let shown: Vec<(&str, Option<&str>)> = (points.iter())
        .map(|p| (p.text.as_str(), p.for_agents.as_deref()))
        .collect();
    assert_eq!(
        shown,
        [
            (
                "Titles get lost,\nall of them.",
                Some("src/title.rs,\nsince wave 3")
            ),
            ("Plain.", None),
            // A list and a block of code stay what they are, and a line in the block is no value.
            (
                "A search.",
                Some("- `src/find.rs`\n  or two\n\n```\nFor agents: code\n```")
            ),
            ("Which?", Some("x.rs")),
            // The group is older than these lines: what only looks like options stays in the text.
            ("Which?\nOptions: only this", Some("y.rs")),
            ("Start it.", Some("z.rs")),
            ("Dark.", Some("w.rs")),
            // The whole rule is for agents.
            ("**Short.** x\nFor agents: v.rs", None),
        ]
    );
    // It ends the value above it, and the next one ends it.
    assert_eq!(points[3].options, ["a", "b"]);
    assert_eq!(points[3].answer, Some(on("2027-03-04", "a or so").into()));
    assert_eq!(points[4].answer, Some(on("2027-03-04", "b").into()));
    let try_it = (points[5].how.as_deref(), points[5].says.as_deref());
    assert_eq!(try_it, (Some("run it"), Some("fine")));
}

/// The viewer folds the words for agents away, and an answer among them would be seen by nobody.
#[test]
fn an_answer_of_another_form_is_not_taken_for_words_for_agents() {
    for answer in [
        "Answer keep it",
        "Answer (soon): keep it",
        "Answer 2027-03-04: keep it",
        "Answer(2027-03-04): keep it",
        "Answer (soon): keep it,\n  all of it",
    ] {
        let text = format!(
            "## Waiting for the owner\n- Keep it?\n  For agents: src/a.rs,\n  Answers.rs\n  {answer}\n  Options: a | b\n"
        );
        let read = open(&text);
        assert_eq!(read.wrong, []);
        let point = &read.groups[0].points[0];
        let want = format!("Keep it?\n{}", answer.replace("\n  ", "\n"));
        assert_eq!(point.text, want);
        assert_eq!(point.for_agents.as_deref(), Some("src/a.rs,\nAnswers.rs"));
        assert_eq!((&point.answer, point.options.len()), (&None, 2));
        // The other groups have no answers, so there it is a line like any other.
        let read = open(&text.replace("Waiting for the owner", "Later"));
        let point = &read.groups[0].points[0];
        assert_eq!(point.text, "Keep it?");
        assert!(
            point
                .for_agents
                .as_ref()
                .unwrap()
                .contains(answer.split(' ').next().unwrap())
        );
    }
}

#[test]
fn the_words_for_agents_stand_there_once_and_are_not_empty() {
    for group in [
        "For the next wave",
        "Later",
        "Waiting for the owner",
        "To try by hand",
        "Ideas",
    ] {
        let text = format!(
            "## {group}\n- [new] a\n  For agents: x\n  For agents: y\n- [new] b\n  For agents:\n- [new] c\n  For agents: z\n"
        );
        let read = open(&text);
        assert_eq!(lines(&read.wrong), [4, 6], "{group}");
        assert_eq!(read.groups[0].points.len(), 1, "{group}");
    }
}

#[test]
fn a_point_of_another_form_is_named_in_the_groups_that_have_one() {
    let text = "## To try by hand\n- Start it.\n- [new]\n- [works] It.\n- [works 2027-13-01] It.\n- [new 2027-03-04] It.\n\
                - [new] It.\n  Says: a\n  Says: b\n- [new] It.\n  How:\n- [new] Right.\n\n## Proposed build rules\n- No bold.\n\
                - **Never closed.\n- **Right.** x\n\n## Waiting for the owner\n- Twice?\n  Answer (2027-03-04): a\n  \
                Answer (2027-03-04): b\n- Right?\n";
    let read = open(text);
    assert_eq!(lines(&read.wrong), [2, 3, 4, 5, 6, 9, 11, 15, 16, 22]);
    let count: Vec<usize> = read.groups.iter().map(|g| g.points.len()).collect();
    assert_eq!(count, [1, 1, 1]);
}

/// A number that is not read would be given to another rule, and nobody would notice.
#[test]
fn a_number_that_a_proposal_names_has_one_form() {
    for bad in [
        "7",
        "Rule 7",
        "rule",
        "rule seven",
        "rule 0",
        "rule -1",
        "rule 7 or 8",
        "rule 7, first of",
        "rule 7,first of A",
        "rule 7, first of A <!-- x -->",
        "rule 7, first of A\n\n  ```\n  x\n  ```",
        "rule 18446744073709551615",
        "rule 7\n  Was: rule 8",
    ] {
        let read = open(&format!(
            "## Proposed build rules\n- **a** x\n  Was: {bad}\n- **b** x\n"
        ));
        assert_eq!(
            (read.wrong.len(), read.groups[0].points.len()),
            (1, 1),
            "{bad}"
        );
        assert!(
            [3, 4].contains(&read.wrong[0].line),
            "{bad}: {:?}",
            read.wrong
        );
    }
    let long = format!("rule 7,\n  first of\n  {}", "Side by side ".repeat(9));
    for right in ["rule 7", "rule 07", "rule 7, first of Side by side", &long] {
        let read = open(&format!(
            "## Proposed build rules\n- **a** x\n  Was: {right}\n"
        ));
        assert_eq!(
            (read.wrong.len(), read.groups[0].points[0].was),
            (0, Some(7)),
            "{right}"
        );
    }
    // In another group they are words like any other.
    let read = open("## Later\n- a\n  Was: long ago\n");
    assert_eq!((read.wrong.len(), read.groups[0].points[0].was), (0, None));
}

/// Files from before there were groups with a meaning. Those of this repository change with every click of its owner, so
/// only their form is looked at.
#[test]
fn what_was_right_before_stays_right() {
    let own = open(include_str!("../../../../../factory/OPEN.md"));
    assert_eq!(own.wrong, []);
    let own = rules(include_str!("../../../../../factory/BUILD-RULES.md"));
    assert_eq!(own.wrong, []);
    let before = "# Open\n\nWords.\n\n## For the next wave\n\n- Whether it holds, since\n  2026-12-24: `cat x` must say so.\n\
                  - Two of one name.\n\n## Later\n- a\n\n  b\n```\n## no\n```\n\n## Waiting for the owner\n\n- The first release.\n";
    let read = open(before);
    assert_eq!(read.wrong, []);
    let count: Vec<usize> = read.groups.iter().map(|g| g.points.len()).collect();
    assert_eq!(count, [2, 1, 1]);
    let before = "# Build rules\n\nWords.\n\n**Code**\n\n1. **Search before you write.** Look\n   through it. *Why: x.*\n\
                  2. **Every `unsafe` block\n   is small** and says why.\n\n**Tests**\n\n3. **Every part has a test,** and its name says so.\n";
    let read = rules(before);
    assert_eq!(read.wrong, []);
    let groups: Vec<Option<&str>> = read.rules.iter().map(|r| r.group.as_deref()).collect();
    assert_eq!(groups, [Some("Code"), Some("Code"), Some("Tests")]);
}

#[test]
fn a_rule_has_a_group_a_core_and_a_text() {
    let text = "# Rules\n\n**Code**\n\n1. **Share, do\n   not copy.** Why.\n2. **Lazy.** It goes\non here.\n\n**Tests**\n3. **All**\n\
                **Not** a group.\n";
    let read = rules(text);
    assert_eq!(read.wrong, []);
    let [one, two, three] = &read.rules[..] else {
        panic!("{read:?}");
    };
    assert_eq!((one.number, one.core.as_str()), (1, "Share, do not copy."));
    assert_eq!(one.text, "**Share, do\nnot copy.** Why.");
    assert_eq!(two.text, "**Lazy.** It goes\non here.");
    assert_eq!(three.group.as_deref(), Some("Tests"));
    assert_eq!(three.text, "**All**\n**Not** a group.");
}

/// Written by hand, the number can be anything.
#[test]
fn a_rule_with_the_greatest_number_is_none() {
    for number in [usize::MAX.to_string(), format!("{}0", usize::MAX)] {
        let read = rules(&format!("1. **a**\n{number}. **b**\n2. **c**\n"));
        assert_eq!((read.rules.len(), read.wrong.len()), (2, 0));
    }
    let text = format!("{}. **a**\n1. **b**\n", usize::MAX - 1);
    assert_eq!(lines(&rules(&text).wrong), [2]);
    let proposed = "## Proposed build rules\n- **c**\n";
    let last = format!("{}. **a**\n", usize::MAX - 1);
    assert!(matches!(
        take_up(proposed, 2, &last),
        Err(Refusal::Unfit(_))
    ));
}
