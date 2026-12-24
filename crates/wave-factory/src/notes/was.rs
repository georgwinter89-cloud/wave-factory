//! The number that a proposed rule had while it held, in its line `Was: rule 7`. A rule keeps its number for ever.

use super::body::{Word, value_in};
use super::lines::{Line, outline};
use super::{GroupKind, rules::countable};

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

impl Was {
    pub fn read(value: &str) -> Option<Was> {
        let rest = value.trim().strip_prefix("rule ")?;
        let (number, group) = match rest.split_once(FIRST_OF) {
            Some((number, group)) => (number, Some(spaced(group))),
            None => (rest, None),
        };
        let is_named = group.as_ref().is_none_or(|group| !group.is_empty());
        let number = countable(number).filter(|number| *number > 0 && is_named)?;
        Some(Was {
            number,
            first_of: group,
        })
    }

    pub fn text(&self) -> String {
        let group = self.first_of.as_ref();
        let group = group.map_or(String::new(), |name| format!("{FIRST_OF}{name}"));
        format!("rule {}{group}", self.number)
    }
}

/// With one space for every row of them: a value is wrapped where a line gets too long.
pub fn spaced(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The highest number that a proposal in OPEN.md names as its own, also one whose entry has another form.
pub fn highest(lines: &[Line]) -> Option<usize> {
    let sections = outline(lines).sections.into_iter();
    let proposed = sections.filter(|s| GroupKind::of(s.name) == GroupKind::Rules);
    let entries = proposed.flat_map(|s| s.entries.into_iter().chain(s.torn));
    let own = entries.flat_map(|span| &lines[span.first..=span.last]);
    let named = own.filter_map(|line| {
        let (_, value) = value_in(line, Word::Was)?;
        let rest = value.trim_start().strip_prefix("rule ")?;
        let digits = rest.find(|c: char| !c.is_ascii_digit());
        countable(&rest[..digits.unwrap_or(rest.len())])
    });
    named.max()
}
