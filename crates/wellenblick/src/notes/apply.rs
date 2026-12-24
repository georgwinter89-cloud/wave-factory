//! One click, applied to the texts as they are at this moment. The entry is found by its mark: what changed elsewhere in the
//! file stays, and an entry that is another one by now refuses the click.

use super::answer::place_mark;
use super::changes::is_same;
use super::wave::wave_mark;
use super::{Change, Desk, Later, Note, State, Texts};
use crate::secrets::HIDDEN;
use crate::settings::{Refusal, Wrong};
use wave_factory::notes::{self, Answer, GroupKind, OpenPoint, Target, Tried};
use wave_factory::today;
use wave_factory::wavefile::{self, WaveFile};

/// The new text of a note.
pub struct Edit {
    pub note: Note,
    pub old: String,
    pub new: String,
}

/// What a click changes. Of a rule the file that gets it comes first: when only one can be written, it is there twice for a
/// moment and never nowhere.
#[derive(Default)]
pub struct Edits {
    pub edits: Vec<Edit>,
    /// What else happened, for the owner.
    pub said: Vec<String>,
}

impl Edits {
    fn one(note: Note, old: &str, new: String) -> Edits {
        Edits::default().and(note, old, new)
    }

    fn and(mut self, note: Note, old: &str, new: String) -> Edits {
        if old != new {
            let old = old.into();
            self.edits.push(Edit { note, old, new });
        }
        self
    }
}

type Done<T> = Result<T, Refusal>;

fn wrong(key: &str, text: impl Into<String>) -> Refusal {
    let (key, text) = (key.into(), text.into());
    Refusal::Wrong(vec![Wrong { key, text }])
}

fn stale(text: impl Into<String>) -> Refusal {
    let (key, text) = (String::new(), text.into());
    Refusal::Stale(vec![Wrong { key, text }])
}

/// What the library refuses; `key` is the field that holds the owner's words.
fn refused(key: &'static str) -> impl Fn(notes::Refusal) -> Refusal {
    move |why| match why {
        notes::Refusal::Words(_) => wrong(key, why.to_string()),
        _ => wrong("", why.to_string()),
    }
}

/// The entry with this mark.
fn marked<T>(all: impl Iterator<Item = (String, T)>, mark: &str) -> Done<T> {
    let mut its = all.filter(|(m, _)| m == mark).map(|(_, entry)| entry);
    let first = its.next();
    if its.next().is_some() {
        return Err(stale(
            "two entries say exactly this, so nobody can tell which one is meant: change one of them in the file",
        ));
    }
    first.ok_or_else(|| stale("this entry was changed or is gone"))
}

fn there<'a>(text: Option<&'a String>, note: &Note) -> Done<&'a str> {
    let text = text.map(String::as_str);
    text.ok_or_else(|| stale(format!("{} is gone", note.path())))
}

/// The same for the file that a rule goes into: the page can show the rule without it.
fn receiving<'a>(text: Option<&'a String>, note: &Note) -> Done<&'a str> {
    let text = text.map(String::as_str);
    text.ok_or_else(|| wrong("", format!("there is no {}: make it first", note.path())))
}

pub fn apply(desk: &Desk, now: &Texts, then: &Texts, change: &Change) -> Done<Edits> {
    match change {
        Change::Spec {
            mark,
            fixed,
            answer,
        } => spec(desk, now, then, mark, *fixed, answer.as_deref()),
        Change::Point { mark, to } => point(now, mark, *to),
        Change::Answer { mark, text } => answer(desk, now, then, mark, text.as_deref()),
        Change::Try { mark, state, says } => tried(desk, now, then, mark, *state, says.as_deref()),
        Change::Rule { mark, holds } => rule(now, mark, *holds),
        Change::Lane {
            wave,
            mark,
            id,
            is_in,
        } => lane(desk, now, wave, mark, id, *is_in),
        Change::Size { wave, mark, size } => {
            let (note, text, _) = the_wave(desk, now, wave, mark)?;
            let new = wavefile::switch_size(text, *size).map_err(|e| wrong("size", e))?;
            Ok(Edits::one(note, text, new))
        }
    }
}

/// The owner's words as they get into a file that is committed. `known` are those that stand at the entry already.
fn words(desk: &Desk, key: &str, note: &Note, sent: &str, known: &[&str]) -> Done<String> {
    if let Some(same) = known.iter().find(|k| is_same(Some(**k), Some(sent))) {
        return Ok(same.to_string());
    }
    if sent.contains(HIDDEN) {
        // The page got a text with something hidden and sends it back: the real one is meant, if there is only one. The
        // same text can be known from several places.
        let shown = |k: &&&str| is_same(Some(&desk.red.text(k)), Some(sent));
        let mut its = known.iter().filter(shown);
        let one = its.next();
        return match one.filter(|one| its.all(|other| is_same(Some(other), Some(one)))) {
            Some(one) => Ok(one.to_string()),
            None => Err(wrong(
                key,
                format!("{HIDDEN} stands for something hidden: write the text without it"),
            )),
        };
    }
    // A line break would hide the second half of a secret from the scan, and in the file it is a space.
    let line: Vec<&str> = sent.split_whitespace().collect();
    if desk.red.holds_hidden(&line.join(" ")) {
        return Err(wrong(
            key,
            format!(
                "this holds something that looks like a secret or that the project forbids, and {} is committed",
                note.path()
            ),
        ));
    }
    Ok(sent.into())
}

/// An answer of today, unless the same one was given before: then it keeps its date, so that taking a change back leaves
/// the file as it was. The later ones of `known` count less.
fn dated(text: String, known: &[Option<&Answer>]) -> Answer {
    let same = |a: &&Answer| is_same(Some(&a.text), Some(&text));
    let same = known.iter().flatten().copied().find(same);
    same.cloned().unwrap_or_else(|| Answer {
        date: today(),
        text,
    })
}

fn texts_of<'a>(answers: &[Option<&'a Answer>]) -> Vec<&'a str> {
    answers.iter().flatten().map(|a| a.text.as_str()).collect()
}

fn spec(
    desk: &Desk,
    now: &Texts,
    then: &Texts,
    mark: &str,
    fixed: bool,
    sent: Option<&str>,
) -> Done<Edits> {
    let text = there(now.spec.as_ref(), &Note::Spec)?;
    let all = notes::spec(text);
    let points = all.points.iter().map(|p| (place_mark(text, &p.place), p));
    let point = marked(points, mark)?;
    let old = then.spec.as_deref().map(notes::spec);
    let old = old.iter().flat_map(|s| &s.points);
    let old = old.filter(|p| p.number == point.number);
    let known = [
        old.filter_map(|p| p.answer.as_ref()).next(),
        point.answer.as_ref(),
    ];
    let answer = sent
        .map(|sent| {
            let words = words(desk, "answer", &Note::Spec, sent, &texts_of(&known))?;
            Ok(dated(words, &known))
        })
        .transpose()?;
    let new = notes::set_point(text, point.place.line, fixed, answer.as_ref());
    Ok(Edits::one(
        Note::Spec,
        text,
        new.map_err(refused("answer"))?,
    ))
}

/// The point of OPEN.md with this mark, and the kind of its group.
fn open_point<'a>(
    text: &str,
    all: &'a notes::Open,
    mark: &str,
) -> Done<(GroupKind, &'a OpenPoint)> {
    let points = all.groups.iter().flat_map(|g| {
        g.points
            .iter()
            .map(|p| (place_mark(text, &p.place), (g.kind, p)))
    });
    marked(points, mark)
}

/// The same point as the last commit has it, when only one has this text.
fn committed(then: &Texts, kind: GroupKind, text: &str) -> Option<OpenPoint> {
    let all = notes::open(then.open.as_deref()?);
    let groups = all.groups.into_iter().filter(|g| g.kind == kind);
    let mut its = groups.flat_map(|g| g.points).filter(|p| p.text == text);
    its.next().filter(|_| its.next().is_none())
}

fn point(now: &Texts, mark: &str, to: Later) -> Done<Edits> {
    let text = there(now.open.as_ref(), &Note::Open)?;
    let all = notes::open(text);
    let (kind, point) = open_point(text, &all, mark)?;
    if !matches!(kind, GroupKind::Next | GroupKind::Later) {
        // There would be no way back into its group.
        return Err(wrong(
            "",
            "only a point for the next wave or for later can be moved here",
        ));
    }
    let to = match to {
        Later::Next => Target::Next,
        Later::Later => Target::Later,
    };
    let new = notes::move_point(text, point.place.line, to);
    Ok(Edits::one(Note::Open, text, new.map_err(refused(""))?))
}

fn answer(desk: &Desk, now: &Texts, then: &Texts, mark: &str, sent: Option<&str>) -> Done<Edits> {
    let text = there(now.open.as_ref(), &Note::Open)?;
    let all = notes::open(text);
    let (kind, point) = open_point(text, &all, mark)?;
    let old = committed(then, kind, &point.text).and_then(|p| p.answer);
    let given = [old.as_ref(), point.answer.as_ref()];
    let mut known = texts_of(&given);
    known.extend(point.options.iter().map(String::as_str));
    let answer = sent
        .map(|sent| {
            let words = words(desk, "text", &Note::Open, sent, &known)?;
            Ok(dated(words, &given))
        })
        .transpose()?;
    let new = notes::set_answer(text, point.place.line, answer.as_ref());
    Ok(Edits::one(Note::Open, text, new.map_err(refused("text"))?))
}

fn tried(
    desk: &Desk,
    now: &Texts,
    then: &Texts,
    mark: &str,
    state: State,
    sent: Option<&str>,
) -> Done<Edits> {
    let text = there(now.open.as_ref(), &Note::Open)?;
    let all = notes::open(text);
    let (kind, point) = open_point(text, &all, mark)?;
    let old = committed(then, kind, &point.text);
    let before = [old.as_ref(), Some(point)];
    let said = before.iter().flatten().filter_map(|p| p.says.as_deref());
    let said: Vec<&str> = said.collect();
    let says = sent
        .map(|sent| words(desk, "says", &Note::Open, sent, &said))
        .transpose()?;
    // As for an answer: what was seen before keeps its date.
    let same = before.iter().flatten().find_map(|p| {
        let tried = p.tried.as_ref()?;
        let is_it = super::answer::state(tried).0 == state;
        (is_it && is_same(p.says.as_deref(), says.as_deref())).then(|| tried.clone())
    });
    let tried = same.unwrap_or_else(|| match state {
        State::New => Tried::New,
        State::Works => Tried::Works(today()),
        State::Fails => Tried::Fails(today()),
    });
    let new = notes::set_try(text, point.place.line, &tried, says.as_deref());
    Ok(Edits::one(Note::Open, text, new.map_err(refused("says"))?))
}

fn rule(now: &Texts, mark: &str, holds: bool) -> Done<Edits> {
    if holds {
        let open = there(now.open.as_ref(), &Note::Open)?;
        let all = notes::open(open);
        let (_, point) = open_point(open, &all, mark)?;
        let rules = receiving(now.rules.as_ref(), &Note::Rules)?;
        let both = notes::take_up(open, point.place.line, rules).map_err(refused(""))?;
        return Ok(Edits::one(Note::Rules, rules, both.rules).and(Note::Open, open, both.open));
    }
    let rules = there(now.rules.as_ref(), &Note::Rules)?;
    let all = notes::rules(rules);
    let marks = all.rules.iter().map(|r| (place_mark(rules, &r.place), r));
    let rule = marked(marks, mark)?;
    let open = receiving(now.open.as_ref(), &Note::Open)?;
    let both = notes::put_back(rules, rule.place.line, open).map_err(refused(""))?;
    let mut edits = Edits::one(Note::Open, open, both.open).and(Note::Rules, rules, both.rules);
    edits.said = renumbered(rule.number, all.rules.last().map_or(0, |last| last.number));
    Ok(edits)
}

/// What the owner hears when rule `gone` of `last` ones goes: other texts may name the ones behind it by their numbers.
fn renumbered(gone: usize, last: usize) -> Vec<String> {
    let first = gone + 1;
    match last {
        _ if last < first => Vec::new(),
        _ if last == first => vec![format!("Rule {first} is rule {gone} now.")],
        _ => vec![format!(
            "Rules {first} to {last} are rules {gone} to {} now.",
            last - 1
        )],
    }
}

/// The file of the wave that has not started, if it is the one that the page means.
fn the_wave<'a>(
    desk: &Desk,
    now: &'a Texts,
    name: &str,
    mark: &str,
) -> Done<(Note, &'a str, WaveFile)> {
    let gone = || stale("this wave has started, or its file is another one by now");
    let (file, text) = now.wave.as_ref().ok_or_else(gone)?;
    let wave = WaveFile::parse(text).map_err(|_| gone())?;
    if desk.red.redact(&wave.wave) != name || wave_mark(&wave) != mark {
        return Err(gone());
    }
    Ok((Note::Wave(file.clone()), text, wave))
}

fn lane(desk: &Desk, now: &Texts, name: &str, mark: &str, id: &str, is_in: bool) -> Done<Edits> {
    let (note, text, wave) = the_wave(desk, now, name, mark)?;
    let mut its = wave.lanes.iter().filter(|l| desk.red.redact(&l.id) == id);
    let id = its.next().map_or(id, |lane| lane.id.as_str());
    if its.any(|other| other.id != id) {
        return Err(stale(
            "two lanes look alike here, because something in their names is hidden: switch this one in the file",
        ));
    }
    let new = wavefile::switch_lane(text, id, is_in).map_err(|e| wrong("", e))?;
    let mut edits = Edits::one(note, text, new.text);
    let others = new.lanes.iter().filter(|other| *other != id);
    edits.said = others
        .map(|other| format!("Lane {other} builds on lane {id}, so it is out as well."))
        .collect();
    Ok(edits)
}
