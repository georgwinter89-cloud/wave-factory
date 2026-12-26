//! The line `Gone: S9, S12` of SPEC.md, in front of its first heading: the numbers of the points that were taken out. Nobody
//! may give one of them again, and without the line only git would know them.

use super::lines::{Kind, Line, Wrong, ending, outline, scan, wrong};
use super::read::number;

const WORD: &str = "Gone:";
const FORM: &str = "want one line `Gone: S<number>, S<number>`, its numbers going up, with an empty line above and \
                    below it, in front of the first `## ...`";

/// What the file says of the points that are gone.
#[derive(Debug, Default)]
pub struct Gone {
    /// Going up, each once; those of a line in another form too, as far as they can be read.
    pub numbers: Vec<u32>,
    pub wrong: Vec<Wrong>,
}

/// The index of the first heading, or of the end where there is none.
fn first_heading(lines: &[Line]) -> usize {
    let sections = outline(lines).sections;
    sections.first().map_or(lines.len(), |s| s.heading)
}

/// The indexes of the lines in front of the first heading that begin with the word, set in or not.
fn found(lines: &[Line]) -> Vec<usize> {
    let above = lines[..first_heading(lines)].iter();
    let its = above.enumerate().filter(|(_, line)| line.is_shown());
    let its = its.filter(|(_, line)| line.text().trim_start().starts_with(WORD));
    its.map(|(i, _)| i).collect()
}

fn line_of(numbers: &[u32]) -> String {
    let ids: Vec<String> = numbers.iter().map(|n| format!("S{n}")).collect();
    format!("{WORD} {}", ids.join(", "))
}

pub fn gone(lines: &[Line]) -> Gone {
    let mut all = Gone::default();
    for (nth, i) in found(lines).into_iter().enumerate() {
        let line = &lines[i];
        let words = line.text().trim_start()[WORD.len()..].split([',', ' ', '\t']);
        let mut numbers: Vec<u32> = words.filter_map(number).collect();
        numbers.sort_unstable();
        numbers.dedup();
        let is_free = |other: Option<&Line>| other.is_none_or(|l| l.kind == Kind::Blank);
        let is_set_off = is_free(i.checked_sub(1).map(|i| &lines[i])) && is_free(lines.get(i + 1));
        let has_form = !numbers.is_empty() && line.text() == line_of(&numbers);
        if nth > 0 || !is_set_off || !has_form {
            all.wrong.push(wrong(line.n, FORM));
        }
        all.numbers.extend(numbers);
    }
    all.numbers.sort_unstable();
    all.numbers.dedup();
    all
}

/// The text in front of the first heading, and the rest.
fn parted(text: &str) -> (&str, &str) {
    let lines = scan(text);
    let heading = lines.get(first_heading(&lines));
    text.split_at(heading.map_or(text.len(), |line| line.start))
}

/// What stands in front of the first heading, with these numbers in its line, which has its form or is not there. `next` is the
/// line end for a file that has none above its heading.
fn head_with(head: &str, numbers: &[u32], next: &str) -> String {
    let lines = scan(head);
    let there = found(&lines).first().map(|&i| (i, &lines[i]));
    match there {
        Some((i, line)) if numbers.is_empty() => {
            // The empty line below it came with it.
            let end = lines.get(i + 1).map_or(line.end(), Line::end);
            head[..line.start].to_string() + &head[end..]
        }
        Some((_, line)) => {
            let end = line.start + line.text().len();
            format!(
                "{}{}{}",
                &head[..line.start],
                line_of(numbers),
                &head[end..]
            )
        }
        None if numbers.is_empty() => head.into(),
        None => {
            let ending = if lines.is_empty() {
                next
            } else {
                ending(&lines)
            };
            let is_set_off = lines.last().is_none_or(|line| line.kind == Kind::Blank);
            let above = if is_set_off { "" } else { ending };
            format!("{head}{above}{}{ending}{ending}", line_of(numbers))
        }
    }
}

/// The text with these numbers in its line, which goes when there are none. `was` is the whole file before the click: without its
/// last entry the text may have no line end left to take. `then` is the text as it was before the line came or changed, where
/// that is known: a line that goes leaves what stood there without it.
pub fn with_gone(text: &str, numbers: &[u32], was: &str, then: Option<&str>) -> String {
    let (head, rest) = parted(text);
    let was = scan(was);
    let next = ending(&was[..was.len().min(1)]);
    let now = gone(&scan(head)).numbers;
    let before = then.map(|then| parted(then).0);
    let before = before.filter(|before| head_with(before, &now, next) == head);
    head_with(before.unwrap_or(head), numbers, next) + rest
}
