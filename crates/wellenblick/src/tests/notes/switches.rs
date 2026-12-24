//! Each switch, and its way back.

use super::super::computer::Trouble;
use super::*;
use wave_factory::today;

/// Each switch, the file it changes and how, what the page is told of it, and the way back.
#[test]
fn every_switch_lands_in_its_file_and_can_be_taken_back() {
    let today = today();
    let dated = |text: &str| text.replace("TODAY", &today);
    let page = Page::usual();
    let of = |word: &str, text: &str, with: Value| {
        let mut change = json!({ "do": word, "mark": page.mark(text) });
        for (key, value) in with.as_object().unwrap() {
            change[key] = value.clone();
        }
        change
    };
    let given = |text: &str| json!({ "answer": { "date": today, "text": text } });
    let never = json!({ "fixed": true, "answer": { "date": "2026-01-02", "text": "never" } });
    // (change, file, what was there, what is there, kind, from, to)
    let table = [
        (
            of("spec", "S2", json!({ "fixed": true, "answer": null })),
            Note::Spec,
            "S2 [open]",
            "S2 [fixed]",
            "spec",
            json!({ "fixed": false }),
            json!({ "fixed": true }),
        ),
        (
            of("spec", "S1", json!({ "fixed": false })),
            Note::Spec,
            "S1 [fixed, built]",
            "S1 [open, built]",
            "spec",
            json!({ "fixed": true }),
            json!({ "fixed": false }),
        ),
        (
            of(
                "spec",
                "S3",
                json!({ "fixed": true, "answer": " blue,\nor so " }),
            ),
            Note::Spec,
            "[open] Which color?\n",
            "[fixed] Which color?\n  Answer (TODAY): blue, or so\n",
            "spec",
            json!({ "fixed": false, "answer": null }),
            json!({ "fixed": true, "answer": { "date": today, "text": "blue, or so" } }),
        ),
        (
            of("spec", "S4", json!({ "fixed": false, "answer": null })),
            Note::Spec,
            "[fixed] May it blink?\n  Answer (2026-01-02): never\n",
            "[open] May it blink?\n",
            "spec",
            never,
            json!({ "fixed": false, "answer": null }),
        ),
        (
            of("point", "Titles", json!({ "to": "later" })),
            Note::Open,
            "- Titles get lost.\n\n## Later\n- A dark page.\n",
            "\n## Later\n- A dark page.\n- Titles get lost.\n",
            "point",
            json!({ "group": "next" }),
            json!({ "group": "later" }),
        ),
        (
            of("answer", "Which font?", json!({ "text": "Serif" })),
            Note::Open,
            "| that of internal-12\n",
            "| that of internal-12\n  Answer (TODAY): Serif\n",
            "answer",
            json!({ "answer": null }),
            given("Serif"),
        ),
        (
            of(
                "try",
                "Write a note.",
                json!({ "state": "fails", "says": "key: gone" }),
            ),
            Note::Open,
            "- [new] Write a note.\n  How: `notes add`\n",
            "- [fails TODAY] Write a note.\n  How: `notes add`\n  Says: key: gone\n",
            "try",
            json!({ "state": "new", "says": null }),
            json!({ "state": "fails", "says": "key: •••" }),
        ),
        (
            of(
                "try",
                "Delete it.",
                json!({ "state": "works", "says": null }),
            ),
            Note::Open,
            "- [fails 2026-01-02] Delete it.\n  Says: it stays\n",
            "- [works TODAY] Delete it.\n",
            "try",
            json!({ "state": "fails", "says": "it stays" }),
            json!({ "state": "works", "says": null }),
        ),
        (
            page.lane("FO", true),
            wave(),
            ", \"off\": true",
            "",
            "lane",
            json!({ "in": false }),
            json!({ "in": true }),
        ),
        (
            page.size(Some("lean")),
            wave(),
            "  ]\n}",
            "  ],\n  \"size\": \"lean\"\n}",
            "size",
            json!({ "size": "small" }),
            json!({ "size": "lean" }),
        ),
    ];
    let before = page.texts();
    for (change, note, old, new, kind, from, to) in table {
        let was = page.c.text(&note);
        assert!(was.contains(old), "{old}");
        let v = page.click(&change);
        assert_eq!(
            page.c.text(&note),
            was.replacen(old, &dated(new), 1),
            "{change}"
        );
        let changes = v["changes"].as_array().unwrap();
        let [c] = &changes[..] else {
            panic!("{change}: {changes:?}");
        };
        assert_eq!(
            (&c["file"], &c["kind"], &c["from"], &c["to"]),
            (&json!(note.path()), &json!(kind), &from, &to),
            "{change}"
        );
        let v = page.click(&c["undo"]);
        assert_eq!(v["changes"], json!([]), "{change}");
        if kind == "point" {
            // It comes back as the last one of its group, which here is the only one.
            assert_eq!(page.c.text(&note), was);
        }
        assert_eq!(page.texts(), before, "{change}");
        assert_eq!(v["said"], json!([]));
    }
}

#[test]
fn a_rule_goes_into_the_other_file_and_comes_back() {
    let page = Page::usual();
    let core = "- **Every error names its line.** *Why: nobody wants to search.*\n";
    let rule =
        |text: &str, holds: bool| json!({ "do": "rule", "mark": page.mark(text), "holds": holds });
    let v = page.click(&rule("**Every", true));
    assert_eq!(
        page.c.text(&Note::Rules),
        format!("{RULES}{}", core.replace("- ", "3. "))
    );
    assert!(!page.c.text(&Note::Open).contains("Every error"));
    assert_eq!(v["said"], json!([]));
    let c = &v["changes"][0];
    assert_eq!(
        (&c["file"], &c["kind"], &c["from"], &c["to"]),
        (
            &json!("factory/BUILD-RULES.md"),
            &json!("rule"),
            &json!({ "holds": false }),
            &json!({ "holds": true })
        )
    );
    // Behind the last rule none gets another number.
    let v = page.click(&c["undo"]);
    assert_eq!((&v["changes"], &v["said"]), (&json!([]), &json!([])));
    assert_eq!(page.texts(), [SPEC, OPEN, RULES, WAVE]);

    // The rule behind it gets a new number. That is no change of the owner's, but they hear of it.
    let v = page.click(&rule("**Search", false));
    assert_eq!(v["said"], json!(["Rule 2 is rule 1 now."]));
    assert_eq!(v["changes"].as_array().unwrap().len(), 1);
    assert_eq!(v["rules"]["rules"][0]["core"], "Never weaken a test.");
    assert_eq!(v["rules"]["rules"][0]["n"], 1);
    let v = page.click(&v["changes"][0]["undo"]);
    assert_eq!(
        (&v["changes"], &v["rules"]["rules"][1]["core"]),
        (&json!([]), &json!("Search first."))
    );

    // Of several, the first and the last one are named.
    let more = format!("{RULES}3. **Say why.** x\n4. **Say where.** x\n");
    let page = Page::new(
        Trouble::default(),
        &[("factory/OPEN.md", OPEN), ("factory/BUILD-RULES.md", &more)],
    );
    let mark = page.mark("**Search");
    let v = page.click(&json!({ "do": "rule", "mark": mark, "holds": false }));
    assert_eq!(v["said"], json!(["Rules 2 to 4 are rules 1 to 3 now."]));
}

#[test]
fn a_lane_takes_those_that_build_on_it_along() {
    let page = Page::usual();
    let v = page.click(&page.lane("CO", false));
    let ins: Vec<bool> = v["wave"]["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["in"] == true)
        .collect();
    assert_eq!(ins, [false, false, false]);
    assert_eq!(
        v["said"],
        json!(["Lane DA builds on lane CO, so it is out as well."])
    );
    assert_eq!(
        (&v["wave"]["blocked_by"], &v["wave"]["agents"]["full"]),
        (&json!([]), &json!(null))
    );
    assert_eq!(v["changes"].as_array().unwrap().len(), 2);
    let (status, why) = page.refused(&page.lane("DA", true));
    assert!(
        status == 422 && why.contains("DA comes after CO, which is out"),
        "{status} {why}"
    );
    assert_eq!(page.refused(&page.lane("XX", true)).0, 422);
    // Each is taken back by itself. The second one's mark is that of the file after the first.
    let v = page.click(&v["changes"][0]["undo"]);
    let v = page.click(&v["changes"][0]["undo"]);
    assert_eq!(
        (&v["changes"], page.c.text(&wave())),
        (&json!([]), WAVE.to_string())
    );

    // Taking back a lane that another one needs by now takes that one out, too.
    let off = WAVE.replace("[\"S3\", \"S1\"]", "[\"S3\", \"S1\"], \"off\": true");
    let off = off.replace("\"after\": \"CO\"", "\"after\": \"CO\", \"off\": true");
    let page = Page::new(
        Trouble::default(),
        &[("factory/waves/002-looks.json", &off)],
    );
    page.click(&page.lane("CO", true));
    let v = page.click(&page.lane("DA", true));
    let undo = v["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["text"] == "CO Colors")
        .unwrap();
    let v = page.click(&undo["undo"]);
    assert_eq!((&v["changes"], page.c.text(&wave())), (&json!([]), off));
}
