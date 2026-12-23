//! A whole run as the page replays it: its record, its agents with times and states, and every event in time order
//! (agents, the desk in the same window, commits, gate records).

use crate::agents;
use crate::computer::Computer;
use crate::context::median;
use crate::discover::{self, Folder, RunDir};
use crate::gates;
use crate::gitlog;
use crate::json::{number, text};
use crate::labels;
use crate::launch::{self, Launch, Launches};
use crate::lines::line_time;
use crate::model::{Agent, Event, LaneInfo, RunInfo, State};
use crate::plan::Plan;
use crate::project::{Project, plain_name};
use crate::redact::Redactor;
use crate::rules::Rules;
use crate::say::{Key, Say};
use crate::source::{Files, Source};
use crate::testlog::Logs;
use crate::transcript::Parser;
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

const MINUTE: i64 = 60 * 1000;

/// A run without a record that was quiet this long has stopped.
pub const RUN_QUIET: i64 = 30 * MINUTE;
/// An agent of a running wave that was quiet this long is shown as still.
const AGENT_QUIET: i64 = 15 * MINUTE;
/// The desk is shown from this long before the wave on.
const LEAD: i64 = 10 * MINUTE;
/// A replay goes on this long after the last thing that happened.
const TAIL: i64 = MINUTE;

/// The project and where its transcripts are.
pub struct Ctx {
    pub project: Project,
    pub rules: Arc<Rules>,
    /// Claude Code's folder, usually ~/.claude.
    pub claude: PathBuf,
    pub launches: Mutex<Launches>,
    pub tests: Mutex<Logs>,
    pub home: PathBuf,
    pub computer: Arc<dyn Computer>,
}

impl Ctx {
    pub fn new(
        project: Project,
        rules: Rules,
        claude: PathBuf,
        home: PathBuf,
        computer: Arc<dyn Computer>,
    ) -> Self {
        Ctx {
            project,
            rules: Arc::new(rules),
            claude,
            launches: Mutex::default(),
            tests: Mutex::default(),
            home,
            computer,
        }
    }

    pub fn folders(&self) -> Vec<Folder> {
        discover::folders(&self.claude, &self.project.root, &self.project.checkout)
    }

    pub fn runs(&self) -> Vec<RunDir> {
        discover::run_dirs(&self.folders())
    }

    pub fn launch(&self, rd: &RunDir) -> Option<Launch> {
        let mut l = self.launches.lock().unwrap_or_else(PoisonError::into_inner);
        l.find(&rd.session_file, &rd.id)
    }

    /// Whether a run is a wave of this project. A run started from a parent folder must name the project.
    pub fn is_ours(&self, rd: &RunDir) -> bool {
        let src = Files { ctx: self, rd };
        let args = launch::args_of(src.record().as_ref(), self.launch(rd).as_ref());
        if !discover::is_wave(&src.journal(), args.as_ref()) {
            return false;
        }
        let named = args.and_then(|a| Plan::read(&a)?.root);
        match named {
            Some(root) => root.canonicalize().unwrap_or(root) == self.project.root,
            None => rd.own || self.mentioned(&src),
        }
    }

    /// Whether an agent's task speaks of a path in this project.
    fn mentioned(&self, src: &Files) -> bool {
        let root = self.project.root.to_string_lossy();
        let names_root = |l: &str| {
            l.match_indices(root.as_ref()).any(|(i, _)| {
                let next = l[i + root.len()..].chars().next();
                !next.is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
            })
        };
        src.metas().iter().any(|(id, _)| {
            let (mut n, mut hit) = (0, false);
            src.transcript(id, &mut |l| {
                n += 1;
                hit |= n <= 5 && l.contains("\"user\"") && names_root(l);
            });
            hit
        })
    }
}

/// A run without its events.
pub struct Found {
    pub run: RunInfo,
    /// The arguments the workflow was started with.
    pub args: Option<Value>,
    pub plan: Plan,
    pub agents: Vec<Agent>,
}

/// The run's record and agents. Times and states of the agents need their transcripts: see `finish`.
pub fn describe(red: &Redactor, src: &dyn Source, now: i64) -> Found {
    let journal = src.journal();
    let mut agents = agents::agents(red, &journal, &src.metas());
    let record = src.record();
    let launch = src.launch();
    let args = launch::args_of(record.as_ref(), launch.as_ref());
    if let Some(args) = &args {
        agents.extend(agents::earlier(red, args, &agents));
    }
    let named = args.as_ref().and_then(Plan::read);
    let wave = named
        .as_ref()
        .map(|p| p.wave.clone())
        .or_else(|| {
            Some(
                record
                    .as_ref()?
                    .pointer("/result/wave")?
                    .as_str()?
                    .to_string(),
            )
        })
        .or_else(|| discover::labelled_wave(&journal))
        .filter(|w| plain_name(w))
        .unwrap_or_default();
    let stored = Some(&wave)
        .filter(|w| !w.is_empty())
        .and_then(|w| src.stored_plan(w));
    let mut plan = stored
        .and_then(|v| Plan::read(&v))
        .or(named)
        .unwrap_or_else(|| Plan::from_agents(wave, &agents));
    plan.add_seen(&agents);
    let run = run_info(
        red,
        src,
        &plan,
        &agents,
        record.as_ref(),
        launch.as_ref(),
        now,
    );
    Found {
        run,
        args,
        plan,
        agents,
    }
}

fn run_info(
    red: &Redactor,
    src: &dyn Source,
    plan: &Plan,
    agents: &[Agent],
    record: Option<&Value>,
    launch: Option<&Launch>,
    now: i64,
) -> RunInfo {
    let n = |k: &str| record.and_then(|r| number(r, k)).unwrap_or(0);
    let last = src.last_change();
    let live = record.is_none() && now - last < RUN_QUIET;
    let status = match record {
        Some(r) => red.line(text(r, "status"), 30),
        None => if live { "running" } else { "stopped" }.into(),
    };
    let start = Some(n("startTime"))
        .filter(|t| *t > 0)
        .or(launch.map(|l| l.t))
        .unwrap_or(0);
    let lane = |l: &LaneInfo| LaneInfo {
        title: red.line(&l.title, 80),
        ..l.clone()
    };
    RunInfo {
        id: src.id().into(),
        wave: red.line(&plan.wave, 80),
        goal: red.line(&plan.goal, 400),
        size: red.line(&plan.size, 12),
        status,
        start,
        end: if record.is_some() {
            start.saturating_add(n("durationMs").max(0))
        } else {
            last
        },
        phases: plan.phases(agents),
        lanes: plan.lanes.iter().map(lane).collect(),
        integrator: plan.integrator.clone(),
        lenses: plan.lenses.iter().map(|l| red.line(l, 40)).collect(),
        tokens: u64::try_from(n("totalTokens")).unwrap_or(0),
        context_full: None,
        live,
    }
}

/// Reads one agent's whole transcript.
pub fn parse_agent(rules: &Arc<Rules>, src: &dyn Source, id: &str) -> (Parser, Vec<Event>) {
    let mut p = Parser::new(id, false, rules.clone());
    let mut ev = Vec::new();
    src.transcript(id, &mut |l| p.feed(l, &mut ev));
    (p, ev)
}

/// Fills in an agent's times, tool count and context from its parser, and a state when it never answered.
pub fn finish(a: &mut Agent, p: &Parser, changed: i64, run_live: bool, now: i64) {
    a.start = p.first.unwrap_or(0);
    a.end = p.last.unwrap_or(0);
    a.tools = p.tools;
    a.context = p.context.now();
    a.context_at = p.context.curve();
    a.compacted = p.context.compacted().to_vec();
    if matches!(a.state, State::Done | State::Lost) {
        return;
    }
    let (state, key) = if !run_live {
        (State::Lost, Key::CutOff)
    } else if now - changed < AGENT_QUIET {
        (State::Running, Key::Working)
    } else {
        (State::Idle, Key::Quiet)
    };
    a.state = state;
    a.outcome = key.into();
}

/// What the agents' transcripts tell about the run as a whole.
#[derive(Default)]
pub struct Sums {
    tokens: u64,
    /// The size of every context that was summed up.
    full: Vec<u64>,
}

impl Sums {
    pub fn add(&mut self, p: &Parser) {
        self.tokens = self.tokens.saturating_add(p.tokens);
        self.full.extend(p.context.full());
    }
}

/// Completes a run with what its agents' transcripts tell, once each agent is finished: their order, the wave's start
/// where nothing else names it, what they were summed up at, and the sum of their tokens where the run has no record yet.
pub fn complete(run: &mut RunInfo, agents: &mut [Agent], sums: Sums, now: i64) {
    agents.sort_by_key(|a| (a.start, a.id.clone()));
    supersede(agents);
    if run.start == 0 {
        run.start = first_start(agents).unwrap_or(now);
    }
    if run.tokens == 0 {
        run.tokens = sums.tokens;
    }
    run.context_full = median(sums.full);
}

fn first_start(agents: &[Agent]) -> Option<i64> {
    agents.iter().map(|a| a.start).filter(|t| *t > 0).min()
}

/// An agent that never answered and was started once more was cut off: it is not still working.
fn supersede(agents: &mut [Agent]) {
    let all: Vec<(String, i64)> = agents
        .iter()
        .map(|a| (labels::base(&a.label).to_string(), a.start))
        .collect();
    for a in agents.iter_mut().filter(|a| a.state != State::Done) {
        if all
            .iter()
            .any(|(l, t)| l == labels::base(&a.label) && *t > a.start)
        {
            a.state = State::Lost;
            a.outcome = Key::Restarted.into();
        }
    }
}

#[derive(Serialize)]
pub struct Snapshot {
    pub run: RunInfo,
    pub agents: Vec<Agent>,
    pub events: Vec<Event>,
    pub from: i64,
    pub to: i64,
    /// Transcript lines and records of test runs that could not be read.
    pub skipped: u32,
    /// What is missing in this replay, and why.
    pub notes: Vec<Say>,
}

/// Builds the snapshot of a run. `after` extends the window past the run's end (gate, merge, release).
pub fn snapshot(rules: &Arc<Rules>, src: &dyn Source, after: i64, now: i64) -> Snapshot {
    let Found {
        mut run,
        plan,
        mut agents,
        ..
    } = describe(&rules.red, src, now);
    let mut events = Vec::new();
    let (mut sums, mut skipped) = (Sums::default(), 0);
    for a in &mut agents {
        let (p, ev) = parse_agent(rules, src, &a.id);
        finish(a, &p, src.changed(&a.id), run.live, now);
        sums.add(&p);
        skipped += p.skipped;
        events.extend(ev);
    }
    complete(&mut run, &mut agents, sums, now);
    let first = first_start(&agents).unwrap_or(run.start);
    let last = agents.iter().map(|a| a.end).max().unwrap_or(now);
    if run.end <= run.start {
        run.end = last.max(run.start);
    }
    let from = since(run.start.min(first));
    let to = if run.live {
        now
    } else {
        run.end.max(last).saturating_add(after).min(now)
    };
    let mut desk = Parser::new("desk", true, rules.clone());
    src.desk(&mut |l| {
        // Records without a time are no messages, or broken: the parser tells them apart.
        if line_time(l).is_none_or(|t| (from..=to).contains(&t)) {
            desk.feed(l, &mut events);
        }
    });
    skipped += desk.skipped;
    let mut notes = Vec::new();
    if !run.wave.is_empty() {
        match src.branches(&plan, from, to) {
            Ok(logs) => events.extend(gitlog::events(&rules.red, &logs)),
            Err(e) => notes.push(no_git(&rules.red, &e)),
        }
        for (name, record) in src.gates(&plan.wave) {
            events.extend(gates::events(&rules.red, &name, &record));
        }
        skipped += src.tests(&plan.wave).broken();
    }
    events.retain(|e| (from..=to).contains(&e.t));
    events.sort_by_key(|e| e.t);
    // Hours in which nothing happened would leave the time slider little room for the wave.
    let quiet = events
        .last()
        .map_or(0, |e| e.t)
        .max(run.end)
        .saturating_add(TAIL);
    let to = if run.live { to } else { to.min(quiet) };
    Snapshot {
        run,
        agents,
        events,
        from,
        to,
        skipped,
        notes,
    }
}

/// The note that git has no commits to show, with its own reason.
pub fn no_git(red: &Redactor, error: &str) -> Say {
    Say::new(Key::NoGit).with("error", red.line(error, 160))
}

/// From when on something counts to a wave that began at `start` (ms).
pub fn since(start: i64) -> i64 {
    start - LEAD
}
