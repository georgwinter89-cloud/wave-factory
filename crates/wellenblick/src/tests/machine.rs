//! How this computer is, as the board gets it.

use super::{Disk, RUN, agent, args};
use crate::computer::{Computer, GB};
use crate::demo::Invented;
use crate::live::{Shared, Watch};
use crate::machine::Machine;
use crate::secrets::HIDDEN;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use wave_factory::machine::{Change, Listed, Owner, Settings, Share, State, Work};

/// A computer that says of itself what a test puts here. For the rest it is the demo's.
struct Said {
    state: Arc<Mutex<State>>,
    rest: Invented,
}

impl Computer for Said {
    fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }
    fn cores(&self) -> usize {
        self.rest.cores()
    }
    fn defaults(&self) -> crate::computer::Defaults {
        self.rest.defaults()
    }
    fn settings(&self) -> Result<Settings, String> {
        self.rest.settings()
    }
    fn projects(&self) -> Result<Vec<Listed>, String> {
        self.rest.projects()
    }
    fn machine_text(&self) -> Option<String> {
        self.rest.machine_text()
    }
    fn config_text(&self) -> Option<String> {
        self.rest.config_text()
    }
    fn is_an_agents(&self) -> bool {
        false
    }
    fn can_write(&self) -> bool {
        true
    }
    fn check(&self, change: &Change) -> Result<(), String> {
        self.rest.check(change)
    }
    fn may_protect(&self, folder: &Path) -> Result<(), String> {
        self.rest.may_protect(folder)
    }
    fn set(&self, change: &Change) -> Result<Vec<String>, String> {
        self.rest.set(change)
    }
    fn protect(&self, folder: &Path) -> Result<Vec<String>, String> {
        self.rest.protect(folder)
    }
    fn unprotect(&self, folder: &Path) -> Result<Vec<String>, String> {
        self.rest.unprotect(folder)
    }
    fn write_config(&self, old: &str, new: &str) -> Result<(), String> {
        self.rest.write_config(old, new)
    }
}

fn work(name: &str, root: PathBuf, agent: Option<&str>) -> Work {
    Work {
        project: Some(Owner {
            name: name.into(),
            root,
        }),
        agent: agent.map(String::from),
        what: "crate store".into(),
        pid: 1,
        since: 1_700_000_000,
    }
}

/// Neither the memory nor the queue can be read.
fn mute() -> State {
    State {
        limit: None,
        used: None,
        shares: Vec::new(),
        killed: None,
        total: None,
        available: None,
        slots: None,
        holding: Vec::new(),
        waiting: Vec::new(),
    }
}

fn busy(d: &Disk) -> State {
    State {
        limit: Some(20 * GB),
        used: Some(9 * GB),
        shares: vec![Share {
            name: "atlas".into(),
            bytes: 8 * GB,
        }],
        killed: Some(2),
        total: Some(32 * GB),
        available: Some(10 * GB),
        slots: Some(8),
        holding: vec![
            work("notes", d.root(), Some("build PA")),
            work("notes", "/home/alice/other/notes".into(), None),
        ],
        waiting: vec![work("internal-7", "/home/alice/x".into(), Some("fix Q"))],
    }
}

#[test]
fn the_board_hears_who_builds_and_who_waits() {
    let d = Disk::configured();
    let said = Said {
        state: Arc::new(Mutex::new(busy(&d))),
        rest: Invented::new(&d.root(), super::CONFIG),
    };
    let ctx = d.ctx_on(Arc::new(said));
    let m = serde_json::to_value(Machine::read(&ctx)).unwrap();
    assert_eq!(
        m,
        json!({
            "limit": 20 * GB, "used": 9 * GB, "used_by": [{ "project": "atlas", "bytes": 8 * GB }], "killed": 2,
            "total": 32 * GB, "available": 10 * GB, "slots": 8,
            "holding": [
                { "project": "notes", "who": "build PA", "what": "crate store", "since": 1_700_000_000_000_i64, "mine": true },
                // Another project may have the same name.
                { "project": "notes", "who": "desk", "what": "crate store", "since": 1_700_000_000_000_i64, "mine": false },
            ],
            "waiting": [
                { "project": HIDDEN, "who": "fix Q", "what": "crate store", "since": 1_700_000_000_000_i64, "mine": false },
            ],
        })
    );
    assert!(
        !m.to_string().contains("/home"),
        "no path of another project"
    );
}

#[test]
fn the_limit_is_known_before_the_first_build_and_a_mute_computer_says_nothing() {
    let d = Disk::configured();
    let state = Arc::new(Mutex::new(State {
        limit: None,
        ..busy(&d)
    }));
    let said = Said {
        state: state.clone(),
        rest: Invented::new(&d.root(), super::CONFIG),
    };
    let ctx = d.ctx_on(Arc::new(said));
    let read = || serde_json::to_value(Machine::read(&ctx)).unwrap();
    assert!(read()["limit"].as_u64().is_some_and(|n| n > 0));
    *state.lock().unwrap() = mute();
    assert_eq!(read(), Value::Null);
}

#[test]
fn only_news_of_the_computer_is_sent_and_another_run_does_not_forget_it() {
    let d = Disk::configured();
    let state = Arc::new(Mutex::new(busy(&d)));
    let said = Said {
        state: state.clone(),
        rest: Invented::new(&d.root(), super::CONFIG),
    };
    let (tx, mut rx) = broadcast::channel(256);
    let shared = Mutex::new(Shared::default());
    let mut watch = Watch::new(Arc::new(d.ctx_on(Arc::new(said))), None);
    let mut look = |times: usize| {
        (0..times).for_each(|_| watch.step(&shared, &tx));
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|m| m.0 == "machine")
            .count()
    };
    assert_eq!(look(1), 1, "told without a wave, too");
    assert_eq!(look(8), 0, "nothing changed");
    state.lock().unwrap().used = Some(9 * GB + 1000);
    assert_eq!(look(8), 0, "a few bytes are no news");
    state.lock().unwrap().used = Some(10 * GB);
    assert_eq!(look(4), 1);
    state.lock().unwrap().waiting.clear();
    state.lock().unwrap().killed = Some(3);
    assert_eq!(look(8), 1, "at most once in two seconds");

    d.run(&d.root(), RUN, &[agent(1, "build PA", "", 0, 9)]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    look(24);
    let s = shared.lock().unwrap();
    assert!(s.run.is_some() && s.machine.is_some());
    drop(s);
    *state.lock().unwrap() = mute();
    assert_eq!(look(4), 1, "and that nothing can be read any more");
}
