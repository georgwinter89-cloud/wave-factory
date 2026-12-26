//! Points that the owner takes out of the specification and of the open points, and brings back until the desk commits it.
//! What was taken out stands nowhere but in the last commit: whatever that cannot give back is asked about or refused, here as
//! well as on the page.

use super::answer::{kind, place_mark};
use super::apply::{Done, Edits, marked, open_point, receiving, refused, stale, there, wrong};
use super::bins::{Bin, Bins, all_points};
use super::{Desk, Note, Now, Texts};
use crate::settings::Refusal;
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use wave_factory::config::{Config, FILE};
use wave_factory::notes::{self, Dropped, GroupKind, OpenPoint, Point};

/// The two files whose points can be taken out.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Which {
    Spec,
    Open,
}

/// Lets a click through only where the page would, too.
fn allowed(bin: Bin, lose: bool) -> Done<()> {
    let why = match bin {
        Bin::Free => return Ok(()),
        Bin::Changed { .. } if lose => return Ok(()),
        Bin::Changed { .. } => {
            "this point was changed since the last commit, and only what the commit has can be brought back".into()
        }
        Bin::New => {
            "no commit has this point yet, so it could not be brought back: the desk has to commit it first".into()
        }
        Bin::Twice => {
            "another point says exactly this, so nobody could tell which one is gone: change one of them in the file".into()
        }
        Bin::Building(wave) => {
            format!("wave {wave} builds this point: it can be taken out once the wave is merged")
        }
        Bin::Unsure(why) => format!("nobody can tell whether a wave builds this point: {why}"),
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
    let bins = Bins::of(now, then);
    if which == Which::Open {
        let text = there(now.texts.open.as_ref(), &Note::Open)?;
        let all = notes::open(text);
        let (kind, point) = open_point(text, &all, mark)?;
        if program.is_some() {
            return Err(wrong("", "an open point is no part of the program"));
        }
        if let Some(bin) = bins.entry(text, kind, point) {
            allowed(bin, lose)?;
        }
        let new = notes::take_out_open(text, point.place.line).map_err(refused(""))?;
        let old = there(then.open.as_ref(), &Note::Open)?;
        let mut gone = notes::gone_open(&new, old).into_iter();
        let (_, was) = gone
            .find(|(_, p)| p.text == point.text)
            .ok_or_else(|| no_way_back("change it by hand"))?;
        notes::bring_back_open(&new, old, was.place.line).map_err(no_way_back)?;
        return Ok(Edits::one(Note::Open, text, new));
    }
    let text = there(now.texts.spec.as_ref(), &Note::Spec)?;
    let all = notes::spec(text);
    let points = all.points.iter().map(|p| (place_mark(text, &p.place), p));
    let point = marked(points, mark)?;
    allowed(bins.point(text, point), lose)?;
    let new = notes::take_out_point(text, point.place.line).map_err(refused(""))?;
    let old = there(then.spec.as_ref(), &Note::Spec)?;
    let mut gone = notes::gone_points(&new, old).into_iter();
    let was = gone
        .find(|p| p.number == point.number)
        .ok_or_else(|| no_way_back("change it by hand"))?;
    notes::bring_back_point(&new, old, was.place.line).map_err(no_way_back)?;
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
            // `Undo` knows only the words of the commit to find it by, and it must not stay when the point comes back.
            if !matches!(notes::dropped(&with, &was), Dropped::Same(_)) {
                return Err(wrong(
                    "",
                    "the words of this point were changed since the last commit, so `Undo` could not find the open point again \
                     by which the program loses it: take that change back first, or take only the point out",
                ));
            }
            Ok(Edits::one(Note::Open, open, with).and(Note::Spec, text, new))
        }
        _ => Ok(Edits::one(Note::Spec, text, new)),
    }
}

/// What the last commit could not give back is not taken out.
fn no_way_back(why: impl Display) -> Refusal {
    let never = "it could not be brought back from the last commit";
    wrong("", format!("{never}: {why}"))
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

pub fn back(read: &Now, then: &Texts, which: Which, mark: &str) -> Done<Edits> {
    let now = &read.texts;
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
                None => match read.unread(&Note::Open) {
                    None => Ok(edits),
                    Some(line) => Err(wrong(
                        "",
                        format!(
                            "nobody can tell whether an open point still says that the program shall lose {}: {line}",
                            point.id()
                        ),
                    )),
                },
            }
        }
    }
}

/// Takes the open point out again that was made when the program should lose this one, as long as it is still that one.
fn without_dropped(mut edits: Edits, open: &str, then: &Texts, point: &Point) -> Done<Edits> {
    let committed = then.open.as_deref().map(|text| notes::dropped(text, point));
    let why = match (notes::dropped(open, point), committed) {
        (Dropped::Never, _) => return Ok(edits),
        (Dropped::Same(line), None | Some(Dropped::Never | Dropped::Changed | Dropped::Unread)) => {
            let new = notes::take_out_open(open, line).map_err(refused(""))?;
            return Ok(edits.and(Note::Open, open, new));
        }
        (Dropped::Same(_), Some(Dropped::Same(_))) => "is committed already",
        (Dropped::Changed, _) => "says something else than this point",
        (Dropped::Unread, _) => "cannot be read as a point for the next wave or for later",
    };
    edits.said.push(format!(
        "The open point that the program shall lose {id} {why}, so it stays in {}. As long as it stands there, the program \
         shall still lose {id}.",
        Note::Open.path(),
        id = point.id()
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
        let at = |i: usize, p: &Point| {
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
        let gone = notes::gone_points(now, then);
        let is_gone = |p: &Point| gone.iter().any(|other| other.number == p.number);
        let all = old.iter().enumerate().filter(|(_, p)| is_gone(p));
        all.map(|(i, p)| GonePoint {
            id: p.id(),
            area: self.red.redact(&p.area),
            text: self.red.text(&p.text),
            fixed: p.fixed,
            built: p.built,
            mark: place_mark(then, &p.place),
            at: at(i, p),
        })
        .collect()
    }

    pub fn gone_entries(&self, now: &str, then: Option<&String>) -> Vec<GoneEntry> {
        let Some(then) = then else {
            return Vec::new();
        };
        let (old, new) = (notes::open(then), notes::open(now));
        let gone = notes::gone_open(now, then);
        let is_gone = |p: &OpenPoint| gone.iter().any(|(_, other)| other.place == p.place);
        let old: Vec<(GroupKind, &OpenPoint)> = all_points(&old).collect();
        let all = old.iter().enumerate().filter(|(_, (_, p))| is_gone(p));
        all.map(|(i, (group, p))| {
            let is_own = |(kind, _): &&(GroupKind, &OpenPoint)| kind == group;
            let is = |(_, p): &(GroupKind, &OpenPoint)| {
                let mut its = all_points(&new).filter(|(kind, _)| kind == group);
                its.position(|(_, other)| other.text == p.text)
            };
            let before = old[..i].iter().rev().filter(is_own).map(is);
            let at = stood(before, old[i + 1..].iter().filter(is_own).map(is));
            GoneEntry {
                kind: kind(*group),
                text: self.red.text(&p.text),
                mark: place_mark(then, &p.place),
                // Nothing of the group is left.
                at: at.unwrap_or(0),
            }
        })
        .collect()
    }
}
