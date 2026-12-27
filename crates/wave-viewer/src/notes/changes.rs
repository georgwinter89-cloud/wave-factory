//! What differs from the last commit in the values that the page can switch, and the click that takes each of them back.
//! An entry is known by what no switch changes: its number, or its text. Where two look alike, nobody can say which one
//! was which, and neither is told of.

use super::answer::{Given, kind, place_mark, state};
use super::taken::Which;
use super::wave::wave_mark;
use super::{Change, Desk, Later, Note, State, Texts};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use wave_factory::config::Size;
use wave_factory::notes::{self, GroupKind, OpenPoint, Point, Reply};
use wave_factory::wavefile::{LaneEntry, WaveFile};

#[derive(Serialize)]
pub struct Difference {
    file: String,
    kind: &'static str,
    text: String,
    from: Map<String, Value>,
    to: Map<String, Value>,
    undo: Change,
}

/// Entries by what they are known by; None for one that is there twice.
type Known<K, T> = BTreeMap<K, Option<T>>;

fn known<K: Ord, T>(all: impl Iterator<Item = (K, T)>) -> Known<K, T> {
    let mut known: Known<K, T> = BTreeMap::new();
    for (key, entry) in all {
        known
            .entry(key)
            .and_modify(|old| *old = None)
            .or_insert(Some(entry));
    }
    known
}

fn entry<'a, K: Ord, T>(all: &'a Known<K, T>, key: &K) -> Option<&'a T> {
    all.get(key)?.as_ref()
}

/// The same words, however the lines are wrapped.
pub fn is_same(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.split_whitespace().eq(b.split_whitespace()),
        (a, b) => a.is_none() && b.is_none(),
    }
}

fn words(answer: Option<&Reply>) -> Option<&str> {
    answer.map(|a| a.text.as_str())
}

/// The values of one entry that differ.
#[derive(Default)]
struct Values {
    from: Map<String, Value>,
    to: Map<String, Value>,
}

impl Values {
    fn put(&mut self, name: &str, differs: bool, from: impl Serialize, to: impl Serialize) {
        if differs {
            self.from.insert(name.into(), json!(from));
            self.to.insert(name.into(), json!(to));
        }
    }

    fn told(
        self,
        desk: &Desk,
        note: Note,
        kind: &'static str,
        text: String,
        undo: Change,
    ) -> Option<Difference> {
        (!self.from.is_empty()).then(|| Difference {
            file: desk.red.redact(&note.path()),
            kind,
            text,
            from: self.from,
            to: self.to,
            undo,
        })
    }
}

/// `own` is the size of a wave whose file names none; None without a wave.
pub fn differences(desk: &Desk, now: &Texts, then: &Texts, own: Option<Size>) -> Vec<Difference> {
    let mut all = spec(desk, now, then);
    all.extend(points(desk, now, then));
    all.extend(gone(desk, now, then));
    all.extend(rules(desk, now, then));
    if let Some(own) = own {
        all.extend(wave(desk, now, then, own));
    }
    all
}

/// The committed point with the values of `now` that `spec` below tells of: whatever else differs, the page has to say itself.
pub fn with_switched(old: &Point, now: &Point) -> Point {
    Point {
        place: now.place.clone(),
        fixed: now.fixed,
        answer: now.answer.clone(),
        ..old.clone()
    }
}

/// The same for a point of OPEN.md and `points`.
pub fn with_switched_entry(old: &OpenPoint, now: &OpenPoint) -> OpenPoint {
    OpenPoint {
        place: now.place.clone(),
        answer: now.answer.clone(),
        tried: now.tried.clone(),
        says: now.says.clone(),
        ..old.clone()
    }
}

/// Whether `points` tells of a point that stood in a group of the one kind and stands in one of the other: a switch moves it
/// only between the next wave and later.
pub fn is_told(was: GroupKind, now: GroupKind) -> bool {
    let is_moved = |kind| matches!(kind, GroupKind::Next | GroupKind::Later);
    was == now || is_moved(was) && is_moved(now)
}

fn spec(desk: &Desk, now: &Texts, then: &Texts) -> Vec<Difference> {
    let (Some(text), Some(old)) = (&now.spec, &then.spec) else {
        return Vec::new();
    };
    let old = notes::spec(old);
    let spec = notes::spec(text);
    let each = spec.points.iter().filter_map(|p| {
        let old = old.points.iter().find(|o| o.number == p.number)?;
        // A question that was a proposal is another point: no switch leads from one to the other.
        if old.is_question() != p.is_question() {
            return None;
        }
        let mut values = Values::default();
        values.put("fixed", old.fixed != p.fixed, old.fixed, p.fixed);
        let [before, after] = [old, p].map(|p| p.answer.clone().map(Reply::from));
        answers(desk, &mut values, before.as_ref(), after.as_ref());
        let undo = Change::Spec {
            mark: place_mark(text, &p.place),
            fixed: old.fixed,
            answer: old.answer.as_ref().map(|a| desk.red.text(&a.text)),
        };
        values.told(desk, Note::Spec, "spec", desk.red.text(&p.text), undo)
    });
    each.collect()
}

fn answers(desk: &Desk, values: &mut Values, old: Option<&Reply>, new: Option<&Reply>) {
    let given = |a: Option<&Reply>| -> Option<Given> { a.map(|a| desk.given(a)) };
    let differs = !is_same(words(old), words(new));
    values.put("answer", differs, given(old), given(new));
}

/// Every point of OPEN.md but the proposed rules, with the kind of its group.
fn by_text(open: &notes::Open) -> Known<&str, (GroupKind, &OpenPoint)> {
    let groups = open.groups.iter().filter(|g| g.kind != GroupKind::Rules);
    let points = groups.flat_map(|g| g.points.iter().map(|p| (p.text.as_str(), (g.kind, p))));
    known(points)
}

fn points(desk: &Desk, now: &Texts, then: &Texts) -> Vec<Difference> {
    let (Some(text), Some(old)) = (&now.open, &then.open) else {
        return Vec::new();
    };
    let (open, old) = (notes::open(text), notes::open(old));
    let (all, old) = (by_text(&open), by_text(&old));
    let places = open.groups.iter().flat_map(|g| &g.points);
    let each = places.filter_map(|p| {
        let key = p.text.as_str();
        let (group, _) = entry(&all, &key).filter(|(_, own)| own.place == p.place)?;
        let (was, old) = entry(&old, &key)?;
        if !is_told(*was, *group) {
            return None;
        }
        let mark = place_mark(text, &p.place);
        let mut values = Values::default();
        let (name, undo) = match group {
            GroupKind::Next | GroupKind::Later => {
                values.put("group", was != group, kind(*was), kind(*group));
                let to = match was {
                    GroupKind::Next => Later::Next,
                    _ => Later::Later,
                };
                ("point", Change::Point { mark, to })
            }
            GroupKind::Waiting => {
                answers(desk, &mut values, old.answer.as_ref(), p.answer.as_ref());
                let text = old.answer.as_ref().map(|a| desk.red.text(&a.text));
                ("answer", Change::Answer { mark, text })
            }
            GroupKind::Try => {
                let of = |p: &OpenPoint| p.tried.as_ref().map_or(State::New, |t| state(t).0);
                let says = |p: &OpenPoint| p.says.as_ref().map(|s| desk.red.text(s));
                values.put("state", of(old) != of(p), of(old), of(p));
                let differs = !is_same(old.says.as_deref(), p.says.as_deref());
                values.put("says", differs, says(old), says(p));
                let (state, says) = (of(old), says(old));
                ("try", Change::Try { mark, state, says })
            }
            GroupKind::Rules | GroupKind::Other => return None,
        };
        values.told(desk, Note::Open, name, desk.red.text(&p.text), undo)
    });
    each.collect()
}

/// The points that were taken out.
fn gone(desk: &Desk, now: &Texts, then: &Texts) -> Vec<Difference> {
    let mut all = Vec::new();
    if let (Some(text), Some(old)) = (&now.spec, &then.spec) {
        let points = notes::gone_points(text, old).into_iter();
        all.extend(points.map(|p| (Which::Spec, place_mark(old, &p.place), p.text)));
    }
    if let (Some(text), Some(old)) = (&now.open, &then.open) {
        let points = notes::gone_open(text, old).into_iter();
        all.extend(points.map(|(_, p)| (Which::Open, place_mark(old, &p.place), p.text)));
    }
    let told = all.into_iter().filter_map(|(file, mark, text)| {
        let mut values = Values::default();
        values.put("out", true, false, true);
        let note = match file {
            Which::Spec => Note::Spec,
            Which::Open => Note::Open,
        };
        let undo = Change::Back { file, mark };
        values.told(desk, note, "gone", desk.red.text(&text), undo)
    });
    told.collect()
}

/// A rule in one of the two files.
struct RulePlace {
    holds: bool,
    mark: String,
}

/// The rules that hold and those that are proposed, by their text. None when one of the files is not there.
fn all_rules(texts: &Texts) -> Option<Known<String, RulePlace>> {
    let (open_text, rules_text) = (texts.open.as_ref()?, texts.rules.as_ref()?);
    let (open, rules) = (notes::open(open_text), notes::rules(rules_text));
    let proposed = open.groups.into_iter().flat_map(|g| g.points);
    let proposed = proposed.filter(|p| p.core.is_some()).map(|p| {
        let mark = place_mark(open_text, &p.place);
        (p.text, RulePlace { holds: false, mark })
    });
    let held = rules.rules.into_iter().map(|r| {
        let mark = place_mark(rules_text, &r.place);
        (r.text, RulePlace { holds: true, mark })
    });
    Some(known(proposed.chain(held)))
}

fn rules(desk: &Desk, now: &Texts, then: &Texts) -> Vec<Difference> {
    let (Some(now), Some(old)) = (all_rules(now), all_rules(then)) else {
        return Vec::new();
    };
    let each = now.iter().filter_map(|(text, rule)| {
        let (rule, old) = (rule.as_ref()?, entry(&old, text)?);
        let mut values = Values::default();
        values.put("holds", old.holds != rule.holds, old.holds, rule.holds);
        let note = if rule.holds { Note::Rules } else { Note::Open };
        let undo = Change::Rule {
            mark: rule.mark.clone(),
            holds: old.holds,
        };
        values.told(desk, note, "rule", desk.red.text(text), undo)
    });
    each.collect()
}

fn wave(desk: &Desk, now: &Texts, then: &Texts, own: Size) -> Vec<Difference> {
    let (Some((name, text)), Some((_, old))) = (&now.wave, &then.wave) else {
        return Vec::new();
    };
    let (Ok(wave), Ok(old)) = (WaveFile::parse(text), WaveFile::parse(old)) else {
        return Vec::new();
    };
    let note = || Note::Wave(name.clone());
    let mark = wave_mark(&wave);
    // A click names the wave and the lane as the page knows them.
    let shown = desk.red.redact(&wave.wave);
    let of = |wave: &WaveFile| -> Known<String, LaneEntry> {
        known(wave.lanes.iter().map(|l| (l.id.clone(), l.clone())))
    };
    let (lanes, old_lanes) = (of(&wave), of(&old));
    let mut all: Vec<Difference> = Vec::new();
    for lane in &wave.lanes {
        let (Some(_), Some(old)) = (entry(&lanes, &lane.id), entry(&old_lanes, &lane.id)) else {
            continue;
        };
        let mut values = Values::default();
        values.put("in", old.off != lane.off, !old.off, !lane.off);
        let undo = Change::Lane {
            wave: shown.clone(),
            mark: mark.clone(),
            id: desk.red.redact(&lane.id),
            is_in: !old.off,
        };
        let text = desk.red.redact(&format!("{} {}", lane.id, lane.title));
        all.extend(values.told(desk, note(), "lane", text, undo));
    }
    if old.size != wave.size {
        // A file without a size has the project's own.
        let [before, after] = [old.size, wave.size].map(|size| size.unwrap_or(own));
        let mut values = Values::default();
        values.put("size", before != after, before, after);
        let undo = Change::Size {
            wave: shown,
            mark,
            size: old.size,
        };
        all.extend(values.told(desk, note(), "size", String::new(), undo));
    }
    all
}
