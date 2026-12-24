//! The table of `factory/KNOWN-REDS.md`. Everything around it is prose and is left alone.

use crate::clock::is_date;
use crate::wavefile::check::wave_name;

const COLUMNS: [&str; 8] = [
    "test", "message", "class", "owner", "first", "last", "due", "state",
];
const CLASSES: [&str; 4] = ["load", "race", "bug", "environment"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Open,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    test: String,
    message: String,
    class: String,
    owner: String,
    last: String,
    /// A date or the name of a wave.
    due: String,
    pub state: State,
}

impl Row {
    pub fn line(&self) -> String {
        format!(
            "{} ({}, {}, last {}, due {}): {}",
            self.test, self.class, self.owner, self.last, self.due, self.message
        )
    }

    /// Open, and its date is over or its wave merged. `today` is `yyyy-mm-dd`, which sorts by time.
    pub fn is_overdue(&self, today: &str, merged: &[String]) -> bool {
        let over = if is_date(&self.due) {
            self.due.as_str() < today
        } else {
            merged.contains(&self.due)
        };
        self.state == State::Open && over
    }
}

/// The rows of the table, or every error as `<line>: <what>`.
pub fn parse(text: &str) -> Result<Vec<Row>, Vec<String>> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let is_head =
        |l: &&str| cells(l).is_some_and(|c| c.iter().map(|c| c.to_lowercase()).eq(COLUMNS));
    let Some(head) = lines.iter().position(is_head) else {
        return Err(vec![format!(
            "1: no table with the head | {} |",
            COLUMNS.join(" | ")
        )]);
    };
    let mut errors = Vec::new();
    let is_rule = |c: &String| c.contains('-') && c.chars().all(|c| matches!(c, '-' | ':'));
    if !lines
        .get(head + 1)
        .and_then(|l| cells(l))
        .is_some_and(|c| c.len() == COLUMNS.len() && c.iter().all(is_rule))
    {
        errors.push(format!(
            "{}: want the line |---|---|---|---|---|---|---|---| under the head",
            head + 2
        ));
    }
    let mut rows = Vec::new();
    for (i, line) in lines
        .iter()
        .enumerate()
        .skip(head + 2)
        .take_while(|(_, l)| l.starts_with('|'))
    {
        match cells(line)
            .ok_or("the row has no | at its end".to_string())
            .and_then(row)
        {
            Ok(row) => rows.push(row),
            Err(e) => errors.push(format!("{}: {e}", i + 1)),
        }
    }
    // A row after an empty line looks like one in the file but belongs to no table.
    for (i, line) in lines
        .iter()
        .enumerate()
        .skip(head + 2)
        .skip_while(|(_, l)| l.starts_with('|'))
    {
        if cells(line).is_some_and(|c| c.len() == COLUMNS.len()) {
            errors.push(format!(
                "{}: this row is cut off from the table by the lines above it",
                i + 1
            ));
        }
    }
    if errors.is_empty() {
        Ok(rows)
    } else {
        Err(errors)
    }
}

/// The cells of a table line; `\|` stands for a `|` inside a cell.
pub(crate) fn cells(line: &str) -> Option<Vec<String>> {
    let mut out = vec![String::new()];
    let mut chars = line.strip_prefix('|')?.chars().peekable();
    while let Some(c) = chars.next() {
        let last = out.last_mut().expect("never empty");
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                last.push('|');
            }
            '|' => out.push(String::new()),
            c => last.push(c),
        }
    }
    let after_last = out.pop()?;
    (after_last.trim().is_empty() && !out.is_empty())
        .then(|| out.iter().map(|c| c.trim().to_string()).collect())
}

fn row(cells: Vec<String>) -> Result<Row, String> {
    let count = cells.len();
    let Ok([test, message, class, owner, first, last, due, state]) = <[String; 8]>::try_from(cells)
    else {
        return Err(format!(
            "{count} cells, want 8 (a | inside a cell is written \\|)"
        ));
    };
    for (name, value) in [("test", &test), ("message", &message), ("owner", &owner)] {
        if value.is_empty() {
            return Err(format!("the cell {name} is empty"));
        }
    }
    if !CLASSES.contains(&class.as_str()) {
        return Err(format!("class {class:?}: want {}", CLASSES.join(", ")));
    }
    for (name, value) in [("first", &first), ("last", &last)] {
        if !is_date(value) {
            return Err(format!("{name} {value:?}: want a date yyyy-mm-dd"));
        }
    }
    if first > last {
        return Err(format!("first {first} is after last {last}"));
    }
    // Something in the form of a date that is none would pass as a wave's name and never be due.
    let date_like = due.len() == 10 && due.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    if !is_date(&due) && (date_like || wave_name(&due).is_err()) {
        return Err(format!(
            "due {due:?}: want a date yyyy-mm-dd or the name of a wave"
        ));
    }
    let state = match state.as_str() {
        "open" => State::Open,
        "closed" => State::Closed,
        other => return Err(format!("state {other:?}: want open or closed")),
    };
    Ok(Row {
        test,
        message,
        class,
        owner,
        last,
        due,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "# Known reds\n\nProse.\n\n| test | message | class | owner | first | last | due | state |\n|---|---|---|---|---|---|---|---|\n";

    fn table(rows: &str) -> Result<Vec<Row>, Vec<String>> {
        parse(&format!("{HEAD}{rows}"))
    }

    #[test]
    fn rows_are_read_with_a_bar_inside_a_cell() {
        let rows = table("| `lexer::ends` | want a \\| b | race | alice | 2026-01-02 | 2026-02-03 | 004-lexer | open |\n\nMore prose.\n").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].message, "want a | b");
        assert_eq!(table("").unwrap(), []);
    }

    #[test]
    fn each_error_names_its_line() {
        let good = "| t | m | load | alice | 2026-01-02 | 2026-01-02 | 2026-03-01 | open |";
        for (row, word) in [
            (good.replace("load", "flaky"), "class"),
            (good.replace("| open", "| fixed"), "state"),
            (good.replace("2026-03-01", "2026-02-30"), "due"),
            (good.replace("2026-03-01", "Next Week"), "due"),
            (good.replacen("2026-01-02", "2026-01-05", 1), "after last"),
            (
                good.replacen("2026-01-02", "2026-13-02", 1),
                "first \"2026-13-02\"",
            ),
            // As text both are later than `first`.
            (
                good.replace("2026-01-02 | 2026-03", "today | 2026-03"),
                "last \"today\"",
            ),
            (
                good.replace("2026-01-02 | 2026-03", "2026-02-30 | 2026-03"),
                "last \"2026-02-30\"",
            ),
            (good.replace("| m ", ""), "7 cells"),
            (good.replace("| m ", "|  "), "message is empty"),
            (good.trim_end_matches('|').to_string(), "at its end"),
        ] {
            let errors = table(&format!("{good}\n{row}\n")).unwrap_err();
            assert!(
                errors.len() == 1 && errors[0].starts_with("8: ") && errors[0].contains(word),
                "{errors:?}"
            );
        }
        assert!(table(&format!("{good}\n\n{good}\n")).unwrap_err()[0].contains("cut off"));
        assert!(parse("# Known reds\n").unwrap_err()[0].contains("no table"));
    }

    #[test]
    fn overdue_is_open_and_past_its_date_or_merged_wave() {
        let rows = table(
            "| a | m | load | x | 2026-01-02 | 2026-01-02 | 2026-03-01 | open |\n\
             | b | m | load | x | 2026-01-02 | 2026-01-02 | 2026-03-02 | open |\n\
             | c | m | load | x | 2026-01-02 | 2026-01-02 | 004-lexer | open |\n\
             | d | m | load | x | 2026-01-02 | 2026-01-02 | 005-writer | open |\n\
             | e | m | load | x | 2026-01-02 | 2026-01-02 | 004-lexer | closed |\n",
        )
        .unwrap();
        let merged = ["004-lexer".to_string()];
        let late: Vec<&str> = rows
            .iter()
            .filter(|r| r.is_overdue("2026-03-02", &merged))
            .map(|r| r.test.as_str())
            .collect();
        assert_eq!(late, ["a", "c"]);
    }
}
