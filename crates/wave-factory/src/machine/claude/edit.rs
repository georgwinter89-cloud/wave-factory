//! Changing one entry of `env` in the text of Claude Code's settings.

use crate::json_text::{self, Object, find, gap, object, root};
use serde_json::Value;

/// The value of `env.<key>`.
pub fn value(text: &str, key: &str) -> Result<Option<Value>, String> {
    let Some(env) = env(text)? else {
        return Ok(None);
    };
    let found = find(text, &env, key)?;
    found.map(|place| json(&text[place])).transpose()
}

/// The text with `env.<key>` set to `value`.
pub fn set(text: &str, key: &str, value: &str) -> Result<String, String> {
    let quoted = |text: &str| Value::from(text).to_string();
    let env = env(text)?;
    let root = root(text)?;
    let Some(env) = env else {
        let gap = gap(text, &root, "\n  ");
        let entry = format!("{}: {}", quoted(key), quoted(value));
        let env = format!("{{{}{entry}{gap}}}", deeper(&gap));
        return json_text::set(text, &root, "env", &env, (&gap, "\n"));
    };
    let outer = gap(text, &root, "");
    json_text::set(text, &env, key, &quoted(value), (&deeper(&outer), &outer))
}

/// The text without `env.<key>`. An `env` that is empty then stays: it may have been so before.
pub fn remove(text: &str, key: &str) -> Result<String, String> {
    match env(text)? {
        Some(env) => json_text::remove(text, &env, key),
        None => Ok(text.into()),
    }
}

/// The gap of one level further in. A file on one line stays on one line.
fn deeper(gap: &str) -> String {
    match gap.rsplit_once('\n') {
        None => String::new(),
        Some((_, indent)) if indent.starts_with('\t') => format!("{gap}\t"),
        Some((_, indent)) => format!("{gap}{}", if indent.is_empty() { "  " } else { indent }),
    }
}

/// The object `env`, after the whole text was found to be JSON.
fn env(text: &str) -> Result<Option<Object>, String> {
    let whole = json(text)?;
    if !whole.is_object() {
        return Err("it holds no JSON object".into());
    }
    let Some(place) = find(text, &root(text)?, "env")? else {
        return Ok(None);
    };
    if !whole["env"].is_object() {
        return Err("its `env` is no object".into());
    }
    object(text, place.start).map(Some)
}

fn json(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| {
        if text.trim().is_empty() {
            "it is empty, and so no valid JSON: remove it".into()
        } else {
            format!("it is no valid JSON ({e})")
        }
    })
}

#[cfg(test)]
mod tests;
