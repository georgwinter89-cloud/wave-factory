//! What the owner switches in a wave file: a lane in or out, and the size. Only these bytes change.

use super::WaveFile;
use crate::config::Size;
use serde_json::Value;
use std::ops::Range;

/// The new text of a wave file, and the lanes that changed: with a lane go those that come after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchedLanes {
    pub text: String,
    pub lanes: Vec<String>,
}

/// Takes a lane out of the wave, and with it every lane that starts from its branch; or takes it in again, which is refused
/// while the lane it comes after is out.
pub fn switch_lane(text: &str, id: &str, goes: bool) -> Result<SwitchedLanes, String> {
    let wave = WaveFile::parse(text)?;
    let lane = wave.lanes.iter().find(|lane| lane.id == id);
    let lane = lane.ok_or_else(|| format!("the wave has no lane {id}"))?;
    let mut ids = vec![id];
    if goes {
        let before = wave
            .lanes
            .iter()
            .find(|l| Some(&l.id) == lane.after.as_ref());
        if let Some(before) = before.filter(|before| before.off) {
            return Err(format!(
                "lane {id} comes after {}, which is out: take that one in first",
                before.id
            ));
        }
    } else {
        // Each lane found adds those that come after it.
        let mut done = 0;
        while let Some(before) = ids.get(done).copied() {
            let next = wave
                .lanes
                .iter()
                .filter(|l| l.after.as_deref() == Some(before));
            let next: Vec<&str> = next.map(|l| l.id.as_str()).collect();
            ids.extend(
                next.into_iter()
                    .filter(|id| !ids.contains(id))
                    .collect::<Vec<_>>(),
            );
            done += 1;
        }
    }
    // In the file's order. A lane that stands there twice is an error of `plan`; both are switched.
    let lanes: Vec<usize> = (0..wave.lanes.len())
        .filter(|i| ids.contains(&wave.lanes[*i].id.as_str()) && wave.lanes[*i].off == goes)
        .collect();
    let mut wanted: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut new = text.to_string();
    // From the last one on, so that the places of the others still hold.
    for i in lanes.iter().rev() {
        let all = members(&new, start_of(&new)?)?;
        let list = named(&all, "lanes").ok_or(ODD)?;
        let entries = elements(&new, list.value.start)?;
        let lane = members(&new, entries.get(*i).ok_or(ODD)?.start)?;
        let value = (!goes).then_some("true");
        new = with_member(&new, &lane, "off", value)?;
        let lane = wanted["lanes"][*i].as_object_mut().ok_or(ODD)?;
        match goes {
            true => lane.remove("off"),
            false => lane.insert("off".into(), true.into()),
        };
    }
    Ok(SwitchedLanes {
        text: proven(new, &wanted)?,
        lanes: lanes.iter().map(|i| wave.lanes[*i].id.clone()).collect(),
    })
}

/// Sets the size; None takes it out, and the project's own holds.
pub fn switch_size(text: &str, size: Option<Size>) -> Result<String, String> {
    WaveFile::parse(text)?;
    let mut wanted: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let all = members(text, start_of(text)?)?;
    let word = size.map(|size| format!("\"{}\"", size.word()));
    let new = with_member(text, &all, "size", word.as_deref())?;
    let map = wanted.as_object_mut().ok_or(ODD)?;
    match size {
        Some(size) => map.insert("size".into(), size.word().into()),
        None => map.remove("size"),
    };
    proven(new, &wanted)
}

const ODD: &str =
    "the wave file is written in a way that a program cannot change: change it by hand";

/// The new text, once it is a wave file and says exactly what was wanted.
fn proven(new: String, wanted: &Value) -> Result<String, String> {
    WaveFile::parse(&new)?;
    let is = serde_json::from_str::<Value>(&new).map_err(|e| e.to_string())?;
    if is != *wanted {
        return Err(ODD.into());
    }
    Ok(new)
}

/// Sets a member of an object, behind its others when it is new, or takes it out.
fn with_member(
    text: &str,
    all: &[Member],
    key: &str,
    value: Option<&str>,
) -> Result<String, String> {
    let at = all.iter().position(|member| member.key == key);
    let (range, new) = match (at, value) {
        (None, None) => return Ok(text.into()),
        (Some(at), Some(value)) => (all[at].value.clone(), value.to_string()),
        (Some(0), None) => {
            let next = all.get(1).ok_or(ODD)?;
            (all[0].start..next.start, String::new())
        }
        (Some(at), None) => (all[at - 1].value.end..all[at].value.end, String::new()),
        (None, Some(value)) => {
            let [.., before, last] = all else {
                return Err(ODD.into());
            };
            // The comma and the line break that stand between two others.
            let between = &text[before.value.end..last.start];
            let end = last.value.end;
            (end..end, format!("{between}\"{key}\": {value}"))
        }
    };
    Ok([&text[..range.start], &new, &text[range.end..]].concat())
}

/// One `"key": value` of an object.
struct Member {
    /// Where its key begins.
    start: usize,
    key: String,
    value: Range<usize>,
}

fn named<'a>(all: &'a [Member], key: &str) -> Option<&'a Member> {
    all.iter().find(|member| member.key == key)
}

// serde_json tells no places. The text below has passed it, so only its marks and strings have to be told apart here; what
// is odd nevertheless ends as an error, never as a panic.

fn start_of(text: &str) -> Result<usize, String> {
    text.find('{').ok_or(ODD.into())
}

/// The members of the object that begins at this byte.
fn members(text: &str, start: usize) -> Result<Vec<Member>, String> {
    let parts = elements(text, start)?;
    let mut all = Vec::new();
    for part in parts {
        let key_end = value_end(text, part.start).ok_or(ODD)?;
        let key = serde_json::from_str(&text[part.start..key_end]).map_err(|_| ODD)?;
        let rest = &text[key_end..part.end];
        let behind = rest.trim_start().strip_prefix(':').ok_or(ODD)?.trim_start();
        all.push(Member {
            start: part.start,
            key,
            value: part.end - behind.len()..part.end,
        });
    }
    Ok(all)
}

/// What stands between the commas of the list or object that begins at this byte, without the spaces around it.
fn elements(text: &str, start: usize) -> Result<Vec<Range<usize>>, String> {
    let bytes = text.as_bytes();
    if !matches!(bytes.get(start), Some(b'{' | b'[')) {
        return Err(ODD.into());
    }
    let mut all = Vec::new();
    let mut from = start + 1;
    let mut at = from;
    loop {
        match bytes.get(at).ok_or(ODD)? {
            b',' | b'}' | b']' => {
                let part = &text[from..at];
                let lead = part.len() - part.trim_start().len();
                if !part.trim().is_empty() {
                    all.push(from + lead..from + part.trim_end().len());
                }
                if bytes[at] != b',' {
                    return Ok(all);
                }
                at += 1;
                from = at;
            }
            b'"' | b'{' | b'[' => at = value_end(text, at).ok_or(ODD)?,
            _ => at += 1,
        }
    }
}

/// The end of the string, object or list that begins at this byte.
fn value_end(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let (mut at, mut depth) = (start, 0);
    loop {
        match bytes.get(at)? {
            b'"' => {
                at += 1;
                while *bytes.get(at)? != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            _ => {}
        }
        at += 1;
        if depth <= 0 {
            return Some(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written by hand: two layouts, escapes, words that look like marks, and fields in another order.
    const WAVE: &str = r#"{
  "wave": "001-parser",
  "goal": "Größer: \"off\": true, {[\\",
  "base": "main",
  "lanes": [
    { "id": "PA", "title": "a } ]", "areas": ["core"], "owned": ["src/"], "text": "\u00fc, \"lanes\": [" },
    {
      "title": "b",
      "text": "Second",
      "after": "PA",
      "areas": [],
      "owned": [],
      "id": "PB"
    },
    {"id":"PC","title":"c","areas":[],"owned":[],"text":"x","after":"PB","spec":["S1","S2"]},
    {"id":"PD","title":"d","areas":[],"owned":[],"text":"x","after":null}
  ]
}
"#;

    #[test]
    fn a_lane_goes_with_those_behind_it_and_comes_back() {
        let out = switch_lane(WAVE, "PB", false).unwrap();
        assert_eq!(out.lanes, ["PB", "PC"]);
        let want = WAVE
            .replace("\"id\": \"PB\"\n", "\"id\": \"PB\",\n      \"off\": true\n")
            .replace("[\"S1\",\"S2\"]}", "[\"S1\",\"S2\"],\"off\": true}");
        assert_eq!(out.text, want);
        let refused = switch_lane(&out.text, "PC", true).unwrap_err();
        assert!(
            refused.contains("PC comes after PB, which is out"),
            "{refused}"
        );
        let one = switch_lane(&out.text, "PB", true).unwrap();
        assert_eq!(one.lanes, ["PB"]);
        assert_eq!(switch_lane(&one.text, "PC", true).unwrap().text, WAVE);

        let first = switch_lane(WAVE, "PA", false).unwrap();
        assert_eq!(first.lanes, ["PA", "PB", "PC"]);
        // It is out already: nothing is left to do.
        let again = switch_lane(&first.text, "PA", false).unwrap();
        assert_eq!((again.text, again.lanes.len()), (first.text, 0));
        assert!(switch_lane(WAVE, "PX", false).is_err());
    }

    #[test]
    fn off_can_stand_anywhere_in_a_lane() {
        for with in [
            "{\"off\": true, \"id\":\"PD\"",
            "{\"id\":\"PD\" , \"off\" : true",
        ] {
            let text = WAVE.replace("{\"id\":\"PD\"", with);
            assert_eq!(switch_lane(&text, "PD", true).unwrap().text, WAVE);
        }
        let text = WAVE.replace("\"after\":null}", "\"off\":false}");
        let new = switch_lane(&text, "PD", false).unwrap().text;
        assert_eq!(new, text.replace("\"off\":false", "\"off\":true"));
    }

    #[test]
    fn the_size_is_set_and_taken_out() {
        let lean = switch_size(WAVE, Some(Size::Lean)).unwrap();
        assert_eq!(
            lean,
            WAVE.replace("  ]\n}", "  ],\n  \"size\": \"lean\"\n}")
        );
        let full = switch_size(&lean, Some(Size::Full)).unwrap();
        assert_eq!(full, lean.replace("lean", "full"));
        assert_eq!(switch_size(&full, None).unwrap(), WAVE);
        assert_eq!(switch_size(WAVE, None).unwrap(), WAVE);
        let none = WAVE.replace("\"goal\"", "\"size\": null, \"goal\"");
        let small = switch_size(&none, Some(Size::Small)).unwrap();
        assert_eq!(small, none.replace("null, \"goal", "\"small\", \"goal"));
    }

    #[test]
    fn what_is_no_wave_file_is_not_changed() {
        for bad in [
            "",
            "{",
            "[]",
            "{}",
            "{\"wave\": \"a\", \"wave\": \"b\"}",
            "\"{\"",
        ] {
            assert!(switch_size(bad, Some(Size::Lean)).is_err(), "{bad}");
            assert!(switch_lane(bad, "PA", false).is_err(), "{bad}");
        }
        let odd = WAVE.replace("\"goal\"", "\"gaol\"");
        assert!(switch_lane(&odd, "PA", false).unwrap_err().contains("gaol"));
    }
}
