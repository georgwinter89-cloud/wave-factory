//! What the classifiers know about the project: its own commands by the place they belong to, and what to hide.

use crate::bash::simple_commands;
use crate::project::{Project, Step};
use crate::redact::Redactor;
use std::path::{Path, PathBuf};
use wave_factory::config::Program;

/// Where a command of the config belongs on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Precheck,
    GateA,
    GateB,
}

struct Known {
    words: Vec<String>,
    name: String,
    place: Place,
}

#[derive(Default)]
pub struct Rules {
    pub red: Redactor,
    known: Vec<Known>,
    /// The programs that the config names, in its order.
    pub programs: Vec<Program>,
    /// Folders in which the project makes programs itself, and those for passing files.
    own: Vec<PathBuf>,
}

impl Rules {
    pub fn new(p: &Project, red: Redactor) -> Self {
        let mut known = Vec::new();
        for (steps, place) in [
            (&p.prechecks, Place::Precheck),
            (&p.gate_a, Place::GateA),
            (&p.gate_b, Place::GateB),
        ] {
            known.extend(steps.iter().filter_map(|s| known_step(s, place)));
        }
        let programs = p.programs.iter().map(|p| Program {
            name: p.name.clone(),
            note: p.note.clone(),
            command: p.command.clone(),
        });
        let mut own = [&p.root, &p.checkout, &p.state, &p.worktrees]
            .map(Clone::clone)
            .to_vec();
        own.extend(["/tmp", "/var/tmp", "/dev/shm"].map(PathBuf::from));
        own.push(std::env::temp_dir());
        Rules {
            programs: programs.collect(),
            red,
            known,
            own,
        }
    }

    /// Whether a file is one of the project's own: in one of its folders, in a temporary one, or in a `target/`.
    pub fn is_own(&self, file: &Path) -> bool {
        self.own.iter().any(|folder| file.starts_with(folder))
            || file.components().any(|part| part.as_os_str() == "target")
    }

    /// The configured step a simple command is. A quick check may have more words behind it; a gate step must be
    /// exactly the configured command, since an agent's targeted test often begins with the same words.
    pub fn step(&self, words: &[String]) -> Option<(&str, Place)> {
        self.known
            .iter()
            .find(|k| match k.place {
                Place::Precheck => words.starts_with(&k.words),
                Place::GateA | Place::GateB => words == k.words,
            })
            .map(|k| (k.name.as_str(), k.place))
    }
}

fn known_step(s: &Step, place: Place) -> Option<Known> {
    let words = simple_commands(&s.run).into_iter().next()?.words;
    let name = if s.name.is_empty() {
        s.run.clone()
    } else {
        s.name.clone()
    };
    Some(Known { words, name, place })
}
