//! A build rule keeps its number for ever, and comes back to its place.

use super::*;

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
    // An empty line between rules, but none below a group's line, and a rule in the very first line.
    let mixed = "1. **z** x\n\n2. **y** x\n\n3. **w** x\n\n**A**\n4. **a** x\n\n5. **b** x\n\n**B**\n6. **c** x\n\n8. **d** x\n";
    // The only rule of the only group, and the first one right below a heading or its group's line.
    let single = "# R\n\n**A**\n\n1. **a.** x\n";
    let headed = "# R\n1. **a** x\n\n2. **b** x\n\n3. **c** x\n";
    let below_it = "# R\n\n**A**\n1. **a** x\n\n2. **b** x\n\n3. **c** x\n";
    let set_off = "# R\n\n**A**\n\n1. **a** x\n2. **b** x\n3. **c** x\n";
    for file in [
        RULES, LOOSE, template, tight, bare, spaced, mixed, single, headed, below_it, set_off,
    ] {
        for text in shapes(file) {
            // Where the kind of line end changes, a line gets that of its neighbour: see
            // `a_line_end_comes_from_the_neighbour` in moving.rs.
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

/// Every order of these.
fn orders<T: Copy>(all: &[T]) -> Vec<Vec<T>> {
    if all.is_empty() {
        return vec![Vec::new()];
    }
    let begun_with = |i: usize| {
        let others = [&all[..i], &all[i + 1..]].concat();
        orders(&others).into_iter().map(move |mut order| {
            order.insert(0, all[i]);
            order
        })
    };
    (0..all.len()).flat_map(begun_with).collect()
}

/// The first rules of a group may go in any order: one that went before the first one did names no group, and must not come back
/// in the group above.
#[test]
fn a_group_gets_its_rules_back_whatever_went_and_came_first() {
    let template = include_str!("../../../templates/BUILD-RULES.md");
    // One empty line for each rule that is away, wherever they belong.
    let loose = "**A**\n\n1. **a** x\n\n2. **b** x\n\n3. **c** x\n\n4. **d** x\n\n5. **e** x\n";
    let more = "1. **z** x\n\n2. **y** x\n\n3. **w** x\n\n4. **v** x\n\n**A**\n\n5. **a** x\n\n6. **b** x\n\n7. **c** x\n\n8. **d** x\n";
    let not_set_off = more.replace("**A**\n\n", "**A**\n");
    let two_and_two = "1. **a** x\n\n2. **b** x\n\n**A**\n\n3. **c** x\n\n4. **d** x\n";
    let three = "**A**\n\n1. **a** x\n2. **b** x\n3. **c** x\n";
    // Two groups that lose all their rules.
    let small = "**A**\n1. **a** x\n2. **b** x\n**B**\n3. **c** x\n4. **d** x\n**C**\n5. **e** x\n";
    for (file, starts) in [
        (RULES, vec![3, 10, 11]),
        (template, vec![10, 11, 15]),
        (small, vec![1, 2, 3, 4]),
        // All but the first one name no group.
        (
            "**A**\n1. **a** x\n**B**\n2. **b** x\n3. **c** x\n4. **d** x\n",
            vec![2, 3, 4],
        ),
        (LOOSE, vec![2, 3, 12]),
        (loose, vec![2, 3]),
        (loose, vec![1, 2, 3]),
        (loose, vec![3, 4, 5]),
        (more, vec![1, 2, 3]),
        (more, vec![3, 4, 5, 6]),
        (more, vec![5, 6, 7]),
        (more, vec![6, 7, 8]),
        (&not_set_off, vec![5, 6, 7]),
        // The last rules of a file, with and without a line end behind them.
        (two_and_two, vec![3, 4]),
        (two_and_two.trim_end(), vec![3, 4]),
        (
            "1. **a** x\n2. **b** x\n\n**A**\n\n3. **c** x\n4. **d** x",
            vec![3, 4],
        ),
        (
            "**A**\n1. **a** x\n\n2. **b** x\n\n**B**\n3. **c** x\n\n4. **d** x",
            vec![3, 4],
        ),
        // Empty lines that no rule has left.
        (
            "1. **a** x\n2. **b** x\n3. **c** x\n4. **d** x\n\n\n**B**\n5. **e** x\n6. **f** x\n",
            vec![3, 4],
        ),
        // An empty line below the group's line alone.
        (three, vec![1, 3]),
        (three, vec![1, 2]),
    ] {
        let orders = orders(&starts);
        for down in &orders {
            let mut gone = Exchanged {
                open: "## Proposed build rules\n".into(),
                rules: file.into(),
            };
            for n in down {
                let line = line_of(&gone.rules, &format!("{n}. "), 0);
                gone = put_back(&gone.rules, line, &gone.open).unwrap();
            }
            for up in &orders {
                let mut now = gone.clone();
                for n in up {
                    let read = open(&now.open);
                    let mut points = read.groups[0].points.iter();
                    let point = points.find(|p| p.was == Some(*n)).unwrap();
                    now = take_up(&now.open, point.place.line, &now.rules).unwrap();
                }
                assert_eq!(now.rules, file, "down {down:?}, up {up:?}");
                assert_eq!(now.open, "## Proposed build rules\n");
            }
        }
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
    // The group is no longer where the number belongs.
    assert_eq!(place("rule 6, first of A", text).1.as_deref(), Some("A"));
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
    let torn = "## Proposed build rules\n- **n** x\n- **o** y\n  Was: rule 20\njunk\n";
    let new = take_up(torn, 2, "1. **a** x\n").unwrap();
    assert_eq!(new.rules, "1. **a** x\n21. **n** x\n");
    // In another group these are words like any others.
    let words = "## Later\n- a\n  Was: rule 90\n\n## Proposed build rules\n- **n** x\n";
    let new = take_up(words, 6, "1. **a** x\n").unwrap();
    assert_eq!(new.rules, "1. **a** x\n2. **n** x\n");
}

/// The line `Was:` goes when the rule comes back. A comment that would go along with it is somebody's words.
#[test]
fn a_comment_beside_the_old_number_is_not_lost() {
    for (entry, line) in [
        (
            "- **A.** a\n<!-- ask Kim before this comes back -->\n  Was: rule 7\n",
            3,
        ),
        (
            "- **A.** a\n  Was: rule 10, first of\n  <!-- the owner's remark -->\n  Tests\n",
            4,
        ),
    ] {
        let text = format!("## Proposed build rules\n{entry}");
        let Err(Refusal::Unfit(why)) = take_up(&text, 2, "1. **a** x\n**Tests**\n") else {
            panic!("the comment is lost: {entry}");
        };
        assert!(why.starts_with(&format!("line {line} stands ")), "{why}");
    }
    // Words behind the group's name are not the name.
    let held = "**Code**\n1. **a** x\n\n**Tests**\n12. **t** x\n";
    for (entry, why) in [
        (
            "rule 10, first of Tests <!-- ask Kim before this comes back -->",
            "no entry that can be changed",
        ),
        (
            "rule 10, first of Tests\n\n  ```\n  code\n  ```",
            "no entry that can be changed",
        ),
        (
            "rule 10, first of Tests\n  Only when Kim has agreed.",
            "`**Tests Only when Kim has agreed.**`",
        ),
        ("rule 10, first of Test", "`**Test**`"),
    ] {
        let text = format!("## Proposed build rules\n- **A.** a\n  Was: {entry}\n");
        let said = take_up(&text, 2, held).unwrap_err().to_string();
        assert!(said.contains(why), "{said}");
    }
    // One that is set in stays with the rule.
    let text =
        "## Proposed build rules\n- **A.** a\n  <!-- one -->\n  Was: rule 7\n  <!-- two -->\n";
    let new = take_up(text, 2, "1. **a** x\n").unwrap();
    assert_eq!(
        new.rules,
        "1. **a** x\n7. **A.** a\n   <!-- one -->\n   <!-- two -->\n"
    );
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
