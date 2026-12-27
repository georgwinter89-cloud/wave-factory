//! The entries of SPEC.md, OPEN.md and BUILD-RULES.md in `factory/`, one by one, and the changes that a click of the owner
//! makes in them. Texts in, texts out: no file is read or written here, and the date comes from the caller. The forms are
//! described in docs/formats.md; `wave-factory notes` checks them with the same reader.
//!
//! A change names its entry by the line it begins on, in the text it is given. Everything outside the entry stays as it is,
//! byte for byte. The result is read again: when it says anything else than what was wanted, there is no result.

mod body;
mod change;
mod dropped;
mod gone;
pub(crate) mod lines;
mod moving;
mod placing;
mod read;
mod rules;
mod taking;
#[cfg(test)]
mod tests;
mod was;
mod words;

pub use change::{set_answer, set_point, set_try};
pub use dropped::{Dropped, drop_from_program, dropped};
pub use lines::Wrong;
pub use moving::{Exchanged, Target, move_point, put_back, take_up};
pub use read::{open, spec};
pub use rules::rules;
pub use taking::{
    bring_back_open, bring_back_point, gone_open, gone_points, is_same_entry, take_out_open,
    take_out_point,
};

pub(crate) use read::number;

use std::fmt::{self, Display};
use std::ops::Range;

/// Where an entry stands in its file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Place {
    /// The line it begins on, counted from 1.
    pub line: usize,
    /// Its exact bytes: from its first one to the end of its last line, without the line end.
    pub bytes: Range<usize>,
}

/// What the owner answered, and when (`yyyy-mm-dd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub date: String,
    pub text: String,
}

/// An answer as OPEN.md has it, where somebody may type one by hand and leave the date out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// None when nobody wrote it down: then it is not known.
    pub date: Option<String>,
    pub text: String,
}

impl Reply {
    /// None without a date, which nobody can make up.
    pub fn dated(&self) -> Option<Answer> {
        Some(Answer {
            date: self.date.clone()?,
            text: self.text.clone(),
        })
    }
}

impl From<Answer> for Reply {
    fn from(Answer { date, text }: Answer) -> Reply {
        Reply {
            date: Some(date),
            text,
        }
    }
}

/// `factory/SPEC.md`: how the finished program shall be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// Only those that have their form.
    pub points: Vec<Point>,
    /// The numbers of points that are there in another form, or twice, or although they are gone.
    pub unread: Vec<u32>,
    /// The numbers of points that were taken out, going up. None of them is given again.
    pub gone: Vec<u32>,
    pub wrong: Vec<Wrong>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub place: Place,
    pub number: u32,
    /// The heading it stands below.
    pub area: String,
    /// Without the answer. Its line ends are kept, because it may hold a list or a block of code.
    pub text: String,
    /// The owner decided it; else it is open.
    pub fixed: bool,
    /// A merged wave built it.
    pub built: bool,
    /// Only a fixed question has one.
    pub answer: Option<Answer>,
}

impl Point {
    /// `S7`
    pub fn id(&self) -> String {
        format!("S{}", self.number)
    }

    /// Else it is a proposal.
    pub fn is_question(&self) -> bool {
        self.text.ends_with('?')
    }

    /// The text with the answer below it.
    pub fn whole(&self) -> String {
        match &self.answer {
            Some(Answer { date, text }) => format!("{}\nAnswer ({date}): {text}", self.text),
            None => self.text.clone(),
        }
    }
}

/// `factory/OPEN.md`: what is still to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    pub groups: Vec<Group>,
    pub wrong: Vec<Wrong>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The line of its heading.
    pub line: usize,
    pub name: String,
    pub kind: GroupKind,
    /// Only those that have their form.
    pub points: Vec<OpenPoint>,
}

/// What a group's name means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    Next,
    Later,
    Waiting,
    Try,
    Rules,
    /// A group of the project's own.
    Other,
}

impl GroupKind {
    const NAMES: [(GroupKind, &str); 5] = [
        (GroupKind::Next, "For the next wave"),
        (GroupKind::Later, "Later"),
        (GroupKind::Waiting, "Waiting for the owner"),
        (GroupKind::Try, "To try by hand"),
        (GroupKind::Rules, "Proposed build rules"),
    ];

    fn of(name: &str) -> GroupKind {
        let found = GroupKind::NAMES.iter().find(|(_, its)| *its == name);
        found.map_or(GroupKind::Other, |(kind, _)| *kind)
    }

    /// Whether the owner can take its points out. The numbers of build rules have rules of their own, and a group of the
    /// project's own means nothing here.
    pub fn has_a_bin(self) -> bool {
        match self {
            GroupKind::Next | GroupKind::Later | GroupKind::Waiting | GroupKind::Try => true,
            GroupKind::Rules | GroupKind::Other => false,
        }
    }

    /// None for a group of the project's own.
    pub fn name(self) -> Option<&'static str> {
        let found = GroupKind::NAMES.iter().find(|(kind, _)| *kind == self);
        found.map(|(_, name)| *name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPoint {
    pub place: Place,
    /// Without the values below. A proposed rule's begins with its core, in bold.
    pub text: String,
    /// Of a point that waits for the owner: answers to choose from.
    pub options: Vec<String>,
    /// Of a point that waits for the owner.
    pub answer: Option<Reply>,
    /// Of a point to try by hand, and only of such a one.
    pub tried: Option<Tried>,
    /// Of a point to try by hand: what to type or click.
    pub how: Option<String>,
    /// Of a point to try by hand: the owner's words.
    pub says: Option<String>,
    /// Of any point but a proposed build rule: files, names and causes, which the owner need not read. Its line ends are kept,
    /// as those of the text.
    pub for_agents: Option<String>,
    /// Of a proposed build rule, and only of such a one: its bold words.
    pub core: Option<String>,
    /// Of a proposed build rule that held before: the number it had, which it gets again.
    pub was: Option<usize>,
}

/// What the owner saw when trying it, with the date (`yyyy-mm-dd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tried {
    New,
    Works(String),
    Fails(String),
}

impl Tried {
    fn read(words: &str) -> Option<Tried> {
        if words == "new" {
            return Some(Tried::New);
        }
        let (state, date) = words.split_once(' ')?;
        let date = Some(date.to_string()).filter(|date| crate::clock::is_date(date))?;
        match state {
            "works" => Some(Tried::Works(date)),
            "fails" => Some(Tried::Fails(date)),
            _ => None,
        }
    }
}

impl Display for Tried {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tried::New => f.write_str("new"),
            Tried::Works(date) => write!(f, "works {date}"),
            Tried::Fails(date) => write!(f, "fails {date}"),
        }
    }
}

/// `factory/BUILD-RULES.md`: what holds for every change of code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    /// Only those that have their form.
    pub rules: Vec<Rule>,
    pub wrong: Vec<Wrong>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub place: Place,
    /// Its own for ever. There may be gaps between those of two rules.
    pub number: usize,
    /// The line in bold it stands below, such as `Tests`.
    pub group: Option<String>,
    /// Its bold words.
    pub core: String,
    /// Everything behind the number, the core included.
    pub text: String,
}

/// Why nothing was changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// No entry that can be changed begins on this line.
    Entry(String),
    /// The owner's words cannot be written down as they are.
    Words(String),
    /// The entry is not one that can be changed like this.
    Unfit(String),
}

impl Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Refusal::Entry(why) | Refusal::Words(why) | Refusal::Unfit(why)) = self;
        f.write_str(why)
    }
}
