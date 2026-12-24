//! A changed wave-factory.toml on the live board.

use super::{Msg, Shared, Watch, send};
use crate::programs::Calls;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::broadcast;

impl Watch {
    /// Takes over what wave-factory.toml says now. Its text is read with every look, so that nothing goes out by rules that
    /// no longer hold, and counted every 2 s. More devices and programs only add to the board; anything else changes what the
    /// events of before say, and the wave is read anew.
    pub fn setup(&mut self, shared: &Mutex<Shared>, tx: &broadcast::Sender<Msg>) {
        let ctx = if self.tick.is_multiple_of(4) {
            self.standing.look()
        } else {
            self.standing.ctx()
        };
        if !Arc::ptr_eq(&ctx, &self.ctx) {
            let is_more = ctx.project.only_adds_to(&self.ctx.project);
            self.ctx = ctx;
            if is_more {
                self.sort_anew(shared, tx);
            } else {
                let next = Watch::new(self.standing.clone(), self.follow.take());
                *self = Watch {
                    broke: self.broke,
                    told: self.told,
                    ..next
                };
                *shared.lock().unwrap_or_else(PoisonError::into_inner) = Shared {
                    hides: self.ctx.hides,
                    ..Shared::default()
                };
                send(tx, "reload", &true);
            }
        }
        let version = self.standing.version();
        if version != self.told {
            self.told = version;
            send(tx, "info", &self.standing.info());
        }
    }

    /// Gives the agents' parsers the new rules, and the events that are there the names that programs have by now.
    fn sort_anew(&mut self, shared: &Mutex<Shared>, tx: &broadcast::Sender<Msg>) {
        for (_, parser) in self.tails.values_mut().chain(&mut self.desk) {
            parser.rules = self.ctx.rules.clone();
        }
        let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
        self.calls = Calls::default();
        if self.calls.add(&self.ctx.rules, &mut s.events) {
            // The pages have the old name in their events.
            send(tx, "reload", &true);
        }
        self.notice(&mut s, tx);
    }

    /// Tells which programs were noticed when that changed.
    pub fn notice(&self, s: &mut Shared, tx: &broadcast::Sender<Msg>) {
        let noticed = self.calls.noticed(&self.ctx.rules);
        if s.noticed != noticed {
            send(tx, "noticed", &noticed);
            s.noticed = noticed;
        }
    }
}
