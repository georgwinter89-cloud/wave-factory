//! What the lanes and the desk of a wave wrote to each other: `results/<wave>/talk.jsonl`, to which `wave-factory talk`
//! appends one line for each message while the wave runs.

mod files;

pub use files::{LaneFiles, lane_files};
pub use wave_factory::record::Kind;

use crate::changes::shown;
use crate::model::{Dir, Event};
use crate::redact::Redactor;
use crate::say::{Key, Say};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use wave_factory::record::{self, MOST, MOST_BYTES};

/// The end of the year 9999 (ms): a page cannot show every number as a time.
const LATEST: i64 = 253_402_300_799_999;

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

impl Talk {
    /// `inside` is the project's folder in the checkout, as [`crate::changes::inside`] gives it.
    pub fn parse(red: &Redactor, inside: &str, bytes: &[u8]) -> Talk {
        let mut talk = Talk {
            more: bytes.len() as u64 > MOST_BYTES,
            ..Talk::default()
        };
        let mut last = 0;
        for line in bytes.split_inclusive(|b| *b == b'\n') {
            if line.trim_ascii().is_empty() {
                continue;
            }
            // What `wave-factory` reads as a message is one here, too, so that the page shows no leave that opens nothing.
            let read = record::Message::read(line, last);
            let time = |m: &record::Message| i64::try_from(m.at).ok().filter(|at| *at <= LATEST);
            let Some((m, at)) = read.and_then(|m| time(&m).map(|at| (m, at))) else {
                // The writer may not be done with the last one; the next look finds it whole.
                talk.skipped += u32::from(line.ends_with(b"\n"));
                continue;
            };
            if talk.messages.len() >= MOST {
                talk.more = true;
                break;
            }
            last = m.n;
            talk.messages.push(Message {
                n: m.n,
                at,
                kind: m.kind,
                from: red.line(&m.from, 80),
                lane: m.sender(),
                to: m.to,
                re: m.re,
                text: red.text(&red.short_path(&m.text)),
                files: m.files.iter().map(|f| shown(red, inside, f)).collect(),
                paths: m.files.into_iter().map(PathBuf::from).collect(),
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
    File::open(path)?
        .take(MOST_BYTES + 1)
        .read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}
