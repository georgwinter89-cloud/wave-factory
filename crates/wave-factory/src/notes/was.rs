//! The number that a proposed rule had while it held, in its line `Was: rule 7`. A rule keeps its number for ever.

use super::GroupKind;
use super::body::{Word, body, value_in};
use super::lines::{Line, Span, outline};
use super::rules::countable;
use super::words::spaced;

/// Between the number and the group, when the rule was the first one below the group's line.
const FIRST_OF: &str = ", first of ";

/// What stands behind `Was:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Was {
    pub number: usize,
    /// The group that the rule was the first one of. Once it is gone, nothing else tells whether its place is above or below
    /// the group's line.
    pub first_of: Option<String>,
}

pub const FORM: &str = "want `Was: rule <n>`, or `Was: rule <n>, first of <group>`";

/// The number in `rule 7`, and what stands behind it.
fn number_in(value: &str) -> Option<(usize, &str)> {
    let rest = value.trim().strip_prefix("rule ")?;
    let digits = rest.find(|c: char| !c.is_ascii_digit());
    let (number, rest) = rest.split_at(digits.unwrap_or(rest.len()));
    Some((countable(number)?, rest))
}

impl Was {
    pub fn read(value: &str) -> Option<Was> {
        let (number, rest) = number_in(value)?;
        let first_of = match rest {
            "" => None,
            rest => Some(spaced(rest.strip_prefix(FIRST_OF)?)),
        };
        let is_named = first_of.as_ref().is_none_or(|group| !group.is_empty());
        (number > 0 && is_named).then_some(Was { number, first_of })
    }

    pub fn text(&self) -> String {
        let group = self.first_of.as_ref();
        let group = group.map_or(String::new(), |name| format!("{FIRST_OF}{name}"));
        format!("rule {}{group}", self.number)
    }

    /// With its group, when the rule that was the first one there waits in OPEN.md as well. Its own line names none, because that
    /// one still stood above it. `lower` is the next lower number that is in force: only what comes behind it can tell.
    pub fn with_group(self, lines: &[Line], lower: usize) -> Was {
        let own = |span: Span| {
            let body = body(lines, span, "", &[Word::Was]);
            Was::read(&body.field(Word::Was)?.text)
        };
        let others = proposed(lines).into_iter().filter_map(own);
        let between = others.filter(|w| lower < w.number && w.number < self.number);
        let first = between
            .filter(|w| w.first_of.is_some())
            .max_by_key(|w| w.number);
        Was {
            number: self.number,
            first_of: self.first_of.or(first.and_then(|w| w.first_of)),
        }
    }
}

/// Every proposed rule in OPEN.md, also one whose entry has another form.
fn proposed(lines: &[Line]) -> Vec<Span> {
    let sections = outline(lines).sections.into_iter();
    let own = sections.filter(|s| GroupKind::of(s.name) == GroupKind::Rules);
    own.flat_map(|s| s.entries.into_iter().chain(s.torn))
        .collect()
}

/// The highest number that a proposal in OPEN.md names as its own.
pub fn highest(lines: &[Line]) -> Option<usize> {
    let spans = proposed(lines).into_iter();
    let own = spans.flat_map(|span| &lines[span.first..=span.last]);
    let named = own.filter_map(|line| Some(number_in(value_in(line, Word::Was)?.1)?.0));
    named.max()
}
