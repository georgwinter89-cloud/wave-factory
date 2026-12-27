//! The switches: what the project's notes say, entry by entry, and the owner's clicks on them. The notes are the
//! specification, the open points, the build rules and the file of the wave that has not started. `wave_factory` reads and
//! changes their texts; here is which entry is meant, what differs from the last commit, and what may be written at all.

mod answer;
mod apply;
mod bins;
mod changes;
pub mod disk;
mod kept;
mod save;
mod taken;
mod wave;

pub use answer::Answer;
pub use save::save;

use crate::computer::Computer;
use crate::project::Project;
use crate::redact::Redactor;
use serde::{Deserialize, Serialize};
use std::hash::Hash;
use taken::Which;
use wave_factory::config::{Config, Size};
use wave_factory::wavefile::{Look, WaveFile};

/// The most characters of a sentence for the page.
const LINE: usize = 300;

/// A file that holds notes. No word of the page ever makes one: the name of a wave's file comes from its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    Spec,
    Open,
    Rules,
    /// By the file's name without `.json`.
    Wave(String),
}

/// The folder of the wave files, from the project's folder on.
pub const WAVES: &str = "factory/waves/";

impl Note {
    /// From the project's folder on.
    pub fn path(&self) -> String {
        match self {
            Note::Spec => "factory/SPEC.md".into(),
            Note::Open => "factory/OPEN.md".into(),
            Note::Rules => "factory/BUILD-RULES.md".into(),
            Note::Wave(name) => format!("{WAVES}{name}.json"),
        }
    }
}

/// How far a wave has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// It has no branch and no gate, and is not merged.
    New,
    Begun,
    Merged,
}

/// Why a note was not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unwritten {
    /// It no longer says what was read.
    Changed,
    /// A sentence for the owner.
    Failed(String),
}

/// What `wave-factory plan` finds in the file of a wave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Looked {
    /// The file's, or the project's own.
    pub size: Size,
    /// The project's own, which holds where the file names none.
    pub own: Size,
    /// How many lenses of its own the project has.
    pub lenses: usize,
    /// The open points that lanes which are in would build.
    pub blocked_by: Vec<String>,
    pub problems: Vec<String>,
}

impl Looked {
    pub fn of(config: &Config, look: Look) -> Looked {
        Looked {
            size: look.size,
            own: config.wave.size,
            lenses: config.lens.len(),
            blocked_by: look.open.into_iter().map(|open| open.id).collect(),
            problems: look.problems,
        }
    }
}

/// Everything the switches are about.
pub struct Desk<'a> {
    pub computer: &'a dyn Computer,
    pub red: &'a Redactor,
}

/// The notes' texts at one moment. None for a file that is not there.
#[derive(Default)]
struct Texts {
    spec: Option<String>,
    open: Option<String>,
    rules: Option<String>,
    /// The file of the wave that has not started, by its name.
    wave: Option<(String, String)>,
}

type Begun = (String, Result<WaveFile, String>);

/// The texts as they are now, and what could not be read, as `<file>: <what>`.
struct Now {
    texts: Texts,
    /// The waves that run or wait for their merge, the newest first: the names of their files, and what those say. None when
    /// nobody can tell which these are.
    begun: Option<Vec<Begun>>,
    /// The notes that are there and cannot be read, each with its line in `wrong`.
    unread: Vec<(Note, String)>,
    wrong: Vec<String>,
}

/// One click, as the page sends it and as a way back is told to the page. A text of the owner is null where there is none.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "do", rename_all = "lowercase", deny_unknown_fields)]
pub enum Change {
    Spec {
        mark: String,
        fixed: bool,
        answer: Option<String>,
    },
    Point {
        mark: String,
        to: Later,
    },
    Answer {
        mark: String,
        text: Option<String>,
    },
    Try {
        mark: String,
        state: State,
        says: Option<String>,
    },
    Rule {
        mark: String,
        holds: bool,
    },
    Lane {
        wave: String,
        mark: String,
        id: String,
        #[serde(rename = "in")]
        is_in: bool,
    },
    Size {
        wave: String,
        mark: String,
        /// Null takes it out of the file, and the project's own holds.
        size: Option<Size>,
    },
    /// Takes a point out.
    Take {
        file: Which,
        mark: String,
        /// Whether the owner knows that what is not committed of it cannot come back.
        lose: bool,
        /// Of a built point, and only of such a one: whether the program shall lose it as well.
        program: Option<bool>,
    },
    /// Brings one back as the last commit has it.
    Back {
        file: Which,
        /// Of the entry in the last commit.
        mark: String,
    },
}

/// The groups between which a point can be moved.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Later {
    Next,
    Later,
}

/// What the owner saw when trying something.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    New,
    Works,
    Fails,
}

/// What an entry is known by: it stays the same while the entry does, whatever changes around it.
fn mark(entry: impl Hash) -> String {
    crate::settings::mark(entry)
}

impl Texts {
    /// The notes as the last commit has them; nothing where git cannot say it.
    fn committed(c: &dyn Computer, now: &Texts) -> Texts {
        let of = |note: Note, now: &Option<String>| now.as_ref().and_then(|_| c.committed(&note));
        let wave = now.wave.as_ref();
        Texts {
            spec: of(Note::Spec, &now.spec),
            open: of(Note::Open, &now.open),
            rules: of(Note::Rules, &now.rules),
            wave: wave.and_then(|(name, _)| {
                let text = c.committed(&Note::Wave(name.clone()))?;
                Some((name.clone(), text))
            }),
        }
    }

    /// The files that are there.
    fn notes(&self) -> Vec<Note> {
        let there = [
            self.spec.as_ref().map(|_| Note::Spec),
            self.open.as_ref().map(|_| Note::Open),
            self.rules.as_ref().map(|_| Note::Rules),
            self.wave.as_ref().map(|(name, _)| Note::Wave(name.clone())),
        ];
        there.into_iter().flatten().collect()
    }
}

impl Now {
    fn read(c: &dyn Computer) -> Now {
        let mut unread = Vec::new();
        let mut text = |note: Note| match c.note(&note) {
            Ok(text) => text,
            Err(e) => {
                let line = format!("{}: {e}", note.path());
                unread.push((note, line));
                None
            }
        };
        let mut texts = Texts {
            spec: text(Note::Spec),
            open: text(Note::Open),
            rules: text(Note::Rules),
            wave: None,
        };
        // Whether a wave has started has to be known for sure: the file of one that runs is not changed.
        let waves = c.waves();
        let all = |stage: Stage| {
            let all = waves.iter().flatten().filter(move |(_, s)| *s == stage);
            all.map(|(name, _)| name.clone())
        };
        if let Some(name) = all(Stage::New).next() {
            texts.wave = text(Note::Wave(name.clone())).map(|text| (name, text));
        }
        let read = |name: String| {
            let wave = wave::begun(c, &name);
            (name, wave)
        };
        let begun: Option<Vec<Begun>> =
            waves.is_ok().then(|| all(Stage::Begun).map(read).collect());
        let mut wrong: Vec<String> = unread.iter().map(|(_, line)| line.clone()).collect();
        let of_waves = begun.iter().flatten().filter_map(|(_, w)| w.as_ref().err());
        wrong.extend(of_waves.cloned());
        wrong.extend(waves.err().map(|e| format!("{WAVES}: {e}")));
        Now {
            texts,
            begun,
            unread,
            wrong,
        }
    }

    /// Why a note is not among the texts although it is there.
    fn unread(&self, note: &Note) -> Option<&String> {
        let mut its = self.unread.iter().filter(|(other, _)| other == note);
        its.next().map(|(_, line)| line)
    }
}

impl Desk<'_> {
    /// Why nothing can be changed here, as a word of the page.
    fn why_not(&self, now: &Now) -> Option<&'static str> {
        let c = self.computer;
        if c.is_an_agents() {
            Some("settings.agent")
        } else if !now.texts.notes().iter().all(|note| c.can_write_note(note)) {
            Some("settings.file")
        } else {
            None
        }
    }
}

/// Which files of a project the switches are about.
#[derive(Clone, Debug)]
pub struct Places {
    /// The project's folder in the main checkout.
    pub root: std::path::PathBuf,
    /// The main checkout itself.
    pub checkout: std::path::PathBuf,
    /// The project's folder of locks and records.
    pub state: std::path::PathBuf,
    /// `root` inside of `checkout`, with a slash behind it, or empty.
    pub inside: String,
}

impl Places {
    pub fn of(p: &Project) -> Places {
        Places {
            root: p.root.clone(),
            checkout: p.checkout.clone(),
            state: p.state.clone(),
            inside: crate::changes::inside(p),
        }
    }
}
