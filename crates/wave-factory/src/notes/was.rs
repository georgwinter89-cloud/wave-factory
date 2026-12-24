//! The number that a proposed rule had while it held, in its line `Was: rule 7`. A rule keeps its number for ever.

use super::GroupKind;
use super::body::{Word, body, value_in};
use super::lines::{Line, Span, outline};
use super::rules::{Numbered, countable};
use super::words::spaced;
use std::collections::BTreeSet;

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

/// A rule on its way back, and how many of its neighbours wait in OPEN.md as well.
#[derive(Debug)]
pub struct Back {
    pub was: Was,
    /// The line of OPEN.md with the group's name, when that is not its own line `Was:` but the one of a rule before it.
    pub named_in: Option<usize>,
    /// Those that belong between it and what stands above it now: its group's line, or the rule with the next lower number.
    pub before: usize,
    /// Those that belong between it and the rule with the next higher number.
    pub after: usize,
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
        // A comment, a block of code or a list behind the name is somebody's words, and no name.
        let is_name = |group: &String| {
            !group.is_empty() && !["<!--", "```", "~~~"].iter().any(|no| group.contains(no))
        };
        let is_named = !rest.contains('\n') && first_of.as_ref().is_none_or(is_name);
        (number > 0 && is_named).then_some(Was { number, first_of })
    }

    pub fn text(&self) -> String {
        let group = self.first_of.as_ref();
        let group = group.map_or(String::new(), |name| format!("{FIRST_OF}{name}"));
        format!("rule {}{group}", self.number)
    }

    /// With what the other proposals tell of its place among `all` that are in force. When the first rule of its group waits as
    /// well, its own line names no group, because that one still stood above it.
    pub fn coming_back(self, lines: &[Line], all: &[Numbered]) -> Back {
        let read = |span: Span| {
            let body = body(lines, span, "", &[Word::Was]);
            let field = body.field(Word::Was)?;
            Some((lines[field.first].n, Was::read(&field.text)?))
        };
        let lower = all.iter().rfind(|rule| rule.number < self.number);
        let higher = all.iter().find(|rule| rule.number > self.number);
        let is_between = |(_, w): &(usize, Was)| {
            lower.is_none_or(|rule| rule.number < w.number)
                && higher.is_none_or(|rule| w.number < rule.number)
        };
        let others = proposed(lines).into_iter().filter_map(read);
        let others: Vec<(usize, Was)> = others.filter(is_between).collect();
        let below = || others.iter().filter(|(_, w)| w.number < self.number);
        let named = below().filter(|(_, w)| w.first_of.is_some());
        let before_it = named.max_by_key(|(_, w)| w.number);
        let before_it = before_it.filter(|_| self.first_of.is_none());
        let named_in = before_it.map(|(line, _)| *line);
        let inherited = before_it.and_then(|(_, w)| w.first_of.clone());
        let first_of = self.first_of.or(inherited);
        let group = lower.and_then(|rule| rule.group);
        let start = if first_of.is_none() || group.map(|(_, name)| spaced(name)) == first_of {
            0
        } else {
            // The group's line comes behind the lower one. Several rules can have been the first below it, each after the one
            // before it had gone. Whatever stands above them all belongs to the group before.
            let same = below().filter(|(_, w)| w.first_of == first_of);
            same.map(|(_, w)| w.number).min().unwrap_or(self.number)
        };
        let count = |from: usize, to: usize| {
            let numbers = others.iter().map(|(_, w)| w.number);
            let own: BTreeSet<usize> = numbers.filter(|n| (from..to).contains(n)).collect();
            own.len()
        };
        let (before, after) = (
            count(start, self.number),
            count(self.number + 1, usize::MAX),
        );
        Back {
            was: Was {
                number: self.number,
                first_of,
            },
            named_in,
            before,
            after,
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
