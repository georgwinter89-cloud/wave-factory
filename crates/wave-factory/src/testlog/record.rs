//! The file of a record. docs/formats.md describes its fields; the viewer reads them.

use super::Program;
use super::parse::{Found, Test};
use super::place::Place;
use crate::clock;
use crate::fail::{OrBroken, Res};
use crate::files;
use serde::Serialize;
use std::path::Path;

const FORMAT: &str = "wave-factory/tests/1";
/// The newest records of a wave that stay.
const KEPT: usize = 500;
/// A half written file this old was left by a killed run.
const LEFT_BEHIND: u64 = 60 * 60 * 1000;

#[derive(Serialize)]
#[cfg_attr(test, derive(serde::Deserialize, Debug, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct Record {
    format: String,
    wave: String,
    agent: String,
    /// When the command that the program belongs to was started, in unix milliseconds. Of the command itself nothing stands here: it
    /// can hold a secret.
    command: Option<u64>,
    commit: String,
    dirty: bool,
    #[serde(rename = "crate")]
    package: String,
    target: String,
    args: Vec<String>,
    /// Unix milliseconds, as is `end`.
    start: u64,
    end: u64,
    exit: i32,
    passed: Option<usize>,
    failed: Option<usize>,
    ignored: Option<usize>,
    /// What the program announced; more than the three sums hold when it did not get through.
    total: Option<usize>,
    names: bool,
    tests: Vec<Test>,
    /// The tests that had begun and have no outcome, as far as the output holds it.
    running: Vec<String>,
}

impl Record {
    /// Of a program that has just ended.
    pub fn new(program: Program, place: &Place, (start, exit): (u64, i32), found: Found) -> Record {
        let sums = found.sums;
        Record {
            format: FORMAT.into(),
            wave: place.wave.clone(),
            agent: place.agent.clone(),
            command: place.command,
            commit: place.commit.clone(),
            dirty: place.dirty,
            package: program.package,
            target: program.target,
            args: program.args,
            start,
            end: clock::now_ms(),
            exit,
            passed: sums.map(|s| s.passed),
            failed: sums.map(|s| s.failed),
            ignored: sums.map(|s| s.ignored),
            total: found.total,
            names: found.names,
            tests: found.tests,
            running: found.running,
        }
    }

    /// Writes it into the folder, and takes the oldest ones away.
    pub fn save(&self, folder: &Path) -> Res<()> {
        files::make_folder(folder)?;
        let name = format!("{}-{}.json", self.start, std::process::id());
        let text = serde_json::to_string(self).expect("plain data");
        files::replace_private(&folder.join(name), &format!("{text}\n"))?;
        prune(folder, clock::now_ms())
    }
}

/// Other programs may do the same at this moment.
fn prune(folder: &Path, now: u64) -> Res<()> {
    let doing = || format!("cannot read {}", folder.display());
    let mut records = Vec::new();
    for file in std::fs::read_dir(folder).or_broken(doing)? {
        let file = file.or_broken(doing)?;
        match parts(&file.file_name().to_string_lossy()) {
            Some((start, pid, "json")) => records.push((start, pid, file.path())),
            Some((start, _, "new")) if start + LEFT_BEHIND < now => files::remove(&file.path())?,
            _ => {}
        }
    }
    records.sort();
    let old = records.len().saturating_sub(KEPT);
    records[..old]
        .iter()
        .try_for_each(|(_, _, path)| files::remove(path))
}

/// `<start>-<pid>.<ending>`; None for a file that is not ours.
fn parts(name: &str) -> Option<(u64, u32, &str)> {
    let (name, ending) = name.split_once('.')?;
    let (start, pid) = name.split_once('-')?;
    Some((start.parse().ok()?, pid.parse().ok()?, ending))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steps::record::Record as GateRecord;

    #[test]
    fn the_newest_records_stay_and_nothing_else_is_touched() {
        let dir = tempfile::tempdir().unwrap();
        let now = 1_800_000_000_000;
        let put = |name: &str| std::fs::write(dir.path().join(name), "").unwrap();
        // 999 is older than 1000, though not as a text.
        put("999-7.json");
        for start in 1000..1000 + KEPT {
            put(&format!("{start}-7.json"));
        }
        for other in ["notes.json", "1-x.json", "5-7.txt"] {
            put(other);
        }
        put(&format!("{}-7.new", now - LEFT_BEHIND - 1));
        put(&format!("{}-7.new", now - 1));
        prune(dir.path(), now).unwrap();
        let has = |name: &str| dir.path().join(name).exists();
        assert!(!has("999-7.json") && has("1000-7.json"));
        assert!(has("notes.json") && has("1-x.json") && has("5-7.txt"));
        assert!(!has(&format!("{}-7.new", now - LEFT_BEHIND - 1)));
        assert!(has(&format!("{}-7.new", now - 1)));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), KEPT + 4);
    }

    /// Reads the example below that heading as a record: it has every field, and the table there names each.
    fn documented<T: Serialize + serde::de::DeserializeOwned>(heading: &str) -> (T, &'static str) {
        let text = include_str!("../../../../docs/formats.md");
        let (_, section) = text.split_once(&format!("### {heading}\n")).unwrap();
        let (section, _) = section.split_once("\n#").unwrap();
        let (_, example) = section.split_once("```json\n").unwrap();
        let (example, _) = example.split_once("```").unwrap();
        let record: T = serde_json::from_str(example).unwrap();
        let again = serde_json::to_value(&record).unwrap();
        let shown: serde_json::Value = serde_json::from_str(example).unwrap();
        assert_eq!(again, shown, "every field is there, and no other");
        for field in shown.as_object().unwrap().keys() {
            assert!(section.contains(&format!("| `{field}` |")), "{field}");
        }
        (record, section)
    }

    /// Whoever reads the records goes by that document.
    #[test]
    fn the_example_in_the_document_is_a_record() {
        let (record, _) = documented::<Record>("The test record");
        assert_eq!(record.format, FORMAT);
    }

    #[test]
    fn the_example_of_the_gate_is_a_record_too() {
        let (record, section) = documented::<GateRecord>("The gate's record");
        let steps = section.lines().find(|l| l.starts_with("| `steps` |"));
        let step = serde_json::to_value(&record.steps[0]).unwrap();
        for field in step.as_object().unwrap().keys() {
            assert!(steps.unwrap().contains(&format!("`{field}`")), "{field}");
        }
    }
}
