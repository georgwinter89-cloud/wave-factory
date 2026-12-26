//! An answer that somebody typed into OPEN.md without its date.

use super::super::computer::Trouble;
use super::*;
use std::process::Command;
use wave_factory::today;

/// The words are those of the page's hand-made answers, which are held to this below.
const TYPED: &str = "\
# Open

## Waiting for the owner
- Which paper?
  Answer: plain
";

fn page() -> Page {
    Page::new(Trouble::default(), &[("factory/OPEN.md", TYPED)])
}

fn change(page: &Page, text: Option<&str>) -> Value {
    json!({ "do": "answer", "mark": page.mark("Which paper?"), "text": text })
}

fn only_point(v: &Value) -> Value {
    v["open"]["groups"][0]["points"][0].clone()
}

#[test]
fn the_page_gets_it_with_no_date() {
    let v = page().state();
    let answer = json!({ "date": null, "text": "plain" });
    assert_eq!(only_point(&v)["answer"], answer);
    assert_eq!((&v["wrong"], &v["changes"]), (&json!([]), &json!([])));
}

#[test]
fn a_click_with_other_words_has_the_date_of_today() {
    let page = page();
    let v = page.click(&change(&page, Some("lined")));
    let dated =
        |text: &str| TYPED.replace("Answer: plain", &format!("Answer ({}): {text}", today()));
    assert_eq!(page.c.text(&Note::Open), dated("lined"));
    let from = json!({ "date": null, "text": "plain" });
    assert_eq!(v["changes"][0]["from"]["answer"], from);
    // The way back is a click, too: the words come back, and with them the day.
    page.click(&v["changes"][0]["undo"]);
    assert_eq!(page.c.text(&Note::Open), dated("plain"));
    assert_eq!(page.state()["changes"], json!([]));
}

#[test]
fn a_click_with_the_same_words_writes_nothing_and_one_can_take_them_out() {
    let page = page();
    let v = page.click(&change(&page, Some(" plain ")));
    assert_eq!(page.c.text(&Note::Open), TYPED);
    assert_eq!(v["changes"], json!([]));
    page.click(&change(&page, None));
    assert_eq!(
        page.c.text(&Note::Open),
        TYPED.replace("\n  Answer: plain", "")
    );
}

/// The demo has no such answer, so `notes-form.test.mjs` cannot find it in the server's own words.
#[test]
fn the_page_s_hand_made_answer_is_the_server_s() {
    let made = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/web/answers.mjs");
    let script =
        "const { notes } = await import(process.argv[1]); console.log(JSON.stringify(notes()))";
    let out = Command::new("node")
        .args(["--input-type=module", "-e", script, made])
        .env_remove("NODE_OPTIONS")
        .output()
        .expect("the tests of the page need Node.js 20 or newer in the PATH");
    assert!(out.status.success(), "{out:?}");
    let made: Value = serde_json::from_slice(&out.stdout).unwrap();
    let groups = made["open"]["groups"].as_array().unwrap();
    let points = groups.iter().flat_map(|g| g["points"].as_array().unwrap());
    let mut points = points.filter(|p| p["text"] == "Which paper?");
    let mut its = points.next().unwrap().clone();
    let mut own = only_point(&page().state());
    for point in [&mut its, &mut own] {
        point["mark"] = json!("");
    }
    assert_eq!(its, own);
}
