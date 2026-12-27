//! What the page receives: runs, agents and events.

use crate::messages::Message;
use crate::say::Say;
use serde::Serialize;
use std::collections::BTreeMap;

/// The kind of an event decides its colour on the board.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Build,
    Test,
    Precheck,
    Device,
    /// A program of its own, such as Blender.
    App,
    Git,
    Web,
    Read,
    Write,
    Msg,
    Wait,
    Other,
}

/// `Out` runs from the actor to the target, `Back` from the target to the actor.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Out,
    Back,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Event {
    /// Milliseconds since the epoch.
    pub t: i64,
    /// The actor: an agent id, `desk`, `git`, `gate` (a record, whoever ran it) or `talk` (a message, whoever wrote it).
    pub who: String,
    pub kind: Kind,
    pub dir: Dir,
    /// A board part: `m:compiler`, `m:dev-pi`, `b:decisions`, `g:A`, `r:publish`, `script`, `owner`, `next`, …
    pub target: String,
    pub say: Say,
    /// Shortened, redacted command, path or first line of an answer.
    pub detail: String,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pass: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fail: Option<u32>,
    /// Pairs a call with its result.
    pub call: String,
    /// Started in the background: the machine stays busy after the call returns.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bg: bool,
    /// A result: the background run that was started or awaited here is over.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub over: bool,
    /// A wait: the call of the background run it is taken to be for. Out and back can differ: a run may end in between.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub awaits: Option<String>,
    /// The end of a background run: the waits of its agent that go on, and the run that each is for from now on, by their calls.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub still_awaits: BTreeMap<String, String>,
    /// What the lanes and the desk wrote to each other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub msg: Option<Box<Message>>,
    /// A result: when its call began, which is after the one before it had ended. Only the counts need it.
    #[serde(skip)]
    pub began: i64,
}

impl Event {
    pub fn new(t: i64, who: &str, kind: Kind, dir: Dir, target: &str, say: impl Into<Say>) -> Self {
        Event {
            t,
            who: who.to_string(),
            kind,
            dir,
            target: target.to_string(),
            say: say.into(),
            detail: String::new(),
            size: 0,
            ok: None,
            pass: None,
            fail: None,
            call: String::new(),
            bg: false,
            over: false,
            awaits: None,
            still_awaits: BTreeMap::new(),
            msg: None,
            began: t,
        }
    }
}

/// An agent's state. `Idle` has not answered and was quiet for a while, `Lost` never will.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Running,
    Idle,
    Done,
    Lost,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Agent {
    pub id: String,
    pub label: String,
    /// scout, build, check, fix, second, scope, branch, or integrate (the integrator's build)
    pub role: String,
    /// The lens of a checker or second look.
    pub lens: String,
    /// The lane's id, or the integrator's.
    pub lane: String,
    pub post: bool,
    pub retry: bool,
    /// The last fixer of a lane, which answers the second looks. Its role is that of every fixer.
    pub last_fixer: bool,
    /// scout, build, check, fix, integrate, post
    pub phase: String,
    pub model: String,
    pub start: i64,
    pub end: i64,
    pub state: State,
    pub outcome: Say,
    pub tools: u32,
    /// It ended in the run this one goes on from: it has no times and no calls here.
    pub earlier: bool,
    /// The tokens the model saw and wrote in the latest answer.
    pub context: Option<u64>,
    /// The same over the time, as [ms, tokens].
    pub context_at: Vec<(i64, u64)>,
    /// When Claude Code summed the context up.
    pub compacted: Vec<i64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LaneInfo {
    pub id: String,
    pub title: String,
    /// The lane whose finished branch it starts from, or empty.
    pub after: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct RunInfo {
    pub id: String,
    /// The wave's name, or empty when no transcript tells it.
    pub wave: String,
    pub goal: String,
    /// small, lean, full
    pub size: String,
    /// running, stopped (quiet without a record), or what the record says
    pub status: String,
    pub start: i64,
    pub end: i64,
    /// The phases this wave has, in order.
    pub phases: Vec<String>,
    /// Every lane, also those that have not started yet.
    pub lanes: Vec<LaneInfo>,
    /// The integrator's id, or empty when the wave has none.
    pub integrator: String,
    /// The lenses of a lane's checkers.
    pub lenses: Vec<String>,
    pub tokens: u64,
    /// The tokens at which the agents of this run were summed up.
    pub context_full: Option<u64>,
    pub live: bool,
}
