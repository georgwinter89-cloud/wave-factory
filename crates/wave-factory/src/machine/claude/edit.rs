//! Changing the text of Claude Code's settings: one entry of `env`, and the lists of the permissions.

use crate::json_text::{self, Object, elements, find, gap, object, root};
use serde_json::Value;
use std::ops::Range;

const ENV: &str = "env";

/// The value of `env.<key>`.
pub fn value(text: &str, key: &str) -> Result<Option<Value>, String> {
    let Some(env) = inside(text, ENV)? else {
        return Ok(None);
    };
    let found = find(text, &env, key)?;
    found.map(|place| json(&text[place])).transpose()
}

/// The text with `env.<key>` set to `value`.
pub fn set(text: &str, key: &str, value: &str) -> Result<String, String> {
    let quoted = |text: &str| Value::from(text).to_string();
    let env = inside(text, ENV)?;
    let root = root(text)?;
    let Some(env) = env else {
        let gap = gap(text, &root, "\n  ");
        let entry = format!("{}: {}", quoted(key), quoted(value));
        let env = format!("{{{}{entry}{gap}}}", deeper(&gap, &gap));
        return json_text::set(text, &root, ENV, &env, (&gap, "\n"));
    };
    let outer = gap(text, &root, "");
    json_text::set(
        text,
        &env,
        key,
        &quoted(value),
        (&deeper(&outer, &outer), &outer),
    )
}

/// The text without `env.<key>`. An `env` that is empty then stays: it may have been so before.
pub fn remove(text: &str, key: &str) -> Result<String, String> {
    match inside(text, ENV)? {
        Some(env) => json_text::remove(text, &env, key),
        None => Ok(text.into()),
    }
}

/// Whether the text has an `env`.
pub fn has_env(text: &str) -> Result<bool, String> {
    Ok(inside(text, ENV)?.is_some())
}

/// The text without an `env` that holds nothing.
pub fn remove_empty_env(text: &str) -> Result<String, String> {
    if json(text)?[ENV]
        .as_object()
        .is_some_and(|env| env.is_empty())
    {
        return json_text::remove(text, &root(text)?, ENV);
    }
    Ok(text.into())
}

/// The texts of the list `<outer>.<key>`, none when it is not there.
pub fn texts(text: &str, outer: &str, key: &str) -> Result<Vec<String>, String> {
    let Some(list) = list(text, outer, key)? else {
        return Ok(Vec::new());
    };
    serde_json::from_str(&text[list.clone()]).map_err(|_| {
        let line = line_of(text, list.start);
        format!("an entry of its `{outer}.{key}` is no text (line {line})")
    })
}

/// The text with more entries at the end of lists in the object `outer`. What of them is not there is made, and looks like
/// the rest of the file.
pub fn extend(text: &str, outer: &str, lists: &[(&str, &[String])]) -> Result<String, String> {
    let mut wanted = json(text)?;
    let mut new = text.to_string();
    for (key, more) in lists.iter().filter(|(_, more)| !more.is_empty()) {
        let mut all = texts(&new, outer, key)?;
        new = appended(&new, outer, key, more)?;
        all.extend(more.iter().cloned());
        wanted[outer][*key] = all.into();
    }
    // The owner's file, and texts in it that nobody here has seen: better no change than a wrong one.
    if json(&new)? != wanted {
        return Err(
            "it is written in a way that a program cannot change: change it by hand".into(),
        );
    }
    Ok(new)
}

fn appended(text: &str, outer: &str, key: &str, more: &[String]) -> Result<String, String> {
    let Some(object) = inside(text, outer)? else {
        let with = json_text::set(text, &root(text)?, outer, "{}", ("\n  ", "\n"))?;
        return appended(&with, outer, key, more);
    };
    let around = gap(text, &root(text)?, "");
    let Some(list) = list(text, outer, key)? else {
        let usual = (&*deeper(&around, &around), &*around);
        let with = json_text::set(text, &object, key, "[]", usual)?;
        return appended(&with, outer, key, more);
    };
    let entries: Vec<String> = more.iter().map(|m| Value::from(&**m).to_string()).collect();
    let close = list.end - 1;
    let starts = elements(text, list.start)?;
    let Some(last) = starts.last() else {
        let back = gap(text, &object, "");
        let (before, between, back) = match deeper(&back, &around) {
            new if new.is_empty() => (String::new(), ", ".into(), ""),
            new => (new.clone(), format!(",{new}"), &*back),
        };
        let new = format!("{before}{}{back}", entries.join(&between));
        return Ok(format!("{}{new}{}", &text[..=list.start], &text[close..]));
    };
    // How the last one begins; the only one may stand beside the bracket.
    let begun = text[..*last].trim_end().len();
    let between = match &text[begun..*last] {
        "" if starts.len() == 1 => " ",
        space => space,
    };
    let end = text[..close].trim_end().len();
    let new: String = entries.iter().map(|e| format!(",{between}{e}")).collect();
    Ok(format!("{}{new}{}", &text[..end], &text[end..]))
}

/// The gap of one level further in than `gap`; `first` is that of the outermost members, one level deep. A file on one line stays
/// on one line.
fn deeper(gap: &str, first: &str) -> String {
    let indent = |gap: &str| gap.rsplit_once('\n').map(|(_, indent)| indent.to_string());
    let Some(own) = indent(gap) else {
        return String::new();
    };
    let level = indent(first).filter(|level| !level.is_empty());
    let usual = if own.starts_with('\t') { "\t" } else { "  " };
    format!("{gap}{}", level.as_deref().unwrap_or(usual))
}

/// The object with that name in the outermost one, after the whole text was found to be JSON.
fn inside(text: &str, name: &str) -> Result<Option<Object>, String> {
    let whole = json(text)?;
    if !whole.is_object() {
        return Err("it holds no JSON object".into());
    }
    let Some(place) = find(text, &root(text)?, name)? else {
        return Ok(None);
    };
    if !whole[name].is_object() {
        let line = line_of(text, place.start);
        return Err(format!("its `{name}` is no object (line {line})"));
    }
    object(text, place.start).map(Some)
}

/// The place of the list `key` in the object `outer`.
fn list(text: &str, outer: &str, key: &str) -> Result<Option<Range<usize>>, String> {
    let Some(object) = inside(text, outer)? else {
        return Ok(None);
    };
    let Some(place) = find(text, &object, key)? else {
        return Ok(None);
    };
    if !text[place.clone()].starts_with('[') {
        let line = line_of(text, place.start);
        return Err(format!("its `{outer}.{key}` is no list (line {line})"));
    }
    Ok(Some(place))
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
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
