//! The points of SPEC.md and OPEN.md, read out of their lines.

use super::body::{Word, body, options, value_in};
use super::gone::gone;
use super::lines::{Line, Outline, Span, Wrong, outline, scan, unclosed, wrong};
use super::rules::core;
use super::was::{self, Was};
use super::{Group, GroupKind, Open, OpenPoint, Place, Point, Spec, Tried};

pub fn place(lines: &[Line], span: Span) -> Place {
    Place {
        line: lines[span.first].n,
        bytes: span.bytes(lines),
    }
}

/// `S<number>` in its one form: no zero in front, and small enough to count on.
pub fn number(id: &str) -> Option<u32> {
    let digits = id.strip_prefix('S')?;
    let is_plain = !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit());
    if !is_plain {
        return None;
    }
    // One less than the greatest, so that there is always a next one.
    digits.parse().ok().filter(|n| *n < u32::MAX)
}

pub fn spec(text: &str) -> Spec {
    let lines = scan(text);
    let Outline {
        sections,
        wrong: mut found,
    } = outline(&lines);
    let mut points: Vec<Point> = Vec::new();
    let mut unread = Vec::new();
    // The numbers of all points with the lines they stand in, those of another form included.
    let mut seen: Vec<(u32, usize)> = Vec::new();
    for section in &sections {
        let torn = section.torn.iter().map(|span| (span, false));
        let entries = section.entries.iter().map(|span| (span, true));
        for (span, is_whole) in entries.chain(torn) {
            let line = lines[span.first];
            let id = line.text()[2..].split_whitespace().next().and_then(number);
            seen.extend(id.map(|id| (id, line.n)));
            match point(&lines, *span, section.name) {
                Ok(point) if is_whole => points.push(point),
                Ok(_) => unread.extend(id),
                Err(what) => {
                    found.push(what);
                    unread.extend(id);
                }
            }
        }
    }
    for (id, line) in lines.iter().filter_map(set_in_point) {
        let what =
            "a point begins at the start of its line: one that is set in is not read as a point";
        found.push(wrong(line, what));
        seen.push((id, line));
        unread.push(id);
    }
    found.extend(unclosed(text));
    seen.sort_by_key(|(_, line)| *line);
    for (i, (number, line)) in seen.iter().enumerate() {
        if seen[..i].iter().any(|(other, _)| other == number) {
            found.push(wrong(
                *line,
                format!(
                    "the number S{number} is there twice: a new point gets the highest plus one"
                ),
            ));
            unread.push(*number);
        }
    }
    let gone = gone(&lines);
    found.extend(gone.wrong);
    for (number, line) in &seen {
        if gone.numbers.contains(number) {
            found.push(wrong(
                *line,
                format!(
                    "S{number} stands in the line `Gone:`, and a number is never given again: a new point gets the highest \
                     of all points and of that line plus one"
                ),
            ));
            unread.push(*number);
        }
    }
    points.retain(|point| !unread.contains(&point.number));
    found.sort();
    Spec {
        points,
        unread,
        gone: gone.numbers,
        wrong: found,
    }
}

/// The number of a point that is set in, and its line. Markdown shows it like any other, so nobody sees that it is not read.
fn set_in_point(line: &Line) -> Option<(u32, usize)> {
    if !line.is_shown() || !line.is_set_in {
        return None;
    }
    let words = line.text().trim_start().strip_prefix(['-', '*', '+'])?;
    let (id, _) = words.strip_prefix([' ', '\t'])?.split_once('[')?;
    Some((number(id.trim())?, line.n))
}

/// The words in the brackets of a point's first line, and what stands behind them.
pub fn marks(line: &str) -> Option<(&str, &str)> {
    line.split_once('[')?.1.split_once(']')
}

fn point(lines: &[Line], span: Span, area: &str) -> Result<Point, Wrong> {
    let line = lines[span.first];
    let bad = |what: &str| wrong(line.n, what);
    let form =
        "want `- S<number> [fixed] <text>` or `[open]`, either with `, built` behind the word";
    let (id, rest) = line.text()[2..].split_once(' ').ok_or(bad(form))?;
    let number = number(id).ok_or(bad(form))?;
    let (state, rest) = marks(rest)
        .filter(|_| rest.starts_with('['))
        .ok_or(bad(form))?;
    let (fixed, built) = match state {
        "fixed" => (true, false),
        "fixed, built" => (true, true),
        "open" => (false, false),
        "open, built" => (false, true),
        _ => return Err(bad(form)),
    };
    if !rest.starts_with(' ') {
        return Err(bad(form));
    }
    let further = &lines[span.first + 1..=span.last];
    let odd = further.iter().filter(|l| l.is_shown() && l.is_set_in);
    for line in odd {
        let words = line.text().trim_start();
        let looks_so = ["Answer (", "Answer:"].iter().any(|w| words.starts_with(w));
        if looks_so && value_in(line, Word::Answer).is_none() {
            return Err(wrong(line.n, "want `Answer (<yyyy-mm-dd>): <text>`"));
        }
    }
    let body = body(lines, span, rest, &[Word::Answer]);
    if let Some(trouble) = body.trouble(lines) {
        return Err(trouble);
    }
    let answer = body.reply(Word::Answer);
    let answer = answer.and_then(|reply| reply.dated());
    let point = Point {
        place: place(lines, span),
        number,
        area: area.trim().into(),
        text: body.text,
        fixed,
        built,
        answer,
    };
    let what = match (&point.answer, point.is_question(), fixed) {
        (Some(_), false, _) => "only a question, a point whose text ends with `?`, has an answer",
        (Some(_), true, false) => {
            "this question has an answer: make it `fixed`, or take the answer out"
        }
        (None, true, true) => {
            "a question is `fixed` only with a line `Answer (<yyyy-mm-dd>): <text>`"
        }
        _ => return Ok(point),
    };
    Err(bad(what))
}

pub fn open(text: &str) -> Open {
    let lines = scan(text);
    let Outline {
        sections,
        wrong: mut found,
    } = outline(&lines);
    let mut groups = Vec::new();
    for section in &sections {
        let kind = GroupKind::of(section.name);
        let mut points = Vec::new();
        for span in &section.entries {
            match open_point(&lines, *span, kind) {
                Ok(point) => points.push(point),
                Err(what) => found.push(what),
            }
        }
        groups.push(Group {
            line: lines[section.heading].n,
            name: section.name.into(),
            kind,
            points,
        });
    }
    found.extend(unclosed(text));
    found.sort();
    Open {
        groups,
        wrong: found,
    }
}

/// The values that the points of a group can have.
pub fn words(kind: GroupKind) -> &'static [Word] {
    match kind {
        GroupKind::Waiting => &[Word::Options, Word::Reply, Word::ForAgents],
        GroupKind::Try => &[Word::How, Word::Says, Word::ForAgents],
        // The whole rule is for agents.
        GroupKind::Rules => &[Word::Was],
        GroupKind::Next | GroupKind::Later | GroupKind::Other => &[Word::ForAgents],
    }
}

fn open_point(lines: &[Line], span: Span, kind: GroupKind) -> Result<OpenPoint, Wrong> {
    let line = lines[span.first];
    let mut rest = &line.text()[2..];
    let mut tried = None;
    if kind == GroupKind::Try {
        let state = marks(rest).filter(|_| rest.starts_with('['));
        let state = state.and_then(|(state, rest)| Some((Tried::read(state)?, rest)));
        let Some((state, behind)) = state.filter(|(_, behind)| behind.starts_with(' ')) else {
            return Err(wrong(
                line.n,
                "want `- [new] <what to try>`, `- [works <yyyy-mm-dd>] ...` or `- [fails <yyyy-mm-dd>] ...`",
            ));
        };
        (tried, rest) = (Some(state), behind);
    }
    let body = body(lines, span, rest, words(kind));
    if let Some(trouble) = body.trouble(lines) {
        return Err(trouble);
    }
    let core = match kind {
        GroupKind::Rules => Some(core(lines, span, rest).ok_or(wrong(
            line.n,
            "want `- **<core>.** <more>. *Why: ...*`, the core in bold",
        ))?),
        _ => None,
    };
    let was = match body.field(Word::Was) {
        Some(field) => {
            let was = Was::read(&field.text);
            Some(was.ok_or(wrong(lines[field.first].n, was::FORM))?.number)
        }
        None => None,
    };
    let choices = body.field(Word::Options);
    Ok(OpenPoint {
        place: place(lines, span),
        options: choices.map_or(Vec::new(), |field| options(&field.text)),
        answer: body.reply(Word::Reply),
        how: body.value(Word::How),
        says: body.value(Word::Says),
        for_agents: body.value(Word::ForAgents),
        text: body.text,
        tried,
        core,
        was,
    })
}
