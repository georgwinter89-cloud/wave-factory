//! What was worked out once and is given out again. It belongs to one [`Ctx`](crate::ctx::Ctx): when the project's config
//! changes there is a new one, and nothing that was hidden or sorted by the old rules is given out any more.

use crate::changes::{Address, Addresses};
use crate::model::RunInfo;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The replays kept in memory; each can be several megabytes.
const REPLAYS: usize = 6;

#[derive(Default)]
pub struct Kept {
    /// Finished runs of the list, by id and the time of their record; none for one that is no wave of the project.
    list: Mutex<HashMap<String, (i64, Option<RunInfo>)>>,
    /// Replays that cannot change any more.
    replays: Mutex<HashMap<String, Arc<String>>>,
    /// The answer about the notes, and the stamp from before it was made.
    notes: Mutex<Option<(String, Arc<String>)>>,
    /// Where the pictures are that the page got addresses of.
    addresses: Mutex<Addresses>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Kept {
    /// What the list says of a run whose record is from this time.
    pub fn listed(&self, run: &str, at: i64) -> Option<Option<RunInfo>> {
        let list = held(&self.list);
        let (seen, info) = list.get(run)?;
        (*seen == at).then(|| info.clone())
    }

    pub fn list(&self, run: &str, at: i64, info: Option<RunInfo>) {
        held(&self.list).insert(run.into(), (at, info));
    }

    pub fn replay(&self, key: &str) -> Option<Arc<String>> {
        held(&self.replays).get(key).cloned()
    }

    pub fn keep_replay(&self, key: String, body: String) {
        let mut replays = held(&self.replays);
        if replays.len() >= REPLAYS {
            replays.clear();
        }
        replays.insert(key, Arc::new(body));
    }

    pub fn remember_addresses(&self, run: &str, new: Vec<(String, Address)>) {
        held(&self.addresses).remember(run, new);
    }

    pub fn address(&self, run: &str, key: &str) -> Option<Address> {
        held(&self.addresses).find(run, key)
    }

    pub fn notes(&self, stamp: &str) -> Option<Arc<String>> {
        let notes = held(&self.notes);
        let (of, body) = notes.as_ref()?;
        (of == stamp).then(|| body.clone())
    }

    pub fn keep_notes(&self, stamp: String, body: Arc<String>) {
        *held(&self.notes) = Some((stamp, body));
    }
}
