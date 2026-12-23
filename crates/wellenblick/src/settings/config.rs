//! The project's values that the page may change, as wave-factory.toml has them.

use crate::redact::Redactor;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use wave_factory::config::Config;

/// The keys of the page, in its order. That an owner's yes comes before a merge and a release is no key: it cannot be
/// named here.
pub const KEYS: [&str; 8] = [
    "size",
    "scout_model",
    "jobs",
    "min_free_gb",
    "precheck",
    "gate_a",
    "gate_b",
    "devices",
];

/// A step of the quick checks or the gate, or a device with its note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setting {
    Word(String),
    Number(u64),
    /// Steps, whose second field is `run`.
    Steps(Vec<Entry>),
    /// Devices, whose second field is `note`.
    Devices(Vec<Entry>),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Step {
    name: String,
    run: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Device {
    name: String,
    #[serde(default)]
    note: String,
}

impl Setting {
    /// The value of a key as the file has it, without the defaults that depend on the computer.
    pub fn of(config: &Config, key: &str) -> Option<Setting> {
        let steps = |all: &[wave_factory::config::Step]| {
            let entry = |s: &wave_factory::config::Step| Entry {
                name: s.name.clone(),
                text: s.run.clone(),
            };
            Setting::Steps(all.iter().map(entry).collect())
        };
        Some(match key {
            "size" => Setting::Word(config.wave.size.word().into()),
            "scout_model" => Setting::Word(config.wave.scout_model.clone()),
            "jobs" => Setting::Number(config.wave.jobs as u64),
            "min_free_gb" => Setting::Number(config.gate.min_free_gb),
            "precheck" => steps(&config.precheck),
            "gate_a" => steps(&config.gate.a),
            "gate_b" => steps(&config.gate.b),
            "devices" => {
                let entry = |d: &wave_factory::config::Device| Entry {
                    name: d.name.clone(),
                    text: d.note.clone(),
                };
                Setting::Devices(config.device.iter().map(entry).collect())
            }
            _ => return None,
        })
    }

    /// What the page sent for a key.
    pub fn sent(key: &str, v: &Value) -> Result<Setting, String> {
        let list = "want a list of entries with a name";
        Ok(match key {
            "size" | "scout_model" => Setting::Word(v.as_str().ok_or("want a text")?.trim().into()),
            "jobs" | "min_free_gb" => {
                let n = v.as_u64().filter(|n| i64::try_from(*n).is_ok());
                Setting::Number(n.ok_or("want a whole number that is not negative")?)
            }
            "precheck" | "gate_a" | "gate_b" => {
                let all: Vec<Step> = Vec::deserialize(v).map_err(|_| list)?;
                let entry = |s: Step| Entry {
                    name: s.name.trim().into(),
                    text: s.run.trim().into(),
                };
                Setting::Steps(all.into_iter().map(entry).collect())
            }
            "devices" => {
                let all: Vec<Device> = Vec::deserialize(v).map_err(|_| list)?;
                let entry = |d: Device| Entry {
                    name: d.name.trim().into(),
                    text: d.note.trim().into(),
                };
                Setting::Devices(all.into_iter().map(entry).collect())
            }
            _ => return Err("this page cannot change that".into()),
        })
    }

    pub fn json(&self) -> Value {
        let all = |list: &[Entry], text: &str| -> Value {
            let one = |e: &Entry| json!({ "name": e.name, text: e.text });
            list.iter().map(one).collect()
        };
        match self {
            Setting::Word(s) => s.as_str().into(),
            Setting::Number(n) => (*n).into(),
            Setting::Steps(list) => all(list, "run"),
            Setting::Devices(list) => all(list, "note"),
        }
    }

    /// Whether the page may see it as it is: no word of it is one that redaction hides.
    pub fn is_plain(&self, red: &Redactor) -> bool {
        let plain = |s: &str| red.redact(s) == s && red.text(s) == s;
        match self {
            Setting::Word(s) => plain(s),
            Setting::Number(n) => plain(&n.to_string()),
            Setting::Steps(list) | Setting::Devices(list) => {
                list.iter().all(|e| plain(&e.name) && plain(&e.text))
            }
        }
    }
}

/// What the page gets of the file: every value, and the keys it must not change.
pub fn shown(red: &Redactor, text: Option<&str>) -> (Map<String, Value>, Vec<&'static str>) {
    let (mut values, mut locked) = (Map::new(), Vec::new());
    // A file that `wave-factory` refuses says nothing for certain: the defaults are shown, and nothing can be changed.
    let config = text.filter(|t| Config::parse(t).is_ok()).and_then(read);
    let holds = config.clone().or_else(|| read("project.name = 'x'"));
    for key in KEYS {
        let value = holds.as_ref().and_then(|c| Setting::of(c, key));
        let value = value.filter(|v| v.is_plain(red));
        if config.is_none() || value.is_none() {
            locked.push(key);
        }
        values.insert(key.into(), value.map_or(Value::Null, |v| v.json()));
    }
    (values, locked)
}

/// The file's own values. `Config::parse` fills in what depends on the computer, and the page has to tell that from what
/// somebody wrote.
pub fn read(text: &str) -> Option<Config> {
    toml::from_str(text).ok()
}
