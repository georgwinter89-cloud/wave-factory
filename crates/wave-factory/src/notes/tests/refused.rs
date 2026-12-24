//! When a build rule does not come back, and what the owner is told then.

use super::*;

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

/// A rule whose own line names no group belongs into the one that a rule before it names. When that group has another name by now,
/// neither goes into the group above, and the message names the line to put right.
#[test]
fn a_group_with_another_name_by_now_takes_no_rule_into_the_one_above() {
    let text =
        "**Code**\n1. **a** x\n\n**Tests**\n2. **b** x\n3. **c** x\n\n**Docs**\n4. **d** x\n";
    let gone = put_back(text, line_of(text, "3. ", 0), "## Proposed build rules\n").unwrap();
    let gone = put_back(&gone.rules, line_of(&gone.rules, "2. ", 0), &gone.open).unwrap();
    let renamed = gone.rules.replace("**Tests**", "**Checks**");
    let named = line_of(&gone.open, "  Was: rule 2, first of Tests", 0);
    for core in ["- **b**", "- **c**"] {
        let said = take_up(&gone.open, line_of(&gone.open, core, 0), &renamed);
        let said = said.unwrap_err().to_string();
        let want = format!("line {named} of OPEN.md: BUILD-RULES.md has no line `**Tests**`");
        assert!(said.contains(&want), "{core}: {said}");
    }
    let right = gone.open.replace("first of Tests", "first of Checks");
    let new = take_up(&right, line_of(&right, "- **c**", 0), &renamed).unwrap();
    assert!(
        new.rules.contains("**Checks**\n3. **c** x\n"),
        "{}",
        new.rules
    );
}
