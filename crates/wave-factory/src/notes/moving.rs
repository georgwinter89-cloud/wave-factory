//! Entries that change their place: a point goes into another group, a build rule from the proposals to those that hold and
//! back.

use super::change::{edited, nothing_on, point_on, proven, unfit};
use super::lines::{Kind, Line, Section, Span, ending, outline, scan};
use super::rules::{numbered, ruled};
use super::{Group, GroupKind, Open, OpenPoint, Place, Refusal, Rule, open, rules};
use std::ops::Range;

/// Where a point of OPEN.md can go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Next,
    Later,
}

/// Both files after a rule went from one into the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchanged {
    pub open: String,
    pub rules: String,
}

/// What goes when an entry goes: its own lines. The line before it stays the file's last one when it was that.
fn taken_out(lines: &[Line], span: Span) -> Range<usize> {
    let last = &lines[span.last];
    let start = lines[span.first].start;
    if last.ending.is_empty() && span.first > 0 {
        return lines[span.first - 1].content_end()..last.end();
    }
    start..last.end()
}

fn is_blank(line: &Line) -> bool {
    line.kind == Kind::Blank
}

/// Puts an entry below the line `after`. An entry that was taken out left two empty lines there, or one at the end of the
/// file, when entries have one between them (`has_gap`): it goes between the two, so that the way back gives the same file.
fn below(lines: &[Line], after: usize, piece: &str, has_gap: bool) -> (Range<usize>, String) {
    let blank = lines[after + 1..].iter().take_while(|l| is_blank(l));
    let blank = blank.count();
    let is_at_end = after + 1 + blank == lines.len();
    let has_room = blank >= 2 || (blank == 1 && is_at_end);
    let after = if has_gap && has_room {
        after + 1
    } else {
        after
    };
    let line = &lines[after];
    let ending = ending(&lines[..=after]);
    let new = if line.ending.is_empty() {
        format!("{ending}{piece}")
    } else {
        format!("{piece}{ending}")
    };
    (line.end()..line.end(), new)
}

/// Whether an empty line stands before the second of the last two entries that follow each other; None when there are no two.
fn gap_between<'a>(lines: &[Line], entries: impl Iterator<Item = &'a Span>) -> Option<bool> {
    let entries: Vec<&Span> = entries.collect();
    let (_, second) = entries.split_first()?;
    Some(is_blank(&lines[second.last()?.first - 1]))
}

/// Whether an empty line stands below a heading before its first entry, as another group has it.
fn gap_below_headings(lines: &[Line], sections: &[Section]) -> bool {
    let used = sections.iter().find(|s| !s.entries.is_empty());
    used.is_none_or(|section| is_blank(&lines[section.heading + 1]))
}

fn made_name(kind: GroupKind) -> &'static str {
    kind.name().expect("only a group with a meaning is made")
}

/// Adds a group without a point: `For the next wave` before `Later`, any other at the end.
fn with_group(text: &str, kind: GroupKind) -> String {
    let lines = scan(text);
    let sections = outline(&lines).sections;
    let later = sections
        .iter()
        .find(|s| GroupKind::of(s.name) == GroupKind::Later);
    let before = later.filter(|_| kind == GroupKind::Next).map(|s| s.heading);
    let above = &lines[..before.unwrap_or(lines.len())];
    let ending = ending(if above.is_empty() { &lines } else { above });
    let mut new = String::new();
    if above.last().is_some_and(|line| line.ending.is_empty()) {
        new += ending;
    }
    if above.last().is_some_and(|line| !is_blank(line)) {
        new += ending;
    }
    new += &format!("## {}{ending}", made_name(kind));
    if gap_below_headings(&lines, &sections) {
        new += ending;
    }
    if before.is_some() {
        new += ending;
    }
    let at = before.map_or(text.len(), |heading| lines[heading].start);
    edited(text, vec![(at..at, new)])
}

/// Puts an entry behind the last one of the first group of that kind, which is made when there is none.
fn put_into(text: &str, kind: GroupKind, piece: &str) -> String {
    let is_there = |text: &str| {
        let lines = scan(text);
        let sections = outline(&lines).sections;
        sections.iter().any(|s| GroupKind::of(s.name) == kind)
    };
    if !is_there(text) {
        let grown = with_group(text, kind);
        // A heading inside a block that is never closed is none: the proof fails then.
        if !is_there(&grown) {
            return grown;
        }
        let mut new = put_into(&grown, kind, piece);
        if !text.is_empty() && !text.ends_with('\n') {
            new.truncate(new.trim_end_matches(['\r', '\n']).len());
        }
        return new;
    }
    let lines = scan(text);
    let sections = outline(&lines).sections;
    let into = sections
        .iter()
        .find(|s| GroupKind::of(s.name) == kind)
        .expect("looked for above");
    let has_gap = if into.last == into.heading {
        gap_below_headings(&lines, &sections)
    } else {
        let own = gap_between(&lines, into.entries.iter());
        let others = || {
            sections
                .iter()
                .find_map(|s| gap_between(&lines, s.entries.iter()))
        };
        own.or_else(others).unwrap_or(true)
    };
    edited(text, vec![below(&lines, into.last, piece, has_gap)])
}

/// The first group of that kind in the values, made as `with_group` makes it.
fn group_of(all: &mut Open, kind: GroupKind) -> &mut Group {
    let there = all.groups.iter().position(|g| g.kind == kind);
    let at = there.unwrap_or_else(|| {
        let later = all.groups.iter().position(|g| g.kind == GroupKind::Later);
        let at = later.filter(|_| kind == GroupKind::Next);
        let at = at.unwrap_or(all.groups.len());
        let new = Group {
            line: 0,
            name: made_name(kind).into(),
            kind,
            points: Vec::new(),
        };
        all.groups.insert(at, new);
        at
    });
    &mut all.groups[at]
}

fn remove_point(all: &mut Open, line: usize) {
    for group in &mut all.groups {
        group.points.retain(|point| point.place.line != line);
    }
}

/// Moves a point of OPEN.md to the end of `For the next wave` or `Later`.
pub fn move_point(text: &str, line: usize, to: Target) -> Result<String, Refusal> {
    let to = match to {
        Target::Next => GroupKind::Next,
        Target::Later => GroupKind::Later,
    };
    let mut wanted = open(text);
    let (from, point) = point_on(&mut wanted, line)?;
    let point = point.clone();
    match from {
        GroupKind::Try | GroupKind::Rules => {
            return Err(unfit(
                "a point to try by hand and a proposed rule have a form of their own and stay in their group",
            ));
        }
        GroupKind::Waiting if point.answer.is_some() || !point.options.is_empty() => {
            return Err(unfit(
                "this point has an answer or options, which only a point that waits for the owner can have",
            ));
        }
        from if from == to => return Ok(text.into()),
        _ => {}
    }
    remove_point(&mut wanted, line);
    let lines = scan(text);
    let span = Span::from(&lines, line - 1);
    let rest = edited(text, vec![(taken_out(&lines, span), String::new())]);
    let new = put_into(&rest, to, &text[point.place.bytes.clone()]);
    group_of(&mut wanted, to).points.push(point);
    proven(new, open, wanted)
}

/// The entry with another mark at its beginning, its further lines set in by as much more or less.
fn marked_anew(lines: &[Line], span: Span, old: &str, new: &str) -> Result<String, Refusal> {
    let mut piece = new.to_string() + &lines[span.first].raw[old.len()..];
    for i in span.first + 1..=span.last {
        let line = &lines[i];
        piece += lines[i - 1].ending;
        if line.raw.trim().is_empty() {
            piece += line.raw;
        } else if new.len() >= old.len() {
            piece += &" ".repeat(new.len() - old.len());
            piece += line.raw;
        } else {
            let less = " ".repeat(old.len() - new.len());
            let rest = line.raw.strip_prefix(&less);
            let rest = rest.filter(|rest| !line.is_shown() || rest.starts_with([' ', '\t']));
            piece += rest.ok_or_else(|| {
                unfit(format!(
                    "line {} is set in by too little to move this rule: want {} spaces",
                    line.n,
                    old.len()
                ))
            })?;
        }
    }
    Ok(piece)
}

/// Puts a rule behind the last one, or behind everything when there is none yet.
fn put_last(text: &str, piece: &str) -> String {
    let lines = scan(text);
    let all: Vec<Span> = numbered(&lines).into_iter().map(|(span, _)| span).collect();
    if let Some(last) = all.last() {
        let has_gap = gap_between(&lines, all.iter()).unwrap_or(true);
        return edited(text, vec![below(&lines, last.last, piece, has_gap)]);
    }
    match lines.iter().rposition(|line| !is_blank(line)) {
        None => format!("{text}{piece}{}", ending(&lines)),
        Some(last) if last + 1 == lines.len() => {
            let piece = format!("{}{piece}", ending(&lines));
            edited(text, vec![below(&lines, last, &piece, true)])
        }
        Some(last) => edited(text, vec![below(&lines, last, piece, true)]),
    }
}

/// Takes the proposed rule on this line of OPEN.md up: it becomes the last one of BUILD-RULES.md, with the next number.
pub fn take_up(open_text: &str, line: usize, rules_text: &str) -> Result<Exchanged, Refusal> {
    let mut wanted = open(open_text);
    let (kind, point) = point_on(&mut wanted, line)?;
    let (GroupKind::Rules, Some(core)) = (kind, point.core.clone()) else {
        return Err(unfit("this is no proposed build rule"));
    };
    let text = point.text.clone();
    remove_point(&mut wanted, line);
    let lines = scan(open_text);
    let span = Span::from(&lines, line - 1);

    let old = scan(rules_text);
    let last = numbered(&old)
        .last()
        .and_then(|(s, _)| ruled(&old[s.first]));
    let number = last.map_or(Some(1), |(n, _)| n.checked_add(1));
    let number = number.ok_or_else(|| unfit("BUILD-RULES.md has no next number"))?;
    let piece = marked_anew(&lines, span, "- ", &format!("{number}. "))?;
    let new = put_last(rules_text, &piece);
    let mut wanted_rules = rules(rules_text);
    let its_group = rules(&new).rules.pop().and_then(|rule| rule.group);
    wanted_rules.rules.push(Rule {
        place: Place::default(),
        number,
        group: its_group,
        core,
        text,
    });
    let rest = edited(open_text, vec![(taken_out(&lines, span), String::new())]);
    Ok(Exchanged {
        open: proven(rest, open, wanted)?,
        rules: proven(new, rules, wanted_rules)?,
    })
}

/// Makes the rule on this line of BUILD-RULES.md a proposal again, the last one in OPEN.md. The rules behind it get new
/// numbers.
pub fn put_back(rules_text: &str, line: usize, open_text: &str) -> Result<Exchanged, Refusal> {
    let mut wanted = rules(rules_text);
    let at = wanted.rules.iter().position(|r| r.place.line == line);
    let at = at.ok_or_else(|| nothing_on(line, &wanted.wrong))?;
    let rule = wanted.rules.remove(at);
    for behind in &mut wanted.rules[at..] {
        behind.number -= 1;
    }
    let lines = scan(rules_text);
    let all: Vec<Span> = numbered(&lines).into_iter().map(|(span, _)| span).collect();
    let number_of = |span: &Span| ruled(&lines[span.first]).map(|(n, _)| n);
    if !all.iter().map(number_of).eq((1..=all.len()).map(Some)) {
        return Err(unfit(
            "the numbers in BUILD-RULES.md do not go up one by one: put that right first",
        ));
    }
    let span = all[rule.number - 1];
    let piece = marked_anew(&lines, span, &format!("{}. ", rule.number), "- ")?;
    let mut edits = vec![(taken_out(&lines, span), String::new())];
    for (i, behind) in all.iter().enumerate().skip(rule.number) {
        edits.extend(renumbered(&lines, *behind, i + 1, i));
    }
    let new_open = put_into(open_text, GroupKind::Rules, &piece);
    let mut wanted_open = open(open_text);
    group_of(&mut wanted_open, GroupKind::Rules)
        .points
        .push(OpenPoint {
            place: Place::default(),
            text: rule.text,
            options: Vec::new(),
            answer: None,
            tried: None,
            how: None,
            says: None,
            core: Some(rule.core),
        });
    Ok(Exchanged {
        open: proven(new_open, open, wanted_open)?,
        rules: proven(edited(rules_text, edits), rules, wanted)?,
    })
}

/// Another number for a rule that stays where it is. When it gets shorter, the further lines stay in line with the first one,
/// if each of them has the space to give.
fn renumbered(lines: &[Line], span: Span, old: usize, new: usize) -> Vec<(Range<usize>, String)> {
    let (old, new) = (old.to_string(), new.to_string());
    let start = lines[span.first].start;
    let mut edits = vec![(start..start + old.len(), new.clone())];
    let further = lines[span.first + 1..=span.last].iter();
    let further: Vec<&Line> = further.filter(|l| !l.raw.trim().is_empty()).collect();
    if new.len() < old.len() && further.iter().all(|line| line.raw.starts_with("  ")) {
        edits.extend(
            further
                .iter()
                .map(|l| (l.start..l.start + 1, String::new())),
        );
    }
    edits
}
