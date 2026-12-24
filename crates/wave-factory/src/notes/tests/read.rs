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
        let is_named = bad.starts_with("- S7") || bad.starts_with("- S1 ");
        assert_eq!(!read.unread.is_empty(), is_named, "{bad}");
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
                ## Proposed build rules\n- **Name the\n  file.** Always. *Why: x.*\n\n## later\n- A group of its own.\n";
    let read = open(text);
    assert_eq!(read.wrong, []);
    let kinds: Vec<GroupKind> = read.groups.iter().map(|g| g.kind).collect();
    use GroupKind::*;
    assert_eq!(kinds, [Next, Waiting, Try, Rules, Other]);
    assert_eq!(
        (read.groups[4].line, read.groups[4].name.as_str()),
        (26, "later")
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
    assert_eq!(asked.answer, Some(on("2027-03-04", "no")));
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

/// The files of this repository and of the templates from before there were groups with a meaning.
#[test]
fn what_was_right_before_stays_right() {
    let own = open(include_str!("../../../../../factory/OPEN.md"));
    assert_eq!(own.wrong, []);
    assert!(own.groups.iter().all(|g| !g.points.is_empty()));
    let own = rules(include_str!("../../../../../factory/BUILD-RULES.md"));
    assert_eq!(own.wrong, []);
    assert!(own.rules.len() >= 16);
    assert_eq!(own.rules[9].group.as_deref(), Some("Tests"));
    let before = "# Open\n\nWords.\n\n## For the next wave\n\n## Later\n- a\n\n  b\n```\n## no\n```\n\n## Waiting for the owner\n";
    assert_eq!(open(before).wrong, []);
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
