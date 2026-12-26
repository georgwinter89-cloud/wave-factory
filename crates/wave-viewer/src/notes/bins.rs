//! Whether a point can be taken out: what the last commit has of it, and which points waves are building. The page shows it at
//! the bins, and a click is held to the same.

use super::wave::in_work;
use super::{Now, Texts};
use std::collections::BTreeMap;
use wave_factory::notes::{self, GroupKind, Open, OpenPoint, Point, is_same_entry};

/// Whether a point can be taken out, for its bin on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bin<'a> {
    Free,
    /// It is not as the last commit has it, and only that would come back.
    Changed {
        /// Whether it differs in anything that no switch changes, of which `changes` says nothing.
        more: bool,
    },
    /// No commit has it.
    New,
    /// Another point says the same, so nobody could tell which one went.
    Twice,
    /// The wave that builds it, which has begun and is not merged.
    Building(&'a str),
    /// Why nobody can tell whether such a wave does.
    Unsure(&'a str),
}

impl<'a> Bin<'a> {
    /// The page's word for it.
    pub fn word(self) -> &'static str {
        match self {
            Bin::Free => "free",
            Bin::Changed { .. } => "changed",
            Bin::New => "new",
            Bin::Twice => "twice",
            Bin::Building(_) => "building",
            Bin::Unsure(_) => "unsure",
        }
    }

    pub fn wave(self) -> Option<&'a str> {
        match self {
            Bin::Building(wave) => Some(wave),
            _ => None,
        }
    }

    /// Whether the page has to say that more would be lost than `changes` tells.
    pub fn is_more(self) -> bool {
        self == Bin::Changed { more: true }
    }
}

/// What decides that: the notes of the last commit, and the points that waves are building.
pub struct Bins<'a> {
    spec: Option<(&'a str, notes::Spec)>,
    open: Option<(&'a str, Open)>,
    /// The texts of all points in OPEN.md as it is now.
    texts: Vec<String>,
    in_work: Result<BTreeMap<String, String>, String>,
}

/// Every point of OPEN.md with the kind of its group.
pub fn all_points(open: &Open) -> impl Iterator<Item = (GroupKind, &OpenPoint)> {
    let groups = open.groups.iter();
    groups.flat_map(|g| g.points.iter().map(|p| (g.kind, p)))
}

impl<'a> Bins<'a> {
    pub fn of(now: &Now, then: &'a Texts) -> Bins<'a> {
        let open = now.texts.open.as_deref().map(notes::open);
        let points = open.iter().flat_map(all_points);
        Bins {
            spec: then.spec.as_deref().map(|text| (text, notes::spec(text))),
            open: then.open.as_deref().map(|text| (text, notes::open(text))),
            texts: points.map(|(_, p)| p.text.clone()).collect(),
            in_work: in_work(now),
        }
    }

    /// `text` is the file as it is now.
    pub fn point(&self, text: &str, p: &Point) -> Bin<'_> {
        let waves = self.in_work.as_ref();
        if let Some(wave) = waves.ok().and_then(|waves| waves.get(&p.id())) {
            return Bin::Building(wave);
        }
        let old = self.spec.as_ref().and_then(|(then, spec)| {
            let old = spec.points.iter().find(|old| old.number == p.number)?;
            Some((&then[old.place.bytes.clone()], old))
        });
        let Some((entry, old)) = old else {
            return Bin::New;
        };
        if let Err(why) = waves {
            return Bin::Unsure(why);
        }
        // It would come back below its old heading.
        if old.area == p.area && is_same_entry(entry, &text[p.place.bytes.clone()]) {
            return Bin::Free;
        }
        let switched = Point {
            place: p.place.clone(),
            fixed: p.fixed,
            answer: p.answer.clone(),
            ..old.clone()
        };
        Bin::Changed {
            more: switched != *p,
        }
    }

    /// None in a group whose points have no switch, or one of another kind.
    pub fn entry(&self, text: &str, group: GroupKind, p: &OpenPoint) -> Option<Bin<'_>> {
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
                    let entry = &then[old.place.bytes.clone()];
                    let is_same = is_same_entry(entry, &text[p.place.bytes.clone()]);
                    if *was == group && is_same {
                        return Some(Bin::Free);
                    }
                    let switched = OpenPoint {
                        place: p.place.clone(),
                        answer: p.answer.clone(),
                        tried: p.tried.clone(),
                        says: p.says.clone(),
                        ..(*old).clone()
                    };
                    let is_moved = |kind| matches!(kind, GroupKind::Next | GroupKind::Later);
                    let is_told = *was == group || is_moved(*was) && is_moved(group);
                    Bin::Changed {
                        more: !is_told || switched != *p,
                    }
                }
                _ => Bin::New,
            },
            None => Bin::New,
        })
    }
}
