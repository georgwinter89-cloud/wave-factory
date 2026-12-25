//! The owner's words, written so that no reader takes a line of them for anything else.

use super::Refusal;
use super::body::begins_a_value;

/// The most characters that a text of the owner may have.
pub const LONGEST: usize = 2000;

/// Where a line is wrapped, as in the other files of a project.
const WIDTH: usize = 120;

/// With one space for every row of spaces and every line break.
pub fn spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One paragraph: every line break and every row of spaces is one space.
pub fn paragraph(text: &str) -> Result<String, Refusal> {
    let text = spaced(text);
    if text.is_empty() {
        return Err(Refusal::Words("the text is empty".into()));
    }
    let count = text.chars().count();
    if count > LONGEST {
        return Err(Refusal::Words(format!(
            "the text has {count} characters, at most {LONGEST} fit"
        )));
    }
    if text.chars().any(char::is_control) {
        return Err(Refusal::Words(
            "the text holds a character that cannot be shown".into(),
        ));
    }
    Ok(text)
}

/// Whether a line may begin with these words: to a reader of Markdown it then is no heading, bullet, quote, table, comment or
/// block of code, and to `body` no value.
fn may_begin_a_line(words: &str) -> bool {
    let word = words.split(' ').next().unwrap_or_default();
    let behind_digits = word.trim_start_matches(|c: char| c.is_ascii_digit());
    let is_number = behind_digits.len() < word.len() && behind_digits.starts_with(['.', ')']);
    let is_mark = word.starts_with(['#', '-', '+', '*', '_', '>', '|', '=', '`', '~', '<']);
    !is_number && !is_mark && !begins_a_value(words)
}

/// `<start> <text>` in lines that are set in by `indent`. The first of them needs no guard, because `start` begins it.
pub fn wrapped(start: &str, text: &str, indent: &str, ending: &str) -> String {
    let mut all = format!("{indent}{start}");
    let mut width = all.chars().count();
    let mut rest = Some(text);
    while let Some(words) = rest {
        let (word, behind) = match words.split_once(' ') {
            Some((word, behind)) => (word, Some(behind)),
            None => (words, None),
        };
        let length = word.chars().count();
        if width + 1 + length > WIDTH && may_begin_a_line(words) {
            all += ending;
            all += indent;
            width = indent.chars().count();
        } else {
            all.push(' ');
            width += 1;
        }
        all += word;
        width += length;
        rest = behind;
    }
    all
}
