//! Every test run of a wave: `wave-factory` writes one file for each into `results/<wave>/tests/`. A wave has hundreds
//! of runs with thousands of tests, so each file is read once and only its sum is kept.

pub mod bench;

use crate::changes::Writer;
use crate::long;
use crate::redact::Redactor;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

const FORMAT: &str = "wave-factory/tests/1";
/// The most bytes of one file. A larger one is no record of a test run.
const FILE: u64 = 8 << 20;
/// The latest outcomes kept of each test.
const LAST: usize = 10;
/// The most bytes of a message, and characters of a name.
const MESSAGE: usize = 4000;
const NAME: usize = 300;
/// The most tests that are named of those that ran when their program ended.
const RUNNING: usize = 100;
/// The waves whose runs stay in memory.
const WAVES: usize = 3;

#[derive(Deserialize)]
struct Record {
    format: String,
    #[serde(default)]
    agent: String,
    /// When the command that it belongs to was started. A record from before has none.
    command: Option<i64>,
    #[serde(default)]
    commit: String,
    #[serde(default)]
    dirty: bool,
    #[serde(rename = "crate", default)]
    krate: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    args: Vec<String>,
    start: i64,
    end: Option<i64>,
    exit: Option<i64>,
    passed: Option<u64>,
    failed: Option<u64>,
    ignored: Option<u64>,
    /// How many tests the program announced. A record from before has none.
    total: Option<u64>,
    names: bool,
    #[serde(default)]
    tests: Vec<One>,
    /// The tests that had begun and never ended.
    #[serde(default)]
    running: Vec<String>,
}

#[derive(Deserialize)]
struct One {
    name: String,
    outcome: Outcome,
    message: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Ok,
    Failed,
    Ignored,
}

/// What a test run says of where its test stands, in the record's own words. They never leave the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    pub krate: Arc<str>,
    pub target: Arc<str>,
    pub commit: Arc<str>,
    /// There was more in the worktree than the commit has.
    pub dirty: bool,
    /// Empty for a whole test program.
    pub name: String,
}

/// One run of one test program.
#[derive(Serialize, Clone, Debug)]
struct Run {
    #[serde(skip)]
    ran: Ran,
    /// Filled in for each answer: which agent it was can change while the wave runs.
    agent: Option<String>,
    who: String,
    /// The page has no use for it.
    #[serde(skip)]
    command: Option<i64>,
    start: i64,
    end: Option<i64>,
    commit: Option<String>,
    dirty: bool,
    #[serde(rename = "crate")]
    krate: String,
    target: String,
    exit: Option<i64>,
    passed: Option<u64>,
    failed: Option<u64>,
    ignored: Option<u64>,
    total: Option<u64>,
    /// Whether every announced test has its result; none where nobody knows how many there were.
    complete: Option<bool>,
    running: Vec<String>,
    names: bool,
    /// Without arguments, so that every test of the program ran.
    whole: bool,
}

impl Run {
    fn is_red(&self) -> bool {
        self.failed.is_some_and(|n| n > 0) || self.exit.is_some_and(|code| code != 0)
    }
}

/// One test over all its runs, with its latest outcome.
#[derive(Clone, Debug)]
struct Test {
    /// How the page names it.
    krate: Arc<str>,
    target: Arc<str>,
    name: String,
    message: Option<String>,
    /// The commit of its newest run, and whether more was changed.
    commit: Arc<str>,
    dirty: bool,
    runs: u32,
    reds: u32,
    /// The newest first.
    last: Vec<(i64, Outcome, Arc<str>)>,
}

/// The test runs of one wave.
#[derive(Clone, Default)]
pub struct Log {
    runs: Vec<Run>,
    /// By crate, test program and name as they are: hidden, two names can look the same. They never leave the program.
    tests: BTreeMap<(Arc<str>, Arc<str>, String), Test>,
    /// The files that were read.
    seen: HashSet<String>,
    /// Those that could not be, with their size and time: one that is being written is read again.
    broken: HashMap<String, (u64, Option<SystemTime>)>,
}

#[derive(Serialize)]
pub struct Answer<'a> {
    /// Whether the project is protected: of others nobody writes down the tests. None when nobody can say it.
    protected: Option<bool>,
    runs: Vec<Run>,
    tests: Vec<TestInfo<'a>>,
}

#[derive(Serialize)]
struct TestInfo<'a> {
    #[serde(rename = "crate")]
    krate: &'a str,
    target: &'a str,
    name: &'a str,
    outcome: Outcome,
    message: Option<&'a str>,
    /// Of the latest run, as in [`Run`].
    agent: Option<&'a str>,
    who: &'a str,
    time: i64,
    runs: u32,
    reds: u32,
    /// The newest first: when, how it went, the label and the agent.
    last: Vec<(i64, Outcome, &'a str, Option<&'a str>)>,
}

impl Record {
    /// The sums hold what was seen until the program ended, and are missing when nothing was. Benchmarks are announced and in
    /// none of the sums: they are measured only with `--bench`, and there the exit code has to tell.
    fn is_complete(&self) -> Option<bool> {
        let total = self.total?;
        let sums = [self.passed, self.failed, self.ignored];
        let sum = sums
            .iter()
            .try_fold(0, |all: u64, n| Some(all.saturating_add((*n)?)));
        let is_bench = self.args.iter().any(|arg| arg == "--bench");
        let got_through = is_bench && matches!(self.exit, Some(0 | 101));
        Some(got_through || sum.is_some_and(|sum| sum >= total))
    }
}

impl Log {
    /// Reads the files that are new. One that `wave-factory` has removed since then still counts: it was a run.
    fn look(&mut self, red: &Redactor, folder: &Path) {
        let mut broken = HashMap::new();
        for e in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".json") || self.seen.contains(&name) {
                continue;
            }
            // No link is followed, and a folder or a pipe is no record.
            let Some(m) = e.metadata().ok().filter(fs::Metadata::is_file) else {
                continue;
            };
            let stamp = (m.len(), m.modified().ok());
            let is_new = self.broken.get(&name) != Some(&stamp);
            let good = is_new
                && m.len() <= FILE
                && fs::read(e.path()).is_ok_and(|text| self.add(red, &text));
            if good {
                self.seen.insert(name);
            } else {
                broken.insert(name, stamp);
            }
        }
        self.broken = broken;
    }

    /// Adds one record; false when it is none, or one of another format.
    pub fn add(&mut self, red: &Redactor, text: &[u8]) -> bool {
        let Ok(r) = serde_json::from_slice::<Record>(text) else {
            return false;
        };
        if r.format != FORMAT {
            return false;
        }
        let complete = r.is_complete();
        let who: Arc<str> = red.line(&r.agent, 80).into();
        let (own_krate, own_target): (Arc<str>, Arc<str>) =
            (r.krate.as_str().into(), r.target.as_str().into());
        let commit: Arc<str> = r.commit.as_str().into();
        let krate: Arc<str> = red.line(&r.krate, 100).into();
        let target: Arc<str> = red.line(&r.target, 100).into();
        for t in r.tests {
            let name = red.line(&t.name, NAME);
            let key = (own_krate.clone(), own_target.clone(), t.name);
            let test = self.tests.entry(key).or_insert_with(|| Test {
                krate: krate.clone(),
                target: target.clone(),
                name,
                message: None,
                commit: commit.clone(),
                dirty: r.dirty,
                runs: 0,
                reds: 0,
                last: Vec::new(),
            });
            test.runs += 1;
            test.reds += u32::from(t.outcome == Outcome::Failed);
            let at = test.last.partition_point(|(time, _, _)| *time > r.start);
            if at == 0 {
                let said = t.message.filter(|m| !m.trim().is_empty());
                test.message = said.map(|m| red.text(&red.short_path(long::cut(&m, MESSAGE).0)));
                (test.commit, test.dirty) = (commit.clone(), r.dirty);
            }
            test.last.insert(at, (r.start, t.outcome, who.clone()));
            test.last.truncate(LAST);
        }
        self.runs.push(Run {
            ran: Ran {
                krate: own_krate,
                target: own_target,
                commit,
                dirty: r.dirty,
                name: String::new(),
            },
            agent: None,
            who: who.to_string(),
            command: r.command,
            start: r.start,
            end: r.end,
            commit: Some(red.line(&r.commit, 40)).filter(|c| !c.is_empty()),
            dirty: r.dirty,
            krate: krate.to_string(),
            target: target.to_string(),
            exit: r.exit,
            passed: r.passed,
            failed: r.failed,
            ignored: r.ignored,
            total: r.total,
            complete,
            running: (r.running.iter().take(RUNNING))
                .map(|name| red.line(name, NAME))
                .collect(),
            names: r.names,
            whole: r.args.is_empty(),
        });
        true
    }

    /// The newest run of the test that the page knows by these names; without a name, of the test program. Hidden, two can
    /// look the same: then the one that ran last is meant.
    pub fn newest(&self, krate: &str, target: &str, name: &str) -> Option<Ran> {
        if name.is_empty() {
            let its = self.runs.iter();
            let its = its.filter(|r| r.krate == krate && r.target == target);
            return its.max_by_key(|r| r.start).map(|r| r.ran.clone());
        }
        let its = self.tests.iter();
        let its = its.filter(|(_, t)| (&*t.krate, &*t.target, &*t.name) == (krate, target, name));
        let newest = its.max_by_key(|(_, t)| t.last.first().map(|(time, _, _)| *time));
        newest.map(|((krate, target, name), t)| Ran {
            krate: krate.clone(),
            target: target.clone(),
            commit: t.commit.clone(),
            dirty: t.dirty,
            name: name.clone(),
        })
    }

    /// How many files could not be read.
    pub fn broken(&self) -> u32 {
        u32::try_from(self.broken.len()).unwrap_or(u32::MAX)
    }

    /// What the page gets: the runs in their order, and each test once.
    pub fn answer<'a>(&'a self, protected: Option<bool>, writers: &'a [Writer]) -> Answer<'a> {
        // Looked up once for each run: it has thousands of tests.
        let agents: HashMap<(i64, &str), &str> = (self.runs.iter())
            .filter_map(|r| {
                let writer = Writer::named(writers, &r.who, r.start / 1000)?;
                Some(((r.start, &*r.who), &*writer.id))
            })
            .collect();
        let agent = |time: i64, who: &'a str| agents.get(&(time, who)).copied();
        let mut runs = self.runs.clone();
        runs.sort_by_key(|r| r.start);
        for r in &mut runs {
            r.agent = agents.get(&(r.start, &*r.who)).map(|&id| id.into());
        }
        let tests = self.tests.values().filter_map(|t| {
            let (time, outcome, who) = t.last.first()?;
            Some(TestInfo {
                krate: &t.krate,
                target: &t.target,
                name: &t.name,
                outcome: *outcome,
                message: t.message.as_deref(),
                agent: agent(*time, who),
                who,
                time: *time,
                runs: t.runs,
                reds: t.reds,
                last: (t.last.iter())
                    .map(|(t, o, who)| (*t, *o, &**who, agent(*t, who)))
                    .collect(),
            })
        });
        Answer {
            protected,
            tests: tests.collect(),
            runs,
        }
    }
}

/// The logs of the waves that were asked for last, the newest at the end.
#[derive(Default)]
pub struct Logs(Vec<(String, Arc<Log>)>);

impl Logs {
    pub fn of(&mut self, red: &Redactor, results: &Path, wave: &str) -> Arc<Log> {
        let at = self.0.iter().position(|(w, _)| w == wave);
        let mut log = at.map_or_else(Arc::default, |at| self.0.remove(at).1);
        Arc::make_mut(&mut log).look(red, &results.join(wave).join("tests"));
        if self.0.len() >= WAVES {
            self.0.remove(0);
        }
        self.0.push((wave.into(), log.clone()));
        log
    }
}
