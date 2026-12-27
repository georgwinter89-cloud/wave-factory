//! The record of a wave's messages, `results/<wave>/talk.jsonl`, and beside it, in `talk/`, who has read what. The record is
//! only ever appended to, under a lock of the kernel, so that two writers at once give two lines with two numbers. A reader
//! takes no lock: a line that is not whole yet is one that cannot be read, and the next look finds it.

use super::{allow, text};
use crate::clock;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files;
use crate::transcripts::labels;
use crate::wavefile::check::lane_id;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

/// The desk, as a sender and as a receiver.
pub const DESK: &str = "desk";
/// The receiver of what goes to every lane and the desk.
pub const ALL: &str = "all";

/// So many characters has a text at most.
pub const MOST_TEXT: usize = 2000;
/// So many messages has a wave at most.
pub const MOST: usize = 500;
/// More than that many of the longest messages.
pub const MOST_BYTES: u64 = 16 << 20;
/// No message of ours gets near this number; a line with a greater one would leave none for the next.
const MOST_NUMBER: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Ask,
    Answer,
    Tell,
    /// The desk lets a lane edit files.
    Allow,
}

/// A line of the record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub n: u64,
    /// Unix milliseconds.
    pub at: u64,
    pub kind: Kind,
    /// An agent's label, or `desk`.
    pub from: String,
    /// A lane's id, `desk`, or `all` for what is told to everybody.
    pub to: String,
    /// The question that an answer or a leave belongs to.
    pub re: Option<u64>,
    /// Empty only at a leave without a reason.
    pub text: String,
    /// What a leave lets the lane edit; no other kind has any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

impl Message {
    /// The message in a line of the record. Nothing for what no writer would have put behind the message with the number `last`.
    pub fn read(line: &[u8], last: u64) -> Option<Message> {
        let m: Message = serde_json::from_slice(line).ok()?;
        (m.n > last && m.n <= MOST_NUMBER && m.is_sound()).then_some(m)
    }

    /// The lane that sent it, or `desk`.
    pub fn sender(&self) -> String {
        labels::parse(&self.from).map_or_else(|| DESK.into(), |label| label.id)
    }

    pub fn is_to_all(&self) -> bool {
        self.to == ALL
    }

    /// Whether the lane, or the desk, shall read it. Not what the lane itself has sent.
    pub fn is_for(&self, lane: &str) -> bool {
        (self.to == lane || self.is_to_all()) && self.sender() != lane
    }

    fn is_sound(&self) -> bool {
        if self.kind == Kind::Allow {
            return self.from == DESK
                && lane_id(&self.to).is_ok()
                && self.to != labels::INTEGRATOR
                && allow::are_sound(&self.files)
                && (self.text.is_empty() || text::check(&self.text).is_ok());
        }
        let from_writer = || labels::parse(&self.from).is_some_and(|l| labels::is_writer(l.role));
        (self.from == DESK || from_writer())
            && (self.to == DESK
                || lane_id(&self.to).is_ok()
                || (self.is_to_all() && self.kind == Kind::Tell))
            && self.re.is_some() == (self.kind == Kind::Answer)
            && text::check(&self.text).is_ok()
            && self.files.is_empty()
    }
}

/// What the record says at one moment.
#[derive(Debug, Default)]
pub struct Record {
    pub messages: Vec<Message>,
    /// The numbers of the lines that cannot be read.
    pub broken: Vec<usize>,
    lines: usize,
    /// The highest number.
    last: u64,
    /// Whether the last line has its line end.
    is_whole: bool,
    /// Whether the file goes on where nobody reads any more.
    is_cut: bool,
}

impl Record {
    fn parse(bytes: &[u8]) -> Record {
        let mut record = Record {
            is_whole: bytes.is_empty() || bytes.ends_with(b"\n"),
            is_cut: bytes.len() as u64 > MOST_BYTES,
            ..Record::default()
        };
        for line in lines(bytes) {
            record.lines += 1;
            match Message::read(line, record.last) {
                Some(m) => {
                    record.last = m.n;
                    record.messages.push(m);
                }
                None => record.broken.push(record.lines),
            }
        }
        record
    }

    /// The question with this number.
    pub fn question(&self, n: u64) -> Option<&Message> {
        let mut all = self.messages.iter();
        all.find(|m| m.n == n && m.kind == Kind::Ask)
    }

    /// The question with this number, which somebody has named.
    pub fn asked(&self, n: u64) -> Res<&Message> {
        self.question(n).ok_or_else(|| {
            let is_there = self.messages.iter().any(|m| m.n == n);
            let why = if is_there {
                "is no question"
            } else {
                "is not there"
            };
            broken(format!(
                "message {n} {why}: `wave-factory talk show --open` has the questions without an answer"
            ))
        })
    }

    pub fn answers(&self, n: u64) -> impl Iterator<Item = &Message> {
        self.messages.iter().filter(move |m| m.re == Some(n))
    }

    pub fn is_open(&self, m: &Message) -> bool {
        m.kind == Kind::Ask && self.answers(m.n).next().is_none()
    }
}

/// The lines of a text whose last one may lack its end.
fn lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    let whole = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let any = !bytes.is_empty();
    whole.split(|b| *b == b'\n').filter(move |_| any)
}

/// What a sender writes; the number and the time come with the line.
pub struct Draft<'a> {
    pub kind: Kind,
    pub from: &'a str,
    pub to: &'a str,
    pub re: Option<u64>,
    pub text: &'a str,
    pub files: &'a [String],
}

/// That somebody has got a message without the hook: from a command that waited for it.
#[derive(Serialize, Deserialize)]
struct Mark {
    by: String,
    n: u64,
    at: u64,
}

/// The messages of one wave on the disk.
#[derive(Debug, Clone)]
pub struct Exchange {
    record: PathBuf,
    /// What was delivered to whom.
    folder: PathBuf,
}

impl Exchange {
    /// `results` is the folder of all waves' results.
    pub fn of(results: &Path, wave: &str) -> Exchange {
        let wave = results.join(wave);
        Exchange {
            record: wave.join("talk.jsonl"),
            folder: wave.join("talk"),
        }
    }

    pub fn path(&self) -> &Path {
        &self.record
    }

    /// How long the record is; 0 when nobody has said anything yet.
    pub fn size(&self) -> Res<u64> {
        match self.record.metadata() {
            Ok(meta) => Ok(meta.len()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(0),
            Err(e) => Err(e).or_broken(|| format!("cannot read {}", self.record.display())),
        }
    }

    pub fn read(&self) -> Res<Record> {
        Ok(Record::parse(&bytes(&self.record)?))
    }

    /// Appends a message and gives its number.
    pub fn append(&self, draft: &Draft) -> Res<u64> {
        self.append_if(draft, |_| Ok(()))
    }

    /// The same, unless `check` finds something against it in the record, to which nobody else can write meanwhile.
    pub fn append_if(&self, draft: &Draft, check: impl FnOnce(&Record) -> Res<()>) -> Res<u64> {
        let doing = || format!("cannot write {}", self.record.display());
        let mut file = appended(&self.record).or_broken(doing)?;
        // Held for as long as it takes to read the record and to write a line.
        file.lock().or_broken(doing)?;
        let mut before = Vec::new();
        let read = (&file).take(MOST_BYTES + 1).read_to_end(&mut before);
        read.or_broken(doing)?;
        let record = Record::parse(&before);
        if record.lines >= MOST || record.is_cut {
            return Err(refused(format!(
                "this wave has {MOST} messages, and there is no room for more: put it into your report"
            )));
        }
        check(&record)?;
        // A line that cannot be read had a number, too: none is given twice.
        let n = record.last.max(record.lines as u64) + 1;
        let message = Message {
            n,
            at: clock::now_ms(),
            kind: draft.kind,
            from: draft.from.into(),
            to: draft.to.into(),
            re: draft.re,
            text: draft.text.into(),
            files: draft.files.to_vec(),
        };
        // A writer that was killed may have left half a line.
        let end = if record.is_whole { "" } else { "\n" };
        let line = serde_json::to_string(&message).expect("plain data");
        let written = file.write_all(format!("{end}{line}\n").as_bytes());
        written.or_broken(doing)?;
        Ok(n)
    }

    /// Notes that these messages were printed to `by`, a label or `desk`.
    pub fn mark(&self, by: &str, numbers: impl IntoIterator<Item = u64>) -> Res<()> {
        let at = clock::now_ms();
        let line = |n| {
            let mark = Mark {
                by: by.into(),
                n,
                at,
            };
            serde_json::to_string(&mark).expect("plain data") + "\n"
        };
        let lines: String = numbers.into_iter().map(line).collect();
        let path = self.marks();
        files::make_folder(&self.folder)?;
        appended(&path)
            .and_then(|mut file| file.write_all(lines.as_bytes()))
            .or_broken(|| format!("cannot write {}", path.display()))
    }

    /// The messages that were printed to `by` since then (unix milliseconds).
    pub fn marked(&self, by: &str, since: u64) -> Res<BTreeSet<u64>> {
        let bytes = bytes(&self.marks())?;
        // A mark that cannot be read costs no more than a message that comes twice.
        let marks = lines(&bytes).filter_map(|line| serde_json::from_slice::<Mark>(line).ok());
        let its = marks.filter(|mark| mark.by == by && mark.at >= since);
        Ok(its.map(|mark| mark.n).collect())
    }

    fn marks(&self) -> PathBuf {
        self.folder.join("read.jsonl")
    }

    /// Where it stands what the hook has delivered to an agent.
    pub fn of_agent(&self, id: &str) -> Res<PathBuf> {
        files::make_folder(&self.folder)?;
        Ok(self.folder.join(format!("agent-{id}.json")))
    }
}

fn appended(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).append(true).create(true).open(path)
}

/// A file as far as anybody reads it, and one byte more when it is longer; empty when it is not there.
fn bytes(path: &Path) -> Res<Vec<u8>> {
    let doing = || format!("cannot read {}", path.display());
    let file = match File::open(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        file => file.or_broken(doing)?,
    };
    let mut bytes = Vec::new();
    let read = file.take(MOST_BYTES + 1).read_to_end(&mut bytes);
    read.or_broken(doing)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests;
