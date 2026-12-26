//! Live mode: a thread looks at the wave's files every 500 ms, turns new lines into events and sends them to every
//! open page.

mod choose;
mod config;
mod talk;

use crate::changes::Writer;
use crate::ctx::Ctx;
use crate::discover::{self, RunDir};
use crate::gates;
use crate::gitlog;
use crate::locks::{self, Lock};
use crate::machine::Machine;
use crate::messages;
use crate::model::{Agent, Dir, Event, Kind, RunInfo};
use crate::plan::Plan;
use crate::programs::{Calls, Seen};
use crate::runs;
use crate::say::{Key, Say};
use crate::source::{Files, Source};
use crate::standing::Standing;
use crate::tail::Tail;
use crate::testlog::Log;
use crate::testlog::bench::{self, Bench};
use crate::transcript::Parser;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};
use tokio::sync::broadcast;

/// One message to the pages: an SSE event name and its JSON.
pub type Msg = Arc<(String, String)>;

/// How many messages wait for a page that is slow. An agent's curve makes some of them large; a page that misses one loads
/// anew.
const WAITING: usize = 512;
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// The pause after a look that broke: what broke it is probably still there.
const AFTER_A_BREAK: Duration = Duration::from_secs(10);
/// The page tells of a break until this many looks went well, five minutes of them.
const HEALED: u64 = 600;

#[derive(Serialize, Default, Clone)]
pub struct Shared {
    pub run: Option<RunInfo>,
    pub agents: Vec<Agent>,
    /// Every event of the wave: the page counts from them, so a page that opens late must get them all.
    pub events: Vec<Event>,
    pub locks: Vec<Lock>,
    pub machine: Option<Machine>,
    pub skipped: u32,
    /// Programs that this wave called again and again and that the config does not name.
    pub noticed: Vec<Seen>,
    /// What is missing on the board right now, and why.
    pub notes: Vec<Say>,
    /// By which rules all this was hidden: see [`Ctx::hides`].
    #[serde(skip)]
    pub hides: u64,
}

impl Shared {
    /// What a page gets first, when the rules with this number hold. What older ones have hidden is not enough any more: then it
    /// gets an empty board, the watch begins anew with its next look and tells the page to load again. The watch may as well
    /// have been faster than whoever asked for the number.
    pub fn first(&self, hides: u64) -> serde_json::Result<String> {
        if self.hides >= hides {
            serde_json::to_string(self)
        } else {
            serde_json::to_string(&Shared::default())
        }
    }
}

pub struct Live {
    pub shared: Arc<Mutex<Shared>>,
    pub tx: broadcast::Sender<Msg>,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub fn start(standing: Arc<Standing>, follow: Option<String>) -> Live {
    let live = Live {
        shared: Arc::new(Mutex::new(Shared::default())),
        tx: broadcast::channel(WAITING).0,
    };
    let (shared, tx) = (live.shared.clone(), live.tx.clone());
    std::thread::spawn(move || {
        let mut w = Watch::new(standing, follow);
        loop {
            std::thread::sleep(attend(&mut w, &shared, &tx, Watch::step));
        }
    });
    live
}

/// One look, and how long to wait for the next. A look that breaks off must not leave a board that stands still and
/// says it is live: the page is told, and the watch begins again.
pub fn attend(
    w: &mut Watch,
    shared: &Mutex<Shared>,
    tx: &broadcast::Sender<Msg>,
    look: impl FnOnce(&mut Watch, &Mutex<Shared>, &broadcast::Sender<Msg>),
) -> Duration {
    if catch_unwind(AssertUnwindSafe(|| look(w, shared, tx))).is_ok() {
        return LOOK_EVERY;
    }
    w.anew(true);
    w.tell(shared, tx);
    AFTER_A_BREAK
}

fn send<T: Serialize>(tx: &broadcast::Sender<Msg>, name: &str, v: &T) {
    if let Ok(json) = serde_json::to_string(v) {
        // An error only means that no page is open.
        let _ = tx.send(Arc::new((name.to_string(), json)));
    }
}

pub struct Watch {
    standing: Arc<Standing>,
    /// The project as this watch knows it.
    ctx: Arc<Ctx>,
    /// The version of the setup that the pages have.
    told: u64,
    follow: Option<String>,
    run: Option<RunDir>,
    info: Option<(RunInfo, Plan)>,
    tails: HashMap<String, (Tail, Parser)>,
    desk: Option<(Tail, Parser)>,
    /// The programs of the events already sent.
    calls: Calls,
    /// Commits and gate steps already sent.
    seen: HashSet<String>,
    tick: u64,
    /// The watch before this one broke.
    broke: bool,
    /// The record of the messages when it was last read.
    talk: messages::Stamp,
    /// The wave's test runs, and what of them is in the events already sent.
    tests: Arc<Log>,
    bench: Bench,
    /// The agents by whose labels the records of test runs name them.
    writers: Vec<Writer>,
    /// Why git has no commits to show.
    no_git: Option<Say>,
}

impl Watch {
    pub fn new(standing: Arc<Standing>, follow: Option<String>) -> Self {
        Watch {
            ctx: standing.ctx(),
            told: standing.version(),
            standing,
            follow,
            run: None,
            info: None,
            tails: HashMap::new(),
            desk: None,
            calls: Calls::default(),
            seen: HashSet::new(),
            tick: 0,
            broke: false,
            talk: None,
            tests: Arc::default(),
            bench: Bench::default(),
            writers: Vec::new(),
            no_git: None,
        }
    }

    /// Begins again. What the pages have been told of the setup they still have.
    fn anew(&mut self, broke: bool) {
        *self = Watch {
            broke,
            told: self.told,
            ..Watch::new(self.standing.clone(), self.follow.take())
        };
    }

    /// Sends the notes when they are not the ones the pages have. Another run takes away what they had.
    fn tell(&self, shared: &Mutex<Shared>, tx: &broadcast::Sender<Msg>) {
        let broke = self.broke && self.tick < HEALED;
        let notes: Vec<Say> = broke
            .then(|| Key::LiveBroke.into())
            .into_iter()
            .chain(self.no_git.clone())
            .collect();
        let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if s.notes != notes {
            send(tx, "notes", &notes);
            s.notes = notes;
        }
    }

    /// One look: the run every 10 s, its agents, gate records and this computer every 2 s, commits every 10 s, new lines always.
    pub fn step(&mut self, shared: &Mutex<Shared>, tx: &broadcast::Sender<Msg>) {
        let now = now_ms();
        self.setup(shared, tx);
        if self.tick.is_multiple_of(20) {
            self.pick(now, shared, tx);
        }
        let mut new = Vec::new();
        for (tail, parser) in self.tails.values_mut().chain(&mut self.desk) {
            for l in tail.lines() {
                parser.feed(&l, &mut new);
            }
        }
        if self.tick.is_multiple_of(4) {
            self.refresh(now, shared, tx);
            self.gates(&mut new);
            self.machine(shared, tx);
        }
        self.talk(&mut new);
        if self.tick % 20 == 2 {
            self.commits(now, &mut new);
        }
        self.tell(shared, tx);
        new.sort_by_key(|e| e.t);
        if let Some((info, plan)) = &self.info {
            let answered =
                |e: &Event| e.dir == Dir::Back && matches!(e.kind, Kind::Test | Kind::Device);
            // The record of a run was written before its answer: it is there now.
            if let Some(rd) = &self.run
                && !plan.wave.is_empty()
                && (self.tick.is_multiple_of(4) || new.iter().any(answered))
            {
                self.tests = Files { ctx: &self.ctx, rd }.tests(&plan.wave);
            }
            if self.tick.is_multiple_of(4) || !new.is_empty() {
                self.bench
                    .count(&self.tests, &self.writers, !info.live, &mut new);
            }
            let since = runs::since(info.start);
            new.retain(|e| e.t >= since);
        }
        let project = &self.ctx.project;
        let devices: Vec<String> = project.devices.iter().map(|d| d.name.clone()).collect();
        let locks = locks::read(&self.ctx.rules.red, &project.locks(), &devices);
        let parsers = self.tails.values().chain(&self.desk);
        let skipped = self.tests.broken() + parsers.map(|(_, p)| p.skipped).sum::<u32>();
        let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if s.locks != locks {
            send(tx, "locks", &locks);
            s.locks = locks;
        }
        if s.skipped != skipped {
            send(tx, "skipped", &skipped);
            s.skipped = skipped;
        }
        if !new.is_empty() {
            self.calls.add(&self.ctx.rules, &mut new);
            send(tx, "events", &new);
            s.events.extend(new);
            self.notice(&mut s, tx);
        }
        drop(s);
        self.tick += 1;
    }

    fn refresh(&mut self, now: i64, shared: &Mutex<Shared>, tx: &broadcast::Sender<Msg>) {
        let Some(rd) = &self.run else { return };
        let src = Files { ctx: &self.ctx, rd };
        let runs::Found {
            mut run,
            plan,
            mut agents,
            ..
        } = runs::describe(&self.ctx.rules.red, &src, now);
        let mut sums = runs::Sums::default();
        for a in &mut agents {
            let (tail, parser) = self.tails.entry(a.id.clone()).or_insert_with(|| {
                let file = rd.dir.join(format!("agent-{}.jsonl", a.id));
                (
                    Tail::new(file),
                    Parser::new(&a.id, false, self.ctx.rules.clone()),
                )
            });
            runs::finish(a, parser, discover::mtime_ms(&tail.path), run.live, now);
            sums.add(parser);
        }
        runs::complete(&mut run, &mut agents, sums, now);
        self.writers = bench::writers_by_transcript(&agents, run.live);
        if run.live {
            run.end = 0; // it moves with every look and says nothing yet
        }
        let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if s.agents != agents {
            send(tx, "agents", &agents);
            s.agents = agents;
        }
        if s.run.as_ref() != Some(&run) {
            send(tx, "run", &run);
            s.run = Some(run.clone());
        }
        drop(s);
        self.info = Some((run, plan));
    }

    /// Tells how this computer is, when there is news of it.
    fn machine(&self, shared: &Mutex<Shared>, tx: &broadcast::Sender<Msg>) {
        let now = Machine::read(&self.ctx);
        let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if Machine::is_news(&now, &s.machine) {
            send(tx, "machine", &now);
            s.machine = now;
        }
    }

    fn gates(&mut self, out: &mut Vec<Event>) {
        let (Some(rd), Some((_, plan))) = (&self.run, &self.info) else {
            return;
        };
        if plan.wave.is_empty() {
            return;
        }
        for (name, record) in (Files { ctx: &self.ctx, rd }).gates(&plan.wave) {
            let events = gates::events(&self.ctx.rules.red, &name, &record);
            out.extend(
                events
                    .into_iter()
                    .filter(|e| self.seen.insert(e.call.clone())),
            );
        }
    }

    fn commits(&mut self, now: i64, out: &mut Vec<Event>) {
        let Some((info, plan)) = &self.info else {
            return;
        };
        if plan.wave.is_empty() {
            return;
        }
        let (red, checkout) = (&self.ctx.rules.red, &self.ctx.project.checkout);
        let logs = match gitlog::logs(checkout, plan, runs::since(info.start), now) {
            Ok(logs) => logs,
            Err(e) => {
                self.no_git = Some(runs::no_git(red, &e));
                return;
            }
        };
        self.no_git = None;
        let events = gitlog::events(red, &logs);
        out.extend(
            events
                .into_iter()
                .filter(|e| self.seen.insert(e.call.clone())),
        );
    }
}
