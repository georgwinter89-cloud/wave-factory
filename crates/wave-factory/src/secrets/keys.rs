//! Private keys as a whole: the lines below the first one are as secret as any token, and nothing in them says so. Only the
//! line at the end does, or the one at the beginning, so nothing is looked at more closely without one of them.
//!
//! There are two ways to read. [`Keys::find`], and [`Trail`] line by line, is the scan's: what it finds stops a release, so it
//! must be a key. [`lines_to_hide`] is for showing a text: there a line too many costs nothing, so it takes more, such as any
//! line of base64 above an end. A key that lies in one line it leaves to `pem` in `crates/wave-viewer/src/secrets.rs`, which reads
//! the same two patterns, [`BLOCK_BEGIN`] and [`BLOCK_END`].

mod shown;

use regex_lite::{Match, Regex};
pub use shown::{BLOCK_BEGIN, BLOCK_END, lines_to_hide};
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

/// The first line of a key, and the last one.
const BEGIN: &str = r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----";
const END: &str = r"-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----";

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

/// A private key in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub at: Range<usize>,
    /// Whether its end is missing.
    pub is_open: bool,
    /// Whether its first line is missing, or has its dashes in common with the key above: who hides that one takes them away,
    /// and then nothing shows any more that this is a key.
    pub is_headless: bool,
}

impl Keys {
    pub fn new() -> Keys {
        let fixed = |text: &str| Regex::new(text).expect("a pattern of this file");
        Keys {
            begin: fixed(BEGIN),
            end: fixed(END),
        }
    }

    /// Where the text holds a private key, from its first line to its last. Line ends may also be written as `\n`, or be
    /// spaces. Between a beginning and the end that fits it everything counts. Without an end it is what looks like a key;
    /// without a beginning too, when it is long enough.
    pub fn find(&self, text: &str) -> Vec<Key> {
        let marks = self.marks(text);
        let mut keys = Vec::new();
        let mut from = 0;
        let mut at = 0;
        while let Some(mark) = marks.get(at) {
            let next = marks.get(at + 1);
            // No key begins before the one above it is over, also when the two share their dashes.
            let start = mark.at.start.max(from);
            let fits = |end: &&Mark| !end.is_begin && end.label(text) == mark.label(text);
            if !mark.is_begin {
                let start = headless(text, between(from, mark.at.start));
                keys.extend(start.map(|start| Key {
                    at: start..mark.at.end,
                    is_open: false,
                    is_headless: true,
                }));
                from = mark.at.end;
            } else if let Some(end) = next.filter(fits) {
                keys.push(Key {
                    at: start..end.at.end,
                    is_open: false,
                    is_headless: start > mark.at.start,
                });
                from = end.at.end;
                at += 1;
            } else {
                let last = next.map_or(text.len(), |next| next.at.start);
                from = body(text, between(mark.at.end, last));
                keys.push(Key {
                    at: start..from,
                    is_open: true,
                    is_headless: start > mark.at.start,
                });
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

/// What stands between two marks. They may share their dashes, and then the second one begins before the first one ends.
fn between(end: usize, start: usize) -> Range<usize> {
    end..start.max(end)
}

/// Where the body ends that begins with this part of the text.
fn body(text: &str, part: Range<usize>) -> usize {
    let mut end = part.start;
    let mut below = Below::default();
    for unit in units(text, part) {
        let bare = &text[unit.clone()];
        if !below.takes(bare) {
            break;
        }
        if !bare.is_empty() {
            end = unit.end;
        }
    }
    end
}

/// Where a key begins that ends with this part of the text and has no first line; None when it is none.
fn headless(text: &str, part: Range<usize>) -> Option<usize> {
    let is_cut = part.start == 0;
    let mut rest = Rest::default();
    let mut start = part.end;
    // The shorter line of base64 that the text begins with, when the full ones come right below it.
    let mut cut = None;
    let units = units(text, part).into_iter();
    for (n, unit) in units.filter(|unit| !unit.is_empty()).enumerate() {
        let bare = &text[unit.clone()];
        if rest.begins_with(bare) {
            start = cut.take().unwrap_or(unit.start);
        } else {
            // A text that begins in the middle of a key mostly begins in the middle of a line.
            let is_first = n == 0 && is_cut && kind(bare) == Kind::Base64;
            cut = is_first.then_some(unit.start);
        }
    }
    rest.is_key().then_some(start)
}

/// What stands below a first line, line by line, as long as it looks like its key.
#[derive(Debug, Default)]
struct Below {
    has_long: bool,
    /// Whether the last line has come, which is shorter.
    has_last: bool,
}

impl Below {
    /// Whether this line still belongs to the key.
    fn takes(&mut self, bare: &str) -> bool {
        let is_long = bare.len() >= LONG;
        let takes = match kind(bare) {
            Kind::Empty => return true,
            Kind::Header => !self.has_long,
            Kind::Full => !self.has_last,
            // The last line is a shorter one, and PGP has its checksum below that.
            Kind::Base64 => {
                let takes = self.has_long && is_checksum(bare)
                    || !self.has_last && (is_long || self.has_long);
                self.has_last |= !is_long;
                takes
            }
            Kind::Other => false,
        };
        self.has_long |= takes && is_long;
        takes
    }
}

/// What may be the rest of a key without a first line, line by line: full lines on end, a shorter last one, and PGP's checksum.
#[derive(Debug, Default)]
struct Rest {
    full: usize,
    has_last: bool,
}

impl Rest {
    /// Takes the next line. Whether it is the first full one of what now may be a key.
    fn begins_with(&mut self, bare: &str) -> bool {
        match kind(bare) {
            Kind::Empty => {}
            Kind::Full => {
                if self.has_last {
                    *self = Rest::default();
                }
                self.full += 1;
                return self.full == 1;
            }
            Kind::Base64 if self.full > 0 && (!self.has_last || is_checksum(bare)) => {
                self.has_last = true;
            }
            _ => *self = Rest::default(),
        }
        false
    }

    /// Whether it is one when its end comes now.
    fn is_key(&self) -> bool {
        self.full >= ENOUGH
    }
}

/// The same line by line, for a text that is too long to be held: finds a key without a first line. One with it is found by
/// that line alone. `P` is what the reader calls the place of a line.
#[derive(Debug, Default)]
pub struct Trail<P = String> {
    /// There below a first line, as long as the lines look like its key.
    below: Option<Below>,
    rest: Rest,
    /// The first of the full lines in `rest`, and where it stands.
    first: Option<Full<P>>,
}

/// A line of a longer text.
#[derive(Debug)]
pub struct Full<P> {
    pub place: P,
    pub line: String,
}

impl<P: Default> Trail<P> {
    /// Takes the next line. When a key ends there that had no first line, and began in an earlier one: its first full line.
    pub fn line(&mut self, keys: &Keys, line: &str, place: impl Fn() -> P) -> Option<Full<P>> {
        // Nearly every line ends here.
        let is_short = line.len() < FULL[0] && !line.contains(DASHES);
        if is_short && self.first.is_none() && self.below.is_none() {
            return None;
        }
        let mut found = None;
        let mut from = 0;
        for mark in keys.marks(line) {
            // One that is in this line as a whole is found there without a trail.
            let is_new = self.takes(line, between(from, mark.at.start));
            let before = std::mem::take(self);
            if mark.is_begin {
                self.below = Some(Below::default());
            } else if before.rest.is_key() && !is_new {
                found = found.or(before.first);
            }
            from = mark.at.end;
        }
        // Kept once for a line: a long one can hold thousands of places where a key may begin.
        if self.takes(line, from..line.len()) {
            self.first = Some(Full {
                place: place(),
                line: line.into(),
            });
        }
        found
    }

    /// Takes a part of a line. Whether what may be a key behind it began in it; `first` is then for the caller to set.
    fn takes(&mut self, line: &str, part: Range<usize>) -> bool {
        let mut is_new = false;
        for unit in units(line, part) {
            let bare = &line[unit];
            if self.below.as_mut().is_some_and(|below| below.takes(bare)) {
                continue;
            }
            self.below = None;
            if self.rest.begins_with(bare) {
                is_new = true;
            } else if self.rest.full == 0 {
                is_new = false;
                self.first = None;
            }
        }
        is_new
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

fn in_base64(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/')
}

fn kind(bare: &str) -> Kind {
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

/// What a quoted text, a list or a comment puts around a line.
fn is_around(c: char) -> bool {
    c.is_whitespace() || "\"'`,;#*|>\\()[]".contains(c)
}

/// The line without what a quoted text, a list or a comment puts around it. A + or / can be base64 and stays, unless a
/// space or a quote stands between.
fn bare(line: &str) -> &str {
    let mut bare = line.trim_matches(is_around);
    // With nothing beside it, it is an empty line of the comment.
    if let Some(rest) = bare.strip_prefix("//")
        && (rest.is_empty() || rest.starts_with(char::is_whitespace))
    {
        bare = rest.trim_start_matches(is_around);
    }
    if let Some(rest) = bare.strip_suffix('+')
        && (rest.is_empty() || rest.ends_with(is_around))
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
