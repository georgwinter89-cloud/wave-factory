//! Private keys as a whole: the lines below the first one are as secret as any token, and nothing in them says so. Only the
//! line at the end does, or the one at the beginning, so nothing is looked at more closely without one of them.

use regex_lite::{Match, Regex};
use std::ops::Range;

/// So long a line of the body is exactly, but for the last one: PEM and PGP have 64, OpenSSH has 70.
const FULL: [usize; 2] = [64, 70];
/// So many of them in front of an end are a key whose beginning is missing.
const ENOUGH: usize = 3;
/// From here on a line of base64 below a beginning belongs to the key, when no end says where that ends.
const LONG: usize = 40;

/// What older keys and PGP write above the body.
const HEADERS: [&str; 7] = [
    "Proc-Type:",
    "DEK-Info:",
    "Version:",
    "Comment:",
    "Hash:",
    "Charset:",
    "MessageID:",
];

/// Both lines have this, and hardly any other one.
const DASHES: &str = "-----";

#[derive(Debug)]
pub struct Keys {
    begin: Regex,
    end: Regex,
}

/// The first or the last line of a key.
#[derive(Debug, Clone)]
struct Mark {
    at: Range<usize>,
    is_begin: bool,
}

impl Mark {
    /// What it says behind BEGIN or END.
    fn label<'a>(&self, text: &'a str) -> &'a str {
        let word = if self.is_begin { "BEGIN" } else { "END" };
        &text[self.at.start + DASHES.len() + word.len()..self.at.end]
    }
}

impl Keys {
    /// `begin` is the expression for the first line.
    pub fn new(begin: &str) -> Result<Keys, regex_lite::Error> {
        Ok(Keys {
            begin: Regex::new(begin)?,
            end: Regex::new(&begin.replace("BEGIN", "END"))?,
        })
    }

    /// Where the text holds a private key, from its first line to its last. Line ends may also be written as `\n`, or be
    /// spaces. Between a beginning and the end that fits it everything counts. Without an end it is what looks like a key;
    /// without a beginning too, when it is long enough.
    pub fn find(&self, text: &str) -> Vec<Range<usize>> {
        let marks = self.marks(text);
        let mut keys = Vec::new();
        let mut from = 0;
        let mut at = 0;
        while let Some(mark) = marks.get(at) {
            let next = marks.get(at + 1);
            let fits = |end: &&Mark| !end.is_begin && end.label(text) == mark.label(text);
            if !mark.is_begin {
                let start = headless(text, from..mark.at.start);
                keys.extend(start.map(|start| start..mark.at.end));
                from = mark.at.end;
            } else if let Some(end) = next.filter(fits) {
                keys.push(mark.at.start..end.at.end);
                from = end.at.end;
                at += 1;
            } else {
                let last = next.map_or(text.len(), |next| next.at.start);
                from = body(text, mark.at.end..last);
                keys.push(mark.at.start..from);
            }
            at += 1;
        }
        keys
    }

    fn marks(&self, text: &str) -> Vec<Mark> {
        if !text.contains(DASHES) {
            return Vec::new();
        }
        let mark = |is_begin| {
            move |m: Match| Mark {
                at: m.range(),
                is_begin,
            }
        };
        let begins = self.begin.find_iter(text).map(mark(true));
        let mut marks: Vec<Mark> = begins
            .chain(self.end.find_iter(text).map(mark(false)))
            .collect();
        marks.sort_by_key(|mark| mark.at.start);
        marks
    }
}

/// Where the body ends that begins with this part of the text.
fn body(text: &str, part: Range<usize>) -> usize {
    let mut end = part.start;
    let (mut has_long, mut has_last) = (false, false);
    for unit in units(text, part) {
        let is_body = match kind(&text[unit.clone()]) {
            Kind::Empty => continue,
            Kind::Header => !has_long,
            Kind::Full => !has_last,
            Kind::Base64 => {
                let is_long = unit.len() >= LONG;
                // The last line is a shorter one, and PGP has its checksum below that.
                let is_body = has_long && is_checksum(&text[unit.clone()])
                    || !has_last && (is_long || has_long);
                has_last |= !is_long;
                is_body
            }
            Kind::Other => false,
        };
        if !is_body {
            break;
        }
        has_long |= unit.len() >= LONG;
        end = unit.end;
    }
    end
}

/// Where a key begins that ends with this part of the text and has no first line; None when it is none.
fn headless(text: &str, part: Range<usize>) -> Option<usize> {
    let units = units(text, part.clone());
    let mut above = units
        .into_iter()
        .rev()
        .map(|unit| (kind(&text[unit.clone()]), unit))
        .filter(|(kind, _)| *kind != Kind::Empty)
        .peekable();
    above.next_if(|(_, unit)| is_checksum(&text[unit.clone()]));
    above.next_if(|(kind, _)| *kind == Kind::Base64);
    let mut full = 0;
    let mut start = part.end;
    while let Some((_, unit)) = above.next_if(|(kind, _)| *kind == Kind::Full) {
        full += 1;
        start = unit.start;
    }
    // A text that begins in the middle of a key mostly begins in the middle of a line.
    let rest: Vec<_> = above.take(2).collect();
    if let [(Kind::Base64, unit)] = &rest[..]
        && part.start == 0
    {
        start = unit.start;
    }
    (full >= ENOUGH).then_some(start)
}

/// The same line by line, for a text that is too long to be held: finds a key without a first line. One with it is found by
/// that line alone.
#[derive(Debug)]
pub struct Trail<P> {
    /// Below a first line, as long as the lines look like its key.
    is_below_begin: bool,
    /// The first of the full lines on end, and where it stands.
    first: Option<(P, String)>,
    full: usize,
    /// Whether the last line has come, which is shorter.
    has_last: bool,
}

impl<P> Default for Trail<P> {
    fn default() -> Trail<P> {
        Trail {
            is_below_begin: false,
            first: None,
            full: 0,
            has_last: false,
        }
    }
}

impl<P> Trail<P> {
    /// Takes the next line. When a key ends there that had no first line: its first full line, and where that stands.
    pub fn line(
        &mut self,
        keys: &Keys,
        line: &str,
        place: impl FnOnce() -> P,
    ) -> Option<(P, String)> {
        let is_mark = line.contains(DASHES);
        // Nearly every line ends here.
        if !is_mark && line.len() < FULL[0] && self.first.is_none() && !self.is_below_begin {
            return None;
        }
        if is_mark && let Some(mark) = keys.marks(line).pop() {
            let before = std::mem::take(self);
            self.is_below_begin = mark.is_begin;
            return before
                .first
                .filter(|_| !mark.is_begin && before.full >= ENOUGH);
        }
        let bare = bare(line);
        match kind(bare) {
            Kind::Empty => {}
            Kind::Header if self.is_below_begin => {}
            Kind::Full | Kind::Base64 if self.is_below_begin => {}
            Kind::Full => {
                if self.has_last {
                    *self = Trail::default();
                }
                self.full += 1;
                self.first.get_or_insert_with(|| (place(), line.into()));
            }
            Kind::Base64 if self.first.is_some() && (!self.has_last || is_checksum(bare)) => {
                self.has_last = true;
            }
            _ => *self = Trail::default(),
        }
        None
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Empty,
    /// A line of base64 as long as all but the last one are.
    Full,
    Base64,
    Header,
    Other,
}

fn kind(bare: &str) -> Kind {
    let in_base64 = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/');
    if bare.is_empty() {
        Kind::Empty
    } else if bare.trim_end_matches('=').bytes().all(in_base64) || is_checksum(bare) {
        // With a filling at its end it is the last line, however long it is.
        if FULL.contains(&bare.len()) && !bare.ends_with('=') {
            Kind::Full
        } else {
            Kind::Base64
        }
    } else if HEADERS.iter().any(|header| bare.starts_with(header)) {
        Kind::Header
    } else {
        Kind::Other
    }
}

/// The line that PGP writes below the body.
fn is_checksum(bare: &str) -> bool {
    bare.len() == 5 && bare.starts_with('=')
}

/// The line without what a quoted text, a list or a comment puts around it. A + or / can be base64 and stays, unless a
/// space or a quote stands between.
fn bare(line: &str) -> &str {
    let is_around = |c: char| c.is_whitespace() || "\"'`,;#*|>\\()[]".contains(c);
    let mut bare = line.trim_matches(is_around);
    if let Some(rest) = bare.strip_prefix("//")
        && rest.starts_with(char::is_whitespace)
    {
        bare = rest.trim_start_matches(is_around);
    }
    if let Some(rest) = bare.strip_suffix('+')
        && rest.ends_with(|c: char| is_around(c))
    {
        bare = rest.trim_end_matches(is_around);
    }
    bare
}

/// The lines of this part of the text, bare. One that holds a body with spaces in place of its line ends is taken apart.
fn units(text: &str, part: Range<usize>) -> Vec<Range<usize>> {
    let place = |unit: &str| {
        let start = unit.as_ptr() as usize - text.as_ptr() as usize;
        start..start + unit.len()
    };
    let mut units = Vec::new();
    let lines = text[part].split('\n').flat_map(|line| line.split("\\n"));
    for line in lines.map(bare) {
        let is_long = |word: &&str| word.len() >= LONG && kind(word) != Kind::Other;
        let mut words = line.split_whitespace();
        let Some(long) = words.find(is_long).filter(|word| word.len() < line.len()) else {
            units.push(place(line));
            continue;
        };
        let (all, long) = (place(line), place(long));
        let before = text[all.start..long.start].trim_end();
        if kind(before) == Kind::Header {
            units.push(place(before));
        } else {
            units.extend(before.split_whitespace().map(place));
        }
        units.extend(text[long.start..all.end].split_whitespace().map(place));
    }
    units
}

#[cfg(test)]
mod tests;
