//! Points that the owner takes out of the specification and of the open points, and brings back until the desk commits it.
//! What was taken out stands nowhere but in the last commit: whatever that cannot give back is asked about or refused, here as
//! well as on the page.

use super::answer::{kind, place_mark};
use super::apply::{Done, Edits, marked, open_point, receiving, refused, stale, there, wrong};
use super::wave::in_work;
use super::{Desk, Note, Now, Texts};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wave_factory::config::{Config, FILE};
use wave_factory::notes::{self, Dropped, GroupKind, Open, OpenPoint, Point, is_same_entry};

/// The two files whose points can be taken out.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Which {
    Spec,
    Open,
}

/// Whether a point can be taken out, for its bin on the page.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Bin {
    Free,
    /// It is not as the last commit has it, and only that would come back.
    Changed,
    /// No commit has it.
    New,
    /// Another point says the same, so nobody could tell which one went.
    Twice,
    /// A wave that has begun and is not merged builds it.
    Building,
    /// Nobody can tell whether such a wave does.
    Unsure,
}

/// What decides that: the notes of the last commit, and the points that waves are building.
pub struct Bins<'a> {
    spec: Option<(&'a str, notes::Spec)>,
    open: Option<(&'a str, Open)>,
    /// The texts of all points in OPEN.md as it is now.
    texts: Vec<String>,
    in_work: Result<BTreeMap<String, String>, String>,
}

fn all_points(open: &Open) -> impl Iterator<Item = (GroupKind, &OpenPoint)> {
    let groups = open.groups.iter();
    groups.flat_map(|g| g.points.iter().map(|p| (g.kind, p)))
}

impl<'a> Bins<'a> {
    pub fn of(desk: &Desk, now: &Now, then: &'a Texts) -> Bins<'a> {
        let open = now.texts.open.as_deref().map(notes::open);
        let points = open.iter().flat_map(all_points);
        Bins {
            spec: then.spec.as_deref().map(|text| (text, notes::spec(text))),
            open: then.open.as_deref().map(|text| (text, notes::open(text))),
            texts: points.map(|(_, p)| p.text.clone()).collect(),
            in_work: in_work(desk, now),
        }
    }

    /// Why nobody can tell which points a wave builds.
    pub fn unsure(&self) -> Option<&String> {
        self.in_work.as_ref().err()
    }

    /// The wave that builds a point.
    pub fn wave(&self, p: &Point) -> Option<&String> {
        self.in_work.as_ref().ok()?.get(&p.id())
    }

    /// `text` is the file as it is now.
    pub fn point(&self, text: &str, p: &Point) -> Bin {
        if self.wave(p).is_some() {
            return Bin::Building;
        }
        let old = self.spec.as_ref().and_then(|(then, spec)| {
            let old = spec.points.iter().find(|old| old.number == p.number)?;
            Some(&then[old.place.bytes.clone()])
        });
        match old {
            None => Bin::New,
            Some(_) if self.in_work.is_err() => Bin::Unsure,
            Some(old) if is_same_entry(old, &text[p.place.bytes.clone()]) => Bin::Free,
            Some(_) => Bin::Changed,
        }
    }

    /// None in a group whose points have no switch, or one of another kind.
    pub fn entry(&self, text: &str, group: GroupKind, p: &OpenPoint) -> Option<Bin> {
        if !group.has_a_bin() {
            return None;
        }
        let its = |other: &OpenPoint| other.text == p.text;
        let old = self.open.as_ref().map(|(then, open)| {
            let same = all_points(open).filter(|(_, old)| its(old));
            (then, same.collect::<Vec<_>>())
        });
        let is_twice = self.texts.iter().filter(|text| **text == p.text).count() > 1;
        Some(match &old {
            Some((_, same)) if is_twice || same.len() > 1 => Bin::Twice,
            Some((then, same)) => match same.first() {
                // Out of another group it would not come back.
                Some((was, old)) if was.has_a_bin() => {
                    let old = &then[old.place.bytes.clone()];
                    let is_same = is_same_entry(old, &text[p.place.bytes.clone()]);
                    match *was == group && is_same {
                        true => Bin::Free,
                        false => Bin::Changed,
                    }
                }
                _ => Bin::New,
            },
            None => Bin::New,
        })
    }
}

/// Lets a click through only where the page would, too.
fn allowed(bin: Bin, lose: bool, wave: Option<&String>, unsure: Option<&String>) -> Done<()> {
    let why = match bin {
        Bin::Free => return Ok(()),
        Bin::Changed if lose => return Ok(()),
        Bin::Changed => {
            "this point was changed since the last commit, and only what the commit has can be brought back".into()
        }
        Bin::New => {
            "no commit has this point yet, so it could not be brought back: the desk has to commit it first".into()
        }
        Bin::Twice => {
            "another point says exactly this, so nobody could tell which one is gone: change one of them in the file".into()
        }
        Bin::Building => format!(
            "wave {} builds this point: it can be taken out once the wave is merged",
            wave.map_or("", String::as_str)
        ),
        Bin::Unsure => format!(
            "nobody can tell whether a wave builds this point: {}",
            unsure.map_or("", String::as_str)
        ),
    };
    Err(wrong("", why))
}

pub fn take(
    desk: &Desk,
    now: &Now,
    then: &Texts,
    (which, mark): (Which, &str),
    lose: bool,
    program: Option<bool>,
) -> Done<Edits> {
    let bins = Bins::of(desk, now, then);
    if which == Which::Open {
        let text = there(now.texts.open.as_ref(), &Note::Open)?;
        let all = notes::open(text);
        let (kind, point) = open_point(text, &all, mark)?;
        if program.is_some() {
            return Err(wrong("", "an open point is no part of the program"));
        }
        if let Some(bin) = bins.entry(text, kind, point) {
            allowed(bin, lose, None, None)?;
        }
        let new = notes::take_out_open(text, point.place.line).map_err(refused(""))?;
        let old = there(then.open.as_ref(), &Note::Open)?;
        let mut gone = notes::gone_open(&new, old).into_iter();
        let gone = gone.find(|(_, p)| p.text == point.text);
        comes_back(gone.map(|(_, p)| notes::bring_back_open(&new, old, p.place.line)))?;
        return Ok(Edits::one(Note::Open, text, new));
    }
    let text = there(now.texts.spec.as_ref(), &Note::Spec)?;
    let all = notes::spec(text);
    let points = all.points.iter().map(|p| (place_mark(text, &p.place), p));
    let point = marked(points, mark)?;
    let bin = bins.point(text, point);
    allowed(bin, lose, bins.wave(point), bins.unsure())?;
    let new = notes::take_out_point(text, point.place.line).map_err(refused(""))?;
    let old = there(then.spec.as_ref(), &Note::Spec)?;
    let mut gone = notes::gone_points(&new, old).into_iter();
    let gone = gone.find(|p| p.number == point.number);
    comes_back(gone.map(|p| notes::bring_back_point(&new, old, p.place.line)))?;
    match (point.built, program) {
        (true, None) => Err(wrong(
            "",
            "the program can do this already: say whether it shall lose it, too",
        )),
        (false, Some(_)) => Err(wrong(
            "",
            "the program cannot do this yet, so there is nothing for it to lose",
        )),
        (true, Some(true)) => {
            let open = receiving(now.texts.open.as_ref(), &Note::Open)?;
            // First: when only one file can be written, nothing that the owner said is lost.
            let with = with_dropped(desk, open, point)?;
            Ok(Edits::one(Note::Open, open, with).and(Note::Spec, text, new))
        }
        _ => Ok(Edits::one(Note::Spec, text, new)),
    }
}

/// Refuses to take out what the last commit could not give back.
fn comes_back(tried: Option<Result<String, notes::Refusal>>) -> Done<()> {
    let never = "it could not be brought back from the last commit";
    match tried {
        Some(Ok(_)) => Ok(()),
        Some(Err(why)) => Err(wrong("", format!("{never}: {why}"))),
        None => Err(wrong("", format!("{never}: change it by hand"))),
    }
}

/// OPEN.md with the point that the program shall no longer do this; one that says so already is enough.
fn with_dropped(desk: &Desk, open: &str, point: &Point) -> Done<String> {
    if let Dropped::Same(_) = notes::dropped(open, point) {
        return Ok(open.into());
    }
    let config = desk.computer.config_text();
    let config = config.and_then(|text| text.ok_or_else(|| format!("there is no {FILE}")));
    let config = config.and_then(|text| Config::parse(&text).map_err(|e| format!("{FILE}: {e}")));
    let config = config.map_err(|why| {
        let what = "the language of the project is not known, in which the open point is written";
        wrong("", format!("{what}: {why}"))
    })?;
    notes::drop_from_program(open, point, &config.project.language).map_err(refused(""))
}

pub fn back(now: &Texts, then: &Texts, which: Which, mark: &str) -> Done<Edits> {
    let gone = || stale("this point is there again, or the last commit no longer has it");
    match which {
        Which::Open => {
            let text = there(now.open.as_ref(), &Note::Open)?;
            let old = there(then.open.as_ref(), &Note::Open)?;
            let all = notes::gone_open(text, old);
            let mut its = all.iter().map(|(_, p)| &p.place);
            let its = its.find(|place| place_mark(old, place) == mark);
            let line = its.ok_or_else(gone)?.line;
            let new = notes::bring_back_open(text, old, line).map_err(refused(""))?;
            Ok(Edits::one(Note::Open, text, new))
        }
        Which::Spec => {
            let text = there(now.spec.as_ref(), &Note::Spec)?;
            let old = there(then.spec.as_ref(), &Note::Spec)?;
            let all = notes::gone_points(text, old);
            let mut its = all.iter();
            let its = its.find(|p| place_mark(old, &p.place) == mark);
            let point = its.ok_or_else(gone)?;
            let new = notes::bring_back_point(text, old, point.place.line).map_err(refused(""))?;
            // Again the file first that gets something.
            let edits = Edits::one(Note::Spec, text, new);
            match &now.open {
                Some(open) => without_dropped(edits, open, then, point),
                None => Ok(edits),
            }
        }
    }
}

/// Takes the open point out again that was made when the program should lose this one, as long as it is still that one.
fn without_dropped(mut edits: Edits, open: &str, then: &Texts, point: &Point) -> Done<Edits> {
    let committed = then.open.as_deref().map(|text| notes::dropped(text, point));
    let why = match (notes::dropped(open, point), committed) {
        (Dropped::Never, _) => return Ok(edits),
        (Dropped::Same(line), None | Some(Dropped::Never | Dropped::Changed)) => {
            let new = notes::take_out_open(open, line).map_err(refused(""))?;
            return Ok(edits.and(Note::Open, open, new));
        }
        (Dropped::Same(_), Some(Dropped::Same(_))) => "is committed already",
        (Dropped::Changed, _) => "says something else than this point",
    };
    edits.said.push(format!(
        "The open point that the program shall lose {} {why}, so it stays in {}.",
        point.id(),
        Note::Open.path()
    ));
    Ok(edits)
}

/// A point that the last commit has and the file does not.
#[derive(Serialize)]
pub struct GonePoint {
    id: String,
    area: String,
    text: String,
    fixed: bool,
    built: bool,
    mark: String,
    /// It stood before the point with this index among those that are there.
    at: usize,
}

#[derive(Serialize)]
pub struct GoneEntry {
    kind: &'static str,
    text: String,
    mark: String,
    /// The same among all points of its kind.
    at: usize,
}

/// Where something stood, by its neighbours: `old` are those before it and those behind it, the nearest first, by the index
/// that each has now, if it is still there.
fn stood(
    before: impl Iterator<Item = Option<usize>>,
    mut behind: impl Iterator<Item = Option<usize>>,
) -> Option<usize> {
    let above = before.flatten().next().map(|i| i + 1);
    above.or_else(|| behind.find_map(|i| i))
}

impl Desk<'_> {
    pub fn gone_points(&self, now: &str, then: Option<&String>) -> Vec<GonePoint> {
        let Some(then) = then else {
            return Vec::new();
        };
        let (old, new) = (notes::spec(then).points, notes::spec(now).points);
        let is = |p: &Point| new.iter().position(|other| other.number == p.number);
        let at = |p: &Point| {
            let i = old.iter().position(|o| o.number == p.number).unwrap_or(0);
            let is_own = |o: &&Point| o.area == p.area;
            // One that stands in another area by now tells nothing.
            let its = |o: &Point| is(o).filter(|&i| new[i].area == p.area);
            let before = old[..i].iter().rev().filter(is_own).map(its);
            let own = stood(before, old[i + 1..].iter().filter(is_own).map(its));
            own.unwrap_or_else(|| {
                // Nothing of its area is left: behind all of the one before it.
                let last = old[..i].iter().rev().find_map(is);
                last.map_or(0, |last| {
                    let rest = new[last..].iter();
                    last + rest.take_while(|o| o.area == new[last].area).count()
                })
            })
        };
        let gone = notes::gone_points(now, then)
            .into_iter()
            .map(|p| GonePoint {
                id: p.id(),
                area: self.red.redact(&p.area),
                text: self.red.text(&p.text),
                fixed: p.fixed,
                built: p.built,
                mark: place_mark(then, &p.place),
                at: at(&p),
            });
        gone.collect()
    }

    pub fn gone_entries(&self, now: &str, then: Option<&String>) -> Vec<GoneEntry> {
        let Some(then) = then else {
            return Vec::new();
        };
        let (old, new) = (notes::open(then), notes::open(now));
        let texts = |open: &Open, kind: GroupKind| -> Vec<String> {
            let its = all_points(open).filter(|(k, _)| *k == kind);
            its.map(|(_, p)| p.text.clone()).collect()
        };
        let gone = notes::gone_open(now, then).into_iter().map(|(group, p)| {
            let (old, new) = (texts(&old, group), texts(&new, group));
            let i = old.iter().position(|text| *text == p.text).unwrap_or(0);
            let is = |text: &String| new.iter().position(|other| other == text);
            let at = stood(old[..i].iter().rev().map(is), old[i + 1..].iter().map(is));
            GoneEntry {
                kind: kind(group),
                text: self.red.text(&p.text),
                mark: place_mark(then, &p.place),
                at: at.unwrap_or(0),
            }
        });
        gone.collect()
    }
}
