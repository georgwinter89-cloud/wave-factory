//! Changing one member of an object in the text of a JSON file. Read and written back by a JSON library the file would come out
//! with its keys in another order, and that library tells no places, so only the bytes of the member are touched here. The
//! texts have passed the library before: what is odd nevertheless ends as an error, never as a panic.

use serde_json::Value;
use std::ops::Range;

/// One `"key": value` in an object, by its place in the text.
struct Member {
    key: Range<usize>,
    value: Range<usize>,
}

/// An object: the place behind its `{`, that of its `}`, and its members.
pub struct Object {
    inside: usize,
    end: usize,
    members: Vec<Member>,
}

/// Where the value of that key stands.
pub fn find(text: &str, object: &Object, key: &str) -> Result<Option<Range<usize>>, String> {
    let at = position(text, object, key)?;
    Ok(at.map(|at| object.members[at].value.clone()))
}

/// Of two members with the same key each program believes another one.
fn position(text: &str, object: &Object, key: &str) -> Result<Option<usize>, String> {
    let is_key =
        |m: &Member| serde_json::from_str::<String>(&text[m.key.clone()]).is_ok_and(|k| k == key);
    let mut found = (0..object.members.len()).filter(|at| is_key(&object.members[*at]));
    let first = found.next();
    if found.next().is_some() {
        return Err(format!("it has {key:?} twice"));
    }
    Ok(first)
}

/// The text with `key` of this object set to `value`, which is JSON. A new member becomes the last one and looks like the
/// others; without others `usual` holds what stands before it and what stands behind it.
pub fn set(
    text: &str,
    object: &Object,
    key: &str,
    value: &str,
    usual: (&str, &str),
) -> Result<String, String> {
    if let Some(place) = find(text, object, key)? {
        return Ok(spliced(text, place, value));
    }
    let gap = gap(text, object, usual.0);
    let entry = format!("{}: {value}", Value::from(key));
    Ok(match object.members.last() {
        Some(last) => {
            let end = last.value.end;
            spliced(text, end..end, &format!(",{gap}{entry}"))
        }
        None => {
            let back = if gap.contains('\n') { usual.1 } else { "" };
            let new = format!("{gap}{entry}{back}");
            spliced(text, object.inside..object.end, &new)
        }
    })
}

/// The text without `key` of this object.
pub fn remove(text: &str, object: &Object, key: &str) -> Result<String, String> {
    let Some(at) = position(text, object, key)? else {
        return Ok(text.into());
    };
    let members = &object.members;
    let cut = match (at.checked_sub(1).map(|n| &members[n]), members.get(at + 1)) {
        (Some(before), _) => before.value.end..members[at].value.end,
        (None, Some(next)) => members[at].key.start..next.key.start,
        (None, None) => object.inside..object.end,
    };
    Ok(spliced(text, cut, ""))
}

fn spliced(text: &str, place: Range<usize>, new: &str) -> String {
    format!("{}{new}{}", &text[..place.start], &text[place.end..])
}

/// What stands before the members of an object, as in the file; `usual` when it has none.
pub fn gap(text: &str, object: &Object, usual: &str) -> String {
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

/// The object that is the whole text.
pub fn root(text: &str) -> Result<Object, String> {
    object(text, skip(text.as_bytes(), 0))
}

fn lost() -> String {
    "its form is not understood".into()
}

/// The first place from `at` on that is no space.
fn skip(bytes: &[u8], mut at: usize) -> usize {
    while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
        at += 1;
    }
    at
}

/// Reads the members of the object that begins at `from`.
pub fn object(text: &str, from: usize) -> Result<Object, String> {
    let bytes = text.as_bytes();
    if bytes.get(from) != Some(&b'{') {
        return Err(lost());
    }
    let mut object = Object {
        inside: from + 1,
        end: from + 1,
        members: Vec::new(),
    };
    let mut at = skip(bytes, object.inside);
    loop {
        match bytes.get(at) {
            Some(b'}') => {
                object.end = at;
                return Ok(object);
            }
            Some(b',') => at = skip(bytes, at + 1),
            Some(b'"') => {
                let key = at..end_of(bytes, at).ok_or_else(lost)?;
                // Behind the key stands the colon.
                let begin = skip(bytes, skip(bytes, key.end) + 1);
                let value = begin..end_of(bytes, begin).ok_or_else(lost)?;
                at = skip(bytes, value.end);
                object.members.push(Member { key, value });
            }
            _ => return Err(lost()),
        }
    }
}

/// Where the elements of the list that begins at `from` begin.
pub fn elements(text: &str, from: usize) -> Result<Vec<usize>, String> {
    let bytes = text.as_bytes();
    if bytes.get(from) != Some(&b'[') {
        return Err(lost());
    }
    let mut all = Vec::new();
    let mut at = skip(bytes, from + 1);
    loop {
        match bytes.get(at) {
            Some(b']') => return Ok(all),
            Some(b',') => at = skip(bytes, at + 1),
            _ => {
                all.push(at);
                at = skip(bytes, end_of(bytes, at).ok_or_else(lost)?);
            }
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
