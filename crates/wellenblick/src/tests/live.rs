use super::{Disk, RUN, T0, agent, append, args, call, changed_at, git, lines, result, told};
use crate::live::{Msg, Shared, Watch, attend, now_ms};
use crate::locks::Hold;
use crate::model::State;
use crate::say::Key;
use serde_json::json;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

struct Page {
    watch: Watch,
    shared: Mutex<Shared>,
    tx: broadcast::Sender<Msg>,
    rx: broadcast::Receiver<Msg>,
}

impl Page {
    fn new(d: &Disk, follow: Option<&str>) -> Self {
        let (tx, rx) = broadcast::channel(256);
        Page {
            watch: Watch::new(Arc::new(d.ctx()), follow.map(String::from)),
            shared: Mutex::default(),
            tx,
            rx,
        }
    }

    /// Looks this many times; the names of the messages that were sent.
    fn look(&mut self, times: usize) -> Vec<String> {
        for _ in 0..times {
            self.watch.step(&self.shared, &self.tx);
        }
        std::iter::from_fn(|| self.rx.try_recv().ok())
            .map(|m| m.0.clone())
            .collect()
    }

    fn state(&self) -> Shared {
        self.shared.lock().unwrap().clone()
    }
}

fn shown_runs(p: &Page) -> Option<String> {
    p.state().run.map(|r| r.id)
}

#[test]
fn new_lines_become_events_and_an_answer_ends_the_agent() {
    let d = Disk::configured();
    let mut a = agent(1, "build PA", "Build", 0, 60);
    a.answer = None;
    let dir = d.run(&d.root(), RUN, &[a]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let mut p = Page::new(&d, None);
    p.look(1);
    let s = p.state();
    assert_eq!(s.run.as_ref().unwrap().wave, "002-search");
    assert_eq!(s.agents.len(), 1);
    let n = s.events.len();
    assert!(n >= 3);

    let file = dir.join("agent-a0000001.jsonl");
    let line = call(70, "toolu_2", "Bash", json!({ "command": "cargo build" })).to_string();
    let (half, rest) = line.split_at(40);
    append(&file, half);
    p.look(1);
    assert_eq!(p.state().events.len(), n, "half a line is no event");
    append(&file, &format!("{rest}\n"));
    assert!(p.look(1).contains(&"events".to_string()));
    let s = p.state();
    assert_eq!(
        (s.events.len(), s.events.last().unwrap().say.key, s.skipped),
        (n + 1, Key::BuildAll, 0)
    );

    append(&file, "a broken line\n");
    append(
        &file,
        &format!("{}\n", result(80, "toolu_2", "Finished", false)),
    );
    let answer = json!({ "type": "result", "agentId": "a0000001", "result": { "done": true } });
    append(&dir.join("journal.jsonl"), &format!("{answer}\n"));
    let sent = p.look(4);
    assert!(
        sent.contains(&"agents".to_string()) && sent.contains(&"skipped".to_string()),
        "{sent:?}"
    );
    let s = p.state();
    assert_eq!((s.skipped, s.agents[0].outcome.key), (1, Key::Done));
}

#[test]
fn a_gate_that_runs_appears_step_by_step() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let mut p = Page::new(&d, None);
    p.look(1);
    let file = d.project().results().join("002-search/gate-a/run.json");
    let step =
        json!({ "name": "tests", "run": "cargo test", "exit": 0, "seconds": 3.0, "warnings": 0 });
    let mut record = json!({ "part": "a", "start": super::T0 + 100_000, "end": null, "exit": null, "steps": [] });
    let gate = |p: &Page| {
        let s = p.state();
        s.events
            .iter()
            .filter(|e| e.who == "gate")
            .map(|e| e.say.key)
            .collect::<Vec<_>>()
    };
    d.write(&file, &record.to_string());
    p.look(4);
    assert_eq!(gate(&p), [Key::GateBegan]);
    record["steps"] = json!([step]);
    d.write(&file, &record.to_string());
    p.look(4);
    assert_eq!(gate(&p), [Key::GateBegan, Key::GateStep]);
    record["end"] = json!(super::T0 + 104_000);
    record["exit"] = json!(0);
    d.write(&file, &record.to_string());
    p.look(8);
    assert_eq!(
        gate(&p),
        [Key::GateBegan, Key::GateStep, Key::GateGreen],
        "each once"
    );
}

#[test]
fn a_running_wave_comes_before_a_finished_one_and_a_named_run_before_both() {
    let d = Disk::configured();
    let mut open = agent(1, "build PA", "Build", 0, 60);
    open.answer = None;
    d.run(&d.root(), "wf_01", &[open]);
    d.run(&d.root(), "wf_02", &[agent(1, "build CL", "Build", 0, 60)]);
    d.finished(&d.root(), "wf_02", 5);
    d.run(&d.root(), "wf_03", &[agent(1, "write a poem", "", 0, 60)]);
    let shown = |follow: Option<&str>| {
        let mut p = Page::new(&d, follow);
        p.look(1);
        p.state().run.unwrap().id
    };
    assert_eq!(shown(None), "wf_01");
    assert_eq!(shown(Some("wf_02")), "wf_02");
}

#[test]
fn a_project_without_anything_shows_an_empty_board() {
    let d = Disk::new();
    let mut p = Page::new(&d, None);
    p.look(5);
    let s = p.state();
    assert!(s.run.is_none() && s.agents.is_empty() && s.events.is_empty());
    assert_eq!(s.locks.len(), 1, "the gate's lock");
}

#[test]
fn a_commit_appears_once_on_its_lanes_rail() {
    let d = Disk::configured();
    let repo = d.root();
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "start"]);
    git(&repo, &["checkout", "-q", "-b", "lane/PA-002-search"]);
    git(
        &repo,
        &["commit", "-q", "--allow-empty", "-m", "store: an index"],
    );
    d.run(&repo, RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    let mut a = args("small", &repo, &[("PA", "")]);
    a["base"] = json!(git(&repo, &["rev-parse", "main"]));
    d.launched(&repo, RUN, a);
    let mut p = Page::new(&d, None);
    p.look(30);
    let commits: Vec<_> = p
        .state()
        .events
        .into_iter()
        .filter(|e| e.who == "git")
        .collect();
    assert_eq!(commits.len(), 1, "seen in two looks at git, told once");
    assert_eq!(
        (&*commits[0].target, commits[0].say.key),
        ("rail:PA", Key::CommitOn)
    );
    assert!(p.state().notes.is_empty());
}

#[test]
fn a_project_git_cannot_read_says_why_no_commits_come() {
    let d = Disk::without_git();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let mut p = Page::new(&d, None);
    let sent = p.look(3);
    assert!(sent.contains(&"notes".to_string()), "{sent:?}");
    assert_eq!(p.state().notes[0].key, Key::NoGit);

    // Another run whose wave nobody knows: git is not asked for it, and what it said of the first is over.
    d.run(&d.root(), "wf_02", &[agent(7, "build CL", "Build", 0, 60)]);
    p.look(20);
    assert_eq!(shown_runs(&p).as_deref(), Some("wf_02"));
    assert_eq!(p.state().notes, []);
}

#[test]
fn the_word_about_git_goes_once_git_can_be_read() {
    let d = Disk::without_git();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let mut p = Page::new(&d, None);
    p.look(3);
    assert_eq!(p.state().notes[0].key, Key::NoGit);
    std::fs::remove_file(d.root().join(".git")).unwrap();
    git(&d.root(), &["init", "-q", "-b", "main"]);
    assert!(p.look(30).contains(&"notes".to_string()));
    assert_eq!(p.state().notes, []);
}

#[test]
fn a_lock_that_is_taken_and_left_is_told() {
    let d = Disk::configured();
    let file = d.project().locks().join("gate.lock");
    d.write(&file, "pid=1\nwho=gate a\nsince=5\n");
    let mut p = Page::new(&d, None);
    p.look(1);
    assert_eq!(p.state().locks[0].state, Hold::Free);
    let gate = std::fs::File::open(&file).unwrap();
    gate.lock().unwrap();
    assert_eq!(p.look(1), ["locks"]);
    let l = p.state().locks[0].clone();
    assert_eq!((l.state, &*l.who), (Hold::Held, "gate a"));
    gate.unlock().unwrap();
    assert_eq!(p.look(2), ["locks"]);
    assert_eq!(p.state().locks[0].state, Hold::Free);
}

#[test]
fn a_finished_wave_stays_for_twelve_hours() {
    let d = Disk::configured();
    let dir = d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    d.finished(&d.root(), RUN, 5);
    let hour = 3600 * 1000;
    let after = |hours: i64| {
        changed_at(&dir, now_ms() - hours * hour);
        let mut p = Page::new(&d, None);
        p.look(1);
        shown_runs(&p)
    };
    assert_eq!(after(11).as_deref(), Some(RUN));
    assert_eq!(after(13), None);
}

#[test]
fn an_agent_started_again_is_no_longer_working() {
    let d = Disk::configured();
    let mut lost = agent(1, "check PA all", "Check", 10, 20);
    let mut again = agent(2, "check PA all retry", "Check", 30, 40);
    (lost.answer, again.answer) = (None, None);
    d.run(
        &d.root(),
        RUN,
        &[agent(0, "build PA", "Build", 0, 5), lost, again],
    );
    let mut p = Page::new(&d, None);
    p.look(1);
    let states: Vec<_> = p
        .state()
        .agents
        .iter()
        .map(|a| (a.state, a.outcome.key))
        .collect();
    let want = [
        (State::Done, Key::Done),
        (State::Lost, Key::Restarted),
        (State::Running, Key::Working),
    ];
    assert_eq!(states, want);
}

#[test]
fn a_newer_wave_takes_the_board() {
    let d = Disk::configured();
    let first = d.run(&d.root(), "wf_01", &[agent(1, "build PA", "Build", 0, 60)]);
    changed_at(&first, now_ms() - 60_000);
    let mut p = Page::new(&d, None);
    p.look(1);
    assert_eq!(shown_runs(&p).as_deref(), Some("wf_01"));
    d.run(&d.root(), "wf_02", &[agent(7, "build CL", "Build", 0, 60)]);
    let sent = p.look(20);
    assert!(sent.contains(&"reload".to_string()), "{sent:?}");
    let s = p.state();
    assert_eq!(s.run.unwrap().id, "wf_02");
    assert_eq!(s.agents[0].lane, "CL");
    assert!(
        s.events.iter().all(|e| e.who != "a0000001"),
        "nothing of the wave before"
    );
}

#[test]
fn without_a_wave_the_desk_is_shown() {
    let d = Disk::configured();
    let desk = d.desk(&d.root());
    d.write(&desk, &lines(&[told(0, "human", "Good morning.")]));
    let mut p = Page::new(&d, None);
    p.look(2);
    let s = p.state();
    assert!(s.run.is_none());
    assert_eq!((s.events.len(), &*s.events[0].detail), (1, "Good morning."));
}

#[test]
fn what_the_desk_did_long_before_the_wave_is_left_out() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    d.finished(&d.root(), RUN, 5);
    let read = |t: i64, id: &str, file: &str| call(t, id, "Read", json!({ "file_path": file }));
    let desk = [
        read(-3600, "toolu_1", "old.md"),
        read(-60, "toolu_2", "plan.md"),
    ];
    d.write(&d.desk(&d.root()), &lines(&desk));
    let mut p = Page::new(&d, None);
    p.look(2);
    let events = p.state().events;
    let seen: Vec<_> = events
        .iter()
        .filter(|e| e.who == "desk")
        .map(|e| &*e.detail)
        .collect();
    assert_eq!(seen, ["plan.md"]);
}

#[test]
fn every_event_of_a_long_wave_is_kept() {
    let d = Disk::configured();
    let mut a = agent(1, "build PA", "Build", 0, 60);
    let read = |i: i64| {
        call(
            i,
            &format!("toolu_{i}"),
            "Read",
            json!({ "file_path": "src/a.rs" }),
        )
    };
    a.lines = (0..9000).map(read).collect();
    d.run(&d.root(), RUN, &[a]);
    let mut p = Page::new(&d, None);
    p.look(2);
    assert_eq!(p.state().events.len(), 9000);
}

#[test]
fn live_and_replay_tell_the_same_tokens() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    let both = || {
        let mut p = Page::new(&d, None);
        p.look(1);
        let ctx = d.ctx();
        let rd = ctx.runs().remove(0);
        let src = crate::source::Files { ctx: &ctx, rd: &rd };
        let replay = crate::runs::snapshot(&ctx.rules, &src, 0, now_ms());
        (p.state().run.unwrap().tokens, replay.run.tokens)
    };
    assert_eq!(both(), (15, 15), "from the transcripts");
    let record = |tokens: i64| {
        let r = json!({ "status": "completed", "startTime": T0, "durationMs": 60_000, "totalTokens": tokens });
        d.write(&d.record(&d.root(), RUN), &r.to_string());
    };
    record(9);
    assert_eq!(
        both(),
        (9, 9),
        "the record knows better, also when it is less"
    );
    record(0);
    assert_eq!(both(), (15, 15));
}

#[test]
fn a_look_that_breaks_is_told_and_the_watch_begins_again() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    let mut p = Page::new(&d, Some(RUN));
    let calm = attend(&mut p.watch, &p.shared, &p.tx, Watch::step);
    let pause = attend(&mut p.watch, &p.shared, &p.tx, |_, _, _| {
        panic!("an invented break")
    });
    assert!(pause > calm);
    assert_eq!(p.state().notes[0].key, Key::LiveBroke);
    assert!(p.look(1).contains(&"notes".to_string()));
    let s = p.state();
    assert_eq!(
        (s.run.unwrap().id, s.events.len()),
        (RUN.to_string(), 3),
        "each event once"
    );
}

#[test]
fn a_break_is_told_until_the_view_works_again() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    let mut p = Page::new(&d, Some(RUN));
    attend(&mut p.watch, &p.shared, &p.tx, |_, _, _| {
        panic!("an invented break")
    });
    let told = |p: &Page| p.state().notes.iter().map(|n| n.key).collect::<Vec<_>>();
    // The first look begins the wave anew, and a page that opens again reads its notes from there.
    assert!(p.look(1).contains(&"reload".to_string()));
    assert_eq!(told(&p), [Key::LiveBroke]);
    p.look(100);
    assert_eq!(told(&p), [Key::LiveBroke], "commits were read since");
    p.look(500);
    assert_eq!(told(&p), []);
}
