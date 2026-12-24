//! Doc tests: rustdoc puts the file and the line into the name, `src/lib.rs - parse (line 12)`.

use super::crates::{Crate, joined};
use super::{Place, State};

pub fn place(state: &State, crates: &[Crate], name: &str) -> Option<Place> {
    let (path, item) = name.split_once(" - ")?;
    let line = item.rsplit_once("(line ").and_then(|(_, n)| {
        let n = n.strip_suffix(')')?;
        n.parse::<usize>().ok()
    });
    let path = crates.iter().find_map(|krate| file(state, krate, path))?;
    let text = line.and_then(|_| state.text(&path));
    let lines = line.zip(text).and_then(|(line, (text, _))| {
        let all: Vec<&str> = text.lines().collect();
        Some((line, Some(end(&all, line)?)))
    });
    Some(Place { path, lines })
}

/// The path begins at the crate or at the workspace around it, whichever rustdoc was started in.
fn file(state: &State, krate: &Crate, path: &str) -> Option<String> {
    let mut found = Vec::new();
    let mut folder = Some(krate.folder.as_str());
    while let Some(from) = folder {
        found.extend(joined(from, path).filter(|p| state.has(p)));
        folder = match from.rsplit_once('/') {
            Some((above, _)) => Some(above),
            None => (!from.is_empty()).then_some(""),
        };
    }
    let own = |p: &&String| {
        let rest = p.strip_prefix(krate.folder.as_str());
        rest.is_some_and(|rest| krate.folder.is_empty() || rest.starts_with('/'))
    };
    let first = found.iter().find(own).or(found.first());
    first.cloned()
}

/// The line that closes the block which opens on this one. None when no block opens there: of a text that another file
/// brings in, rustdoc names the file that asks for it with a line of the other.
fn end(all: &[&str], line: usize) -> Option<usize> {
    let is_mark = |l: &&str| {
        let l = l.trim_start();
        let marks = ["///", "//!", "*"];
        let l = marks.iter().find_map(|m| l.strip_prefix(m)).unwrap_or(l);
        ["```", "~~~"].iter().any(|m| l.trim_start().starts_with(m))
    };
    let opens = all.get(line.checked_sub(1)?).is_some_and(is_mark);
    let further = all.get(line..)?.iter().position(is_mark);
    Some(line + further.filter(|_| opens)? + 1)
}
