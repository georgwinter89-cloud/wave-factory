//! The numbers of points that are gone.

use super::*;

fn wrong_in(text: &str) -> Vec<usize> {
    spec(text).wrong.into_iter().map(|w| w.line).collect()
}

#[test]
fn the_reader_gives_the_numbers_of_the_line() {
    let text = "# S\n\nGone: S2, S9, S12\n\n## A\n- S1 [open] a\n";
    for text in shapes(text) {
        let read = spec(&text);
        assert_eq!((read.gone, read.wrong), (vec![2, 9, 12], vec![]));
    }
    let read = spec("Gone: S2\n\n## A\n");
    assert_eq!((read.gone, read.wrong), (vec![2], vec![]));
    // Without the line a file is as right as before, and what stands in a comment, in a block of code or inside of a sentence
    // is no such line.
    for text in [
        "# S\n\n## A\n- S1 [open] a\n",
        "# S\n<!--\nGone: S1\n-->\n```\nGone: S1\n```\nThe line `Gone: S1`.\n\n## A\n- S1 [open] a\n",
    ] {
        let read = spec(text);
        assert_eq!((read.gone, read.wrong), (vec![], vec![]));
    }
}

#[test]
fn a_line_in_another_form_is_named() {
    for line in [
        "Gone:",
        "Gone: ",
        "Gone: S9, S2",
        "Gone: S2, S2",
        "Gone: S2,S9",
        "Gone:  S2",
        "Gone: 2",
        "Gone: S2.",
        "Gone: S02",
        "Gone: S2, x",
        "  Gone: S2",
        "Gone: S2 and S9",
        "Gone: S99999999999",
    ] {
        let text = format!("# S\n\n{line}\n\n## A\n- S1 [open] a\n");
        assert_eq!(wrong_in(&text), [3], "{line}");
        // Nothing can be written into it, and nothing is lost.
        let why = take_out_point(&text, 6).unwrap_err().to_string();
        assert!(
            why.contains("line 3 of SPEC.md") && why.contains("put that right first"),
            "{why}"
        );
    }
    // Not set apart, twice, and below a heading.
    assert_eq!(wrong_in("# S\nGone: S2\n\n## A\n"), [2]);
    assert_eq!(wrong_in("# S\n\nGone: S2\n## A\n"), [3]);
    assert_eq!(wrong_in("Gone: S2\n\nGone: S3\n\n## A\n"), [3]);
    assert_eq!(wrong_in("# S\n\n## A\nGone: S2\n"), [4]);
}

/// Nobody switches or builds such a point: which of the two is meant cannot be told.
#[test]
fn a_point_with_a_number_that_is_gone_is_refused() {
    let read = spec("Gone: S2\n\n## A\n- S1 [open] a\n- S2 [fixed] b\n  - S1 [open] c\n");
    assert!(read.points.is_empty() && read.unread.contains(&2));
    let read = spec("Gone: S2, S7\n\n## A\n- S1 [open] a\n- S2 [fixed] b\n");
    assert_eq!((read.points.len(), read.unread), (1, vec![2]));
    let [wrong] = &read.wrong[..] else {
        panic!("{:?}", read.wrong);
    };
    assert!(
        wrong.line == 5 && wrong.what.contains("a number is never given again"),
        "{wrong:?}"
    );
}

#[test]
fn the_line_grows_and_shrinks_with_the_points() {
    let text = "# S\nWords\n## A\n- S12 [open] a\n- S9 [open] b\n- S10 [open] c\n";
    let one = take_out_point(text, 4).unwrap();
    assert!(
        one.starts_with("# S\nWords\n\nGone: S12\n\n## A\n- S9"),
        "{one}"
    );
    let two = take_out_point(&one, line_of(&one, "- S9", 0)).unwrap();
    assert!(two.contains("\n\nGone: S9, S12\n\n"), "{two}");
    let back = bring_back_point(&two, text, 4).unwrap();
    assert!(back.contains("\n\nGone: S9\n\n## A\n- S12"), "{back}");
    assert_eq!(bring_back_point(&back, text, 5).unwrap(), text);
    // Its line ends are those of the file, also when the file has none left without the point.
    let of_windows = "## A\r\n- S1 [open] a\r\n- S2 [open] b\r\n";
    let new = take_out_point(of_windows, 2).unwrap();
    assert_eq!(new, "Gone: S1\r\n\r\n## A\r\n- S2 [open] b\r\n");
    let new = take_out_point("## A\r\n- S1 [open] a", 2).unwrap();
    assert_eq!(new, "Gone: S1\r\n\r\n## A");
    // When somebody wrote above it meanwhile, their words stay, and so does one empty line more.
    let other = two
        .replace("Words", "More words")
        .replace("- S10 [open] c\n", "");
    let back = bring_back_point(&other, text, 4).unwrap();
    let back = bring_back_point(&back, text, 5).unwrap();
    assert_eq!(
        back,
        "# S\nMore words\n\n## A\n- S12 [open] a\n- S9 [open] b\n"
    );
}
