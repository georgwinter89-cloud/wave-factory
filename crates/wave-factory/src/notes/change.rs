//! The changes inside an entry, and the proof that a change did what it should and nothing else.

use super::body::{Body, Word, body};
use super::lines::{Kind, Line, Span, ending, scan, unclosed};
use super::read::{marks, words};
use super::words::{paragraph, spaced, wrapped};
use super::{
    Answer, GroupKind, Open, OpenPoint, Place, Refusal, Reply, Rules, Spec, Tried, Wrong, open,
    spec,
};
use crate::clock::is_date;
use std::ops::Range;

/// The values without the places, which a change moves.
pub trait Bare {
    fn bare(self) -> Self;
}

fn unplaced(wrong: Vec<Wrong>) -> Vec<Wrong> {
    let all = wrong.into_iter();
    all.map(|w| Wrong { line: 0, ..w }).collect()
}

impl Bare for Spec {
    fn bare(mut self) -> Self {
        self.wrong = unplaced(self.wrong);
        for point in &mut self.points {
            point.place = Place::default();
        }
        self
    }
}

impl Bare for Open {
    fn bare(mut self) -> Self {
        self.wrong = unplaced(self.wrong);
        for group in &mut self.groups {
            group.line = 0;
            for point in &mut group.points {
                point.place = Place::default();
            }
        }
        self
    }
}

impl Bare for Rules {
    fn bare(mut self) -> Self {
        self.wrong = unplaced(self.wrong);
        for rule in &mut self.rules {
            rule.place = Place::default();
        }
        self
    }
}

/// The new text, once it says exactly what was wanted.
pub fn proven<T: Bare + PartialEq>(
    new: String,
    read: fn(&str) -> T,
    wanted: T,
) -> Result<String, Refusal> {
    if read(&new).bare() == wanted.bare() {
        return Ok(new);
    }
    Err(Refusal::Unfit(
        "the file is written in a way that a program cannot change safely here: change it by hand"
            .into(),
    ))
}

/// Nothing is changed in a text with a comment or a block of code that is never closed: the entry above it reaches to the end
/// of the file, and no reader sees what stands there.
pub fn closed(text: &str) -> Result<(), Refusal> {
    match unclosed(text) {
        None => Ok(()),
        Some(Wrong { line, what }) => Err(unfit(format!("line {line}: {what}: close it by hand"))),
    }
}

/// The new text after a change inside an entry. No reader tells of comments, so they are compared here.
fn inside<T: Bare + PartialEq>(
    text: &str,
    edits: Vec<(Range<usize>, String)>,
    read: fn(&str) -> T,
    wanted: T,
) -> Result<String, Refusal> {
    let new = edited(text, edits);
    comments_kept(&scan(text), &scan(&new))?;
    proven(new, read, wanted)
}

/// Refuses a change that would lose a comment, and names the first one.
pub fn comments_kept(old: &[Line], new: &[Line]) -> Result<(), Refusal> {
    let is_comment = |line: &&Line| line.kind == Kind::Comment;
    let mut left = new.iter().filter(is_comment).map(|line| line.raw);
    let mut all = old.iter().filter(is_comment);
    match all.find(|line| left.next() != Some(line.raw)) {
        None => Ok(()),
        Some(line) => Err(in_the_way(line)),
    }
}

fn in_the_way(line: &Line) -> Refusal {
    unfit(format!(
        "line {} stands between the words that this would replace: change it by hand",
        line.n
    ))
}

/// Why no entry can be changed on this line.
pub fn nothing_on(line: usize, wrong: &[Wrong]) -> Refusal {
    let hint = wrong.iter().find(|w| w.line == line);
    Refusal::Entry(match hint {
        Some(hint) => format!("line {line} has another form: {}", hint.what),
        None => format!("no entry that can be changed begins on line {line}"),
    })
}

pub fn unfit(why: impl Into<String>) -> Refusal {
    Refusal::Unfit(why.into())
}

/// Puts each text in the place of its range. The ranges do not overlap.
pub fn edited(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(range, _)| range.start);
    let mut new = String::with_capacity(text.len());
    let mut done = 0;
    for (range, words) in edits {
        new += &text[done..range.start];
        new += &words;
        done = range.end;
    }
    new + &text[done..]
}

/// The entry that begins on this line, which the reader has found there.
fn span_on(lines: &[Line], line: usize) -> Span {
    Span::from(lines, line - 1)
}

fn checked(answer: &Answer) -> Result<Answer, Refusal> {
    dated(&answer.date)?;
    Ok(Answer {
        date: answer.date.clone(),
        text: paragraph(&answer.text)?,
    })
}

fn dated(date: &str) -> Result<(), Refusal> {
    if is_date(date) {
        return Ok(());
    }
    Err(unfit(format!("{date:?} is no date: want yyyy-mm-dd")))
}

/// The bytes between the brackets in the first line of an entry.
fn marked(line: &Line) -> Range<usize> {
    let (state, _) = marks(line.raw).expect("the reader has found them");
    let start = line.start + line.raw.find('[').expect("as above") + 1;
    start..start + state.len()
}

/// Writes one value of an entry, or takes it out: in its place when there is one already, else at the entry's end.
pub fn valued(
    lines: &[Line],
    span: Span,
    body: &Body,
    word: Word,
    value: Option<(&str, &str)>,
) -> Result<Option<(Range<usize>, String)>, Refusal> {
    let old = body.field(word);
    // Inside a block that is set in a line may begin at the margin. It can be anything, a point that was swallowed too.
    let own = old.map_or(&[][..], |old| &lines[old.first..=old.last]);
    if let Some(line) = own.iter().find(|l| l.indent() == 0 && !l.text().is_empty()) {
        return Err(in_the_way(line));
    }
    let ending = ending(&lines[..=span.last]);
    Ok(match (old, value) {
        (None, None) => None,
        (None, Some((start, text))) => {
            let end = lines[span.last].content_end();
            let new = wrapped(start, text, "  ", ending);
            Some((end..end, format!("{ending}{new}")))
        }
        (Some(old), None) => {
            // The line end before it goes with it, so that the entry's last line keeps the one it has.
            let before = lines[old.first - 1].content_end();
            Some((before..lines[old.last].content_end(), String::new()))
        }
        (Some(old), Some((start, text))) => {
            let first = &lines[old.first];
            let indent = &first.raw[..first.indent()];
            let new = wrapped(start, text, indent, ending);
            Some((first.start..lines[old.last].content_end(), new))
        }
    })
}

/// `word` is the file's own for an answer.
fn answered(
    lines: &[Line],
    span: Span,
    body: &Body,
    word: Word,
    new: Option<&Answer>,
) -> Result<Option<(Range<usize>, String)>, Refusal> {
    let start = new.map(|a| format!("{} ({}):", word.text(), a.date));
    let value = start.as_deref().zip(new.map(|a| a.text.as_str()));
    valued(lines, span, body, word, value)
}

/// Makes a point of SPEC.md fixed or open. A question gets fixed with an answer, or keeps the one it has; open takes the
/// answer out.
pub fn set_point(
    text: &str,
    line: usize,
    fixed: bool,
    answer: Option<&Answer>,
) -> Result<String, Refusal> {
    closed(text)?;
    let mut wanted = spec(text);
    let Some(point) = wanted.points.iter_mut().find(|p| p.place.line == line) else {
        return Err(nothing_on(line, &wanted.wrong));
    };
    let old = point.answer.clone();
    point.answer = match (fixed, answer) {
        (false, None) => None,
        (true, None) if !point.is_question() => None,
        (true, None) if old.is_some() => old.clone(),
        (true, None) => {
            return Err(unfit(format!(
                "{} is a question: it gets fixed with an answer",
                point.id()
            )));
        }
        (true, Some(answer)) if point.is_question() => Some(checked(answer)?),
        (true, Some(_)) => {
            return Err(unfit(format!(
                "{} is no question, so it has no answer",
                point.id()
            )));
        }
        (false, Some(_)) => return Err(unfit("an open point has no answer")),
    };
    let was_fixed = std::mem::replace(&mut point.fixed, fixed);
    let lines = scan(text);
    let span = span_on(&lines, line);
    let body = body(&lines, span, "", &[Word::Answer]);
    let state = |fixed| if fixed { "fixed" } else { "open" };
    let start = marked(&lines[span.first]).start;
    let mut edits = vec![(start..start + state(was_fixed).len(), state(fixed).into())];
    if old != point.answer {
        let new = point.answer.as_ref();
        edits.extend(answered(&lines, span, &body, Word::Answer, new)?);
    }
    inside(text, edits, spec, wanted)
}

/// The point of OPEN.md that begins on this line, and the kind of its group.
pub fn point_on(all: &mut Open, line: usize) -> Result<(GroupKind, &mut OpenPoint), Refusal> {
    let missing = nothing_on(line, &all.wrong);
    let mut points = all
        .groups
        .iter_mut()
        .flat_map(|group| group.points.iter_mut().map(|point| (group.kind, point)));
    points
        .find(|(_, point)| point.place.line == line)
        .ok_or(missing)
}

/// Writes the answer of a point that waits for the owner, or takes it out. One in the words that stand there already changes
/// nothing: somebody may have typed them, longer than a click may be or without a date.
pub fn set_answer(text: &str, line: usize, answer: Option<&Answer>) -> Result<String, Refusal> {
    closed(text)?;
    let mut wanted = open(text);
    let (kind, point) = point_on(&mut wanted, line)?;
    if kind != GroupKind::Waiting {
        return Err(unfit("only a point that waits for the owner has an answer"));
    }
    if let (Some(old), Some(new)) = (&point.answer, answer)
        && spaced(&old.text) == spaced(&new.text)
    {
        return Ok(text.into());
    }
    let new = answer.map(checked).transpose()?;
    point.answer = new.clone().map(Reply::from);
    let lines = scan(text);
    let span = span_on(&lines, line);
    let body = body(&lines, span, "", words(kind));
    let edit = answered(&lines, span, &body, Word::Reply, new.as_ref())?;
    inside(text, edit.into_iter().collect(), open, wanted)
}

/// Writes what the owner saw when trying a point by hand, and their words. No words take out those that were there.
pub fn set_try(
    text: &str,
    line: usize,
    tried: &Tried,
    says: Option<&str>,
) -> Result<String, Refusal> {
    closed(text)?;
    let mut wanted = open(text);
    let (kind, point) = point_on(&mut wanted, line)?;
    if kind != GroupKind::Try {
        return Err(unfit("this is no point to try by hand"));
    }
    if let Tried::Works(date) | Tried::Fails(date) = tried {
        dated(date)?;
    }
    let says = says.map(paragraph).transpose()?;
    point.tried = Some(tried.clone());
    let old = std::mem::replace(&mut point.says, says.clone());
    let lines = scan(text);
    let span = span_on(&lines, line);
    let mut edits = vec![(marked(&lines[span.first]), tried.to_string())];
    if old != says {
        let start = format!("{}:", Word::Says.text());
        let value = says.as_deref().map(|says| (start.as_str(), says));
        let body = body(&lines, span, "", words(kind));
        edits.extend(valued(&lines, span, &body, Word::Says, value)?);
    }
    inside(text, edits, open, wanted)
}
