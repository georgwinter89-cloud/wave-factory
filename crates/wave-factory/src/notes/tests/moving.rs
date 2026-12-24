//! Entries that go into another group or another file, and come back.

use super::*;

/// The points of the groups with these names, by their text.
fn texts(text: &str, name: &str) -> Vec<String> {
    let read = open(text);
    let group = read.groups.into_iter().find(|g| g.name == name);
    group.map_or(Vec::new(), |g| {
        g.points.into_iter().map(|p| p.text).collect()
    })
}

/// Moves the last point of a group to the other one and back.
#[track_caller]
fn there_and_back(text: &str, from: &str, to: Target) -> String {
    let (back, there) = match to {
        Target::Next => (Target::Later, "For the next wave"),
        Target::Later => (Target::Next, "Later"),
    };
    let point = |text: &str, group: &str| {
        let read = open(text);
        let group = read.groups.into_iter().find(|g| g.name == group).unwrap();
        group.points.into_iter().next_back().unwrap()
    };
    let first = point(text, from);
    let new = move_point(text, first.place.line, to).unwrap();
    let moved = point(&new, there);
    assert_eq!(
        &new[moved.place.bytes.clone()],
        &text[first.place.bytes.clone()]
    );
    let (went, came) = changed(text, &new);
    assert!(went.len() <= came.len() + 1 && came.len() <= went.len() + 4);
    let again = move_point(&new, moved.place.line, back).unwrap();
    assert_eq!(again, text, "over\n{new}");
    new
}

#[test]
fn a_point_goes_to_the_end_of_the_other_group_and_back() {
    for file in [
        // As the template has it, with an entry right below its heading, and with an empty line around each.
        "# O\n\n## For the next wave\n- a\n- b\n\n## Later\n\n## Waiting for the owner\n",
        "# O\n\n## For the next wave\n\n- a\n- b\n\n## Later\n\n- c\n\n## Other\n",
        "# O\n\n## For the next wave\n\n- a\n\n- b\n\n## Later\n\n- c\n\n- d\n\n## Other\n- x\n",
        "# O\n\n## For the next wave\n\n- b\n\n## Later\n\n## Other\n",
        "# O\n\n## For the next wave\n- b\n\n## Later\n\n- c\n",
        "## For the next wave\n- b\n## Later\n- c\n",
        "## Later\n- c\n\n## For the next wave\n- a\n- b\n",
        "## Later\n- c\n<!-- of c -->\n\n## For the next wave\n- a\n- größer\n  über\n\n  ```\n## no heading\n  ```\n<!-- more -->\n",
        "## For the next wave\n- same\n- same\n\n## Later\n- same\n\nWrong here.\n\n## Other\n- x\nwrong\n",
    ] {
        for text in shapes(file) {
            // In the middle of a mixed file the neighbour's line end is another one: see below.
            let is_mixed = text.contains("\r\n") && text.replace("\r\n", "").contains('\n');
            if !is_mixed {
                there_and_back(&text, "For the next wave", Target::Later);
            }
        }
    }
}

#[test]
fn a_line_end_comes_from_the_neighbour() {
    let text = "## For the next wave\r\n- a\r\n\r\n## Later\n- b\n  c\n";
    let new = move_point(text, 5, Target::Next).unwrap();
    assert_eq!(
        new,
        "## For the next wave\r\n- a\r\n- b\n  c\r\n\r\n## Later\n"
    );
}

#[test]
fn a_group_that_is_missing_is_made_in_its_place() {
    let text = "# O\n\n## Other\n\n- a\n\n## Later\n\n- b\n- c\n";
    let new = move_point(text, 10, Target::Next).unwrap();
    let want = "# O\n\n## Other\n\n- a\n\n## For the next wave\n\n- c\n\n## Later\n\n- b\n";
    assert_eq!(new, want);
    let tight = "## Later\r\n- b\r\n- c\r\n";
    let new = move_point(tight, 3, Target::Next).unwrap();
    assert_eq!(
        new,
        "## For the next wave\r\n- c\r\n\r\n## Later\r\n- b\r\n"
    );
    for end in ["", "\n"] {
        let text = format!("## For the next wave\n- a\n- b{end}");
        let new = move_point(&text, 3, Target::Later).unwrap();
        assert_eq!(
            new,
            format!("## For the next wave\n- a\n\n## Later\n- b{end}")
        );
    }
}

#[test]
fn a_point_with_a_form_of_its_own_stays() {
    let text = "## Waiting for the owner\n- Plain\n- Asked\n  Options: a | b\n\n## To try by hand\n- [new] x\n\n\
                ## Proposed build rules\n- **x** y\n\n## Later\n- z\n";
    for line in [3, 7, 10] {
        let new = move_point(text, line, Target::Next);
        assert!(matches!(new, Err(Refusal::Unfit(_))), "{line}: {new:?}");
    }
    assert_eq!(move_point(text, 13, Target::Later).unwrap(), text);
    let new = move_point(text, 2, Target::Later).unwrap();
    assert_eq!(texts(&new, "Later"), ["z", "Plain"]);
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
            // It comes back as the last one.
            let there = texts(&back.open, "Proposed build rules");
            assert!(there[2].starts_with("**Every error names\nthe file.**"));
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
            if text.contains("\r\n") && text.replace("\r\n", "").contains('\n') {
                continue;
            }
            for held in ["1. **b** x\n", RULES] {
                let new = take_up(&text, 4, held).unwrap();
                let read = rules(&new.rules);
                let last = read.rules.last().unwrap();
                let back = put_back(&new.rules, last.place.line, &new.open).unwrap();
                assert_eq!(
                    (back.open.as_str(), back.rules.as_str()),
                    (text.as_str(), held)
                );
            }
        }
    }
    let text =
        "1. **a** x\n2. **Say it like this.** For example:\n\n   ```rust\n   let a = 1;\n   ```\n";
    let new = put_back(text, 2, "").unwrap();
    assert!(
        new.open
            .ends_with("For example:\n\n  ```rust\n  let a = 1;\n  ```\n")
    );
}

/// The last proposal keeps even its place.
#[test]
fn the_last_proposal_comes_back_byte_for_byte() {
    for text in shapes(PROPOSED) {
        let line = line_of(&text, "- **Zwei", 0);
        let new = take_up(&text, line, RULES).unwrap();
        let line = line_of(&new.rules, "12. ", 0);
        let back = put_back(&new.rules, line, &new.open).unwrap();
        assert_eq!(
            (back.open.as_str(), back.rules.as_str()),
            (text.as_str(), RULES)
        );
    }
}

#[test]
fn the_rules_behind_one_that_goes_get_new_numbers() {
    for text in shapes(RULES) {
        let new = put_back(&text, line_of(&text, "3. ", 0), "").unwrap();
        let read = rules(&new.rules);
        assert_eq!(read.wrong, []);
        let cores: Vec<&str> = read.rules.iter().map(|r| r.core.as_str()).collect();
        let want = [
            "Eins.", "Zwei.", "Vier.", "Fünf.", "Sechs.", "Sieben.", "Acht.", "Neun.", "Zwei.",
            "Elf.",
        ];
        assert_eq!(cores, want);
        // From 10 to 9 the further lines stay in line.
        assert!(new.rules.contains("\n9. **Zwei.** Same."));
        assert!(new.rules.contains("\n   Weiter."));
        assert!(new.rules.contains("\n10. **Elf.** x"));
        assert!(new.rules.contains("\n    <!-- a note -->"));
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
        "## Proposed build rules\n\n- **a.** x\n- **a.** x\n"
    );
    assert_eq!(take_up(&gone.open, 4, &gone.rules).unwrap().rules, text);
}

/// Nobody touched the tenth rule, so nothing in it holds up another one, and nothing falls out of it.
#[test]
fn a_rule_behind_whose_lines_have_no_space_to_give_changes_only_its_number() {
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
        let end = format!("8. **r9** x\n9. **t** x\n{further}\n");
        assert!(new.rules.ends_with(&end), "{}", new.rules);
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
    let text = "1. **a** x\n3. **b** x\n";
    assert!(matches!(put_back(text, 1, ""), Err(Refusal::Unfit(_))));
    assert!(matches!(put_back(text, 2, ""), Err(Refusal::Entry(_))));
    // The last one has its place in a row that has begun anew, but not in the file.
    let text = "1. **a** x\n5. **b** x\n6. **c** x\n";
    assert!(matches!(put_back(text, 3, ""), Err(Refusal::Unfit(_))));
    let text = "## Later\n- **a** x\n";
    assert!(matches!(take_up(text, 2, ""), Err(Refusal::Unfit(_))));
}

/// Beside an entry of another form the right ones can still be switched, and it stays as it is.
#[test]
fn a_wrong_entry_elsewhere_holds_up_nothing() {
    let text = "## Proposed build rules\n- no bold\n- **a.** x\n";
    let rules_text = "1. no bold\n2. **b.** x\n";
    let new = take_up(text, 3, rules_text).unwrap();
    assert_eq!(new.rules, "1. no bold\n2. **b.** x\n3. **a.** x\n");
    let back = put_back(&new.rules, 2, &new.open).unwrap();
    assert_eq!(back.rules, "1. no bold\n2. **a.** x\n");
}
