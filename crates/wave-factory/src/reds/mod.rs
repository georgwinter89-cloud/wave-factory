//! `reds`: the list of known red tests. A row explains a red; it never turns a red gate green.

mod rerun;
mod table;

pub use rerun::rerun;
pub(crate) use table::cells;

use crate::clock;
use crate::fail::{Res, refused};
use crate::git;
use crate::out;
use crate::project::Project;
use std::path::Path;
use table::{Row, State};

const FILE: &str = "factory/KNOWN-REDS.md";

fn read(folder: &Path) -> Result<Vec<Row>, Vec<String>> {
    let text = std::fs::read_to_string(folder.join(FILE)).map_err(|e| {
        vec![format!(
            "{FILE}: {e}: `wave-factory init` writes an empty one"
        )]
    })?;
    table::parse(&text)
        .map_err(|errors| errors.into_iter().map(|e| format!("{FILE}:{e}")).collect())
}

/// What is wrong with the table's form in that worktree; empty when it is right.
pub fn check_file(folder: &Path) -> Vec<String> {
    read(folder).err().unwrap_or_default()
}

fn rows(p: &Project) -> Res<Vec<Row>> {
    read(&p.here).map_err(|errors| refused(errors.join("\n")))
}

pub fn check(p: &Project) -> Res<u8> {
    Ok(match read(&p.here) {
        Ok(rows) => out::verdict(true, format!("{FILE}: {}", out::count(rows.len(), "row"))),
        Err(errors) => {
            for error in &errors {
                out::plain(format!("  {error}"));
            }
            out::verdict(
                false,
                format!("{FILE}: {}", out::count(errors.len(), "error")),
            )
        }
    })
}

/// The open rows.
pub fn list(p: &Project) -> Res<u8> {
    let rows = rows(p)?;
    let open: Vec<&Row> = rows.iter().filter(|r| r.state == State::Open).collect();
    for row in &open {
        out::plain(row.line());
    }
    out::say(format!(
        "{} open, {} closed in {FILE}",
        open.len(),
        rows.len() - open.len()
    ));
    Ok(0)
}

/// The open rows whose date has passed or whose wave is merged; red when there is one.
pub fn overdue(p: &Project) -> Res<u8> {
    let rows = rows(p)?;
    let merged = git::merged_waves(&p.here, &p.config.project.main)?;
    let today = clock::today();
    let late: Vec<&Row> = rows
        .iter()
        .filter(|r| r.is_overdue(&today, &merged))
        .collect();
    for row in &late {
        out::plain(row.line());
    }
    let count = late.len();
    out::say(if count == 0 {
        "no known red is overdue".into()
    } else {
        format!("{count} overdue in {FILE}")
    });
    Ok(u8::from(count > 0))
}
