//! The project as its wave-factory.toml says it now. The file is looked at again and again, and a change of it holds at once:
//! for the next answer, for the live board and for every page that is open.

use crate::ctx::Ctx;
use crate::project::Project;
use crate::say::{Arg, Key, Say};
use regex_lite::Regex;
use serde::Serialize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use wave_factory::config::FILE;

/// What the page asks for first.
#[derive(Serialize)]
pub struct Info {
    pub demo: bool,
    /// The language named on the command line, or empty.
    pub lang: String,
    pub project: String,
    pub devices: Vec<Named>,
    pub programs: Vec<Named>,
    pub gate_b: bool,
    pub release: bool,
    pub notes: Vec<Say>,
}

/// A device or a program of the config.
#[derive(Serialize)]
pub struct Named {
    pub name: String,
    pub note: String,
}

/// So many looks of the watch in a row must find the same before it counts: an editor may be halfway through the file.
const SURE: u8 = 2;

pub struct Standing {
    demo: bool,
    lang: String,
    now: Mutex<Now>,
}

struct Now {
    ctx: Arc<Ctx>,
    /// What the page is told about the setup.
    notes: Vec<Say>,
    /// The text of the file that holds.
    text: Option<String>,
    /// Why the file cannot be read, and how many looks found it so.
    broken: Option<(String, u8)>,
    /// Patterns that are gone from the file go on hiding for so many looks.
    holding: u8,
    /// Another number for each change of what the page is told.
    version: u64,
}

impl Standing {
    /// `text` is the one of wave-factory.toml that the project comes from; none when it has none.
    pub fn new(
        ctx: Ctx,
        text: Option<String>,
        notes: Vec<Say>,
        lang: &str,
        demo: bool,
    ) -> Standing {
        let now = Now {
            text,
            ctx: Arc::new(ctx),
            notes,
            broken: None,
            holding: 0,
            version: 0,
        };
        Standing {
            demo,
            lang: lang.into(),
            now: Mutex::new(now),
        }
    }

    /// The project for an answer. What the file hides since a moment ago is hidden in it already.
    pub fn ctx(&self) -> Arc<Ctx> {
        self.read(false).ctx.clone()
    }

    /// One look of the watch: only these count how long the file has been as it is.
    pub fn look(&self) -> Arc<Ctx> {
        self.read(true).ctx.clone()
    }

    pub fn version(&self) -> u64 {
        self.held().version
    }

    pub fn info(&self) -> Info {
        let now = self.read(false);
        let (p, red) = (&now.ctx.project, &now.ctx.rules.red);
        let named = |name: &str, note: &str| Named {
            name: name.into(),
            note: red.line(note, 80),
        };
        let mut notes = now.notes.clone();
        if let Some((why, _)) = now.broken.as_ref().filter(|(_, looks)| *looks >= SURE) {
            notes.push(Say::new(Key::OldConfig).with("error", red.line(why, 160)));
        }
        Info {
            demo: self.demo,
            lang: self.lang.clone(),
            project: red.line(&p.name, 60),
            devices: p.devices.iter().map(|d| named(&d.name, &d.note)).collect(),
            programs: p.programs.iter().map(|p| named(&p.name, &p.note)).collect(),
            gate_b: !p.gate_b.is_empty(),
            release: p.release,
            notes,
        }
    }

    fn held(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self, counts: bool) -> MutexGuard<'_, Now> {
        let mut now = self.held();
        now.read(counts);
        now
    }
}

impl Now {
    fn read(&mut self, counts: bool) {
        // Read while this is held: an answer that waited must not bring back an older text.
        let text = self.ctx.computer.config_text();
        // An editor may empty the file before it writes.
        let text = text.map(|text| text.filter(|text| !text.is_empty()));
        if text.as_ref() == Ok(&self.text) {
            if self.broken.take().is_some_and(|(_, looks)| looks >= SURE) {
                self.version += 1;
            }
            self.let_go(counts);
            return;
        }
        let new = text.and_then(|text| text.ok_or_else(|| format!("there is no {FILE}")));
        let new = new.and_then(|text| Ok((self.ctx.project.again(&text)?, text)));
        match new {
            Ok((project, text)) => {
                self.broken = None;
                self.text = Some(text);
                self.take(project);
            }
            Err(why) => self.is_broken(why, counts),
        }
    }

    fn is_broken(&mut self, why: String, counts: bool) {
        let (before, looks) = self.broken.take().unwrap_or_default();
        let after = looks.saturating_add(u8::from(counts));
        if after >= SURE && (looks < SURE || before != why) {
            self.version += 1;
        }
        self.broken = Some((why, after));
        if self.holding > 0 {
            self.holding = SURE;
        }
    }

    /// Takes the project over. A pattern that is gone from the file goes on hiding for a while: the file may be half
    /// written, and what was shown once cannot be hidden again.
    fn take(&mut self, mut project: Project) {
        let is_gone = |p: &&Option<String>| {
            let is_one = p.as_deref().is_some_and(|p| Regex::new(p).is_ok());
            is_one && !project.forbid.contains(p)
        };
        let gone: Vec<_> = self
            .ctx
            .project
            .forbid
            .iter()
            .filter(is_gone)
            .cloned()
            .collect();
        self.holding = if gone.is_empty() { 0 } else { SURE };
        project.forbid.extend(gone);
        self.set(project);
    }

    /// Lets go of patterns that the file no longer has, once it stood like that long enough and all of its own are good.
    fn let_go(&mut self, counts: bool) {
        let hides_less = |n: &Say| matches!(n.key, Key::BadPattern | Key::NoForbid);
        if self.holding == 0 || !counts || self.notes.iter().any(hides_less) {
            return;
        }
        self.holding -= 1;
        if self.holding == 0
            && let Some(Ok(project)) = self.text.as_deref().map(|t| self.ctx.project.again(t))
        {
            self.set(project);
        }
    }

    fn set(&mut self, project: Project) {
        if project != self.ctx.project {
            let (ctx, notes) = self.ctx.again(project);
            self.ctx = Arc::new(ctx);
            self.notes = notes;
        }
        self.version += 1;
    }
}

/// The project's rules and every note about its setup.
pub fn setup(p: &Project, home: &std::path::Path) -> (crate::rules::Rules, Vec<Say>) {
    let (red, bad) = crate::redact::Redactor::new(p, home);
    let mut notes = p.notes.clone();
    for value in notes.iter_mut().flat_map(|n| n.args.values_mut()) {
        if let Arg::Text(t) = value {
            *t = red.line(t, 160);
        }
    }
    notes.extend(bad);
    (crate::rules::Rules::new(p, red), notes)
}
