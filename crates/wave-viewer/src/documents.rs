//! The project's knowledge files as the page reads them: a fixed list, so that no request can name another file.

use crate::long;
use crate::notes::{Note, WAVES};
use crate::redact::Redactor;
use crate::secrets;
use crate::settings::file::is_gone;
use serde::Serialize;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// The board's banks: the part's name on the board, and its file or folder. `web/layout.js` has the same list.
pub const BANKS: [(&str, &str); 9] = [
    ("b:agents", "AGENTS.md"),
    ("b:spec", "factory/SPEC.md"),
    ("b:decisions", "factory/DECISIONS.md"),
    ("b:contracts", "factory/CONTRACTS.md"),
    ("b:waves", WAVES),
    ("b:open", "factory/OPEN.md"),
    ("b:reds", "factory/KNOWN-REDS.md"),
    ("b:rules", "factory/BUILD-RULES.md"),
    ("b:upkeep", "factory/UPKEEP.md"),
];

/// The most bytes of a document.
pub const MOST: usize = 1 << 20;

/// A document's first bytes and when it last changed (ms).
pub type Text = (Vec<u8>, i64);

/// Opens a file of the list, named from the project's folder on. No run is needed for it.
pub type Open<'a> = &'a dyn Fn(&str) -> Option<Text>;

#[derive(Serialize)]
pub struct Document {
    /// From the project's folder on, as the changes name it.
    file: String,
    text: String,
    changed: Option<i64>,
    missing: bool,
    /// Something at its end is not shown.
    cut: bool,
}

/// The file a key stands for; nothing for any other word. The bank of the waves is a folder and opens this wave's file, and
/// nothing where `wave` is empty because there is none.
pub fn file_of(key: &str, wave: &str) -> Option<String> {
    match key {
        "spec" => return Some("SPEC.md".into()),
        "wave" | "waves" => {
            return crate::project::plain_name(wave).then(|| Note::Wave(wave.into()).path());
        }
        _ => {}
    }
    let bank = BANKS.iter().find(|(part, _)| part[2..] == *key)?;
    Some(bank.1.to_string())
}

/// The file that a key opens in this project: its specification is one the owner decides point by point, and an older
/// project has only the text at its root.
pub fn opened(open: Open, key: &str, wave: &str) -> Option<String> {
    let points = Note::Spec.path();
    if key == "spec" && open(&points).is_some() {
        return Some(points);
    }
    file_of(key, wave)
}

pub fn read(red: &Redactor, open: Open, file: String) -> Document {
    let Some((bytes, changed)) = open(&file) else {
        return Document {
            file: red.redact(&file),
            text: String::new(),
            changed: None,
            missing: true,
            cut: false,
        };
    };
    let all = String::from_utf8_lossy(&bytes);
    let (head, cut) = long::cut(&all, MOST);
    // In a JSON text a secret can stand behind escapes, so it is taken apart first.
    let parsed = file
        .ends_with(".json")
        .then(|| serde_json::from_str::<Value>(head).ok())
        .flatten();
    let text = parsed
        .and_then(|v| serde_json::to_string_pretty(&red.value(v)).ok())
        .unwrap_or_else(|| red.text(head));
    Document {
        file: red.redact(&file),
        text,
        changed: Some(changed),
        missing: false,
        cut,
    }
}

/// The file behind a name below `root`, without links; None when there is none. A link may lead to another file of the
/// project, but not out of it, and not to one with secrets.
pub fn real(root: &Path, file: &str) -> Result<Option<PathBuf>, String> {
    let failed = |e: io::Error| format!("cannot read it: {e}");
    let real = match root.join(file).canonicalize() {
        Err(e) if is_gone(&e) => {
            return Ok(None);
        }
        real => real.map_err(failed)?,
    };
    let root = root.canonicalize().map_err(failed)?;
    let inside = real
        .strip_prefix(&root)
        .map_err(|_| "it is a link that leads out of the project")?;
    if secrets::is_secret_file(&inside.to_string_lossy()) {
        return Err("it is a link to a file with secrets".into());
    }
    Ok(Some(real))
}

/// A file of the list below `root`. What [`real`] refuses is no document.
pub fn open(root: &Path, file: &str) -> Option<Text> {
    let real = real(root, file).ok()??;
    if !fs::metadata(&real).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    let opened = File::open(&real).ok()?;
    opened.take(MOST as u64 + 1).read_to_end(&mut bytes).ok()?;
    Some((bytes, crate::discover::mtime_ms(&real)))
}
