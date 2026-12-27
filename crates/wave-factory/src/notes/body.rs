//! What stands in an entry: its text, and the values that have a line of their own.

use super::Reply;
use super::lines::{Kind, Line, Span, Wrong, wrong};
use crate::clock::is_date;

/// A set-in line that begins with one of these words holds a value of its own, up to the next such line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// In SPEC.md, always with its date.
    Answer,
    /// The answer in OPEN.md. Somebody may type it by hand, so its date can be missing, and what only looks like one is kept in
    /// the owner's sight.
    Reply,
    Options,
    How,
    Says,
    Was,
    /// Files, names and causes. The owner reads the rest alone.
    ForAgents,
}

impl Word {
    const ALL: [Word; 7] = [
        Word::Answer,
        Word::Reply,
        Word::Options,
        Word::How,
        Word::Says,
        Word::Was,
        Word::ForAgents,
    ];

    pub fn text(self) -> &'static str {
        match self {
            Word::Answer | Word::Reply => "Answer",
            Word::Options => "Options",
            Word::How => "How",
            Word::Says => "Says",
            Word::Was => "Was",
            Word::ForAgents => "For agents",
        }
    }
}

/// Whether a set-in line with these words at its start could be read as the start of a value. One value has a name of two
/// words, so a line's first word alone does not tell.
pub fn begins_a_value(words: &str) -> bool {
    Word::ALL.iter().any(|word| words.starts_with(word.text()))
}

/// A value of an entry, with the indexes of its lines.
#[derive(Debug)]
pub struct Field {
    pub word: Word,
    pub date: Option<String>,
    pub text: String,
    pub first: usize,
    /// Comments behind the value are not its own.
    pub last: usize,
}

#[derive(Debug)]
pub struct Body {
    pub text: String,
    pub fields: Vec<Field>,
}

impl Body {
    pub fn field(&self, word: Word) -> Option<&Field> {
        self.fields.iter().find(|field| field.word == word)
    }

    pub fn value(&self, word: Word) -> Option<String> {
        self.field(word).map(|field| field.text.clone())
    }

    pub fn reply(&self, word: Word) -> Option<Reply> {
        self.field(word).map(|field| Reply {
            date: field.date.clone(),
            text: field.text.clone(),
        })
    }

    /// A word that is there twice, or stands before nothing.
    pub fn trouble(&self, lines: &[Line]) -> Option<Wrong> {
        self.fields.iter().enumerate().find_map(|(i, field)| {
            let word = field.word.text();
            let what = if field.text.is_empty() {
                format!("nothing stands behind `{word}`")
            } else if self.fields[..i].iter().any(|f| f.word == field.word) {
                format!("an entry has at most one line `{word}`")
            } else {
                return None;
            };
            Some(wrong(lines[field.first].n, what))
        })
    }
}

/// The date, if the word has one, and what stands behind it.
pub fn value_in<'a>(line: &Line<'a>, word: Word) -> Option<(Option<String>, &'a str)> {
    if !line.is_shown() || !line.is_set_in {
        return None;
    }
    let rest = line.text().trim_start().strip_prefix(word.text())?;
    if !matches!(word, Word::Answer | Word::Reply) {
        return Some((None, rest.strip_prefix(':')?));
    }
    if word == Word::Reply
        && let Some(text) = rest.strip_prefix(':')
    {
        // With nothing behind it nobody has answered yet.
        return (!text.trim().is_empty()).then_some((None, text));
    }
    let (date, text) = rest.strip_prefix(" (")?.split_once("):")?;
    is_date(date).then(|| (Some(date.to_string()), text))
}

/// Whether the line, which is no answer, looks like one that somebody wrote in another form, `Answer yes` for example. In the
/// specification such a line is an error, so its reader looks for less; here it only keeps the words in the owner's sight.
fn is_nearly_an_answer(line: &Line) -> bool {
    let behind = line.text().trim_start().strip_prefix(Word::Answer.text());
    let is_the_word = behind.is_some_and(|b| b.is_empty() || b.starts_with([' ', ':', '(']));
    is_the_word && line.is_shown() && line.is_set_in
}

/// The options of a value `<a> | <b>`; none when it is only a sentence.
pub fn options(text: &str) -> Vec<String> {
    let all: Vec<String> = text.split('|').map(|o| o.trim().to_string()).collect();
    if all.len() < 2 || all.iter().any(String::is_empty) {
        return Vec::new();
    }
    all
}

/// The text of an entry or one of its values, by the indexes of its lines.
struct Part<'a> {
    /// None for the text, which can go on behind a value.
    start: Option<(Word, Option<String>)>,
    /// What stands in its first line.
    rest: &'a str,
    first: usize,
    last: usize,
}

/// The entry's text, which begins with `rest` in its first line, and the values that it can have here.
pub fn body(lines: &[Line], span: Span, rest: &str, words: &[Word]) -> Body {
    let mut parts = vec![Part {
        start: None,
        rest,
        first: span.first,
        last: span.first,
    }];
    for (i, line) in lines
        .iter()
        .enumerate()
        .take(span.last + 1)
        .skip(span.first + 1)
    {
        let mut found = words.iter();
        let found = found.find_map(|word| Some((*word, value_in(line, *word)?)));
        match found {
            Some((word, (date, rest))) => parts.push(Part {
                start: Some((word, date)),
                rest,
                first: i,
                last: i,
            }),
            None => {
                let part = parts.last_mut().expect("the first line's");
                // As a part of the value above it, a choice or the words for agents, everybody would miss it.
                if part.start.is_some() && words.contains(&Word::Reply) && is_nearly_an_answer(line)
                {
                    parts.push(Part {
                        start: None,
                        rest: line.text(),
                        first: i,
                        last: i,
                    });
                } else {
                    part.last = i;
                }
            }
        }
    }
    let mut text = String::new();
    let mut fields = Vec::new();
    for Part {
        start,
        rest,
        first,
        last,
    } in parts
    {
        let further = &lines[first + 1..=last];
        match start {
            Some((word, date)) => {
                // Files and names often stand in a list, as the text of an entry may.
                let glue = if word == Word::ForAgents { '\n' } else { ' ' };
                let value = joined(rest, further, glue);
                if word == Word::Options && options(&value).is_empty() {
                    // Somebody's own words that begin alike: they stay part of the text.
                    text.push('\n');
                    text += &joined(lines[first].text().trim_start(), further, '\n');
                    continue;
                }
                let own = |line: &Line| !matches!(line.kind, Kind::Comment | Kind::Blank);
                let last = further
                    .iter()
                    .rposition(own)
                    .map_or(first, |i| first + 1 + i);
                fields.push(Field {
                    word,
                    date,
                    text: value,
                    first,
                    last,
                });
            }
            None => {
                if first > span.first {
                    text.push('\n');
                }
                text += &joined(rest, further, '\n');
            }
        }
    }
    Body { text, fields }
}

/// The words behind `rest` as one text, without comments and without what the lines are set in by. `glue` stands between
/// two lines of prose: a line's end is only a wrap in a value, and is kept in a text that may hold a list. A block of code is set
/// in like the line that opens it.
fn joined(rest: &str, further: &[Line], glue: char) -> String {
    let is_code = |i: usize| further[i].kind == Kind::Code;
    let own = (0..further.len())
        .filter(|&i| further[i].is_shown() || is_code(i) && (i == 0 || !is_code(i - 1)));
    let width = own.map(|i| further[i].indent()).min().unwrap_or(0);
    let mut all = rest.trim().to_string();
    let mut was_prose = true;
    for line in further.iter().filter(|line| line.kind != Kind::Comment) {
        let is_prose = line.is_shown();
        let words = line.text().get(line.indent().min(width)..);
        all.push(if was_prose && is_prose { glue } else { '\n' });
        all += match words {
            Some(words) if is_prose && glue == ' ' => words.trim_start(),
            words => words.unwrap_or_default(),
        };
        was_prose = is_prose;
    }
    all.trim().to_string()
}
