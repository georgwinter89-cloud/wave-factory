//! The rules of BUILD-RULES.md, read out of their lines. UPKEEP.md has the same form.

use super::body::body;
use super::lines::{Line, Span, Wrong, scan, unclosed, wrong};
use super::read::place;
use super::words::spaced;
use super::{Rule, Rules};

/// The bold words that an entry begins with; they may go on in the next line.
pub fn core(lines: &[Line], span: Span, rest: &str) -> Option<String> {
    let further = lines[span.first + 1..=span.last].iter();
    let further = further.filter(|line| line.is_shown()).map(Line::text);
    let whole: Vec<&str> = [rest].into_iter().chain(further).collect();
    let whole = whole.join(" ");
    let (core, _) = whole.strip_prefix("**")?.split_once("**")?;
    Some(spaced(core))
}

/// A number that is small enough that there is always a next one.
pub fn countable(digits: &str) -> Option<usize> {
    let is_number = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    let number = is_number.then(|| digits.parse().ok())??;
    (number < usize::MAX).then_some(number)
}

/// The mark that a rule's first line begins with, such as `7. `, as long as it is there, and its number.
pub fn ruled<'a>(line: &Line<'a>) -> Option<(&'a str, usize)> {
    let (digits, _) = line.text().split_once(". ")?;
    Some((&line.raw[..digits.len() + 2], countable(digits)?))
}

/// A line in bold and nothing else: the rules below it are a group.
fn group(line: &str) -> Option<&str> {
    let name = line.strip_prefix("**")?.strip_suffix("**")?;
    (!name.is_empty() && !name.contains("**")).then_some(name)
}

/// The index of a group's line, and its name.
pub type GroupLine<'a> = (usize, &'a str);

/// Every line that begins a group.
pub fn groups<'a>(lines: &[Line<'a>]) -> Vec<GroupLine<'a>> {
    let all = lines.iter().enumerate();
    let own = all.filter(|(_, line)| line.is_shown() && !line.is_set_in);
    own.filter_map(|(i, line)| Some((i, group(line.text())?)))
        .collect()
}

/// A line with a number at its beginning, and its entry.
#[derive(Debug, Clone, Copy)]
pub struct Numbered<'a> {
    pub span: Span,
    pub number: usize,
    /// The group it stands in.
    pub group: Option<GroupLine<'a>>,
}

/// Every numbered line, whether the rest of its form is right or not.
pub fn numbered<'a>(lines: &[Line<'a>]) -> Vec<Numbered<'a>> {
    let groups = groups(lines);
    let shown = lines.iter().enumerate().filter(|(_, line)| line.is_shown());
    let found = shown.filter_map(|(i, line)| {
        Some(Numbered {
            span: rule_span(lines, i),
            number: ruled(line)?.1,
            group: groups.iter().rfind(|(of, _)| *of < i).copied(),
        })
    });
    found.collect()
}

/// Whether nothing but the group's line tells where this rule belongs: no rule of its group stands above it.
pub fn is_first_of_group(all: &[Numbered], i: usize) -> bool {
    i == 0 || all[i - 1].group != all[i].group
}

/// The rules whose number does not go up. A gap is right: the number of a rule that went back to the proposals stays free.
pub fn out_of_order(lines: &[Line], all: &[Numbered]) -> Vec<Wrong> {
    let mut found = Vec::new();
    let mut highest: Option<&Numbered> = None;
    for (i, rule) in all.iter().enumerate() {
        let line = |rule: &Numbered| lines[rule.span.first].n;
        let number = rule.number;
        let what = match (
            all[..i].iter().find(|other| other.number == number),
            highest,
        ) {
            (Some(first), _) => format!(
                "the number {number} is there twice, first in line {}: a new rule gets the highest plus one",
                line(first)
            ),
            (None, Some(above)) if above.number > number => format!(
                "the number {number} stands below {}, but the numbers of rules only go up",
                above.number
            ),
            (None, None) if number == 0 => "the numbers of rules begin with 1".into(),
            _ => {
                highest = Some(rule);
                continue;
            }
        };
        found.push(wrong(line(rule), what));
    }
    found
}

/// A paragraph may go on right below a rule without being set in, as Markdown has it.
fn rule_span(lines: &[Line], first: usize) -> Span {
    let mut span = Span::from(lines, first);
    while let Some(line) = lines.get(span.last + 1) {
        let text = line.text();
        let is_other = text.starts_with(['#', '-', '|', '<']) || group(text).is_some();
        if !line.is_shown() || line.is_set_in || is_other || ruled(line).is_some() {
            break;
        }
        span = Span {
            first,
            last: Span::from(lines, span.last + 1).last,
        };
    }
    span
}

pub fn rules(text: &str) -> Rules {
    let lines = scan(text);
    let mut found = Vec::new();
    for line in &lines {
        if line.is_shown() && line.raw.starts_with("- ") {
            found.push(wrong(line.n, "want a numbered rule: `<n>. **<core>** ...`"));
        }
    }
    let all = numbered(&lines);
    let odd = out_of_order(&lines, &all);
    let mut rules = Vec::new();
    for Numbered {
        span,
        number,
        group,
    } in all
    {
        let line = &lines[span.first];
        let (mark, _) = ruled(line).expect("it was read as a rule");
        let rest = line.text().get(mark.len()..).unwrap_or_default();
        let Some(core) = core(&lines, span, rest) else {
            found.push(wrong(
                line.n,
                "want `<n>. **<core>** ...`, the core in bold",
            ));
            continue;
        };
        if odd.iter().all(|wrong| wrong.line != line.n) {
            rules.push(Rule {
                place: place(&lines, span),
                number,
                group: group.map(|(_, name)| name.into()),
                core,
                text: body(&lines, span, rest, &[]).text,
            });
        }
    }
    found.extend(odd);
    found.extend(unclosed(text));
    found.sort();
    Rules {
        rules,
        wrong: found,
    }
}
