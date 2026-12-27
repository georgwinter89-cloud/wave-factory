//! The switches on an invented computer: what a click does to the notes' texts, and what it may not do.

mod bins;
mod disk;
mod hidden;
mod kept;
mod refused;
mod shown;
mod switches;
mod taken;
mod taken_built;
mod undated;
mod words;

use super::computer::{Test, Trouble};
use super::{CONFIG, rules};
use crate::notes::{Desk, Note, save};
use crate::settings::Refusal;
use serde_json::{Value, json};
use std::path::Path;

pub const SPEC: &str = "\
# Notes

## Goal
- S1 [fixed, built] It keeps notes.
- S2 [open] It has a search.

## Looks
- S3 [open] Which color?
- S4 [fixed] May it blink?
  Answer (2026-01-02): never
- S5 [fixed] Runs on internal-4711.
- S6 [fixed] Where does it run?
  Answer (2026-01-03): on internal-4711
";

pub const OPEN: &str = "\
# Open

## For the next wave
- Titles get lost.

## Later
- A dark page.

## Waiting for the owner
- Which font?
  Options: Sans | Serif | that of internal-12
- Which color?
  Answer (2026-01-02): green

## To try by hand
- [new] Write a note.
  How: `notes add`
- [fails 2026-01-02] Delete it.
  Says: it stays

## Ideas
- A sound.

## Proposed build rules
- **Every error names its line.** *Why: nobody wants to search.*
";

pub const RULES: &str = "\
# Rules

1. **Search first.** *Why: two versions drift apart.*
2. **Never weaken a test.** *Why: it told you something.*
";

pub const WAVE: &str = r#"{
  "wave": "002-looks", "goal": "It looks good.", "base": "main",
  "lanes": [
    { "id": "CO", "title": "Colors", "areas": ["a"], "owned": ["src/a"], "text": "x", "spec": ["S3", "S1"] },
    { "id": "DA", "title": "Dark", "areas": ["a"], "owned": ["src/b"], "text": "x", "after": "CO" },
    { "id": "FO", "title": "Fonts", "areas": ["a"], "owned": ["src/c"], "text": "x", "spec": ["S2"], "off": true }
  ]
}
"#;

pub const ALL: [(&str, &str); 4] = [
    ("factory/SPEC.md", SPEC),
    ("factory/OPEN.md", OPEN),
    ("factory/BUILD-RULES.md", RULES),
    ("factory/waves/002-looks.json", WAVE),
];

fn wave() -> Note {
    Note::Wave("002-looks".into())
}

struct Page {
    c: Test,
}

impl Page {
    fn new(trouble: Trouble, notes: &[(&str, &str)]) -> Page {
        Page::configured(CONFIG, trouble, notes)
    }

    fn configured(config: &str, trouble: Trouble, notes: &[(&str, &str)]) -> Page {
        // The lanes of its wave work in this area.
        let config = format!("{config}[areas.a]\npaths = [\"src\"]\n");
        let c = Test::new(Path::new("/home/alice/notes"), &config, trouble).with_notes(notes);
        Page { c }
    }

    fn usual() -> Page {
        Page::new(Trouble::default(), &ALL)
    }

    fn with<T>(&self, work: impl Fn(&Desk) -> T) -> T {
        let rules = rules();
        work(&Desk {
            computer: &self.c,
            red: &rules.red,
        })
    }

    fn state(&self) -> Value {
        self.with(|desk| serde_json::to_value(desk.answer()).unwrap())
    }

    fn send(&self, change: &Value) -> Result<Value, Refusal> {
        let body = json!({ "change": change }).to_string();
        self.with(|desk| save(desk, body.as_bytes()).map(|s| serde_json::to_value(s).unwrap()))
    }

    #[track_caller]
    fn click(&self, change: &Value) -> Value {
        self.send(change)
            .unwrap_or_else(|e| panic!("{change}: {e:?}"))
    }

    /// The refusal as the status that the page gets, and its sentence.
    #[track_caller]
    fn refused(&self, change: &Value) -> (u16, String) {
        let (status, errors) = match self.send(change) {
            Ok(_) => panic!("{change} was taken"),
            Err(Refusal::Never(e)) => (403, e),
            Err(Refusal::Stale(e)) => (409, e),
            Err(Refusal::Wrong(e)) => (422, e),
            Err(Refusal::Failed(e)) => (500, e),
        };
        assert_eq!(errors.len(), 1, "{errors:?}");
        (status, errors[0].text.clone())
    }

    fn texts(&self) -> Vec<String> {
        let notes = [Note::Spec, Note::Open, Note::Rules, wave()];
        notes.iter().map(|n| self.c.text(n)).collect()
    }

    /// The mark of the only entry that begins with this text, or has this number.
    #[track_caller]
    fn mark(&self, text: &str) -> String {
        let v = self.state();
        let points = v["open"]["groups"].as_array().into_iter().flatten();
        let points = points.flat_map(|g| g["points"].as_array().unwrap());
        let others = [&v["spec"]["points"], &v["rules"]["rules"]];
        let others = others.into_iter().filter_map(Value::as_array).flatten();
        let its = |e: &&Value| e["text"].as_str().unwrap().starts_with(text) || e["id"] == text;
        let all: Vec<&Value> = points.chain(others).filter(its).collect();
        assert_eq!(all.len(), 1, "{text}: {all:?}");
        all[0]["mark"].as_str().unwrap().into()
    }

    fn wave_mark(&self) -> String {
        self.state()["wave"]["mark"].as_str().unwrap().into()
    }

    fn answer(&self, id: &str, text: &str) -> Value {
        json!({ "do": "spec", "mark": self.mark(id), "fixed": true, "answer": text })
    }

    fn lane(&self, id: &str, is_in: bool) -> Value {
        json!({ "do": "lane", "wave": "002-looks", "mark": self.wave_mark(), "id": id, "in": is_in })
    }

    fn size(&self, size: Option<&str>) -> Value {
        json!({ "do": "size", "wave": "002-looks", "mark": self.wave_mark(), "size": size })
    }
}
