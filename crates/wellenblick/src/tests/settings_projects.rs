//! The projects of the settings page: which one a path means, and whose memory is whose.

use super::computer::{Test, Trouble};
use super::settings::Page;
use super::{CONFIG, Disk};
use crate::computer::Computer;
use crate::secrets::HIDDEN;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// A page of a project whose `forbid` hides these names.
fn hiding(names: &str) -> Page {
    let p = Page::new(Trouble::default());
    let config = CONFIG.replace("internal-[0-9]+", names);
    p.d.write(&p.d.root().join(wave_factory::config::FILE), &config);
    p
}

/// Whether the computer protects the project in this folder beside the page's own.
fn is_protected(p: &Page, name: &str) -> bool {
    let path = p.d.root().with_file_name(name);
    p.c.settings().unwrap().protects(&path)
}

#[test]
fn a_hidden_name_never_changes_another_project() {
    let same = format!("~/alice/{HIDDEN}");
    // Both are protected and look the same: nobody can say which one is meant.
    let p = hiding("tidepool|lantern");
    let shown = p.get()["machine"]["projects"].clone();
    let shown = shown.as_array().unwrap().iter();
    assert_eq!(shown.filter(|l| l["path"] == same.as_str()).count(), 2);
    assert_eq!(p.wrong(json!({ "unprotect": [same] })), [same.as_str()]);
    // Where only one of them can be meant, it is that one.
    let p = hiding("lantern|old-atlas");
    p.save(json!({ "protect": [same], "unprotect": [same] }))
        .unwrap();
    assert!(is_protected(&p, "old-atlas") && !is_protected(&p, "lantern"));
    assert!(is_protected(&p, "tidepool"));
}

#[test]
fn a_project_named_twice_is_refused() {
    let p = Page::new(Trouble::default());
    let full = p.d.root().with_file_name("old-atlas");
    let (short, full) = ("~/alice/old-atlas", full.to_str().unwrap());
    assert_eq!(p.wrong(json!({ "protect": [short, full] })), [full]);
    let twice = json!({ "unprotect": ["~/alice/lantern", "~/alice/lantern"] });
    assert_eq!(p.wrong(twice), ["~/alice/lantern"]);
}

#[test]
fn memory_is_told_only_where_it_is_clear_whose_it_is() {
    let used = |p: &Page| -> Vec<Value> {
        let v = p.get();
        let all = v["machine"]["projects"].as_array().unwrap().iter();
        all.filter(|p| p["name"] == "tidepool")
            .map(|p| p["used"].clone())
            .collect()
    };
    let p = Page::new(Trouble::default());
    assert!(used(&p)[0].is_number());
    p.save(json!({ "protect": ["/another/tidepool"] })).unwrap();
    assert_eq!(used(&p), [Value::Null, Value::Null], "two of one name");

    let mut state = p.c.state();
    let share = state.shares[0].clone();
    assert_eq!(share.name, "tidepool");
    state.shares.push(share);
    let d = Disk::configured();
    let c = Test::saying(&d.root(), CONFIG, Arc::new(Mutex::new(state)));
    assert_eq!(
        used(&Page { d, c }),
        [Value::Null],
        "two shares of one name"
    );
}
