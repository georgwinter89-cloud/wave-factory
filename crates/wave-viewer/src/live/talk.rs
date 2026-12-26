//! What the lanes and the desk write to each other while the wave runs.

use super::Watch;
use crate::messages::{self, Stamp};
use crate::model::Event;
use crate::runs;
use crate::source::{Files, Source};

/// What the watch knows of the record of the messages.
#[derive(Default)]
pub struct Heard {
    /// The record when it was last read.
    stamp: Stamp,
    /// What of it could not be read.
    pub broken: u32,
}

impl Watch {
    /// The messages that were not sent yet. The record is read again only when something was written to it.
    pub fn talk(&mut self, out: &mut Vec<Event>) {
        let (Some(rd), Some((info, plan))) = (&self.run, &self.info) else {
            return;
        };
        if plan.wave.is_empty() {
            return;
        }
        let stamp = messages::stamp(&self.ctx.project.results(), &plan.wave);
        if stamp.is_none() || stamp == self.talk.stamp {
            return;
        }
        let talk = Files { ctx: &self.ctx, rd }.talk(&plan.wave);
        // One that could not be read is tried again.
        self.talk = Heard {
            stamp: stamp.filter(|_| !talk.unreadable),
            broken: talk.broken(),
        };
        let events = talk.events(runs::since(info.start));
        out.extend(
            events
                .into_iter()
                .filter(|e| self.seen.insert(e.call.clone())),
        );
    }
}
