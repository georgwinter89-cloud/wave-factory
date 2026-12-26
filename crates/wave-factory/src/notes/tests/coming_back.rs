//! Where a point comes back to when the file is no longer as it was when the point went.

use super::super::lines::{ending, scan};
use super::taking::{OF_OPEN, OF_SPEC};
use super::*;

/// Somebody wrote there meanwhile: then it stands beside the neighbour that is left.
#[test]
fn a_point_comes_back_beside_its_neighbour_when_others_came_or_moved() {
    let then = "## For the next wave\n- x\n\n## Later\n- a\n- b\n- c\n\n## Other\n";
    let out = |text: &str, key: &str| OF_OPEN.out(text, key);
    let back = |now: &str, key: &str| OF_OPEN.undo(now, then, key);
    let came = out(then, "b").replace("- a\n", "- a\n- new\n");
    assert_eq!(
        back(&came, "b"),
        "## For the next wave\n- x\n\n## Later\n- a\n- b\n- new\n- c\n\n## Other\n"
    );
    // The one above it is gone as well: before the one below it.
    let came = out(&out(then, "a"), "b").replace("- c\n", "- new\n- c\n");
    assert_eq!(texts(&back(&came, "b"), "Later"), ["new", "b", "c"]);
    // The switch moved the one above it: the file is as if only that had happened.
    let moved = move_point(then, 5, Target::Next).unwrap();
    assert_eq!(back(&out(&moved, "b"), "b"), moved);
    // Nothing of the group is left but something new.
    let mut now = then.to_string();
    for key in ["a", "b", "c"] {
        now = out(&now, key);
    }
    let now = now.replace("## Later\n", "## Later\n- new\n");
    assert_eq!(texts(&back(&now, "b"), "Later"), ["new", "b"]);
    // Nor the group: it is made, as for a point that moves.
    let now = "## For the next wave\n- x\n\n## Other\n";
    let new = back(now, "b");
    assert_eq!(
        new,
        "## For the next wave\n- x\n\n## Other\n\n## Later\n- b\n"
    );
    // Nobody knows where the area of a specification belongs.
    let then = "# S\n\n## A\n- S1 [open] a\n\n## B\n- S2 [open] b\n";
    let now = "# S\n\nGone: S1\n\n## B\n- S2 [open] b\n";
    let why = bring_back_point(now, then, 4).unwrap_err().to_string();
    assert!(why.contains("`## A`, below which S1 stood"), "{why}");
}

/// Two switches or an editor can turn the neighbours round. The point stands behind the one that was above it, and the bin of
/// one that is still there works, too.
#[test]
fn a_point_comes_back_when_its_neighbours_changed_places() {
    let then = "## For the next wave\n- a\n- x\n- b\n\n## Later\n- c\n";
    let moved = |text: &str| {
        let line = line_of(text, "- a", 0);
        let later = move_point(text, line, Target::Later).unwrap();
        move_point(&later, line_of(&later, "- a", 0), Target::Next).unwrap()
    };
    for then in shapes(then) {
        let back = OF_OPEN.undo(&moved(&OF_OPEN.out(&then, "x")), &then, "x");
        assert_eq!(texts(&back, "For the next wave"), ["b", "a", "x"]);
        let now = moved(&then);
        assert_eq!(texts(&now, "For the next wave"), ["x", "b", "a"]);
        let back = OF_OPEN.undo(&OF_OPEN.out(&now, "x"), &then, "x");
        assert_eq!(texts(&back, "For the next wave"), ["b", "a", "x"]);
    }
    let then = "# S\n\n## A\n- S1 [open] a\n- S2 [open] b\n- S3 [open] c\n\n## B\n- S4 [open] d\n";
    let now = "# S\n\nGone: S2\n\n## A\n- S3 [open] c\n- S1 [open] a\n\n## B\n- S4 [open] d\n";
    assert_eq!(
        OF_SPEC.undo(now, then, "S2"),
        "# S\n\n## A\n- S3 [open] c\n- S1 [open] a\n- S2 [open] b\n\n## B\n- S4 [open] d\n"
    );
}

/// The switch made a group below the last line, which had no line end in the commit.
#[test]
fn the_last_point_of_a_file_without_a_last_line_end_comes_back_above_a_new_group() {
    let then = "# T\n\n## For the next wave\n\n- a\n\n- b";
    for then in [then.to_string(), then.replace('\n', "\r\n")] {
        let now = OF_OPEN.out(&then, "a");
        let now = move_point(&now, line_of(&now, "- b", 0), Target::Later).unwrap();
        let now = OF_OPEN.out(&now, "b");
        let now = OF_OPEN.undo(&now, &then, "a");
        let now = OF_OPEN.undo(&now, &then, "b");
        let nl = ending(&scan(&then));
        assert_eq!(now, format!("{then}{nl}## Later{nl}{nl}"));
    }
}
