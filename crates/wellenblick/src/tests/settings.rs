//! The settings page: what it gets, and what saving does. No test touches the real computer.

use super::{CONFIG, Disk};
use crate::computer::{Computer, Defaults};
use crate::demo::Invented;
use crate::settings::{Desk, Refusal, save};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use wave_factory::machine::{Change, Listed, Settings, State};

/// What goes wrong on the computer of a test.
#[derive(Default)]
pub struct Trouble {
    pub agent: bool,
    pub locked: bool,
    pub broken: bool,
    pub no_set: bool,
    /// The values are written, but the builds that run keep the old ones.
    pub half_set: bool,
    pub no_config: bool,
}

/// The demo's computer with trouble; it counts what is written.
pub struct Test {
    rest: Invented,
    trouble: Trouble,
    pub written: Mutex<Vec<&'static str>>,
}

impl Test {
    pub fn new(root: &Path, config: &str, trouble: Trouble) -> Test {
        Test {
            rest: Invented::new(root, config),
            trouble,
            written: Mutex::default(),
        }
    }

    fn wrote(&self, what: &'static str) {
        self.written.lock().unwrap().push(what);
    }

    fn files(&self) -> (Option<String>, Option<String>) {
        (self.machine_text(), self.config_text())
    }
}

impl Computer for Test {
    fn state(&self) -> State {
        self.rest.state()
    }
    fn cores(&self) -> usize {
        self.rest.cores()
    }
    fn defaults(&self) -> Defaults {
        self.rest.defaults()
    }
    fn settings(&self) -> Result<Settings, String> {
        if self.trouble.broken {
            return Err("machine.toml: broken".into());
        }
        self.rest.settings()
    }
    fn projects(&self) -> Result<Vec<Listed>, String> {
        self.rest.projects()
    }
    fn machine_text(&self) -> Option<String> {
        self.rest.machine_text()
    }
    fn config_text(&self) -> Option<String> {
        self.rest.config_text()
    }
    fn is_an_agents(&self) -> bool {
        self.trouble.agent
    }
    fn can_write(&self) -> bool {
        !self.trouble.locked
    }
    fn check(&self, change: &Change) -> Result<(), String> {
        self.rest.check(change)
    }
    fn may_protect(&self, folder: &Path) -> Result<(), String> {
        if folder.ends_with("no-project") {
            return Err(format!("{} is no git project", folder.display()));
        }
        self.rest.may_protect(folder)
    }
    fn set(&self, change: &Change) -> Result<Vec<String>, String> {
        if self.trouble.no_set {
            return Err("the disk is full".into());
        }
        self.wrote("machine");
        let done = self.rest.set(change);
        if self.trouble.half_set {
            return Err("the builds that run keep the old limit".into());
        }
        done
    }
    fn protect(&self, folder: &Path) -> Result<Vec<String>, String> {
        self.wrote("protect");
        self.rest.protect(folder)?;
        Ok(vec!["Builds of it share the memory now.".into()])
    }
    fn unprotect(&self, folder: &Path) -> Result<Vec<String>, String> {
        self.wrote("unprotect");
        self.rest.unprotect(folder)
    }
    fn write_config(&self, old: &str, new: &str) -> Result<(), String> {
        if self.trouble.no_config {
            return Err("cannot write wave-factory.toml".into());
        }
        self.wrote("config");
        self.rest.write_config(old, new)
    }
}

struct Page {
    d: Disk,
    c: Test,
}

impl Page {
    fn new(trouble: Trouble) -> Page {
        let d = Disk::configured();
        let c = Test::new(&d.root(), CONFIG, trouble);
        Page { d, c }
    }

    fn get(&self) -> Value {
        self.with(|desk| serde_json::to_value(desk.answer()).unwrap())
    }

    fn with<T>(&self, act: impl FnOnce(&Desk) -> T) -> T {
        let ctx = self.d.ctx();
        let home: PathBuf = self.d.base();
        act(&Desk {
            computer: &self.c,
            red: &ctx.rules.red,
            name: "notes",
            home: &home,
        })
    }

    /// Saves these parts with what the page has seen.
    fn save(&self, parts: Value) -> Result<Value, Refusal> {
        let mut body = json!({ "seen": self.get()["seen"] });
        body.as_object_mut()
            .unwrap()
            .extend(parts.as_object().unwrap().clone());
        self.post(body.to_string().as_bytes())
    }

    fn post(&self, body: &[u8]) -> Result<Value, Refusal> {
        self.with(|desk| save(desk, body).map(|s| serde_json::to_value(s).unwrap()))
    }

    /// The keys that were refused, in order; nothing may have been written.
    fn wrong(&self, parts: Value) -> Vec<String> {
        let before = self.c.files();
        let refused = self.save(parts.clone());
        assert_eq!(self.c.files(), before);
        assert!(self.c.written.lock().unwrap().is_empty());
        match refused {
            Err(Refusal::Wrong(all)) => {
                assert!(all.iter().all(|w| !w.text.is_empty()), "{all:?}");
                all.into_iter().map(|w| w.key).collect()
            }
            other => panic!("{parts} gave {other:?}"),
        }
    }
}

#[test]
fn the_page_gets_what_holds_and_what_would_hold() {
    let v = Page::new(Trouble::default()).get();
    let m = &v["machine"];
    assert_eq!(
        m["values"],
        json!({ "memory_gb": 18, "slots": 0, "reserve_gb": null })
    );
    assert_eq!(
        m["defaults"],
        json!({ "memory_gb": 22, "slots": 8, "reserve_gb": 2 })
    );
    assert_eq!(
        (&m["cores"], &m["total"]),
        (&json!(8), &json!(32_u64 << 30))
    );
    let projects = m["projects"].as_array().unwrap();
    let of = |name: &str| projects.iter().find(|p| p["name"] == name).unwrap();
    assert_eq!(
        of("tidepool"),
        &json!({ "name": "tidepool", "path": "~/alice/tidepool", "protected": true, "building_outside": false,
                 "used": 64 * (1_u64 << 30) / 10, "slots": 2 })
    );
    let old = of("old-atlas");
    assert_eq!(
        (&old["protected"], &old["building_outside"]),
        (&json!(false), &json!(true))
    );
    assert_eq!((&old["used"], &old["slots"]), (&Value::Null, &json!(0)));
    assert_eq!(
        (&v["project"]["name"], &v["project"]["locked"]),
        (&json!("notes"), &json!([]))
    );
    assert_eq!(
        (&v["writable"], &v["why_not"]),
        (&json!(true), &Value::Null)
    );
}

#[test]
fn saving_changes_every_kind_at_once_and_says_what_it_did() {
    let p = Page::new(Trouble::default());
    let before = p.get();
    let done = p
        .save(json!({
            "machine": { "memory_gb": 20, "reserve_gb": 3 },
            "project": { "size": "small", "jobs": 6 },
            "protect": ["~/alice/old-atlas", "/somewhere/else/größe 1"],
            "unprotect": ["~/alice/lantern"],
        }))
        .unwrap();
    assert_eq!(
        done["machine"]["values"],
        json!({ "memory_gb": 20, "slots": 0, "reserve_gb": 3 })
    );
    assert_eq!(
        (
            &done["project"]["values"]["size"],
            &done["project"]["values"]["jobs"]
        ),
        (&json!("small"), &json!(6))
    );
    let list = done["machine"]["projects"].as_array().unwrap();
    let is = |path: &str| list.iter().find(|p| p["path"] == path).unwrap()["protected"].clone();
    assert_eq!(
        (
            is("~/alice/old-atlas"),
            is("~/alice/lantern"),
            is("/somewhere/else/größe 1")
        ),
        (json!(true), json!(false), json!(true))
    );
    assert_eq!(
        done["done"],
        json!([
            "memory_gb",
            "reserve_gb",
            "jobs",
            "size",
            "~/alice/old-atlas",
            "/somewhere/else/größe 1",
            "~/alice/lantern"
        ])
    );
    assert_eq!(done["uncommitted"], true);
    assert_eq!(done["said"].as_array().unwrap().len(), 2);
    assert_ne!(done["seen"], before["seen"]);
    let config = p.c.config_text().unwrap();
    assert!(
        config.starts_with("\n[project]\nname = \"notes\"\n[wave]\nworktrees = \"../notes-wt\"\n"),
        "{config}"
    );
    // The machine alone changes nothing in the project.
    let done = p.save(json!({ "machine": { "slots": 4 } })).unwrap();
    assert_eq!(
        (&done["uncommitted"], &done["done"]),
        (&json!(false), &json!(["slots"]))
    );
}

#[test]
fn a_file_that_changed_since_is_not_written_over() {
    let p = Page::new(Trouble::default());
    let seen = p.get()["seen"].clone();
    p.save(json!({ "project": { "jobs": 2 } })).unwrap();
    let before = p.c.files();
    for body in [
        json!({ "seen": seen, "project": { "jobs": 3 } }),
        json!({ "seen": seen, "machine": { "slots": 3 } }),
        json!({ "seen": { "machine": "", "project": "" } }),
    ] {
        let refused = p.post(body.to_string().as_bytes());
        assert!(matches!(refused, Err(Refusal::Stale)), "{body}");
    }
    assert_eq!(p.c.files(), before);
}

#[test]
fn everything_wrong_is_named_at_once_and_nothing_is_written() {
    let p = Page::new(Trouble::default());
    let all = p.wrong(json!({
        "machine": { "memory_gb": -1, "cores": 4 },
        "project": { "size": "huge", "jobs": 3, "release": true, "confirm_merge": false },
        "protect": ["~/alice/no-project", "relative/x", "../x", "~/alice/tidepool", "~/alice/lantern"],
        "unprotect": ["~/alice/old-atlas", "~/alice/lantern"],
    }));
    assert_eq!(
        all,
        [
            "cores",
            "memory_gb",
            "size",
            "confirm_merge",
            "release",
            "~/alice/no-project",
            "relative/x",
            "../x",
            "~/alice/tidepool",
            "~/alice/lantern",
            "~/alice/old-atlas"
        ]
    );
    assert_eq!(
        p.wrong(json!({ "machine": { "memory_gb": 64, "slots": 2 } })),
        ["memory_gb"]
    );
    assert_eq!(
        p.wrong(json!({ "machine": { "reserve_gb": 18 } })),
        ["reserve_gb"]
    );
    // A value that must stay hidden comes back with a question, never into a committed file.
    let token = ["ghp", "_", "A1b2C3d4E5f6G7h8I9j0K1l2"].concat();
    let step = json!([{ "name": "x", "run": format!("TOKEN={token} ./x") }]);
    assert_eq!(
        p.wrong(json!({ "project": { "precheck": step } })),
        ["precheck"]
    );
}

#[test]
fn a_body_of_another_form_is_refused() {
    let p = Page::new(Trouble::default());
    let before = p.c.files();
    for body in [
        "",
        "[]",
        "{}",
        "{\"seen\":{}}",
        "{\"seen\":{\"machine\":\"\",\"project\":\"\"},\"more\":1}",
        "\u{0}",
    ] {
        let refused = p.post(body.as_bytes());
        assert!(
            matches!(refused, Err(Refusal::Wrong(_))),
            "{body}: {refused:?}"
        );
    }
    assert_eq!(p.c.files(), before);
}

#[test]
fn a_value_that_is_hidden_is_locked() {
    let d = Disk::configured();
    let config = CONFIG.replace("on the shelf", "internal-12");
    let p = Page {
        c: Test::new(&d.root(), &config, Trouble::default()),
        d,
    };
    let v = p.get();
    assert_eq!(v["project"]["locked"], json!(["devices"]));
    assert!(!v.to_string().contains("internal-12"));
    assert_eq!(
        p.wrong(json!({ "project": { "devices": [] } })),
        ["devices"]
    );
    p.save(json!({ "project": { "jobs": 5 } })).unwrap();
    assert!(
        p.c.config_text().unwrap().contains("internal-12"),
        "the others can be changed"
    );
}

#[test]
fn who_may_not_write_changes_nothing() {
    for (trouble, why) in [
        (
            Trouble {
                agent: true,
                ..Trouble::default()
            },
            "settings.agent",
        ),
        (
            Trouble {
                locked: true,
                ..Trouble::default()
            },
            "settings.file",
        ),
        (
            Trouble {
                broken: true,
                ..Trouble::default()
            },
            "settings.broken",
        ),
    ] {
        let p = Page::new(trouble);
        let v = p.get();
        assert_eq!(
            (&v["writable"], &v["why_not"]),
            (&json!(false), &json!(why))
        );
        let before = p.c.files();
        let refused = p.save(json!({ "project": { "jobs": 3 } }));
        assert!(matches!(refused, Err(Refusal::Never(_))), "{why}");
        assert_eq!(p.c.files(), before);
        assert!(p.c.written.lock().unwrap().is_empty());
    }
}

#[test]
fn when_a_step_fails_the_ones_before_it_are_taken_back() {
    let parts = json!({
        "machine": { "slots": 3 }, "project": { "jobs": 3 }, "protect": ["~/alice/old-atlas"],
        "unprotect": ["~/alice/lantern"],
    });
    for trouble in [
        Trouble {
            no_set: true,
            ..Trouble::default()
        },
        Trouble {
            no_config: true,
            ..Trouble::default()
        },
    ] {
        let p = Page::new(trouble);
        let (before, config) = (p.get()["machine"].clone(), p.c.config_text());
        match p.save(parts.clone()) {
            Err(Refusal::Failed(why)) => assert_eq!(why.len(), 1, "{why:?}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            (p.get()["machine"].clone(), p.c.config_text()),
            (before, config)
        );
    }
    // The value stands in the file: that is done, with a word about the rest.
    let p = Page::new(Trouble {
        half_set: true,
        ..Trouble::default()
    });
    let done = p.save(json!({ "machine": { "slots": 3 } })).unwrap();
    assert_eq!(done["machine"]["values"]["slots"], 3);
    assert_eq!(
        done["said"],
        json!(["the builds that run keep the old limit"])
    );
}
