//! Points that go into another group, and come back.

use super::*;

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
        "## For the next wave\n- a\n  For agents: x\n- b\n    For agents: src/b.rs,\n    - since  wave 3\n\n## Later\n\n- c\n",
        "## For the next wave\n- same\n- same\n\n## Later\n- same\n\nWrong here.\n\n## Other\n- x\nwrong\n",
    ] {
        for text in shapes(file) {
            // In the middle of a mixed file the neighbour's line end is another one: see below.
            if !is_mixed(&text) {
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

/// In the other groups these words would be read as words for agents, which the viewer folds away.
#[test]
fn an_answer_of_another_form_does_not_move_behind_the_words_for_agents() {
    let text = "## Waiting for the owner\n- Keep it?\n  For agents: a.rs\n  Answer: yes\n";
    for to in [Target::Next, Target::Later] {
        let new = move_point(text, 2, to);
        assert!(matches!(new, Err(Refusal::Unfit(_))), "{new:?}");
    }
}
