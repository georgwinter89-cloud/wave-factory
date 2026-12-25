//! Finds a project's workflow runs and the desk's sessions among Claude Code's transcripts.

use super::json::text;
use super::labels;
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Claude Code's folder: the one that was named, else `${CLAUDE_CONFIG_DIR:-~/.claude}`.
pub fn claude_dir(named: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(dir) = named {
        return match dir.is_dir() {
            true => Ok(dir.into()),
            false => Err(format!("--claude-dir: {} is no folder", dir.display())),
        };
    }
    let set = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty());
    match (set("CLAUDE_CONFIG_DIR"), set("HOME")) {
        (Some(dir), _) => Ok(dir.into()),
        (None, Some(home)) => Ok(Path::new(&home).join(".claude")),
        (None, None) => Err("HOME is not set: name Claude Code's folder with --claude-dir".into()),
    }
}

/// A folder with transcripts. The sessions of a parent folder may belong to other projects.
#[derive(Debug, Clone, PartialEq)]
pub struct Folder {
    pub path: PathBuf,
    pub own: bool,
}

/// One run: its transcript folder and, once it finished, its record.
#[derive(Debug, Clone, PartialEq)]
pub struct RunDir {
    pub id: String,
    pub dir: PathBuf,
    pub record: Option<PathBuf>,
    pub session_file: PathBuf,
    pub own: bool,
}

/// The name Claude Code gives a folder's transcripts: every character but ASCII letters and digits as a dash.
pub fn slug(path: &Path) -> String {
    let dashes = |c: char| {
        let n = if c.is_ascii_alphanumeric() {
            0
        } else {
            c.len_utf16()
        };
        std::iter::repeat_n('-', n).chain((n == 0).then_some(c))
    };
    path.to_string_lossy().chars().flat_map(dashes).collect()
}

/// Longer names are cut here and get a suffix.
const SLUG_MAX: usize = 200;

/// The transcript folders of the project's root and its parents, up to the parent of the main checkout.
pub fn folders(claude: &Path, root: &Path, checkout: &Path) -> Vec<Folder> {
    let projects = claude.join("projects");
    let last = checkout.parent().unwrap_or(checkout);
    let mut out = Vec::new();
    for dir in root.ancestors() {
        let (name, own) = (slug(dir), dir == root);
        if name.len() <= SLUG_MAX {
            out.push(Folder {
                path: projects.join(name),
                own,
            });
        } else {
            let cut = format!("{}-", &name[..SLUG_MAX]);
            let all = fs::read_dir(&projects).into_iter().flatten().flatten();
            let named = all.filter(|e| e.file_name().to_string_lossy().starts_with(&cut));
            out.extend(named.map(|e| Folder {
                path: e.path(),
                own,
            }));
        }
        if dir == last {
            break;
        }
    }
    out.retain(|f| f.path.is_dir());
    // A long name is cut, and then the project and its parent can have the same one: the project comes first.
    let mut seen = HashSet::new();
    out.retain(|f| seen.insert(f.path.clone()));
    out
}

pub fn run_dirs(folders: &[Folder]) -> Vec<RunDir> {
    let mut out = Vec::new();
    for f in folders {
        for s in fs::read_dir(&f.path).into_iter().flatten().flatten() {
            let session = s.file_name().to_string_lossy().into_owned();
            for (id, dir) in runs_of(&s.path()) {
                let record = s.path().join("workflows").join(format!("{id}.json"));
                out.push(RunDir {
                    id,
                    dir,
                    record: record.exists().then_some(record),
                    session_file: f.path.join(format!("{session}.jsonl")),
                    own: f.own,
                });
            }
        }
    }
    out
}

/// The runs in a session's folder, by id.
fn runs_of(session: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    let all = fs::read_dir(session.join("subagents/workflows"));
    let all = all.into_iter().flatten().flatten();
    all.map(|r| (r.file_name().to_string_lossy().into_owned(), r.path()))
        .filter(|(id, dir)| valid_run(id) && dir.is_dir())
}

/// An agent of a workflow, as Claude Code notes it before the agent's first tool call.
#[derive(Debug, Clone, PartialEq)]
pub struct Started {
    pub run: String,
    pub label: String,
    /// When that was written, in unix milliseconds.
    pub at: i64,
}

/// The agent with this id in one of the workflows of a session, which is named by its transcript.
pub fn started(session_file: &Path, agent: &str) -> Option<Started> {
    if !valid_agent(agent) || session_file.extension()? != "jsonl" {
        return None;
    }
    runs_of(&session_file.with_extension("")).find_map(|(run, dir)| {
        Some(Started {
            run,
            label: label_in(&dir, agent)?,
            at: mtime_ms(&own_file(&dir, agent)),
        })
    })
}

fn own_file(run: &Path, agent: &str) -> PathBuf {
    run.join(format!("agent-{agent}.meta.json"))
}

/// The label in the agent's own file, empty when it has none; None without such a file.
fn label_in(run: &Path, agent: &str) -> Option<String> {
    /// Claude Code writes some hundred bytes.
    const MOST: u64 = 1 << 20;
    let mut meta = Vec::new();
    let file = fs::File::open(own_file(run, agent)).ok()?;
    file.take(MOST).read_to_end(&mut meta).ok()?;
    let meta: Value = serde_json::from_slice(&meta).ok()?;
    Some(text(&meta, "description").into())
}

/// Run ids and agent ids go into paths: only the shapes Claude Code writes are accepted.
pub fn valid_run(id: &str) -> bool {
    id.len() < 40
        && id
            .strip_prefix("wf_")
            .is_some_and(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
}

pub fn valid_agent(id: &str) -> bool {
    !id.is_empty() && id.len() < 40 && id.chars().all(|c| c.is_ascii_alphanumeric())
}

pub fn mtime_ms(p: &Path) -> i64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64)
}

/// The newest change inside a run folder; while it is empty, its own: a run that has just begun is no old one.
pub fn last_change(dir: &Path) -> i64 {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| mtime_ms(&e.path()))
        .max()
        .unwrap_or_else(|| mtime_ms(dir))
}

/// The newest session of a folder: the live desk while no wave runs.
pub fn newest_session(folder: &Path) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .max_by_key(|p| mtime_ms(p))
}

/// A run's journal, empty when it has none yet. A start that does not name its agent's label gets the one that stands in
/// the agent's own file.
pub fn journal(run: &Path) -> io::Result<String> {
    let bytes = match fs::read(run.join("journal.jsonl")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        read => read?,
    };
    let labelled = |line: &str| {
        // The answers are long, and nothing is looked for in them.
        let start = Some(line).filter(|l| l.contains("\"started\""))?;
        let mut v: Value = serde_json::from_str(start).ok()?;
        let id = text(&v, "agentId");
        if text(&v, "type") != "started" || !text(&v, "label").is_empty() || !valid_agent(id) {
            return None;
        }
        v["label"] = label_in(run, id)?.into();
        Some(v.to_string())
    };
    let lines = String::from_utf8_lossy(&bytes);
    let lines = lines
        .lines()
        .map(|l| labelled(l).unwrap_or_else(|| l.into()) + "\n");
    Ok(lines.collect())
}

/// Whether a run is a wave of Wave Factory. Arguments of a wave say so, with one label of the workflow's beside them;
/// others are passed over, because the format is no promise. Without such arguments every label it started an agent with
/// has to be one of the workflow's, and it has started a builder or, so far, scouts.
pub fn is_wave(journal: &str, args: Option<&Value>) -> bool {
    let started: Vec<_> = entries(journal)
        .filter(|v| text(v, "type") == "started")
        .map(|v| labels::parse(text(&v, "label")))
        .collect();
    let role = |l: &Option<labels::Label>, r: &str| l.as_ref().is_some_and(|l| l.role == r);
    let says_so = |a: &Value| {
        !text(a, "wave").is_empty()
            && a.get("lanes").is_some_and(Value::is_array)
            && a.pointer("/project/root").is_some_and(Value::is_string)
    };
    if args.is_some_and(says_so) {
        return started.iter().any(Option::is_some);
    }
    !started.is_empty()
        && started.iter().all(Option::is_some)
        && (started.iter().any(|l| role(l, "build")) || started.iter().all(|l| role(l, "scout")))
}

/// The wave's name as the branch check's label tells it.
pub fn labelled_wave(journal: &str) -> Option<String> {
    entries(journal).find_map(|v| {
        let label = labels::parse(text(&v, "label"))?;
        label.branch.strip_prefix("int/").map(String::from)
    })
}

/// The lines of a journal that can be read.
pub fn entries(journal: &str) -> impl Iterator<Item = Value> {
    journal.lines().filter_map(|l| serde_json::from_str(l).ok())
}
