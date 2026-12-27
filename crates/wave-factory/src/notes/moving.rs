//! Entries that change their place: a point goes into another group, a build rule from the proposals to those that hold and
//! back.

use super::body::{Word, body};
use super::change::{closed, comments_kept, edited, nothing_on, point_on, proven, unfit, valued};
use super::lines::{Line, Section, Span, ending, outline, scan};
use super::placing::{below, is_blank, rule_taken_out, with_rule};
use super::read::words;
use super::rules::{countable, groups, is_first_of_group, numbered, out_of_order, ruled};
use super::was::{Was, highest};
use super::words::{spaced, wrapped};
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
pub(super) fn taken_out(lines: &[Line], span: Span) -> Range<usize> {
    let last = &lines[span.last];
    let start = lines[span.first].start;
    if last.ending.is_empty() && span.first > 0 {
        return lines[span.first - 1].content_end()..last.end();
    }
    start..last.end()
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

/// Whether an empty line stands above an entry that comes behind the last one of this group.
pub(super) fn has_gap(lines: &[Line], sections: &[Section], into: &Section) -> bool {
    if into.last == into.heading {
        return gap_below_headings(lines, sections);
    }
    let own = gap_between(lines, into.entries.iter());
    let others = || {
        sections
            .iter()
            .find_map(|s| gap_between(lines, s.entries.iter()))
    };
    own.or_else(others).unwrap_or(true)
}

/// Puts an entry behind the last one of the first group of that kind, which is made when there is none.
pub(super) fn put_into(text: &str, kind: GroupKind, piece: &str) -> String {
    let is_there = |text: &str| {
        let lines = scan(text);
        let sections = outline(&lines).sections;
        sections.iter().any(|s| GroupKind::of(s.name) == kind)
    };
    if !is_there(text) {
        let grown = with_group(text, kind);
        // Never without an end: if the new heading were not read as one, the proof fails.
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
    let has_gap = has_gap(&lines, &sections, into);
    edited(text, vec![below(&lines, into.last, piece, has_gap)])
}

/// The first group of that kind in the values, made as `with_group` makes it.
pub(super) fn group_of(all: &mut Open, kind: GroupKind) -> &mut Group {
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

pub(super) fn remove_point(all: &mut Open, line: usize) {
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
    closed(text)?;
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
            // At the margin it would no longer belong to the rule.
            let rest = rest.filter(|rest| line.is_inside || rest.starts_with([' ', '\t']));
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

/// Refuses rules whose numbers do not go up: nobody can tell the place of one among them.
fn in_order(lines: &[Line]) -> Result<(), Refusal> {
    match out_of_order(lines, &numbered(lines)).first() {
        None => Ok(()),
        Some(wrong) => Err(unfit(format!(
            "line {} of BUILD-RULES.md: {}: put that right first",
            wrong.line, wrong.what
        ))),
    }
}

/// Refuses a rule whose group is not there; `line` is the one of OPEN.md that names it. It may be more than a name: words that
/// somebody wrote behind it would go with the line.
fn has_group(lines: &[Line], was: &Was, line: usize) -> Result<(), Refusal> {
    let Some(name) = &was.first_of else {
        return Ok(());
    };
    if groups(lines)
        .iter()
        .any(|(_, group)| spaced(group) == *name)
    {
        return Ok(());
    }
    Err(unfit(format!(
        "line {line} of OPEN.md: BUILD-RULES.md has no line `**{name}**`: put the group's name right, or take it out"
    )))
}

/// Takes the proposed rule on this line of OPEN.md up into BUILD-RULES.md. One that held before gets its number and its place
/// again. A new one, or one whose number somebody has given away, becomes the last, with a number that no rule ever had.
pub fn take_up(open_text: &str, line: usize, rules_text: &str) -> Result<Exchanged, Refusal> {
    closed(open_text)?;
    closed(rules_text)?;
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
    let numbers = || numbered(&old).into_iter().map(|rule| rule.number);

    let its = body(&lines, span, "", words(kind));
    let was = its.field(Word::Was).and_then(|f| Was::read(&f.text));
    let was = was.filter(|was| numbers().all(|number| number != was.number));
    if was.is_some() {
        in_order(&old)?;
    }
    let back = was.map(|was| was.coming_back(&lines, &numbered(&old)));
    if let Some(back) = &back {
        let own = lines[its.fields[0].first].n;
        has_group(&old, &back.was, back.named_in.unwrap_or(own))?;
    }
    let number = match &back {
        Some(back) => back.was.number,
        None => {
            let last = numbers().chain(highest(&lines)).max().unwrap_or(0);
            let next = countable(&(last + 1).to_string());
            next.ok_or_else(|| unfit(format!("there is no number behind {last}")))?
        }
    };
    let without = valued(&lines, span, &its, Word::Was, None)?;
    let without = edited(open_text, without.into_iter().collect());
    let bare = scan(&without);
    let bare_span = Span::from(&bare, line - 1);
    // A comment beside the line `Was:` no longer belongs to the entry once that line is gone.
    comments_kept(
        &lines[span.first..=span.last],
        &bare[bare_span.first..=bare_span.last],
    )?;
    let piece = marked_anew(&bare, bare_span, "- ", &format!("{number}. "))?;

    let (range, piece, group) = with_rule(rules_text, &piece, back.as_ref());
    let mut wanted_rules = rules(rules_text);
    let above = wanted_rules.rules.iter().rposition(|r| r.number < number);
    let new_rule = Rule {
        place: Place::default(),
        number,
        group,
        core,
        text,
    };
    wanted_rules
        .rules
        .insert(above.map_or(0, |i| i + 1), new_rule);
    let rest = edited(open_text, vec![(taken_out(&lines, span), String::new())]);
    Ok(Exchanged {
        open: proven(rest, open, wanted)?,
        rules: proven(
            edited(rules_text, vec![(range, piece)]),
            rules,
            wanted_rules,
        )?,
    })
}

/// Makes the rule on this line of BUILD-RULES.md a proposal again, the last one in OPEN.md. It remembers its number there, and
/// the others keep theirs.
pub fn put_back(rules_text: &str, line: usize, open_text: &str) -> Result<Exchanged, Refusal> {
    closed(rules_text)?;
    closed(open_text)?;
    let mut wanted = rules(rules_text);
    let at = wanted.rules.iter().position(|r| r.place.line == line);
    let at = at.ok_or_else(|| nothing_on(line, &wanted.wrong))?;
    let rule = wanted.rules.remove(at);
    let lines = scan(rules_text);
    in_order(&lines)?;
    let all = numbered(&lines);
    let its = |i: &usize| lines[all[*i].span.first].n == line;
    let i = (0..all.len()).find(its).expect("the reader has found it");
    let span = all[i].span;
    let first_of = all[i].group.filter(|_| is_first_of_group(&all, i));
    let was = Was {
        number: rule.number,
        first_of: first_of.map(|(_, name)| spaced(name)),
    };
    let (mark, _) = ruled(&lines[span.first]).expect("as above");
    let mut piece = marked_anew(&lines, span, mark, "- ")?;
    let its_lines = scan(open_text);
    let ending = match its_lines.iter().any(|line| !line.ending.is_empty()) {
        true => ending(&its_lines),
        false => ending(&lines[..=span.last]),
    };
    let start = format!("{}:", Word::Was.text());
    piece += ending;
    piece += &wrapped(&start, &was.text(), "  ", ending);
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
            for_agents: None,
            core: Some(rule.core),
            was: Some(rule.number),
        });
    let edits = vec![(rule_taken_out(&lines, &all, i), String::new())];
    Ok(Exchanged {
        open: proven(new_open, open, wanted_open)?,
        rules: proven(edited(rules_text, edits), rules, wanted)?,
    })
}
