//! The project's values that the page may change, as wave-factory.toml has them.

use crate::redact::Redactor;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use wave_factory::config::{Config, Device, Program, Step};

/// What stands at a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Word,
    Number,
    Steps,
    Devices,
    Programs,
}

/// A value that the page may change, and where the file has it.
#[derive(Debug, PartialEq, Eq)]
pub struct Key {
    /// The page's name of it.
    pub name: &'static str,
    /// The table in the file, None for the file itself, and the entry in it.
    pub table: Option<&'static str>,
    pub entry: &'static str,
    pub kind: Kind,
}

const fn key(
    name: &'static str,
    table: Option<&'static str>,
    entry: &'static str,
    kind: Kind,
) -> Key {
    Key {
        name,
        table,
        entry,
        kind,
    }
}

/// Every key, in the page's order. That an owner's yes comes before a merge and a release is no key: it cannot be named
/// here.
pub static KEYS: [Key; 9] = [
    key("size", Some("wave"), "size", Kind::Word),
    key("scout_model", Some("wave"), "scout_model", Kind::Word),
    key("jobs", Some("wave"), "jobs", Kind::Number),
    key("min_free_gb", Some("gate"), "min_free_gb", Kind::Number),
    key("precheck", None, "precheck", Kind::Steps),
    key("gate_a", Some("gate"), "a", Kind::Steps),
    key("gate_b", Some("gate"), "b", Kind::Steps),
    key("devices", None, "device", Kind::Devices),
    key("programs", None, "program", Kind::Programs),
];

impl Key {
    pub fn named(name: &str) -> Result<&'static Key, String> {
        let known = KEYS.iter().find(|k| k.name == name);
        known.ok_or_else(|| "this page cannot change that".into())
    }
}

/// A step of the quick checks or the gate, or a device or a program with its note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub text: String,
    /// How a program is called, where the file says so. The page does not show it: what it sends without one keeps the
    /// file's, and an empty one takes that away.
    pub command: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setting {
    Word(String),
    Number(u64),
    /// Entries, and what the file calls their second field.
    List(&'static str, Vec<Entry>),
}

impl Setting {
    /// The value of a key in what [`read`] gives.
    pub fn of(config: &Value, key: &Key) -> Option<Setting> {
        let table = key.table.map_or(Some(config), |table| config.get(table))?;
        Setting::from(key.kind, table.get(key.entry)?).ok()
    }

    /// What the page sent for a key.
    pub fn sent(key: &Key, v: &Value) -> Result<Setting, String> {
        let bare = |s: String| s.trim().to_string();
        Ok(match Setting::from(key.kind, v)? {
            Setting::Word(s) => Setting::Word(bare(s)),
            Setting::Number(n) => Setting::Number(n),
            Setting::List(second, all) => {
                let entry = |e: Entry| Entry {
                    name: bare(e.name),
                    text: bare(e.text),
                    command: e.command.map(bare),
                };
                Setting::List(second, all.into_iter().map(entry).collect())
            }
        })
    }

    fn from(kind: Kind, v: &Value) -> Result<Setting, String> {
        let no_list = |_| "want a list of entries with a name";
        Ok(match kind {
            Kind::Word => Setting::Word(v.as_str().ok_or("want a text")?.into()),
            Kind::Number => {
                // The file's numbers have a sign, and with it no room for the greatest ones.
                let n = v.as_u64().filter(|n| i64::try_from(*n).is_ok());
                Setting::Number(n.ok_or("want a whole number that is not negative")?)
            }
            Kind::Steps => {
                let all: Vec<Step> = Vec::deserialize(v).map_err(no_list)?;
                let entry = |s: Step| Entry {
                    name: s.name,
                    text: s.run,
                    command: None,
                };
                Setting::List("run", all.into_iter().map(entry).collect())
            }
            Kind::Devices => {
                let all: Vec<Device> = Vec::deserialize(v).map_err(no_list)?;
                let entry = |d: Device| Entry {
                    name: d.name,
                    text: d.note,
                    command: None,
                };
                Setting::List("note", all.into_iter().map(entry).collect())
            }
            Kind::Programs => {
                let all: Vec<Program> = Vec::deserialize(v).map_err(no_list)?;
                let entry = |p: Program| Entry {
                    name: p.name,
                    text: p.note,
                    command: p.command,
                };
                Setting::List("note", all.into_iter().map(entry).collect())
            }
        })
    }

    pub fn json(&self) -> Value {
        match self {
            Setting::Word(s) => s.as_str().into(),
            Setting::Number(n) => (*n).into(),
            Setting::List(second, all) => {
                let one = |e: &Entry| {
                    let mut one = json!({ "name": e.name, *second: e.text });
                    if let Some(command) = &e.command {
                        one["command"] = command.as_str().into();
                    }
                    one
                };
                all.iter().map(one).collect()
            }
        }
    }

    /// Whether the page may see it as it is: no word of it is one that redaction hides.
    pub fn is_plain(&self, red: &Redactor) -> bool {
        let plain = |s: &str| red.redact(s) == s && red.text(s) == s;
        match self {
            Setting::Word(s) => plain(s),
            Setting::Number(n) => plain(&n.to_string()),
            Setting::List(_, all) => all.iter().all(|e| {
                plain(&e.name) && plain(&e.text) && e.command.as_deref().is_none_or(plain)
            }),
        }
    }
}

/// What the page gets of the file: every value, and the keys it must not change.
pub fn shown(red: &Redactor, text: Option<&str>) -> (Map<String, Value>, Vec<&'static str>) {
    let (mut values, mut locked) = (Map::new(), Vec::new());
    // A file that `wave-factory` refuses says nothing for certain: the defaults are shown, and nothing can be changed.
    let config = text.filter(|t| Config::parse(t).is_ok()).and_then(read);
    let holds = config.clone().or_else(|| read("project.name = 'x'"));
    for key in &KEYS {
        let value = holds.as_ref().and_then(|c| Setting::of(c, key));
        let value = value.filter(|v| v.is_plain(red));
        if config.is_none() || value.is_none() {
            locked.push(key.name);
        }
        values.insert(key.name.into(), value.map_or(Value::Null, |v| v.json()));
    }
    (values, locked)
}

/// The file's own values. `Config::parse` fills in what depends on the computer, and the page has to tell that from what
/// somebody wrote.
pub fn read(text: &str) -> Option<Value> {
    let config: Config = toml::from_str(text).ok()?;
    serde_json::to_value(config).ok()
}
