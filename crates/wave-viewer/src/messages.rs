//! What the lanes and the desk of a wave wrote to each other: `results/<wave>/talk.jsonl`, to which `wave-factory talk`
//! appends one line for each message while the wave runs.

mod files;

pub use files::{LaneFiles, lane_files};

use crate::changes::shown;
use crate::labels;
use crate::model::{Dir, Event};
use crate::redact::Redactor;
use crate::say::{Key, Say};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

/// The writer stops at these numbers, too. What lies behind them is not read, and the page says so.
const BYTES: u64 = 16 << 20;
const MESSAGES: usize = 500;
const TEXT: usize = 2000;
const HIGHEST: u64 = 1_000_000;
/// The most files of one leave.
const PATHS: usize = 500;
/// The end of the year 9999 (ms): a page cannot show every number as a time.
const LATEST: i64 = 253_402_300_799_999;

/// The desk as a sender and a receiver, and the receiver of what goes to everybody.
const DESK: &str = "desk";
const ALL: &str = "all";

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Ask,
    Answer,
    Tell,
    /// The desk lets a lane edit files that the plan did not give it.
    Allow,
}

#[derive(Deserialize)]
struct Line {
    n: u64,
    at: i64,
    kind: Kind,
    from: String,
    to: String,
    re: Option<u64>,
    text: String,
    #[serde(default)]
    files: Vec<String>,
}

/// A message as the page gets it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Message {
    pub n: u64,
    /// Milliseconds since the epoch.
    pub at: i64,
    pub kind: Kind,
    /// An agent's label, or `desk`.
    pub from: String,
    /// The sender's lane, the integrator's id, or `desk`.
    pub lane: String,
    /// A lane's id, the integrator's, `desk` or `all`.
    pub to: String,
    /// The question that this answers.
    pub re: Option<u64>,
    pub text: String,
    /// What a leave is for.
    pub files: Vec<String>,
    /// The same as git names them. They never leave the program.
    #[serde(skip)]
    paths: Vec<PathBuf>,
}

/// The messages of a wave, in their order.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Talk {
    /// They reach the page as events, each at its time.
    #[serde(skip)]
    pub messages: Vec<Message>,
    /// How many lines cannot be read, or are of a kind that this program does not know.
    pub skipped: u32,
    /// There are more messages than are read.
    pub more: bool,
    /// There is a record, and it cannot be read.
    pub unreadable: bool,
    /// Nobody has written a message yet.
    pub missing: bool,
}

impl Line {
    /// The sender's lane, or `desk`; nothing for a line that `wave-factory` would not have written.
    fn sender(&self) -> Option<String> {
        let lane = if self.from == DESK {
            DESK.into()
        } else {
            Some(labels::parse(&self.from)?.id).filter(|id| !id.is_empty())?
        };
        let is_lane = |id: &str| labels::parse(&format!("build {id}")).is_some_and(|l| l.id == id);
        let to_one = self.to == DESK || is_lane(&self.to);
        let is_whole = match self.kind {
            Kind::Ask => to_one && self.re.is_none() && !self.text.is_empty(),
            Kind::Answer => to_one && self.re.is_some() && !self.text.is_empty(),
            Kind::Tell => (to_one || self.to == ALL) && self.re.is_none() && !self.text.is_empty(),
            Kind::Allow => {
                lane == DESK
                    && is_lane(&self.to)
                    && self.to != labels::INTEGRATOR
                    && (1..=PATHS).contains(&self.files.len())
                    && self.files.iter().all(|f| is_plain(Path::new(f)))
            }
        };
        let is_sound = is_whole
            && (self.kind == Kind::Allow || self.files.is_empty())
            && (1..=HIGHEST).contains(&self.n)
            && (0..=LATEST).contains(&self.at)
            && self.text.chars().count() <= TEXT;
        is_sound.then_some(lane)
    }
}

/// Whether a path leads from a folder on into it, and nowhere else.
fn is_plain(path: &Path) -> bool {
    path.components().next().is_some()
        && path.components().all(|c| matches!(c, Component::Normal(_)))
}

impl Talk {
    /// `inside` is the project's folder in the checkout, as [`crate::changes::inside`] gives it.
    pub fn parse(red: &Redactor, inside: &str, bytes: &[u8]) -> Talk {
        let mut talk = Talk {
            more: bytes.len() as u64 > BYTES,
            ..Talk::default()
        };
        let mut last = 0;
        for line in bytes.split_inclusive(|b| *b == b'\n') {
            if line.trim_ascii().is_empty() {
                continue;
            }
            let read = serde_json::from_slice::<Line>(line).ok();
            let sound = read.and_then(|l| l.sender().map(|lane| (l, lane)));
            let Some((l, lane)) = sound.filter(|(l, _)| l.n > last) else {
                // The writer may not be done with the last one; the next look finds it whole.
                talk.skipped += u32::from(line.ends_with(b"\n"));
                continue;
            };
            if talk.messages.len() >= MESSAGES {
                talk.more = true;
                break;
            }
            last = l.n;
            talk.messages.push(Message {
                n: l.n,
                at: l.at,
                kind: l.kind,
                from: red.line(&l.from, 80),
                lane,
                to: l.to,
                re: l.re,
                text: red.text(&red.short_path(&l.text)),
                files: l.files.iter().map(|f| shown(red, inside, f)).collect(),
                paths: l.files.into_iter().map(PathBuf::from).collect(),
            });
        }
        talk
    }

    /// Each message as an event, from `since` on (ms): what was written before is there from the beginning.
    pub fn events(&self, since: i64) -> Vec<Event> {
        let event = |m: &Message| {
            let say = Say::new(Key::Factory).with("sub", "talk");
            let kind = crate::model::Kind::Msg;
            let mut e = Event::new(m.at.max(since), "talk", kind, Dir::Out, "talk", say);
            e.call = format!("talk/{}", m.n);
            e.size = m.text.len() as u64;
            e.msg = Some(Box::new(m.clone()));
            e
        };
        self.messages.iter().map(event).collect()
    }

    /// What is missing of the record, for the count that the board tells of. A record that cannot be read at all counts as one.
    pub fn broken(&self) -> u32 {
        self.skipped + u32::from(self.unreadable)
    }

    pub fn of(red: &Redactor, inside: &str, results: &Path, wave: &str) -> Talk {
        match load(&place(results, wave)) {
            Ok(Some(bytes)) => Talk::parse(red, inside, &bytes),
            Ok(None) => Talk {
                missing: true,
                ..Talk::default()
            },
            Err(_) => Talk {
                unreadable: true,
                ..Talk::default()
            },
        }
    }
}

fn place(results: &Path, wave: &str) -> PathBuf {
    results.join(wave).join("talk.jsonl")
}

/// The size and the time of the record: another one means that something was written. Nothing where there is no record.
pub type Stamp = Option<(u64, Option<SystemTime>)>;

pub fn stamp(results: &Path, wave: &str) -> Stamp {
    let m = fs::symlink_metadata(place(results, wave)).ok()?;
    Some((m.len(), m.modified().ok()))
}

/// The bytes that count and one more when there are others behind them; nothing where nobody has written a message.
fn load(path: &Path) -> io::Result<Option<Vec<u8>>> {
    // No link is followed, and a folder or a pipe is no record.
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err(io::Error::other("no file")),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(BYTES + 1).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}
