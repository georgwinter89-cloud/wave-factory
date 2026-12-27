//! Points that the owner takes out of SPEC.md and OPEN.md, and brings back from the last commit as long as that has them.

use super::change::{closed, edited, nothing_on, point_on, proven, unfit};
use super::gone::{gone, with_gone};
use super::lines::{Kind, Line, Section, Span, ending, outline, scan, unclosed};
use super::moving::{group_of, has_gap, put_into, remove_point, taken_out};
use super::placing::below;
use super::{GroupKind, Open, OpenPoint, Point, Refusal, open, spec};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;

/// The text without this entry. Refuses when something stands between its lines that nobody can say belongs to it.
fn without(text: &str, span: Span) -> Result<String, Refusal> {
    let lines = scan(text);
    let further = &lines[span.first + 1..=span.last];
    let is_foreign =
        |line: &&Line| line.kind == Kind::Comment || line.indent() == 0 && !line.text().is_empty();
    if let Some(line) = further.iter().find(is_foreign) {
        let what = match line.kind {
            Kind::Comment => "is a comment inside of this point and would be lost with it",
            _ => {
                "stands inside of this point but at the margin, so nobody can tell whether it belongs to it"
            }
        };
        let n = line.n;
        return Err(unfit(format!("line {n} {what}: take it out by hand")));
    }
    Ok(edited(text, vec![(taken_out(&lines, span), String::new())]))
}

/// Refuses while the line of the numbers cannot be written.
fn with_a_right_line(text: &str) -> Result<(), Refusal> {
    match gone(&scan(text)).wrong.first() {
        None => Ok(()),
        Some(wrong) => Err(unfit(format!(
            "line {} of SPEC.md: {}: put that right first",
            wrong.line, wrong.what
        ))),
    }
}

/// Takes the point on this line out of SPEC.md. Its number goes into the line `Gone:`.
pub fn take_out_point(text: &str, line: usize) -> Result<String, Refusal> {
    closed(text)?;
    let mut wanted = spec(text);
    let at = wanted.points.iter().position(|p| p.place.line == line);
    let at = at.ok_or_else(|| nothing_on(line, &wanted.wrong))?;
    with_a_right_line(text)?;
    wanted.gone.push(wanted.points.remove(at).number);
    wanted.gone.sort_unstable();
    let rest = without(text, Span::from(&scan(text), line - 1))?;
    proven(with_gone(&rest, &wanted.gone, text, None), spec, wanted)
}

/// Takes the point on this line out of OPEN.md. Its group stays.
pub fn take_out_open(text: &str, line: usize) -> Result<String, Refusal> {
    closed(text)?;
    let mut wanted = open(text);
    let (kind, _) = point_on(&mut wanted, line)?;
    if !kind.has_a_bin() {
        return Err(unfit(
            "a proposed build rule and a point of the project's own groups are not taken out here",
        ));
    }
    remove_point(&mut wanted, line);
    let rest = without(text, Span::from(&scan(text), line - 1))?;
    proven(rest, open, wanted)
}

/// Whether two entries say the same, whatever ends their lines: git may write other line ends into a checkout than it keeps.
pub fn is_same_entry(a: &str, b: &str) -> bool {
    a.lines().eq(b.lines())
}

/// The committed text with the line ends of the file, when each of them has one kind only.
fn aligned<'a>(then: &'a str, now: &str) -> Cow<'a, str> {
    let crlf = |text: &str| text.matches("\r\n").count();
    let lf = |text: &str| text.matches('\n').count();
    let (all, of_now) = (lf(then), lf(now));
    if crlf(then) == 0 && of_now > 0 && crlf(now) == of_now {
        Cow::Owned(then.replace('\n', "\r\n"))
    } else if crlf(then) == all && all > 0 && of_now > 0 && crlf(now) == 0 {
        Cow::Owned(then.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(then)
    }
}

/// The lines of a text that no reader took for a part of an entry with its form, by the lines on which those begin. A point that
/// somebody mistyped is still there, in one of them.
fn unread_lines<'a>(text: &'a str, read: &[usize]) -> Vec<&'a str> {
    let lines = scan(text);
    let outline = outline(&lines);
    let sections = outline.sections.iter();
    let spans = sections.flat_map(|s| s.entries.iter().chain(&s.torn));
    let unread = spans.filter(|span| !read.contains(&lines[span.first].n));
    let mut all: Vec<&str> = unread.map(|span| lines[span.first].raw).collect();
    all.extend(outline.wrong.iter().map(|w| lines[w.line - 1].raw));
    all
}

fn is_mistyped(text: &str, unread: &[&str]) -> bool {
    let first = text.lines().next().unwrap_or_default();
    unread.iter().any(|line| line.contains(first))
}

/// The points of the committed SPEC.md that the file no longer has in any form. Their places are those in the committed text.
pub fn gone_points(now: &str, then: &str) -> Vec<Point> {
    if unclosed(now).is_some() || unclosed(then).is_some() {
        return Vec::new();
    }
    let read = spec(now);
    let places: Vec<usize> = read.points.iter().map(|p| p.place.line).collect();
    let unread = unread_lines(now, &places);
    let is_there = |p: &Point| {
        let is_known = read.points.iter().any(|other| other.number == p.number);
        let is_noted = read.gone.contains(&p.number);
        is_known || read.unread.contains(&p.number) || !is_noted && is_mistyped(&p.text, &unread)
    };
    let points = spec(then).points.into_iter();
    points.filter(|p| !is_there(p)).collect()
}

/// The points of the committed OPEN.md that the file no longer has in any form or group, with the kind of the group they stood in.
/// One is known by its text, so of those that say the same nobody can tell which is gone.
pub fn gone_open(now: &str, then: &str) -> Vec<(GroupKind, OpenPoint)> {
    if unclosed(now).is_some() || unclosed(then).is_some() {
        return Vec::new();
    }
    let read = open(now);
    let there: Vec<&OpenPoint> = read.groups.iter().flat_map(|g| &g.points).collect();
    let places: Vec<usize> = there.iter().map(|p| p.place.line).collect();
    let unread = unread_lines(now, &places);
    let is_there = |text: &str| there.iter().any(|p| p.text == text) || is_mistyped(text, &unread);
    let old = open(then);
    let count = |text: &str| {
        let all = old.groups.iter().flat_map(|g| &g.points);
        all.filter(|p| p.text == text).count()
    };
    let groups = old.groups.iter().filter(|g| g.kind.has_a_bin());
    let points = groups.flat_map(|g| g.points.iter().map(|p| (g.kind, p)));
    points
        .filter(|(_, p)| !is_there(&p.text) && count(&p.text) == 1)
        .map(|(kind, p)| (kind, p.clone()))
        .collect()
}

/// The section with the same name; of several the one in the same place among them.
fn section_like<'a, 'b>(
    all: &'a [Section<'b>],
    old: &[Section],
    at: usize,
) -> Option<&'a Section<'b>> {
    let name = old[at].name.trim();
    let nth = old[..at].iter().filter(|s| s.name.trim() == name).count();
    let mut same = all.iter().filter(|s| s.name.trim() == name);
    same.clone().nth(nth).or_else(|| same.next())
}

/// The bytes of the section `at` between these two entries, or from its heading and to its end where there is none. They run
/// backwards when `to` stands above `from`.
fn between(
    lines: &[Line],
    all: &[Section],
    at: usize,
    from: Option<Span>,
    to: Option<Span>,
) -> Range<usize> {
    let next = all.get(at + 1).map(|s| s.heading);
    let end = to.map(|span| span.first).or(next);
    let start = from.map_or(all[at].heading, |span| span.last);
    let last = lines.last().map_or(0, Line::end);
    lines[start].content_end()..end.map_or(last, |i| lines[i].start)
}

/// The text without these entries, which are in their order, and where its byte `end` behind them lies then.
fn all_out(text: &str, spans: &[Span], end: usize) -> (String, usize) {
    let mut rest = text.to_string();
    // From the last one on: the lines above keep their numbers.
    for span in spans.iter().rev() {
        let range = taken_out(&scan(&rest), *span);
        rest.replace_range(range, "");
    }
    let end = end - (text.len() - rest.len());
    (rest, end)
}

/// Where the entries of the committed text are now, by the lines on which they begin: on a line of the file, or away, which is
/// None. One of which nobody can tell it is missing.
type Now = BTreeMap<usize, Option<usize>>;

/// Puts the entry on the line `line` of the committed text back into the file, between the neighbours it had. None when its
/// section is gone.
///
/// Where nothing else happened between those neighbours the bytes are those of the commit, whatever else is still away. Else it
/// stands right behind the one above it, or before the one below.
fn put_back_in(now: &str, then: &str, line: usize, places: &Now) -> Option<String> {
    let (lines, old_lines) = (scan(now), scan(then));
    let (sections, old) = (outline(&lines).sections, outline(&old_lines).sections);
    let first = line - 1;
    let is_its = |s: &Section| s.entries.iter().any(|e| e.first == first);
    let its = old.iter().position(is_its)?;
    let section = section_like(&sections, &old, its)?;
    let entries = &old[its].entries;
    let at = entries.iter().position(|e| e.first == first)?;
    // The entry in both texts, when it stands in this section still.
    let stays = |span: &Span| {
        let line = (*places.get(&old_lines[span.first].n)?)?;
        let mut all = section.entries.iter();
        Some((*span, *all.find(|e| lines[e.first].n == line)?))
    };
    let above = entries[..at].iter().rposition(|e| stays(e).is_some());
    let under = entries[at..].iter().position(|e| stays(e).is_some());
    let under = under.map(|i| at + i);
    let (old_above, now_above) = above.and_then(|i| stays(&entries[i])).unzip();
    let (old_under, now_under) = under.and_then(|i| stays(&entries[i])).unzip();

    let was = between(&old_lines, &old, its, old_above, old_under);
    let heading = section.heading;
    let nth = sections.iter().position(|s| s.heading == heading)?;
    let is = between(&lines, &sections, nth, now_above, now_under);
    let between_them = &entries[above.map_or(0, |i| i + 1)..under.unwrap_or(entries.len())];
    // Taken out, or in another group by now.
    let is_away = |e: &&Span| places.contains_key(&old_lines[e.first].n);
    let away: Vec<Span> = between_them.iter().filter(is_away).copied().collect();
    let (rest, end) = all_out(then, &away, was.end);
    // No text at all when the two neighbours stand the other way round by now.
    if now.get(is.clone()) == Some(&rest[was.start..end]) {
        let others: Vec<Span> = away.into_iter().filter(|e| e.first != first).collect();
        let (rest, end) = all_out(then, &others, was.end);
        let mut new = rest[was.start..end].to_string();
        // The commit may end there without a line end, while something stands below by now.
        if is.end < now.len() && !new.ends_with('\n') {
            new += ending(&lines);
        }
        return Some(edited(now, vec![(is, new)]));
    }
    let piece = &then[entries[at].bytes(&old_lines)];
    let has_gap = has_gap(&lines, &sections, section);
    let edit = match (now_above, now_under) {
        (Some(above), _) => below(&lines, above.last, piece, has_gap),
        (None, Some(under)) => {
            let start = lines[under.first].start;
            let ending = ending(&lines[..under.first]);
            let gap = if has_gap { ending } else { "" };
            (start..start, format!("{piece}{ending}{gap}"))
        }
        (None, None) => below(&lines, section.last, piece, has_gap),
    };
    Some(edited(now, vec![edit]))
}

fn never_there(line: usize) -> Refusal {
    Refusal::Entry(format!(
        "no point that was taken out begins on line {line} of the last commit"
    ))
}

/// Brings the point on this line of the committed SPEC.md back into the file, which no longer has it. Its number leaves the line
/// `Gone:`.
pub fn bring_back_point(now: &str, then: &str, line: usize) -> Result<String, Refusal> {
    closed(now)?;
    let then = &*aligned(then, now);
    let mut its = gone_points(now, then).into_iter();
    let point = its.find(|p| p.place.line == line);
    let point = point.ok_or_else(|| never_there(line))?;
    with_a_right_line(now)?;
    let mut wanted = spec(now);
    let mut places = Now::new();
    for old in spec(then).points {
        let now = wanted.points.iter().find(|p| p.number == old.number);
        if now.is_some() || !wanted.unread.contains(&old.number) {
            places.insert(old.place.line, now.map(|p| p.place.line));
        }
    }
    let new = put_back_in(now, then, line, &places).ok_or_else(|| {
        unfit(format!(
            "SPEC.md no longer has the heading `## {}`, below which {} stood: put that back first",
            point.area,
            point.id()
        ))
    })?;
    wanted.gone.retain(|number| *number != point.number);
    let new = with_gone(&new, &wanted.gone, now, Some(then));
    // The place is where the reader finds it; the proof is that nothing else changed.
    let read = spec(&new).points;
    let at = read.iter().position(|p| p.number == point.number);
    let at = at.unwrap_or(0).min(wanted.points.len());
    wanted.points.insert(at, point);
    proven(new, spec, wanted)
}

/// Brings the point on this line of the committed OPEN.md back into the file, which no longer has it. A group that is gone is made
/// as for a point that is moved.
pub fn bring_back_open(now: &str, then: &str, line: usize) -> Result<String, Refusal> {
    closed(now)?;
    let then = &*aligned(then, now);
    let mut its = gone_open(now, then).into_iter();
    let its = its.find(|(_, p)| p.place.line == line);
    let (kind, point) = its.ok_or_else(|| never_there(line))?;
    let mut wanted = open(now);
    let places = places_of(&wanted, &open(then));
    let Some(new) = put_back_in(now, then, line, &places) else {
        let new = put_into(now, kind, &then[point.place.bytes.clone()]);
        group_of(&mut wanted, kind).points.push(point);
        return proven(new, open, wanted);
    };
    let read = open(&new);
    let found = read.groups.iter().zip(&mut wanted.groups);
    for (group, wanted) in found {
        if let Some(at) = group.points.iter().position(|p| p.text == point.text) {
            wanted.points.insert(at.min(wanted.points.len()), point);
            break;
        }
    }
    proven(new, open, wanted)
}

/// Where the points of the committed OPEN.md are now. A text that is there twice, now or then, says nothing.
fn places_of(now: &Open, then: &Open) -> Now {
    let points = |open: &Open| -> Vec<(String, usize)> {
        let all = open.groups.iter().flat_map(|g| &g.points);
        all.map(|p| (p.text.clone(), p.place.line)).collect()
    };
    let (now, then) = (points(now), points(then));
    let mut places = Now::new();
    for (text, line) in &then {
        let of = |all: &[(String, usize)]| -> Vec<usize> {
            let same = all.iter().filter(|(other, _)| other == text);
            same.map(|(_, line)| *line).collect()
        };
        match (&of(&then)[..], &of(&now)[..]) {
            ([_], []) => places.insert(*line, None),
            ([_], [is]) => places.insert(*line, Some(*is)),
            _ => None,
        };
    }
    places
}
