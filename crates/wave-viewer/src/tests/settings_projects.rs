//! The projects of the settings page: which one a path means, and whose memory is whose.

use super::CONFIG;
use super::computer::{Test, Trouble};
use super::settings::Page;
use crate::computer::Computer;
use crate::secrets::HIDDEN;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wave_factory::machine::Share;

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
fn memory_is_told_by_the_folder_and_not_by_the_name() {
    // The number of each project of that name, by its folder.
    let used = |p: &Page| -> BTreeMap<String, Value> {
        let v = p.get();
        let all = v["machine"]["projects"].as_array().unwrap().iter();
        all.filter(|p| p["name"] == "tidepool")
            .map(|p| (p["path"].as_str().unwrap().into(), p["used"].clone()))
            .collect()
    };
    let (own, other) = ("~/alice/tidepool", "/another/tidepool");
    let want = |of_own: Value, of_other: Value| {
        BTreeMap::from([(own.to_string(), of_own), (other.to_string(), of_other)])
    };
    let p = Page::new(Trouble::default());
    p.save(json!({ "protect": [other] })).unwrap();
    let mut state = p.c.state();
    let share = state.shares[0].clone();
    assert_eq!(share.name, "tidepool");
    assert_eq!(used(&p), want(json!(share.bytes), Value::Null));

    // Now the other one uses some too, and so does a third one of that name whose folder nobody knows.
    let more = |root: Option<&str>, bytes: u64| Share {
        root: root.map(PathBuf::from),
        bytes,
        ..share.clone()
    };
    state.shares.insert(0, more(None, 6));
    state.shares.push(more(Some(other), 5));
    let c = Test::saying(&p.d.root(), CONFIG, Arc::new(Mutex::new(state)));
    let p = Page { d: p.d, c };
    p.save(json!({ "protect": [other] })).unwrap();
    assert_eq!(used(&p), want(json!(share.bytes), json!(5)));
}
