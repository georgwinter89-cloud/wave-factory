//! The owner's words: they stay words, keep what is hidden, and keep their dates.

use super::super::computer::Trouble;
use super::*;
use wave_factory::today;

#[test]
fn the_owner_s_words_never_become_anything_else() {
    let token = ["ghp", "_", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8"].concat();
    let broken = format!("{}\n{}", &token[..20], &token[20..]);
    // Neither line holds a secret, but in the file they are one.
    let parted = ["pass", "word:\n", "hunter2Xk9QpL4vZ8"].concat();
    let long = "word ".repeat(500);
    for bad in [
        "",
        " \n ",
        "\u{7}",
        &long,
        &token,
        &parted,
        "for internal-99",
        "a ••• b",
        "on •••",
    ] {
        let page = Page::usual();
        for change in [
            page.answer("S3", bad),
            json!({ "do": "answer", "mark": page.mark("Which font?"), "text": bad }),
            json!({ "do": "try", "mark": page.mark("Write"), "state": "fails", "says": bad }),
        ] {
            let (status, why) = page.refused(&change);
            assert_eq!(status, 422, "{bad}");
            assert!(
                !why.contains(&token[4..]) && !why.contains("hunter2") && !why.contains("internal"),
                "{why}"
            );
        }
        assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE], "{bad}");
    }
    for odd in [
        "- S9 [fixed] mine",
        "# A heading\n\n## Another",
        "```\ncode",
        "<!-- hidden",
        "Answer (2026-01-01): two\nOptions: a | b",
        "1. **Rule.** x",
        "use the key: F5",
        "\"quotes\" \\ and | pipes",
        &broken,
    ] {
        let page = Page::usual();
        let count = |v: &Value| {
            let groups = v["open"]["groups"].as_array().unwrap();
            let points = groups.iter().map(|g| g["points"].as_array().unwrap().len());
            (
                v["spec"]["points"].as_array().unwrap().len(),
                points.collect::<Vec<_>>(),
            )
        };
        let before = count(&page.state());
        page.click(&page.answer("S3", odd));
        page.click(&json!({ "do": "answer", "mark": page.mark("Which font?"), "text": odd }));
        let v = page.click(
            &json!({ "do": "try", "mark": page.mark("Write"), "state": "fails", "says": odd }),
        );
        assert_eq!(count(&v), before, "{odd}");
        assert_eq!(v["wrong"], json!([]), "{odd}");
        let line: Vec<&str> = odd.split_whitespace().collect();
        let all = page.texts().concat();
        // Wrapped lines are one text to the reader.
        let all: Vec<&str> = all.split_whitespace().collect();
        assert_eq!(all.join(" ").matches(&line.join(" ")).count(), 3, "{odd}");
    }
}

/// What is hidden on the page is still there in the file, and a click must not write the sign instead.
#[test]
fn a_hidden_entry_can_be_switched_and_taken_back() {
    let page = Page::usual();
    let v = page.click(&json!({ "do": "spec", "mark": page.mark("S5"), "fixed": false }));
    assert!(
        page.c
            .text(&Note::Spec)
            .contains("- S5 [open] Runs on internal-4711.")
    );
    page.click(&v["changes"][0]["undo"]);
    let v = page.click(&json!({ "do": "spec", "mark": page.mark("S6"), "fixed": false }));
    let undo = &v["changes"][0]["undo"];
    assert_eq!(undo["answer"], "on •••");
    page.click(undo);
    assert_eq!(page.texts()[0], SPEC);
    page.click(&json!({ "do": "answer", "mark": page.mark("Which font?"), "text": "that of •••" }));
    assert!(
        page.c
            .text(&Note::Open)
            .contains("): that of internal-12\n")
    );
    // The same text is known twice: from the last commit and from an option or the entry as it is now.
    let open = OPEN
        .replace(
            "internal-12\n",
            "internal-12\n  Answer (2026-01-02): that of internal-12\n",
        )
        .replace("Says: it stays", "Says: with the key: F5 it stays");
    let page = Page::new(Trouble::default(), &[("factory/OPEN.md", &open)]);
    let v =
        page.click(&json!({ "do": "answer", "mark": page.mark("Which font?"), "text": "Sans" }));
    let undo = &v["changes"][0]["undo"];
    assert_eq!(undo["text"], "that of •••");
    page.click(undo);
    assert_eq!(page.c.text(&Note::Open), open);
    let says = "with the key: ••• it stays";
    let v = page.click(
        &json!({ "do": "try", "mark": page.mark("Delete"), "state": "works", "says": says }),
    );
    assert!(
        page.c
            .text(&Note::Open)
            .contains("Says: with the key: F5 it stays")
    );
    page.click(&v["changes"][0]["undo"]);
    assert_eq!(page.c.text(&Note::Open), open);
    // Two that look the same: nobody can say which one is meant.
    let open = OPEN.replace("Sans | Serif", "that of internal-7 | Serif");
    let page = Page::new(Trouble::default(), &[("factory/OPEN.md", &open)]);
    let change = json!({ "do": "answer", "mark": page.mark("Which font?"), "text": "that of •••" });
    assert_eq!(page.refused(&change).0, 422);
}

#[test]
fn the_same_answer_keeps_its_date() {
    let page = Page::usual();
    page.click(&page.answer("S4", "always"));
    assert!(
        page.c
            .text(&Note::Spec)
            .contains(&format!("({}): always", today()))
    );
    let v = page.click(&page.answer("S4", "  never "));
    assert_eq!(
        (page.c.text(&Note::Spec).as_str(), &v["changes"]),
        (SPEC, &json!([]))
    );
    let set = |state: &str, says: Option<&str>| {
        page.click(
            &json!({ "do": "try", "mark": page.mark("Delete"), "state": state, "says": says }),
        );
    };
    set("fails", Some("something else"));
    assert!(
        page.c
            .text(&Note::Open)
            .contains(&format!("[fails {}] Delete", today()))
    );
    set("new", None);
    set("fails", Some("it stays"));
    assert_eq!(page.c.text(&Note::Open), OPEN);
    // The project's own size, chosen by hand again, is written down; back to nothing leads only the way back.
    page.click(&page.size(Some("lean")));
    let v = page.click(&page.size(Some("small")));
    assert_eq!(v["changes"], json!([]));
    page.click(&page.size(None));
    assert_eq!(page.c.text(&wave()), WAVE);
}
