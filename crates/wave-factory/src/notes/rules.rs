//! The rules of BUILD-RULES.md, read out of their lines. UPKEEP.md has the same form.

use super::body::body;
use super::lines::{Line, Span, scan, wrong};
use super::read::place;
use super::{Rule, Rules};

/// The bold words that an entry begins with; they may go on in the next line.
pub fn core(lines: &[Line], span: Span, rest: &str) -> Option<String> {
    let further = lines[span.first + 1..=span.last].iter();
    let further = further.filter(|line| line.is_shown()).map(Line::text);
    let whole: Vec<&str> = [rest].into_iter().chain(further).collect();
    let whole = whole.join(" ");
    let (core, _) = whole.strip_prefix("**")?.split_once("**")?;
    Some(core.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The number that a rule's first line begins with, and what stands behind it. There is always a next number.
pub fn ruled<'a>(line: &Line<'a>) -> Option<(usize, &'a str)> {
    let (number, rest) = line.text().split_once(". ")?;
    let is_number = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    let number = is_number.then(|| number.parse().ok())??;
    (number < usize::MAX).then_some((number, rest))
}

/// A line in bold and nothing else: the rules below it are a group.
fn group(line: &str) -> Option<&str> {
    let name = line.strip_prefix("**")?.strip_suffix("**")?;
    (!name.is_empty() && !name.contains("**")).then_some(name)
}

/// Every numbered line with its entry, whether the rest of its form is right or not, and the group it stands in.
pub fn numbered<'a>(lines: &[Line<'a>]) -> Vec<(Span, Option<&'a str>)> {
    let mut found = Vec::new();
    let mut of = None;
    for (i, line) in lines.iter().enumerate().filter(|(_, line)| line.is_shown()) {
        if ruled(line).is_some() {
            found.push((rule_span(lines, i), of));
        } else if !line.is_set_in {
            of = group(line.text()).or(of);
        }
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
    let mut rules = Vec::new();
    let mut last = 0;
    for (span, group) in numbered(&lines) {
        let line = &lines[span.first];
        let Some((number, rest)) = ruled(line) else {
            continue;
        };
        let is_next = number == last + 1;
        if !is_next {
            let what = format!("want the number {}, not {number}", last + 1);
            found.push(wrong(line.n, what));
        }
        last = number;
        let Some(core) = core(&lines, span, rest) else {
            found.push(wrong(
                line.n,
                "want `<n>. **<core>** ...`, the core in bold",
            ));
            continue;
        };
        if is_next {
            rules.push(Rule {
                place: place(&lines, span),
                number,
                group: group.map(Into::into),
                core,
                text: body(&lines, span, rest, &[]).text,
            });
        }
    }
    found.sort();
    Rules {
        rules,
        wrong: found,
    }
}
