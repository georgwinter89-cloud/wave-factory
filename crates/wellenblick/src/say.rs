//! What the server tells the page in words: a key and values. The words themselves are in web/lang/.

use serde::{Serialize, Serializer};
use std::collections::BTreeMap;

macro_rules! keys {
    ($($name:ident = $text:literal,)*) => {
        /// Every key the server can send. A test holds the page's languages to this list.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Key { $($name),* }

        impl Key {
            #[cfg(test)]
            pub const ALL: &[Key] = &[$(Key::$name),*];

            pub fn text(self) -> &'static str {
                match self { $(Key::$name => $text),* }
            }
        }
    };
}

keys! {
    // What an actor does.
    Reads = "act.reads",
    ReadsFiles = "act.reads_files",
    Edits = "act.edits",
    Writes = "act.writes",
    Stores = "act.stores",
    Lists = "act.lists",
    Searches = "act.searches",
    Knowledge = "act.knowledge",
    Shell = "act.shell",
    Python = "act.python",
    OwnScript = "act.own_script",
    Tool = "act.tool",
    Program = "act.program",
    WebSearch = "act.web_search",
    WebPage = "act.web_page",
    Browser = "act.browser",
    Fetches = "act.fetches",
    GitHub = "act.github",
    StartsHelper = "act.starts_helper",
    StartsWave = "act.starts_wave",
    ToHelper = "act.to_helper",
    ToDesk = "act.to_desk",
    AsksOwner = "act.asks_owner",
    HandsIn = "act.hands_in",
    Waits = "act.waits",
    WaitsFor = "act.waits_for",
    Item = "act.item",
    OwnerWrites = "act.owner_writes",
    Notice = "act.notice",
    // Cargo.
    Build = "act.build",
    BuildAll = "act.build_all",
    Check = "act.check",
    CheckAll = "act.check_all",
    Clippy = "act.clippy",
    ClippyAll = "act.clippy_all",
    Test = "act.test",
    TestAll = "act.test_all",
    RunsProgram = "act.runs_program",
    Docs = "act.docs",
    Fmt = "act.fmt",
    Cargo = "act.cargo",
    Step = "act.step",
    // Git.
    Commits = "act.commits",
    Merges = "act.merges",
    MergesMain = "act.merges_main",
    Pushes = "act.pushes",
    Worktree = "act.worktree",
    Git = "act.git",
    GitLog = "act.git_log",
    CommitOn = "act.commit_on",
    Joins = "act.joins",
    // The program wave-factory.
    Precheck = "act.precheck",
    Gate = "act.gate",
    GateAll = "act.gate_all",
    GateBegan = "act.gate_began",
    GateStep = "act.gate_step",
    GateGreen = "act.gate_green",
    GateRed = "act.gate_red",
    ReleaseDry = "act.release_dry",
    ReleasePublish = "act.release_publish",
    Plan = "act.plan",
    RedsRerun = "act.reds_rerun",
    RedsList = "act.reds_list",
    Device = "act.device",
    DeviceStatus = "act.device_status",
    Factory = "act.factory",
    // How an agent stands or what it answered.
    Working = "out.working",
    Quiet = "out.quiet",
    CutOff = "out.cut_off",
    Restarted = "out.restarted",
    NoAnswer = "out.no_answer",
    Earlier = "out.earlier",
    Findings = "out.findings",
    NoFindings = "out.no_findings",
    Verdicts = "out.verdicts",
    VerdictsOpen = "out.verdicts_open",
    Done = "out.done",
    NotDone = "out.not_done",
    Map = "out.map",
    Branch = "out.branch",
    NoBranch = "out.no_branch",
    Table = "out.table",
    // Notes about the setup.
    NoConfig = "note.no_config",
    BadConfig = "note.bad_config",
    OldConfig = "note.old_config",
    BadPattern = "note.bad_pattern",
    NoForbid = "note.no_forbid",
    NoGit = "note.no_git",
    LiveBroke = "note.live_broke",
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.text())
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum Arg {
    Num(i64),
    Text(String),
    Say(Box<Say>),
}

impl From<i64> for Arg {
    fn from(n: i64) -> Self {
        Arg::Num(n)
    }
}
impl From<&str> for Arg {
    fn from(s: &str) -> Self {
        Arg::Text(s.to_string())
    }
}
impl From<String> for Arg {
    fn from(s: String) -> Self {
        Arg::Text(s)
    }
}
impl From<Say> for Arg {
    fn from(s: Say) -> Self {
        Arg::Say(Box::new(s))
    }
}

/// One phrase: `{"key": "act.build", "args": {"what": "inkwell"}}`.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Say {
    pub key: Key,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<&'static str, Arg>,
}

impl Say {
    pub fn new(key: Key) -> Self {
        Say {
            key,
            args: BTreeMap::new(),
        }
    }

    pub fn with(mut self, name: &'static str, value: impl Into<Arg>) -> Self {
        self.args.insert(name, value.into());
        self
    }
}

impl From<Key> for Say {
    fn from(key: Key) -> Self {
        Say::new(key)
    }
}
