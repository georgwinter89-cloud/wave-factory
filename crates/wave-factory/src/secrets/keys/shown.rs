//! The reading for whoever shows a text line by line: rather a line too many than one too few.

use super::{DASHES, HEADERS, Keys, in_base64, is_around};
use regex_lite::Regex;
use std::sync::OnceLock;

/// The first line of a block, and the last one. Of any block and not only of a private key: a certificate costs nothing here.
pub const BLOCK_BEGIN: &str = "-----BEGIN [A-Z0-9 ]*-----";
pub const BLOCK_END: &str = "-----END [A-Z0-9 ]*-----";

struct Marks {
    begin: Regex,
    end: Regex,
    keys: Keys,
}

fn marks() -> &'static Marks {
    static MARKS: OnceLock<Marks> = OnceLock::new();
    MARKS.get_or_init(|| {
        let fixed = |text: &str| Regex::new(text).expect("a pattern of this file");
        Marks {
            begin: fixed(BLOCK_BEGIN),
            end: fixed(BLOCK_END),
            keys: Keys::new(),
        }
    })
}

/// Which of these lines belong to a key, or may, that is written over several of them. Whatever `Keys::find` finds is among
/// them. A key that lies in one line as a whole is not: whoever hides it there can keep the name before it.
pub fn lines_to_hide(lines: &[&str]) -> Vec<bool> {
    let mut hidden = vec![false; lines.len()];
    if !lines.iter().any(|line| line.contains(DASHES)) {
        return hidden;
    }
    blocks(lines, &mut hidden);
    let starts: Vec<usize> = lines
        .iter()
        .scan(0, |next, line| {
            let start = *next;
            *next += line.len() + 1;
            Some(start)
        })
        .collect();
    let line_of = |at: usize| starts.partition_point(|start| *start <= at) - 1;
    for key in marks().keys.find(&lines.join("\n")) {
        let (first, last) = (line_of(key.at.start), line_of(key.at.end - 1));
        if first < last {
            hidden[first..=last].fill(true);
        }
    }
    hidden
}

/// A block without its end or, in a patch, without its beginning reaches as far as its lines look like one: a text that only
/// names the first line of a key goes on.
fn blocks(lines: &[&str], hidden: &mut [bool]) {
    let Marks { begin, end, .. } = marks();
    // A pattern takes much longer than this look, and hardly any line has the dashes.
    let first = |mark: &Regex, line: &str| {
        let found = line.contains(DASHES).then(|| mark.find(line)).flatten();
        found.map(|m| m.range())
    };
    // Whether a block begins in the line and does not end there.
    let opens = |line: &str| first(begin, line).is_some_and(|at| !end.is_match(&line[at.end..]));
    let mut i = 0;
    while i < lines.len() {
        if !opens(lines[i]) {
            i += 1;
            continue;
        }
        let mut below = lines[i + 1..].iter();
        let next = below.position(|line| first(end, line).or(first(begin, line)).is_some());
        let last = match next.map(|n| i + 1 + n) {
            Some(n) if first(end, lines[n]).is_some() => n,
            _ => {
                let body = lines[i + 1..].iter().take_while(|line| may_be_of_one(line));
                i + body.count()
            }
        };
        hidden[i..=last].fill(true);
        // The next one may begin where this one ends.
        i = last.max(i + 1);
    }
    // Upwards from each end without a beginning, all in one pass: the end of a key looks like a line of one, and a
    // walk from each of them would go over the same lines again and again.
    let mut is_below_a_key = false;
    for (i, line) in lines.iter().enumerate().rev() {
        let closes = first(end, line)
            .is_some_and(|at| first(begin, line).is_none_or(|begin| begin.start > at.start));
        is_below_a_key = closes || is_below_a_key && may_be_of_one(line);
        hidden[i] |= is_below_a_key;
    }
}

/// A line of base64 of any length, a header, or an empty line. A list or a patch in a text also puts signs around it that can
/// be base64: how long the line is does not count here.
fn may_be_of_one(line: &str) -> bool {
    let is_sign = |c| is_around(c) || matches!(c, '+' | '-' | '/');
    let is_base64 = |part: &str| {
        let mut bare = part.trim_matches(is_sign).bytes();
        bare.all(|b| in_base64(b) || b == b'=')
    };
    let bare = line.trim_matches(is_sign);
    line.split("\\n").all(is_base64) || HEADERS.iter().any(|header| bare.starts_with(header))
}
