//! The lines of a file in `factory/`, where they lie in it, and which of them make an entry.

use std::ops::Range;

/// What a line is for whoever reads the entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Shown,
    Blank,
    /// In a block of code, its fences included.
    Code,
    Comment,
}

#[derive(Debug, Clone, Copy)]
pub struct Line<'a> {
    /// Counted from 1.
    pub n: usize,
    /// Its first byte in the file.
    pub start: usize,
    /// Without its line end.
    pub raw: &'a str,
    /// `\n`, `\r\n`, or nothing at the end of a file.
    pub ending: &'a str,
    pub kind: Kind,
    /// Whether it begins with a space or a tab. For code and comments, whether the line that opened them does.
    pub is_set_in: bool,
    /// Whether an earlier line opened the block of code or the comment that this one stands in.
    pub is_inside: bool,
}

impl<'a> Line<'a> {
    pub fn text(&self) -> &'a str {
        self.raw.trim_end()
    }

    pub fn is_shown(&self) -> bool {
        self.kind == Kind::Shown
    }

    /// Where its content ends and its line end begins.
    pub fn content_end(&self) -> usize {
        self.start + self.raw.len()
    }

    pub fn end(&self) -> usize {
        self.content_end() + self.ending.len()
    }

    /// The bytes it is set in by.
    pub fn indent(&self) -> usize {
        self.raw.len() - self.raw.trim_start_matches([' ', '\t']).len()
    }
}

pub fn scan(text: &str) -> Vec<Line<'_>> {
    scanned(text).0
}

/// The comment or block of code that is never closed. Nobody can tell what stands behind it.
pub fn unclosed(text: &str) -> Option<Wrong> {
    scanned(text).1
}

fn scanned(text: &str) -> (Vec<Line<'_>>, Option<Wrong>) {
    // The mark that closes the block of code, and whether the block that is open was set in.
    let (mut fence, mut in_comment, mut is_block_set_in) = (None, false, false);
    // The line that began the last comment or block.
    let mut opened = 0;
    // The mark that some editors put before the first line is no part of it.
    let marked = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut start = text.len() - marked.len();
    let mut lines = Vec::new();
    for (i, whole) in marked.split_inclusive('\n').enumerate() {
        let raw = match whole.strip_suffix('\n') {
            Some(line) => line.strip_suffix('\r').unwrap_or(line),
            None => whole,
        };
        let is_set_in = raw.starts_with([' ', '\t']);
        let words = raw.trim_start();
        let mark = ["```", "~~~"]
            .into_iter()
            .find(|mark| words.starts_with(mark));
        let is_inside = in_comment || fence.is_some();
        let kind = if in_comment {
            in_comment = !raw.contains("-->");
            Kind::Comment
        } else if fence.is_some() {
            if mark == fence {
                fence = None;
            }
            Kind::Code
        } else if mark.is_some() {
            fence = mark;
            Kind::Code
        } else if words.starts_with("<!--") {
            in_comment = !raw.contains("-->");
            Kind::Comment
        } else if words.is_empty() {
            Kind::Blank
        } else {
            Kind::Shown
        };
        if !is_inside {
            is_block_set_in = is_set_in;
            opened = i + 1;
        }
        lines.push(Line {
            n: i + 1,
            start,
            raw,
            ending: &whole[raw.len()..],
            kind,
            is_set_in: is_block_set_in,
            is_inside,
        });
        start += whole.len();
    }
    let what = match (in_comment, fence) {
        (true, _) => Some("comment"),
        (_, Some(_)) => Some("block of code"),
        _ => None,
    };
    let never = what.map(|what| {
        let what = format!("this {what} is never closed, so nothing behind it can be read");
        wrong(opened, what)
    });
    (lines, never)
}

/// The line end that a new line below these gets: that of the nearest one.
pub fn ending<'a>(above: &[Line<'a>]) -> &'a str {
    let mut above = above.iter().rev();
    above
        .find(|line| !line.ending.is_empty())
        .map_or("\n", |line| line.ending)
}

/// An entry by the indexes of its first and its last line. What is set in below it belongs to it, code and comments too, and
/// so does whatever stands between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub first: usize,
    pub last: usize,
}

impl Span {
    pub fn from(lines: &[Line], first: usize) -> Span {
        let mut last = first;
        for (i, line) in lines.iter().enumerate().skip(first + 1) {
            if line.kind != Kind::Blank && line.is_set_in {
                last = i;
            } else if line.is_shown() {
                break;
            }
        }
        Span { first, last }
    }

    /// From its first byte to its last one, without the last line's end.
    pub fn bytes(&self, lines: &[Line]) -> Range<usize> {
        lines[self.first].start..lines[self.last].content_end()
    }
}

/// What is wrong, and in which line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wrong {
    pub line: usize,
    pub what: String,
}

pub fn wrong(line: usize, what: impl Into<String>) -> Wrong {
    Wrong {
        line,
        what: what.into(),
    }
}

/// A heading of the second level and the bullets below it.
#[derive(Debug)]
pub struct Section<'a> {
    pub name: &'a str,
    /// The index of the heading's line.
    pub heading: usize,
    pub entries: Vec<Span>,
    /// The index of the last line that is shown or belongs to an entry; the heading's when nothing stands below it.
    pub last: usize,
    /// Entries with a line right below them that is neither set in nor a bullet, so that nobody knows whose it is.
    pub torn: Vec<Span>,
}

pub struct Outline<'a> {
    pub sections: Vec<Section<'a>>,
    pub wrong: Vec<Wrong>,
}

pub fn outline<'a>(lines: &[Line<'a>]) -> Outline<'a> {
    let mut sections: Vec<Section> = Vec::new();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate().filter(|(_, line)| line.is_shown()) {
        let text = line.text();
        if let Some(name) = text.strip_prefix("## ") {
            sections.push(Section {
                name,
                heading: i,
                entries: Vec::new(),
                last: i,
                torn: Vec::new(),
            });
            continue;
        }
        let Some(section) = sections.last_mut() else {
            if text.starts_with("- ") {
                found.push(wrong(
                    line.n,
                    "this bullet stands below no heading `## ...`",
                ));
            }
            continue;
        };
        if text.starts_with("- ") {
            let span = Span::from(lines, i);
            section.last = span.last;
            section.entries.push(span);
            continue;
        }
        if !line.is_set_in {
            found.push(wrong(
                line.n,
                "want a bullet (`- ...`), its further lines set in, or a heading `## ...`",
            ));
            let is_right_below = |span: &mut Span| {
                span.last == section.last
                    && lines[span.last..i].iter().all(|l| l.kind != Kind::Blank)
            };
            section.torn.extend(section.entries.pop_if(is_right_below));
        }
        section.last = section.last.max(i);
    }
    Outline {
        sections,
        wrong: found,
    }
}
