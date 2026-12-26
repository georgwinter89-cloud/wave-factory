//! What the page gets to see of the notes. Everything that comes from a file is redacted; a mark is that of the real text.

use super::changes::{Difference, differences};
use super::wave::{Building, Wave, building, wave};
use super::{Desk, LINE, Note, Now, State, Texts, mark};
use serde::Serialize;
use wave_factory::notes::{self, GroupKind, OpenPoint, Place, Point, Rule, Tried, Wrong};

#[derive(Serialize)]
pub struct Answer {
    spec: Option<Spec>,
    open: Option<Open>,
    rules: Option<Rules>,
    wave: Option<Wave>,
    building: Option<Building>,
    changes: Vec<Difference>,
    wrong: Vec<String>,
    writable: bool,
    why_not: Option<&'static str>,
}

#[derive(Serialize)]
struct Spec {
    file: String,
    points: Vec<SpecPoint>,
}

#[derive(Serialize)]
struct SpecPoint {
    id: String,
    area: String,
    text: String,
    fixed: bool,
    built: bool,
    question: bool,
    answer: Option<Given>,
    mark: String,
}

/// An answer of the owner.
#[derive(Serialize)]
pub struct Given {
    /// Null for one that somebody typed into OPEN.md without it.
    date: Option<String>,
    text: String,
}

#[derive(Serialize)]
struct Open {
    file: String,
    groups: Vec<Group>,
}

#[derive(Serialize)]
struct Group {
    name: String,
    kind: &'static str,
    points: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    text: String,
    mark: String,
    options: Vec<String>,
    answer: Option<Given>,
    state: Option<State>,
    date: Option<String>,
    how: Option<String>,
    says: Option<String>,
    /// Files, names and causes, which the page folds away.
    for_agents: Option<String>,
    core: Option<String>,
    /// The number of a proposed rule that was in force.
    was: Option<usize>,
}

#[derive(Serialize)]
struct Rules {
    file: String,
    rules: Vec<RuleInfo>,
}

#[derive(Serialize)]
struct RuleInfo {
    n: usize,
    group: Option<String>,
    core: String,
    text: String,
    mark: String,
}

/// The mark of the entry that stands at this place of a note's text.
pub fn place_mark(text: &str, place: &Place) -> String {
    mark(&text[place.bytes.clone()])
}

/// The page's word for a group.
pub fn kind(kind: GroupKind) -> &'static str {
    match kind {
        GroupKind::Next => "next",
        GroupKind::Later => "later",
        GroupKind::Waiting => "waiting",
        GroupKind::Try => "try",
        GroupKind::Rules => "rules",
        GroupKind::Other => "other",
    }
}

/// The page's word for what the owner saw, and when.
pub fn state(tried: &Tried) -> (State, Option<&String>) {
    match tried {
        Tried::New => (State::New, None),
        Tried::Works(date) => (State::Works, Some(date)),
        Tried::Fails(date) => (State::Fails, Some(date)),
    }
}

impl Desk<'_> {
    pub fn answer(&self) -> Answer {
        let mut now = Now::read(self.computer);
        let committed = Texts::committed(self.computer, &now.texts);
        let texts = &now.texts;
        let mut wrong = std::mem::take(&mut now.wrong);
        let mut note = |note: Note, all: &[Wrong]| {
            let line = |w: &Wrong| format!("{}:{}: {}", note.path(), w.line, w.what);
            wrong.extend(all.iter().map(line));
        };
        let spec = texts.spec.as_deref().map(|text| {
            let spec = notes::spec(text);
            note(Note::Spec, &spec.wrong);
            Spec {
                file: Note::Spec.path(),
                points: spec.points.iter().map(|p| self.point(text, p)).collect(),
            }
        });
        let open = texts.open.as_deref().map(|text| {
            let open = notes::open(text);
            note(Note::Open, &open.wrong);
            let group = |g: &notes::Group| Group {
                name: self.red.redact(&g.name),
                kind: kind(g.kind),
                points: g.points.iter().map(|p| self.entry(text, p)).collect(),
            };
            Open {
                file: Note::Open.path(),
                groups: open.groups.iter().map(group).collect(),
            }
        });
        let rules = texts.rules.as_deref().map(|text| {
            let rules = notes::rules(text);
            note(Note::Rules, &rules.wrong);
            Rules {
                file: Note::Rules.path(),
                rules: rules.rules.iter().map(|r| self.rule(text, r)).collect(),
            }
        });
        let (wave, own) = wave(self, texts, &mut wrong).unzip();
        let building = building(self, &now, &mut wrong);
        let why_not = self.why_not(&now);
        Answer {
            changes: differences(self, &now.texts, &committed, own),
            spec,
            open,
            rules,
            wave,
            building,
            wrong: wrong.iter().map(|w| self.red.line(w, LINE)).collect(),
            writable: why_not.is_none(),
            why_not,
        }
    }

    pub fn given(&self, answer: &notes::Reply) -> Given {
        Given {
            date: answer.date.clone(),
            text: self.red.text(&answer.text),
        }
    }

    fn point(&self, text: &str, p: &Point) -> SpecPoint {
        SpecPoint {
            id: p.id(),
            area: self.red.redact(&p.area),
            text: self.red.text(&p.text),
            fixed: p.fixed,
            built: p.built,
            question: p.is_question(),
            answer: p.answer.clone().map(|a| self.given(&a.into())),
            mark: place_mark(text, &p.place),
        }
    }

    fn entry(&self, text: &str, p: &OpenPoint) -> Entry {
        let shown = |s: &String| self.red.text(s);
        let tried = p.tried.as_ref().map(state);
        Entry {
            text: shown(&p.text),
            mark: place_mark(text, &p.place),
            options: p.options.iter().map(shown).collect(),
            answer: p.answer.as_ref().map(|a| self.given(a)),
            state: tried.map(|(state, _)| state),
            date: tried.and_then(|(_, date)| date.cloned()),
            how: p.how.as_ref().map(shown),
            says: p.says.as_ref().map(shown),
            for_agents: p.for_agents.as_ref().map(shown),
            core: p.core.as_ref().map(shown),
            was: p.was,
        }
    }

    fn rule(&self, text: &str, r: &Rule) -> RuleInfo {
        RuleInfo {
            n: r.number,
            group: r.group.as_ref().map(|g| self.red.redact(g)),
            core: self.red.text(&r.core),
            text: self.red.text(&r.text),
            mark: place_mark(text, &r.place),
        }
    }
}
