//! `run.json`: what a run of the gate was about and how it ended. Wellenblick shows it, merge and release trust it.

use crate::clock;
use crate::config::Part;
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::out;
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub part: Part,
    pub commit: String,
    pub branch: Option<String>,
    /// Whether the worktree was no longer the commit when the run ended.
    pub dirty: bool,
    pub wave: String,
    /// Unix milliseconds, as is `end`.
    pub start: u64,
    /// None while it runs, and for ever when it was killed.
    pub end: Option<u64>,
    /// 0 green, 1 red, 128 and the signal's number when it was stopped.
    pub exit: Option<i32>,
    pub steps: Vec<StepRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepRecord {
    pub name: String,
    pub run: String,
    pub exit: i32,
    pub seconds: f64,
    pub warnings: usize,
}

impl StepRecord {
    /// Exit 0 and no warning.
    pub fn is_green(&self) -> bool {
        self.exit == 0 && self.warnings == 0
    }
}

impl Record {
    pub fn is_green(&self) -> bool {
        self.end.is_some() && self.exit == Some(0) && !self.dirty
    }

    /// Writes the record into its run's folder.
    pub fn save(&self, folder: &Path) -> Res<()> {
        let text = serde_json::to_string_pretty(self).expect("plain data");
        files::replace(&folder.join("run.json"), &format!("{text}\n"))
    }
}

/// Makes the folder of a new run: `gate-a`, then `gate-a-2`, `gate-a-3`.
pub fn claim(results: &Path, wave: &str, part: Part) -> Res<PathBuf> {
    let folder = results.join(wave);
    files::make_folder(&folder)?;
    let mut n = 1;
    loop {
        let name = if n == 1 {
            format!("gate-{}", part.word())
        } else {
            format!("gate-{}-{n}", part.word())
        };
        let run = folder.join(name);
        match std::fs::create_dir(&run) {
            Ok(()) => return Ok(run),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e).or_broken(|| format!("cannot make {}", run.display())),
        }
    }
}

/// Every run of the gate there is a record of, with its folder.
pub fn all(results: &Path) -> Res<Vec<(PathBuf, Record)>> {
    let mut found = Vec::new();
    for wave in folders(results)? {
        for run in folders(&wave)? {
            let file = run.join("run.json");
            let Some(text) = files::text(&file)? else {
                continue;
            };
            match serde_json::from_str(&text) {
                Ok(record) => found.push((run, record)),
                Err(e) => out::note(format!(
                    "{} is no record of a run and does not count: {e}",
                    file.display()
                )),
            }
        }
    }
    Ok(found)
}

fn folders(at: &Path) -> Res<Vec<PathBuf>> {
    let doing = || format!("cannot read {}", at.display());
    let entries = match std::fs::read_dir(at) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).or_broken(doing),
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry.or_broken(doing)?.path();
        if path.is_dir() {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

/// The newest run of `part` on a commit that `counts` when it is green, else why not. A later red beats an earlier
/// green.
pub fn newest_green(
    runs: &[(PathBuf, Record)],
    part: Part,
    counts: impl Fn(&str) -> bool,
) -> Result<&Record, String> {
    let of_part = runs
        .iter()
        .filter(|(_, r)| r.part == part && counts(&r.commit));
    let Some((folder, record)) = of_part.max_by_key(|(_, r)| r.start) else {
        return Err(format!("gate part {} never ran on it", part.word()));
    };
    if record.is_green() {
        return Ok(record);
    }
    let how = match (record.end, record.exit) {
        (None, _) | (_, None) => "is still running or was killed",
        _ if record.dirty => "changed the worktree while it ran",
        _ => "is red",
    };
    let at = clock::local_time(record.start / 1000);
    Err(format!(
        "the newest run of gate part {} on it ({at}) {how}: {}",
        part.word(),
        folder.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        name: &str,
        part: Part,
        start: u64,
        end: Option<u64>,
        exit: Option<i32>,
    ) -> (PathBuf, Record) {
        let record = Record {
            part,
            commit: "aa11".into(),
            branch: None,
            dirty: false,
            wave: "001-parser".into(),
            start,
            end,
            exit,
            steps: Vec::new(),
        };
        (name.into(), record)
    }

    #[test]
    fn the_newest_run_decides() {
        let green = run("one", Part::A, 1, Some(2), Some(0));
        let red = run("two", Part::A, 3, Some(4), Some(1));
        let open = run("three", Part::A, 5, None, None);
        let ask = |runs: &[_], commit: &str| {
            newest_green(runs, Part::A, |c| c == commit).map(|r| r.start)
        };
        assert_eq!(ask(std::slice::from_ref(&green), "aa11"), Ok(1));
        assert!(
            ask(std::slice::from_ref(&green), "bb22")
                .unwrap_err()
                .contains("never ran")
        );
        assert!(
            ask(&[red.clone(), green.clone()], "aa11")
                .unwrap_err()
                .contains("is red")
        );
        assert!(
            ask(&[green.clone(), open], "aa11")
                .unwrap_err()
                .contains("still running")
        );
        let mut dirty = green.clone();
        dirty.1.dirty = true;
        assert!(
            ask(&[dirty], "aa11")
                .unwrap_err()
                .contains("changed the worktree")
        );
        assert!(newest_green(&[green], Part::B, |_| true).is_err());
    }

    #[test]
    fn each_run_gets_its_own_folder() {
        let dir = tempfile::tempdir().unwrap();
        let name = |part| claim(dir.path(), "001-parser", part).unwrap();
        assert!(name(Part::A).ends_with("001-parser/gate-a"));
        assert!(name(Part::A).ends_with("001-parser/gate-a-2"));
        assert!(name(Part::B).ends_with("001-parser/gate-b"));
    }
}
