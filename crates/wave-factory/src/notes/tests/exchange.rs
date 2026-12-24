//! Build rules that go back to the proposals and are taken up again.

use super::*;

/// What the proposals remember of the time when they held.
fn numbers_kept(open_text: &str) -> Vec<Option<usize>> {
    let read = open(open_text);
    let proposed = read.groups.iter().filter(|g| g.kind == GroupKind::Rules);
    proposed
        .flat_map(|g| g.points.iter().map(|p| p.was))
        .collect()
}

/// The text with a line below its last entry, as a file's end has it.
fn with_line(text: &str, line: &str) -> String {
    let its = ["\r\n", "\n"].into_iter().find(|end| text.ends_with(end));
    let other = if text.contains("\r\n") { "\r\n" } else { "\n" };
    match its.and_then(|end| Some((end, text.strip_suffix(end)?))) {
        Some((end, text)) => format!("{text}{end}  {line}{end}"),
        None => format!("{text}{other}  {line}"),
    }
}

const RULES: &str = "\
# Build rules

**Code**

1. **Eins.** Größer.
2. **Zwei.** Same.
3. **Drei,
   vier.** Mit Code:

   ```
   1. **no rule**
   ```
4. **Vier.** x
5. **Fünf.** x
6. **Sechs.** x
7. **Sieben.** x
8. **Acht.** x
9. **Neun.** x

**Tests**

10. **Zwei.** Same.
    Weiter.
11. **Elf.** x
    <!-- a note -->
";

const PROPOSED: &str = "\
# Open

## Later
- a

## Proposed build rules
- **Alt.** x
- **Every error names
  the file.** *Why: größer.*

  - a list
- **Zwei.** Same.
";

#[test]
fn a_rule_is_taken_up_and_comes_back() {
    for open_text in shapes(PROPOSED) {
        for rules_text in shapes(RULES) {
            let line = line_of(&open_text, "- **Every", 0);
            let new = take_up(&open_text, line, &rules_text).unwrap();
            let last = rules(&new.rules).rules.pop().unwrap();
            assert_eq!(
                (last.number, last.core.as_str()),
                (12, "Every error names the file.")
            );
            assert_eq!(last.group.as_deref(), Some("Tests"));
            assert!(new.rules.contains("12. **Every error names"));
            assert!(new.rules.contains("\n    the file.** *Why: größer.*"));
            assert!(new.rules.contains("\n    - a list"));
            assert_eq!(texts(&new.open, "Proposed build rules").len(), 2);

            let back = put_back(&new.rules, last.place.line, &new.open).unwrap();
            assert_eq!(back.rules, rules_text);
            // It comes back as the last one, and nobody else gets its number.
            let there = texts(&back.open, "Proposed build rules");
            assert!(there[2].starts_with("**Every error names\nthe file.**"));
            assert_eq!(numbers_kept(&back.open), [None, None, Some(12)]);
            let (went, _) = changed(&open_text, &back.open);
            // In a file without a last line end the line before gets one.
            assert!(went.len() <= 2, "{went:?}");
        }
    }
}

/// A rule of one line with an example below it: the code gives no line of words to measure by.
#[test]
fn a_rule_with_nothing_but_code_below_it_is_moved() {
    for block in [
        "  ~~~\n  y\n  ~~~",
        "\n  ```rust\n  let a = 1;\n\n    b();\n  ```",
        "  ```\n  y\n  ```\n  <!-- z -->",
    ] {
        for text in shapes(&format!(
            "# Open\n\n## Proposed build rules\n- **A.** x\n{block}\n"
        )) {
            // With both kinds of line ends it takes the neighbour's: see above.
            if is_mixed(&text) {
                continue;
            }
            for (held, number) in [("1. **b** x\n", 2), (RULES, 12)] {
                let new = take_up(&text, 4, held).unwrap();
                let read = rules(&new.rules);
                let last = read.rules.last().unwrap();
                let back = put_back(&new.rules, last.place.line, &new.open).unwrap();
                let want = with_line(&text, &format!("Was: rule {number}"));
                assert_eq!((back.open.as_str(), back.rules.as_str()), (&*want, held));
                let again = take_up(&back.open, 4, held).unwrap();
                assert_eq!(again, new);
            }
        }
    }
    let text =
        "1. **a** x\n2. **Say it like this.** For example:\n\n   ```rust\n   let a = 1;\n   ```\n";
    let new = put_back(text, 2, "").unwrap();
    assert!(
        new.open
            .ends_with("For example:\n\n  ```rust\n  let a = 1;\n  ```\n  Was: rule 2\n")
    );
}

/// The last proposal keeps even its place. The first way back adds the number, or it would be given away; from then on
/// every click and its way back give the same files.
#[test]
fn the_last_proposal_comes_back_byte_for_byte() {
    for text in shapes(PROPOSED) {
        let line = line_of(&text, "- **Zwei", 0);
        let new = take_up(&text, line, RULES).unwrap();
        let held = line_of(&new.rules, "12. ", 0);
        let back = put_back(&new.rules, held, &new.open).unwrap();
        let want = with_line(&text, "Was: rule 12");
        assert_eq!((back.open.as_str(), back.rules.as_str()), (&*want, RULES));
        let again = take_up(&back.open, line, &back.rules).unwrap();
        assert_eq!(again, new);
        assert_eq!(put_back(&again.rules, held, &again.open).unwrap(), back);
    }
}

/// Takes the rule on this line back and up again. Both files must be the same as before, byte for byte.
#[track_caller]
fn back_and_up_again(rules_text: &str, line: usize, open_text: &str) -> Exchanged {
    let back = put_back(rules_text, line, open_text).unwrap();
    let proposed = open(&back.open);
    let group = proposed.groups.iter().find(|g| g.kind == GroupKind::Rules);
    let point = group.unwrap().points.last().unwrap();
    let again = take_up(&back.open, point.place.line, &back.rules).unwrap();
    assert_eq!(
        (again.rules.as_str(), again.open.as_str()),
        (rules_text, open_text),
        "over\n{}\n{}",
        back.rules,
        back.open
    );
    back
}

/// Rules with an empty line between them, groups without one below their line, words below a group's line, and gaps.
const LOOSE: &str = "\
# Rules

**One**

These hold everywhere.

2. **a.** x

3. **b.** x

   more

7. **c.** x

**Side  by side**

9. **d.** x

**Last**
Only here.

12. **e.** x
";

#[test]
fn every_rule_that_goes_leaves_a_gap_and_comes_back_byte_for_byte() {
    let template = include_str!("../../../templates/BUILD-RULES.md");
    let tight = "1. **a** x\n2. **b** x\n4. **c** x\n";
    let bare = "**A**\n1. **a** x\n2. **b** x\n**B**\n3. **c** x\n";
    let spaced = "**A**\n\n1. **a** x\n\n2. **b** x\n\n**B**\n\n3. **c** x\n\n4. **d** x\n";
    for file in [RULES, LOOSE, template, tight, bare, spaced] {
        for text in shapes(file) {
            // Where the kind of line end changes, a line gets that of its neighbour: see above.
            if is_mixed(&text) {
                continue;
            }
            for open_text in shapes(PROPOSED) {
                if is_mixed(&open_text) {
                    continue;
                }
                let held = rules(&text);
                assert_eq!(held.wrong, []);
                for (i, rule) in held.rules.iter().enumerate() {
                    let back = back_and_up_again(&text, rule.place.line, &open_text);
                    let left = rules(&back.rules);
                    assert_eq!(left.wrong, []);
                    let others = held.rules.iter().enumerate().filter(|(j, _)| *j != i);
                    let others = others.map(|(_, r)| (r.number, &r.text, &r.group));
                    let left = left.rules.iter().map(|r| (r.number, &r.text, &r.group));
                    assert!(left.eq(others), "{}", back.rules);
                    assert_eq!(numbers_kept(&back.open).last(), Some(&Some(rule.number)));
                }
            }
        }
    }
}

/// Whatever goes first and whatever comes back first, the numbers stay and go up.
#[test]
fn several_rules_go_and_come_back_in_any_order() {
    let mut now = Exchanged {
        open: "## Proposed build rules\n".into(),
        rules: RULES.into(),
    };
    for start in ["10. ", "3. ", "11. "] {
        now = put_back(&now.rules, line_of(&now.rules, start, 0), &now.open).unwrap();
    }
    let want = "- **Zwei.** Same.\n  Weiter.\n  Was: rule 10, first of Tests\n- **Drei,\n  vier.** Mit Code:\n\n  ```\n  \
                1. **no rule**\n  ```\n  Was: rule 3\n- **Elf.** x\n  <!-- a note -->\n  Was: rule 11, first of Tests\n";
    assert_eq!(now.open, format!("## Proposed build rules\n{want}"));
    for order in [
        [0, 0, 0],
        [0, 1, 0],
        [1, 0, 0],
        [1, 1, 0],
        [2, 0, 0],
        [2, 1, 0],
    ] {
        let mut now = now.clone();
        for nth in order {
            now = take_up(&now.open, line_of(&now.open, "- **", nth), &now.rules).unwrap();
        }
        assert_eq!(now.rules, RULES, "{order:?}");
        assert_eq!(now.open, "## Proposed build rules\n");
    }
}

/// Without the group in its line a rule stands behind the one with the next lower number, or before all others.
#[test]
fn a_number_written_by_hand_has_its_place_as_well() {
    let place = |was: &str, text: &str| {
        let open_text = format!("## Proposed build rules\n- **n** x\n  Was: {was}\n");
        let new = take_up(&open_text, 2, text).unwrap();
        let read = rules(&new.rules);
        assert_eq!(read.wrong, []);
        let own = read.rules.into_iter().find(|r| r.core == "n").unwrap();
        (own.number, own.group, new.rules)
    };
    let text = "**A**\n\n2. **a** x\n5. **b** x\n\n**B**\n\n7. **c** x\n";
    let (number, group, new) = place("rule 6", text);
    assert_eq!((number, group.as_deref()), (6, Some("A")));
    assert!(new.contains("5. **b** x\n6. **n** x\n\n**B**"), "{new}");
    let (_, group, new) = place("rule 6, first of B", text);
    assert_eq!(group.as_deref(), Some("B"));
    assert!(new.contains("**B**\n\n6. **n** x\n7. **c** x"), "{new}");
    // The group is gone, or no longer where the number belongs.
    for was in ["rule 6, first of C", "rule 6, first of A"] {
        assert_eq!(place(was, text).1.as_deref(), Some("A"), "{was}");
    }
    let (_, group, new) = place("rule 1", text);
    assert_eq!(group.as_deref(), Some("A"));
    assert!(new.starts_with("**A**\n\n1. **n** x\n2. **a** x"), "{new}");
}

/// A file with an empty line between its rules gets one above a new rule too, and gives it back.
#[test]
fn a_new_rule_at_the_end_keeps_the_way_the_file_is_spaced() {
    let proposed = "## Proposed build rules\n- **n** x\n";
    for (text, want) in [
        (
            "1. **a** x\n\n2. **b** x\n",
            "1. **a** x\n\n2. **b** x\n\n3. **n** x\n",
        ),
        (
            "1. **a** x\n\n2. **b** x",
            "1. **a** x\n\n2. **b** x\n\n3. **n** x",
        ),
        (
            "1. **a** x\n2. **b** x",
            "1. **a** x\n2. **b** x\n3. **n** x",
        ),
        ("1. **a** x\n", "1. **a** x\n2. **n** x\n"),
    ] {
        let new = take_up(proposed, 2, text).unwrap();
        assert_eq!(new.rules, want);
        let back = put_back(
            &new.rules,
            line_of(want, &format!("{}. **n", want.matches("**").count() / 2), 0),
            &new.open,
        );
        assert_eq!(back.unwrap().rules, text);
    }
}

/// The number that somebody has given away by hand stays with whoever has it.
#[test]
fn a_number_that_was_given_away_is_not_there_twice() {
    let open_text =
        "## Proposed build rules\n- **n** x\n  Was: rule 2\n- **o** x\n  Was: rule 9\n- **p** x\n";
    // Also when the rule that has it now has another form.
    for held in ["1. **a** x\n2. **b** x\n", "1. **a** x\n2. no bold\n"] {
        let new = take_up(open_text, 2, held).unwrap();
        assert_eq!(new.rules, format!("{held}10. **n** x\n"));
        assert_eq!(numbers_kept(&new.open), [Some(9), None]);
        // A new one gets a number that no rule ever had, also when only a proposal remembers the highest.
        let new = take_up(open_text, 6, held).unwrap();
        assert_eq!(new.rules, format!("{held}10. **p** x\n"));
    }
    let twice = "## Proposed build rules\n- **n** x\n  Was: rule 2\n- **o** x\n  Was: rule 2\n";
    let first = take_up(twice, 4, "1. **a** x\n").unwrap();
    let second = take_up(&first.open, 2, &first.rules).unwrap();
    assert_eq!(second.rules, "1. **a** x\n2. **o** x\n3. **n** x\n");
    // One whose entry nobody can read still has its number.
    let odd = "## Proposed build rules\n- no bold\n  Was: rule 20\n- **o** x\n";
    let new = take_up(odd, 4, "1. **a** x\n").unwrap();
    assert_eq!(new.rules, "1. **a** x\n21. **o** x\n");
}

#[test]
fn the_rules_behind_one_that_goes_keep_their_numbers() {
    for text in shapes(RULES) {
        let new = put_back(&text, line_of(&text, "3. ", 0), "").unwrap();
        let read = rules(&new.rules);
        assert_eq!(read.wrong, []);
        let numbers: Vec<usize> = read.rules.iter().map(|r| r.number).collect();
        assert_eq!(numbers, [1, 2, 4, 5, 6, 7, 8, 9, 10, 11]);
        let (went, came) = changed(&text, &new.rules);
        assert_eq!((went.len(), came.len()), (6, 0));
        assert!(new.open.starts_with("## Proposed build rules"));
        let there = texts(&new.open, "Proposed build rules");
        assert_eq!(
            there,
            ["**Drei,\nvier.** Mit Code:\n\n```\n1. **no rule**\n```"]
        );
    }
}

#[test]
fn the_first_rule_and_the_only_one() {
    let proposed = "## Proposed build rules\n\n- **a.** x\n";
    let first = take_up(proposed, 3, "").unwrap();
    assert_eq!(
        (first.open.as_str(), first.rules.as_str()),
        ("## Proposed build rules\n\n", "1. **a.** x\n")
    );
    let first = take_up(proposed, 3, "# R\n").unwrap();
    assert_eq!(first.rules, "# R\n\n1. **a.** x\n");
    let text = "# R\n\n1. **a.** x\n";
    let gone = put_back(text, 3, proposed).unwrap();
    assert_eq!(
        gone.open,
        "## Proposed build rules\n\n- **a.** x\n- **a.** x\n  Was: rule 1\n"
    );
    assert_eq!(take_up(&gone.open, 4, &gone.rules).unwrap().rules, text);
    // The other one is new, so it gets a new number.
    let other = take_up(&gone.open, 3, &gone.rules).unwrap();
    assert_eq!(other.rules, "# R\n\n2. **a.** x\n");
}

/// Nobody touched the tenth rule, so nothing in it holds up another one.
#[test]
fn a_rule_behind_whose_lines_have_no_space_to_give_stays_as_it_is() {
    let before: String = (1..10).map(|n| format!("{n}. **r{n}** x\n")).collect();
    for further in [
        "not set in",
        " ```\n code\n ```",
        "  y\n ~~~\n  c\n ~~~",
        " <!-- a note -->",
        " <!--\nof two lines\n -->",
        "  ```\nat the margin\n  ```",
    ] {
        let new = put_back(&format!("{before}10. **t** x\n{further}\n"), 1, "");
        let new = new.unwrap_or_else(|why| panic!("{further}: {why}"));
        let (_, rest) = before.split_once('\n').unwrap();
        assert_eq!(new.rules, format!("{rest}10. **t** x\n{further}\n"));
    }
    // Such a rule itself is not moved, and the message names the line.
    let text = format!("{before}10. **t** x\n  ```\n  code\n  ```\n");
    let Err(Refusal::Unfit(why)) = put_back(&text, 10, "") else {
        panic!("it is moved");
    };
    assert!(why.contains("line 11 is set in by too little"), "{why}");
}

#[test]
fn a_rule_that_cannot_be_moved_whole_is_refused() {
    // Set in by two, where the number needs four; and not set in at all.
    for further in ["  too little", "not at all", "\tby a tab"] {
        let text = format!("{RULES}12. **Zwölf.** x\n{further}\n");
        let line = line_of(&text, "12. ", 0);
        let Err(Refusal::Unfit(why)) = put_back(&text, line, "") else {
            panic!("{further} is moved");
        };
        assert!(
            why.contains(&format!("line {} is set in by too little", line + 1)),
            "{why}"
        );
        // It does not hold up another one.
        assert!(put_back(&text, line_of(&text, "11. ", 0), "").is_ok());
    }
    let text = "## Later\n- **a** x\n";
    assert!(matches!(take_up(text, 2, ""), Err(Refusal::Unfit(_))));
}

/// Nobody can tell the place of a rule among numbers that go down or are there twice. The message names the line.
#[test]
fn numbers_that_do_not_go_up_are_put_right_first() {
    let proposed = "## Proposed build rules\n- **n** x\n  Was: rule 2\n";
    for (text, line, what) in [
        (
            "1. **a** x\n5. **b** x\n4. **c** x\n",
            3,
            "the number 4 stands below 5",
        ),
        (
            "1. **a** x\n5. **b** x\n5. **c** x\n",
            3,
            "the number 5 is there twice, first in line 2",
        ),
        (
            "0. **a** x\n5. **b** x\n",
            1,
            "the numbers of rules begin with 1",
        ),
    ] {
        let all = [put_back(text, 2, ""), take_up(proposed, 2, text)];
        for refused in all {
            let Err(Refusal::Unfit(why)) = refused else {
                panic!("{text}: {refused:?}");
            };
            let start = format!("line {line} of BUILD-RULES.md: {what}");
            assert!(why.starts_with(&start), "{why}");
        }
        assert!(matches!(put_back(text, line, ""), Err(Refusal::Entry(_))));
        // A new rule stands behind them all, and that place is sure.
        let fresh = take_up("## Proposed build rules\n- **n** x\n", 2, text).unwrap();
        assert_eq!(fresh.rules, format!("{text}6. **n** x\n"));
    }
}

/// Beside an entry of another form the right ones can still be switched, and it stays as it is.
#[test]
fn a_wrong_entry_elsewhere_holds_up_nothing() {
    let text = "## Proposed build rules\n- no bold\n- **a.** x\n";
    let rules_text = "1. no bold\n2. **b.** x\n";
    let new = take_up(text, 3, rules_text).unwrap();
    assert_eq!(new.rules, "1. no bold\n2. **b.** x\n3. **a.** x\n");
    let back = put_back(&new.rules, 2, &new.open).unwrap();
    assert_eq!(back.rules, "1. no bold\n3. **a.** x\n");
}
