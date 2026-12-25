//! The locks of the gate and the shared devices. Whether one is held `wave-factory`'s own code says, which reads it from
//! /proc/locks: a probe that takes the lock could make a starting gate wait.

use crate::redact::Redactor;
use serde::Serialize;
use std::path::Path;
use wave_factory::locks::{holder, is_held};

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    /// `gate` or `dev-<name>`
    pub id: String,
    pub state: Hold,
    pub who: String,
    /// Since when it is held (ms), as far as its file says so.
    pub since: Option<i64>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Hold {
    Free,
    Held,
    /// The kernel's table or the lock file could not be read. It must not look free.
    Unknown,
}

/// The gate's lock and one for each device.
pub fn read(red: &Redactor, folder: &Path, devices: &[String]) -> Vec<Lock> {
    let one = |id: String, file: String| {
        let path = folder.join(file);
        let state = match is_held(&path) {
            Ok(true) => Hold::Held,
            Ok(false) => Hold::Free,
            Err(_) => Hold::Unknown,
        };
        let holder = holder(&path).filter(|_| state == Hold::Held);
        let since = holder.as_ref().and_then(|h| h.since.checked_mul(1000));
        Lock {
            id,
            state,
            since: since.and_then(|ms| i64::try_from(ms).ok()),
            who: holder.map(|h| red.line(&h.who, 40)).unwrap_or_default(),
        }
    };
    let gate = one("gate".into(), "gate.lock".into());
    let devices = devices
        .iter()
        .map(|d| one(format!("dev-{d}"), format!("device-{d}.lock")));
    std::iter::once(gate).chain(devices).collect()
}
