//! The gate's records (`results/<wave>/gate-<a|b>[-N]/run.json`): when a part ran, its steps and how it ended.

use crate::json::{list, number, text};
use crate::model::{Dir, Event, Kind};
use crate::redact::Redactor;
use crate::say::{Key, Say};
use serde_json::Value;
use std::path::Path;

/// Every gate record of a wave: the folder's name and the record. One that is half written is left for the next look.
pub fn records(results: &Path, wave: &str) -> Vec<(String, Value)> {
    let Ok(rd) = std::fs::read_dir(results.join(wave)) else {
        return Vec::new();
    };
    let mut out: Vec<(String, Value)> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let file = name
                .starts_with("gate-")
                .then(|| e.path().join("run.json"))?;
            Some((
                name,
                serde_json::from_slice(&std::fs::read(file).ok()?).ok()?,
            ))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The start, the finished steps and the end of one record. Green means exit 0 and no warning in any step.
pub fn events(red: &Redactor, name: &str, v: &Value) -> Vec<Event> {
    let (target, part) = match text(v, "part").to_ascii_lowercase().as_str() {
        "a" => ("g:A", "A"),
        "b" => ("g:B", "B"),
        _ => return Vec::new(),
    };
    let Some(start) = number(v, "start") else {
        return Vec::new();
    };
    let ev = |t: i64, dir: Dir, id: &str, say: Say, ok: Option<bool>| {
        let mut e = Event::new(t, "gate", Kind::Test, dir, target, say);
        e.call = format!("{name}/{id}");
        e.size = 2000;
        e.ok = ok;
        e
    };
    let mut out = vec![ev(
        start,
        Dir::Out,
        "start",
        Say::new(Key::GateBegan).with("part", part),
        None,
    )];
    let (mut t, mut clean) = (start, true);
    for (i, s) in list(v, "steps").enumerate() {
        let Some(exit) = number(s, "exit") else {
            continue;
        };
        let seconds = s
            .get("seconds")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            .clamp(0.0, 1e6);
        let warnings = number(s, "warnings").unwrap_or(0);
        t = t.saturating_add((seconds * 1000.0) as i64);
        clean &= warnings == 0;
        let step = red.line(text(s, "name"), 40);
        let say = Say::new(Key::GateStep)
            .with("name", step)
            .with("seconds", seconds.round() as i64)
            .with("n", warnings);
        let mut e = ev(
            t,
            Dir::Back,
            &format!("step{i}"),
            say,
            Some(exit == 0 && warnings == 0),
        );
        e.detail = red.line(text(s, "run"), 160);
        out.push(e);
    }
    if let (Some(end), Some(exit)) = (number(v, "end"), number(v, "exit")) {
        let green = exit == 0 && clean;
        let key = if green { Key::GateGreen } else { Key::GateRed };
        let mut e = ev(
            end,
            Dir::Back,
            "end",
            Say::new(key).with("part", part),
            Some(green),
        );
        e.over = true;
        out.push(e);
    }
    out
}
