//! The wave that has not started, and the one that is being built.

use super::{Desk, Note, Now, Texts, mark};
use serde::Serialize;
use wave_factory::config::Size;
use wave_factory::wavefile::{self, WaveFile};

#[derive(Serialize)]
pub struct Wave {
    name: String,
    file: String,
    mark: String,
    size: Size,
    lanes: Vec<Lane>,
    agents: Agents,
    blocked_by: Vec<String>,
    problems: Vec<String>,
}

#[derive(Serialize)]
struct Lane {
    id: String,
    title: String,
    after: Option<String>,
    #[serde(rename = "in")]
    is_in: bool,
    spec: Vec<String>,
}

/// The least and the most agents that a wave of each size starts; null for a size that it cannot have.
#[derive(Serialize)]
struct Agents {
    small: Option<[usize; 2]>,
    lean: Option<[usize; 2]>,
    full: Option<[usize; 2]>,
}

#[derive(Serialize)]
pub struct Building {
    wave: String,
    points: Vec<String>,
}

/// Of the whole wave what the page can switch or shows beside a switch: a lane's long text may change without making a
/// click on the wave old.
pub fn wave_mark(wave: &WaveFile) -> String {
    let lanes = wave.lanes.iter();
    let lanes: Vec<_> = lanes
        .map(|l| (&l.id, &l.title, &l.after, l.off, &l.spec))
        .collect();
    mark((&wave.wave, wave.size.map(Size::word), lanes))
}

/// The wave for the page, and the size that holds where its file names none.
pub fn wave(desk: &Desk, texts: &Texts, wrong: &mut Vec<String>) -> Option<(Wave, Size)> {
    let (name, text) = texts.wave.as_ref()?;
    let file = Note::Wave(name.clone()).path();
    let wave = WaveFile::parse(text)
        .map_err(|e| wrong.push(format!("{file}: {e}")))
        .ok()?;
    let looked = desk.computer.look(&wave);
    let going = wave.going().count();
    let agents = |size| {
        let agents = wavefile::agents(size, going, looked.lenses)?;
        Some([agents.least, agents.most])
    };
    let shown = |s: &String| desk.red.redact(s);
    let lane = |l: &wavefile::LaneEntry| Lane {
        id: shown(&l.id),
        title: shown(&l.title),
        after: l.after.as_ref().map(shown),
        is_in: !l.off,
        spec: l.spec.iter().map(shown).collect(),
    };
    let wave = Wave {
        name: shown(&wave.wave),
        file: shown(&file),
        mark: wave_mark(&wave),
        size: looked.size,
        lanes: wave.lanes.iter().map(lane).collect(),
        agents: Agents {
            small: agents(Size::Small),
            lean: agents(Size::Lean),
            full: agents(Size::Full),
        },
        blocked_by: looked.blocked_by.iter().map(shown).collect(),
        problems: looked.problems.iter().map(|p| desk.red.text(p)).collect(),
    };
    Some((wave, looked.own))
}

pub fn building(desk: &Desk, now: &Now, wrong: &mut Vec<String>) -> Option<Building> {
    let note = Note::Wave(now.building.clone()?);
    let text = desk.computer.note(&note);
    let wave = text.and_then(|text| WaveFile::parse(&text.unwrap_or_default()));
    let wave = wave
        .map_err(|e| wrong.push(format!("{}: {e}", note.path())))
        .ok()?;
    let mut points: Vec<String> = Vec::new();
    for point in wave.going().flat_map(|lane| &lane.spec) {
        let shown = desk.red.redact(point);
        if !points.contains(&shown) {
            points.push(shown);
        }
    }
    Some(Building {
        wave: desk.red.redact(&wave.wave),
        points,
    })
}
