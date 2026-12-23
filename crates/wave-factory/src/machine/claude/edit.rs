//! Changing one entry of `env` in the text of a JSON file. Read and written back by a JSON library the file would come out
//! with its keys in another order, so only the bytes of the entry are touched.

use serde_json::Value;
use std::ops::Range;

/// One `"key": value` in an object, by its place in the text.
struct Member {
    key: Range<usize>,
    value: Range<usize>,
}

/// An object: the place behind its `{`, and its members.
struct Object {
    inside: usize,
    end: usize,
    members: Vec<Member>,
}

/// The value of `env.<key>`.
pub fn value(text: &str, key: &str) -> Result<Option<Value>, String> {
    let Some((env, _)) = env(text)? else {
        return Ok(None);
    };
    let found = find(text, &env, key)?;
    found.map(|m| json(&text[m.value.clone()])).transpose()
}

/// The text with `env.<key>` set to `value`.
pub fn set(text: &str, key: &str, value: &str) -> Result<String, String> {
    let quoted = |text: &str| Value::from(text).to_string();
    let entry = format!("{}: {}", quoted(key), quoted(value));
    let Some((env, _)) = env(text)? else {
        let root = object(text, start(text))?;
        let gap = gap(text, &root, "\n  ");
        let env = format!("\"env\": {{{}{entry}{gap}}}", deeper(&gap));
        return Ok(insert(text, &root, (&gap, "\n"), &env));
    };
    if let Some(member) = find(text, &env, key)? {
        return Ok(spliced(text, member.value.clone(), &quoted(value)));
    }
    let root = object(text, start(text))?;
    let outer = gap(text, &root, "");
    let gap = gap(text, &env, &deeper(&outer));
    Ok(insert(text, &env, (&gap, &outer), &entry))
}

/// The text without `env.<key>`. An `env` that is empty then stays: it may have been so before.
pub fn remove(text: &str, key: &str) -> Result<String, String> {
    let Some((env, _)) = env(text)? else {
        return Ok(text.into());
    };
    let Some(at) = env.members.iter().position(|m| is_key(text, m, key)) else {
        return Ok(text.into());
    };
    find(text, &env, key)?;
    let members = &env.members;
    let cut = match (at.checked_sub(1).map(|n| &members[n]), members.get(at + 1)) {
        (Some(before), _) => before.value.end..members[at].value.end,
        (None, Some(next)) => members[at].key.start..next.key.start,
        (None, None) => env.inside..env.end,
    };
    Ok(spliced(text, cut, ""))
}

fn spliced(text: &str, place: Range<usize>, new: &str) -> String {
    format!("{}{new}{}", &text[..place.start], &text[place.end..])
}

/// The new member as the last one. `gap` stands before it, and `back` before the bracket when it is the only one.
fn insert(text: &str, object: &Object, (gap, back): (&str, &str), entry: &str) -> String {
    match object.members.last() {
        Some(last) => {
            let end = last.value.end;
            spliced(text, end..end, &format!(",{gap}{entry}"))
        }
        None => {
            let back = if gap.contains('\n') { back } else { "" };
            let new = format!("{gap}{entry}{back}");
            spliced(text, object.inside..object.end, &new)
        }
    }
}

/// What stands before the members of an object, as in the file; `usual` when it has none.
fn gap(text: &str, object: &Object, usual: &str) -> String {
    let Some(first) = object.members.first() else {
        return usual.into();
    };
    // With several, how the last one begins: the first may stand beside the bracket.
    let from = object.members.iter().rev().nth(1).map(|m| m.value.end);
    let last = object.members.last().unwrap_or(first);
    let between = &text[from.unwrap_or(object.inside)..last.key.start];
    between
        .trim_start()
        .strip_prefix(',')
        .unwrap_or(between)
        .into()
}

/// The gap of one level further in. A file on one line stays on one line.
fn deeper(gap: &str) -> String {
    match gap.rsplit_once('\n') {
        None => String::new(),
        Some((_, indent)) if indent.starts_with('\t') => format!("{gap}\t"),
        Some((_, indent)) => format!("{gap}{}", if indent.is_empty() { "  " } else { indent }),
    }
}

/// The object `env` and its member in the root, after the whole text was found to be JSON.
fn env(text: &str) -> Result<Option<(Object, Range<usize>)>, String> {
    let whole = json(text)?;
    if !whole.is_object() {
        return Err("it holds no JSON object".into());
    }
    let root = object(text, start(text))?;
    let Some(member) = find(text, &root, "env")? else {
        return Ok(None);
    };
    if !whole["env"].is_object() {
        return Err("its `env` is no object".into());
    }
    let env = object(text, member.value.start)?;
    Ok(Some((env, member.value.clone())))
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

/// The member with that key. Of two with the same key each program believes another one.
fn find<'a>(text: &str, object: &'a Object, key: &str) -> Result<Option<&'a Member>, String> {
    let mut found = object.members.iter().filter(|m| is_key(text, m, key));
    let first = found.next();
    if found.next().is_some() {
        return Err(format!("it has {key:?} twice"));
    }
    Ok(first)
}

fn is_key(text: &str, member: &Member, key: &str) -> bool {
    serde_json::from_str::<String>(&text[member.key.clone()]).is_ok_and(|k| k == key)
}

/// The first place that is no space.
fn start(text: &str) -> usize {
    text.len() - text.trim_start().len()
}

/// Reads the members of the object that begins at `from`. The text is known to be JSON.
fn object(text: &str, from: usize) -> Result<Object, String> {
    let lost = || "its form is not understood".to_string();
    let bytes = text.as_bytes();
    let skip = |mut at: usize| {
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        at
    };
    let mut object = Object {
        inside: from + 1,
        end: from + 1,
        members: Vec::new(),
    };
    let mut at = skip(object.inside);
    loop {
        match bytes.get(at) {
            Some(b'}') => {
                object.end = at;
                return Ok(object);
            }
            Some(b',') => at = skip(at + 1),
            Some(b'"') => {
                let key = at..end_of(bytes, at).ok_or_else(lost)?;
                // Behind the key stands the colon.
                let begin = skip(skip(key.end) + 1);
                let value = begin..end_of(bytes, begin).ok_or_else(lost)?;
                at = skip(value.end);
                object.members.push(Member { key, value });
            }
            _ => return Err(lost()),
        }
    }
}

/// The end of the value that begins at `from`.
fn end_of(bytes: &[u8], from: usize) -> Option<usize> {
    let (mut depth, mut at, mut in_text) = (0usize, from, false);
    loop {
        let b = *bytes.get(at)?;
        match b {
            b'\\' if in_text => at += 1,
            b'"' => in_text = !in_text,
            _ if in_text => {}
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.checked_sub(1)?,
            _ => {}
        }
        at += 1;
        // A number or a word ends where something else begins.
        let next = bytes.get(at);
        let goes_on = !matches!(b, b'"' | b'}' | b']')
            && next.is_some_and(|n| !n.is_ascii_whitespace() && !matches!(n, b',' | b'}' | b']'));
        if !in_text && depth == 0 && !goes_on {
            return Some(at);
        }
    }
}

#[cfg(test)]
mod tests;
