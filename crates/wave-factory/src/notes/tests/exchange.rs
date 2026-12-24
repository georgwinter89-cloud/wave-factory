//! Build rules that go back to the proposals and are taken up again.

use super::*;

/// What the proposals remember of the time when they held.
pub fn numbers_kept(open_text: &str) -> Vec<Option<usize>> {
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

pub const RULES: &str = "\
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

pub const PROPOSED: &str = "\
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
