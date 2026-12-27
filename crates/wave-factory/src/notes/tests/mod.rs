mod change;
mod coming_back;
mod dropped;
mod exchange;
mod gone;
mod hostile;
mod moving;
mod numbers;
mod read;
mod refused;
mod taking;
mod undated;

use super::*;

const RULES: &str = "\
# Build rules

**Code**

1. **Eins.** Größer.
2. **Zwei.** Same.
3. **Drei,
   vier.** Mit Code:

   ```
   1. **no rule**
   ```
4. **Vier.** x
5. **Fünf.** x
6. **Sechs.** x
7. **Sieben.** x
8. **Acht.** x
9. **Neun.** x

**Tests**

10. **Zwei.** Same.
    Weiter.
11. **Elf.** x
    <!-- a note -->
";

const PROPOSED: &str = "\
# Open

## Later
- a

## Proposed build rules
- **Alt.** x
- **Every error names
  the file.** *Why: größer.*

  - a list
- **Zwei.** Same.
";

/// The same file as other editors write it: with a mark at its beginning, with other line ends, with both kinds, and with a last
/// line that has none.
fn shapes(text: &str) -> Vec<String> {
    let crlf = text.replace('\n', "\r\n");
    // The first half of the lines has the one kind, the rest the other.
    let half = text.lines().count() / 2;
    let mixed: String = text
        .split_inclusive('\n')
        .enumerate()
        .map(|(i, line)| match i < half {
            true => line.replace('\n', "\r\n"),
            false => line.to_string(),
        })
        .collect();
    let mut all = vec![
        text.to_string(),
        crlf.clone(),
        mixed,
        format!("\u{feff}{text}"),
    ];
    for text in [text, &crlf] {
        all.push(text.trim_end().to_string());
    }
    all
}

/// The line, counted from 1, of the nth line that begins with these words.
#[track_caller]
fn line_of(text: &str, start: &str, nth: usize) -> usize {
    let mut found = text
        .lines()
        .enumerate()
        .filter(|(_, l)| l.starts_with(start));
    found.nth(nth).expect("a line that begins like this").0 + 1
}

fn on(date: &str, text: &str) -> Answer {
    Answer {
        date: date.into(),
        text: text.into(),
    }
}

/// The lines that are in only one of the two texts: what went, and what came.
fn changed<'a>(old: &'a str, new: &'a str) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut went: Vec<&str> = old.split_inclusive('\n').collect();
    let mut came = Vec::new();
    for line in new.split_inclusive('\n') {
        match went.iter().position(|l| *l == line) {
            Some(at) => drop(went.remove(at)),
            None => came.push(line),
        }
    }
    (went, came)
}

/// Whether the file has both kinds of line ends.
fn is_mixed(text: &str) -> bool {
    text.contains("\r\n") && text.replace("\r\n", "").contains('\n')
}

/// The points of the groups with these names, by their text.
fn texts(text: &str, name: &str) -> Vec<String> {
    let read = open(text);
    let group = read.groups.into_iter().find(|g| g.name == name);
    group.map_or(Vec::new(), |g| {
        g.points.into_iter().map(|p| p.text).collect()
    })
}

/// What the proposals remember of the time when they held.
fn numbers_kept(open_text: &str) -> Vec<Option<usize>> {
    let read = open(open_text);
    let proposed = read.groups.iter().filter(|g| g.kind == GroupKind::Rules);
    proposed
        .flat_map(|g| g.points.iter().map(|p| p.was))
        .collect()
}
