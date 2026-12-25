//! Where an entry goes among the others of its file, and which empty lines it stands between. A rule that comes back stands
//! where it stood before.

use super::lines::{Kind, Line, ending, scan};
use super::rules::{GroupLine, Numbered, groups, is_first_of_group, numbered};
use super::was::Back;
use super::words::spaced;
use std::ops::Range;

pub fn is_blank(line: &Line) -> bool {
    line.kind == Kind::Blank
}

fn blanks<'a>(lines: impl Iterator<Item = &'a Line<'a>>) -> usize {
    lines.take_while(|line| is_blank(line)).count()
}

/// Puts an entry below the line `after`. An entry that was taken out left two empty lines there, or one at the end of the
/// file, when entries have one between them (`has_gap`): it goes between the two, so that the way back gives the same file.
pub fn below(lines: &[Line], after: usize, piece: &str, has_gap: bool) -> (Range<usize>, String) {
    let gap = usize::from(has_gap);
    below_others(lines, after, piece, gap, 0)
}

/// The same when others that are still away belong above it: it stands behind `gap` empty lines, one of them for each of those.
/// At the end of the file nothing is left of them, and up to `new` of these lines are written.
fn below_others(
    lines: &[Line],
    after: usize,
    piece: &str,
    gap: usize,
    new: usize,
) -> (Range<usize>, String) {
    let blank = blanks(lines[after + 1..].iter());
    let is_at_end = after + 1 + blank == lines.len();
    let room = if is_at_end {
        blank
    } else {
        blank.saturating_sub(1)
    };
    let after = after + gap.min(room);
    let missing = if is_at_end {
        new.min(gap.saturating_sub(room))
    } else {
        0
    };
    let line = &lines[after];
    let ending = ending(&lines[..=after]);
    let above = ending.repeat(missing);
    let new = if line.ending.is_empty() {
        format!("{above}{ending}{piece}")
    } else {
        format!("{above}{piece}{ending}")
    };
    (line.end()..line.end(), new)
}

/// What goes when the rule at this place goes, and whether an empty line above it goes along: behind the last rule of a file
/// nobody would see that one stood there. Coming back it brings that line again: `rule_below` does it below another rule, and
/// `with_rule` itself below its group's line.
pub fn rule_taken_out(lines: &[Line], all: &[Numbered], at: usize) -> Range<usize> {
    let span = all[at].span;
    let last = &lines[span.last];
    let above = lines[..span.first].iter().rposition(|l| !is_blank(l));
    let Some(above) = above.filter(|_| span.last + 1 == lines.len()) else {
        return lines[span.first].start..last.end();
    };
    if last.ending.is_empty() {
        return lines[above].content_end()..last.end();
    }
    let is_below_a_rule = at > 0 && all[at - 1].span.last == above;
    // The place that it leaves lies between it and the one above.
    let is_loose = is_below_a_rule && gap_between_rules(lines, all, at) == Some(true);
    let first = if is_loose { above + 1 } else { span.first };
    lines[first].start..last.end()
}

/// `below` for a rule: at the end of a file it brings its empty line itself, and those of the `before` others.
fn rule_below(
    lines: &[Line],
    after: usize,
    piece: &str,
    gap: Option<bool>,
    before: usize,
) -> (Range<usize>, String) {
    let is_last = after + 1 == lines.len();
    let new = match gap {
        Some(true) => before + usize::from(is_last),
        _ => 0,
    };
    let gap = usize::from(gap.unwrap_or(true));
    below_others(lines, after, piece, gap + before, new)
}

/// Puts a rule above the one that begins on the line `first`, with nothing but empty lines between them. `is_set_off`: whether an
/// empty line stood above it, as far as the rest of the file shows. `away` are the others above and below it that are still away,
/// if each of them has left an empty line.
fn rule_above(
    lines: &[Line],
    first: usize,
    piece: &str,
    is_set_off: bool,
    away: Option<(usize, usize)>,
) -> (Range<usize>, String) {
    let blank = blanks(lines[..first].iter().rev());
    let away = away.filter(|(before, after)| before + after > 0 && blank > before + after);
    // The rule left the one above it and the one below it. A single one is either.
    let skipped = match (blank, away) {
        (_, Some((_, after))) => blank - 1 - after,
        (0, _) => 0,
        (1, _) => usize::from(is_set_off && first > blank),
        _ => 1,
    };
    let at = first - blank + skipped;
    let above = if at == 0 { lines } else { &lines[..at] };
    let start = lines[at].start;
    (start..start, format!("{piece}{}", ending(above)))
}

/// Whether an empty line stands between rules that follow each other. What stands above the rule `seam` does not count: that
/// is what is asked.
fn gap_between_rules(lines: &[Line], all: &[Numbered], seam: usize) -> Option<bool> {
    let pairs = all.windows(2).enumerate().filter(|(i, _)| i + 1 != seam);
    let mut gaps = pairs.filter_map(|(_, pair)| {
        let between = &lines[pair[0].span.last + 1..pair[1].span.first];
        between.iter().all(is_blank).then_some(!between.is_empty())
    });
    gaps.next_back()
}

/// Whether an empty line stands above the first rule of a group. The group `own` does not count, for the same reason.
fn gap_below_groups(lines: &[Line], all: &[Numbered], own: Option<GroupLine>) -> Option<bool> {
    let has_line = |i: usize| all[i].group.is_some() && all[i].group != own;
    let firsts = (0..all.len()).filter(|&i| has_line(i) && is_first_of_group(all, i));
    let mut gaps = firsts.map(|i| is_blank(&lines[all[i].span.first - 1]));
    gaps.next_back()
}

/// Puts a rule into the text of BUILD-RULES.md: behind all others, or where it stood before. Also tells the group it stands in
/// then. The numbers in the text must go up when it comes back.
pub fn with_rule(
    text: &str,
    piece: &str,
    back: Option<&Back>,
) -> (Range<usize>, String, Option<String>) {
    let lines = scan(text);
    let all = numbered(&lines);
    let was = back.map(|back| &back.was);
    let at = was.map_or(all.len(), |was| {
        all.partition_point(|rule| rule.number < was.number)
    });
    let (lower, higher) = (all[..at].last(), all.get(at));
    let gap = gap_between_rules(&lines, &all, at);
    // Where rules have no empty line between them, one that is away has left none.
    let away = back.filter(|_| gap != Some(false));
    let away = away.map(|back| (back.before, back.after));
    let before = away.map_or(0, |(before, _)| before);
    let from = lower.map_or(0, |rule| rule.span.last + 1);
    let to = higher.map_or(lines.len(), |rule| rule.span.first);
    // Between a group's line and a single empty line: either the line above the rule or, where rules have one between them, the
    // one below it.
    let is_set_off =
        |own: Option<GroupLine>| gap_below_groups(&lines, &all, own).unwrap_or(gap != Some(true));
    let groups = groups(&lines);
    let its_own = was
        .and_then(|was| was.first_of.as_deref())
        .and_then(|name| {
            let mut between = groups.iter().filter(|(i, _)| (from..to).contains(i));
            between.rfind(|(_, group)| spaced(group) == name)
        });
    let ((range, new), group) = match (its_own, lower, higher) {
        (Some(own), _, Some(higher)) if higher.group == Some(*own) => {
            let is_set_off = is_set_off(Some(*own));
            let edit = rule_above(&lines, higher.span.first, piece, is_set_off, away);
            (edit, Some(own.1))
        }
        (Some(own), ..) => {
            let next = groups.iter().map(|(i, _)| *i).find(|i| *i > own.0);
            let its_lines = &lines[own.0..next.map_or(to, |next| next.min(to))];
            let last = its_lines.iter().rposition(|line| !is_blank(line));
            let after = own.0 + last.expect("the group's own line");
            let has_gap = gap_below_groups(&lines, &all, Some(*own)).unwrap_or(true);
            let has_gap = usize::from(has_gap);
            let others = if gap == Some(true) { before } else { 0 };
            // With a line end behind it, the end of the file still shows whether an empty line stood there.
            let is_seen = !lines[after].ending.is_empty();
            let new = if is_seen { others } else { has_gap + others };
            let edit = below_others(&lines, after, piece, has_gap + before, new);
            (edit, Some(own.1))
        }
        (None, Some(lower), _) => (
            rule_below(&lines, lower.span.last, piece, gap, before),
            lower.group.map(|(_, name)| name),
        ),
        (None, None, Some(higher)) => (
            rule_above(&lines, higher.span.first, piece, gap != Some(true), away),
            higher.group.map(|(_, name)| name),
        ),
        (None, None, None) => (
            the_first_rule(text, &lines, piece),
            groups.last().map(|(_, name)| *name),
        ),
    };
    (range, new, group.map(Into::into))
}

/// Puts a rule behind everything in a file that has none.
fn the_first_rule(text: &str, lines: &[Line], piece: &str) -> (Range<usize>, String) {
    match lines.iter().rposition(|line| !is_blank(line)) {
        None => (text.len()..text.len(), format!("{piece}{}", ending(lines))),
        Some(last) if last + 1 == lines.len() => {
            let piece = format!("{}{piece}", ending(lines));
            below(lines, last, &piece, true)
        }
        Some(last) => below(lines, last, piece, true),
    }
}
