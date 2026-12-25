use super::{Agent, Disk, RUN, T0, agent, args, call, changed_at, result};
use crate::labels::INTEGRATOR;
use crate::live::now_ms;
use crate::model::{Agent as Shown, State};
use crate::plan::Plan;
use crate::runs::{Snapshot, snapshot};
use crate::say::Key;
use crate::source::Files;
use serde_json::json;
use std::fs;
use std::path::Path;

const HOUR: i64 = 3600 * 1000;

fn shot(d: &Disk, after: i64, now: i64) -> Snapshot {
    let ctx = d.ctx();
    let rd = ctx.runs().into_iter().find(|r| r.id == RUN).unwrap();
    snapshot(&ctx.rules, &Files { ctx: &ctx, rd: &rd }, after, now)
}

fn small() -> Vec<Agent> {
    vec![
        agent(1, "build PA", "Build", 0, 600),
        agent(2, "check PA all", "Check", 610, 700),
        agent(3, "fix PA", "Fix", 710, 800),
    ]
}

#[test]
fn a_small_wave_has_one_lane_and_no_integrator() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &small());
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    d.finished(&d.root(), RUN, 14);
    let s = shot(&d, 0, T0 + 24 * HOUR);
    let run = &s.run;
    assert_eq!(
        (&*run.wave, &*run.size, &*run.status, &*run.goal),
        ("002-search", "small", "completed", "Find notes")
    );
    assert_eq!(
        (run.integrator.as_str(), run.live, run.tokens),
        ("", false, 1234)
    );
    assert_eq!(run.phases, ["build", "check", "fix"]);
    assert_eq!(run.lenses, ["all"]);
    assert_eq!(
        (run.lanes[0].id.as_str(), run.lanes[0].title.as_str()),
        ("PA", "Work of PA")
    );
    assert_eq!((run.start, run.end), (T0, T0 + 14 * 60_000));
    assert_eq!(
        s.agents.iter().map(|a| &*a.role).collect::<Vec<_>>(),
        ["build", "check", "fix"]
    );
    assert_eq!(
        (s.agents[0].start, s.agents[0].end, s.agents[0].tools),
        (T0, T0 + 600_000, 1)
    );
    assert!(s.events.is_sorted_by_key(|e| e.t));
    assert!(
        s.events
            .iter()
            .any(|e| e.who == "desk" && e.say.key == Key::StartsWave)
    );
    assert_eq!(s.to, run.end);
}

#[test]
fn a_full_wave_keeps_the_lanes_order_and_their_dependence() {
    let d = Disk::configured();
    let mut a = args("full", &d.root(), &[("PA", ""), ("HT", "PA"), ("CL", "")]);
    a["lenses"] = json!([{ "key": "privacy", "text": "…" }]);
    // One lane has begun; the others exist only in the plan.
    let mut first = agent(1, "scout PA", "Scout", 0, 60);
    first.answer = None;
    d.run(&d.root(), RUN, &[first]);
    d.launched(&d.root(), RUN, a);
    let s = shot(&d, 0, crate::live::now_ms());
    assert!(s.run.live);
    assert_eq!(
        (&*s.run.size, &*s.run.integrator, &*s.run.status),
        ("full", INTEGRATOR, "running")
    );
    let lanes: Vec<_> = s.run.lanes.iter().map(|l| (&*l.id, &*l.after)).collect();
    assert_eq!(lanes, [("PA", ""), ("HT", "PA"), ("CL", "")]);
    assert_eq!(
        s.run.lenses,
        ["correctness", "safety", "tests", "upkeep", "privacy"]
    );
    assert_eq!(s.run.phases.len(), 6);
    assert_eq!((s.agents.len(), s.agents[0].state), (1, State::Running));
}

#[test]
fn the_stored_plan_comes_before_the_arguments_and_those_before_the_labels() {
    let d = Disk::configured();
    d.run(
        &d.root(),
        RUN,
        &[
            agent(1, "build PA", "Build", 0, 60),
            agent(2, "check PA all", "Check", 70, 90),
            agent(3, "build CL", "Build", 0, 60),
            agent(4, "branch int/002-search", "Post", 100, 110),
        ],
    );
    let s = shot(&d, 0, T0 + HOUR);
    assert_eq!(
        (&*s.run.wave, &*s.run.size),
        ("002-search", "lean"),
        "from the labels"
    );
    assert_eq!(
        s.run.lanes.iter().map(|l| &*l.id).collect::<Vec<_>>(),
        ["PA", "CL"]
    );
    assert_eq!((s.run.start, s.run.end), (T0, s.run.end.max(T0)));

    d.launched(
        &d.root(),
        RUN,
        args("lean", &d.root(), &[("CL", ""), ("PA", "")]),
    );
    assert_eq!(
        shot(&d, 0, T0 + HOUR).run.lanes[0].id,
        "CL",
        "from the arguments"
    );

    let mut stored = args("lean", &d.root(), &[("PA", ""), ("CL", "PA"), ("ZZ", "")]);
    stored["goal"] = json!("The stored goal");
    let file = d.project().results().join("002-search/wave.json");
    d.write(&file, &stored.to_string());
    let s = shot(&d, 0, T0 + HOUR);
    assert_eq!((s.run.lanes.len(), &*s.run.goal), (3, "The stored goal"));
    d.write(&file, "{ half");
    assert_eq!(
        shot(&d, 0, T0 + HOUR).run.lanes.len(),
        2,
        "an unreadable plan is no plan"
    );
}

#[test]
fn a_time_inside_the_arguments_is_not_the_wave_s_start() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &small());
    let mut a = args("small", &d.root(), &[("PA", "")]);
    a["timestamp"] = json!("2020-01-01T00:00:00.000Z");
    d.launched(&d.root(), RUN, a);
    assert_eq!(shot(&d, 0, T0 + 24 * HOUR).run.start, T0 - 5000);
}

#[test]
fn labels_alone_tell_the_size() {
    let of = |labels: &[&str]| {
        let d = Disk::configured();
        let list: Vec<Agent> = labels
            .iter()
            .enumerate()
            .map(|(i, l)| agent(i, l, "", i as i64, 60))
            .collect();
        d.run(&d.root(), RUN, &list);
        let run = shot(&d, 0, T0 + HOUR).run;
        (run.size, run.integrator, run.lenses.join(" "))
    };
    let s = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    assert_eq!(of(&["build PA", "check PA all"]), s("small", "", "all"));
    assert_eq!(of(&["build PA", "build CL"]), s("lean", "IN", "all"));
    assert_eq!(
        of(&[
            "scout PA",
            "build PA",
            "check PA tests",
            "check PA privacy",
            "check PA safety"
        ]),
        s("full", "IN", "safety tests privacy")
    );
}

#[test]
fn a_lost_agent_and_its_repeat_are_told_apart() {
    let d = Disk::configured();
    let mut lost = agent(2, "check PA all", "Check", 610, 620);
    lost.answer = None;
    let mut agents = small();
    agents[1] = lost;
    agents.push(agent(4, "check PA all retry", "Check", 640, 700));
    d.run(&d.root(), RUN, &agents);
    d.finished(&d.root(), RUN, 14);
    let s = shot(&d, 0, T0 + HOUR);
    let of = |id: &str| s.agents.iter().find(|a: &&Shown| a.id == id).unwrap();
    assert_eq!(
        (of("a0000002").state, of("a0000002").outcome.key),
        (State::Lost, Key::Restarted)
    );
    assert!(of("a0000004").retry && of("a0000004").state == State::Done);
}

#[test]
fn broken_files_never_stop_the_replay() {
    let d = Disk::configured();
    let dir = d.run(&d.root(), RUN, &small());
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    d.finished(&d.root(), RUN, 14);
    let whole = shot(&d, 0, T0 + HOUR);
    // A broken line in the middle, a record of a kind nobody knows, bytes that are no text, a line cut off at the end.
    let file = dir.join("agent-a0000001.jsonl");
    let mut text = fs::read(&file).unwrap();
    text.extend_from_slice(b"{\"type\":\"user\", broken\n{\"type\":\"weather\",\"sun\":true}\n\xff\xfe\n{\"type\":\"assistant\",\"times");
    fs::write(&file, text).unwrap();
    fs::write(dir.join("agent-a0000002.meta.json"), "{").unwrap();
    fs::remove_file(dir.join("agent-a0000003.jsonl")).unwrap();
    let mut journal = fs::read(dir.join("journal.jsonl")).unwrap();
    journal.extend_from_slice(b"\xff not json\n{\"type\":\"resu");
    fs::write(dir.join("journal.jsonl"), journal).unwrap();
    let s = shot(&d, 0, T0 + HOUR);
    assert_eq!(s.agents.len(), 3);
    assert_eq!(
        (whole.skipped, s.skipped),
        (0, 2),
        "the broken line and the one that is no text"
    );
    assert!(
        s.events.len() < whole.events.len(),
        "one transcript is gone"
    );
}

#[test]
fn a_record_that_is_garbage_counts_as_none() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &small());
    d.write(&d.record(&d.root(), RUN), "[1, 2");
    let s = shot(&d, 0, crate::live::now_ms());
    assert_eq!((s.run.live, &*s.run.status), (true, "running"));
}

#[test]
fn the_desk_is_shown_for_the_hours_asked_for() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &small());
    d.finished(&d.root(), RUN, 14);
    let desk = d.desk(&d.root());
    let merge = json!({ "command": "wave-factory merge 002-search --owner-said 'yes'" });
    d.write(
        &desk,
        &super::lines(&[
            call(2 * 3600, "toolu_m", "Bash", merge),
            result(2 * 3600 + 5, "toolu_m", "merged", false),
        ]),
    );
    let merged = |s: &Snapshot| s.events.iter().any(|e| e.target == "r:main");
    let now = T0 + 24 * HOUR;
    assert!(!merged(&shot(&d, HOUR, now)));
    let s = shot(&d, 6 * HOUR, now);
    assert!(merged(&s));
    assert_eq!(s.to, T0 + (2 * 3600 + 5 + 60) * 1000);
}

#[test]
fn a_plan_needs_a_name_that_is_no_path_and_a_lane() {
    let good = args("lean", Path::new("/p"), &[("PA", "")]);
    assert_eq!(
        Plan::read(&good).unwrap().root.as_deref(),
        Some(Path::new("/p"))
    );
    for (key, value) in [
        ("wave", json!("../../x")),
        ("wave", json!(7)),
        ("lanes", json!([])),
        ("lanes", json!("PA")),
    ] {
        let mut bad = good.clone();
        bad[key] = value;
        assert_eq!(Plan::read(&bad), None, "{key}");
    }
    let mut odd = good;
    odd["lanes"] = json!([{ "id": "PA" }, { "id": "not an id" }, 5]);
    assert_eq!(Plan::read(&odd).unwrap().lanes.len(), 1);
}

#[test]
fn the_gates_records_belong_to_the_replay() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &small());
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    d.finished(&d.root(), RUN, 14);
    let start = T0 + 15 * 60_000;
    let record =
        json!({ "part": "a", "start": start, "end": start + 5000, "exit": 0, "steps": [] });
    let file = d.project().results().join("002-search/gate-a/run.json");
    d.write(&file, &record.to_string());
    let s = shot(&d, HOUR, T0 + 24 * HOUR);
    let gate = s
        .events
        .iter()
        .filter(|e| e.who == "gate")
        .map(|e| e.say.key);
    assert_eq!(gate.collect::<Vec<_>>(), [Key::GateBegan, Key::GateGreen]);
}

#[test]
fn a_run_that_went_quiet_has_stopped_and_a_quiet_agent_is_still() {
    let d = Disk::configured();
    let mut a = agent(1, "build PA", "Build", 0, 60);
    a.answer = None;
    let dir = d.run(&d.root(), RUN, &[a]);
    let now = now_ms();
    let after = |minutes: i64| {
        changed_at(&dir, now - minutes * 60_000);
        let s = shot(&d, 0, now);
        (s.run.status, s.run.live, s.agents[0].state)
    };
    assert_eq!(after(14), ("running".into(), true, State::Running));
    assert_eq!(after(16), ("running".into(), true, State::Idle));
    assert_eq!(after(31), ("stopped".into(), false, State::Lost));
}

#[test]
fn tokens_are_added_up_until_there_is_a_record() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &small());
    assert_eq!(shot(&d, 0, now_ms()).run.tokens, 3 * 15);
}

#[test]
fn the_records_result_names_a_wave_nobody_launched_here() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &small());
    let mut record = json!({ "status": "completed", "startTime": T0, "durationMs": i64::MAX,
                             "result": { "wave": "007-export" } });
    d.write(&d.record(&d.root(), RUN), &record.to_string());
    let s = shot(&d, HOUR, T0 + HOUR);
    assert_eq!((&*s.run.wave, s.run.end), ("007-export", i64::MAX));
    record["result"]["wave"] = json!("../../etc");
    d.write(&d.record(&d.root(), RUN), &record.to_string());
    assert_eq!(shot(&d, 0, T0 + HOUR).run.wave, "", "a path is no name");
}

#[test]
fn an_integrator_the_plan_does_not_name_is_shown() {
    let d = Disk::configured();
    let mut agents = small();
    agents.push(agent(5, "build IN", "Integrate", 810, 900));
    d.run(&d.root(), RUN, &agents);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    assert_eq!(shot(&d, 0, T0 + HOUR).run.integrator, INTEGRATOR);
}

#[test]
fn a_wave_that_goes_on_shows_what_the_earlier_run_finished() {
    let d = Disk::configured();
    let mut a = args("small", &d.root(), &[("PA", "")]);
    a["have"] = json!({ "build PA": { "done": true }, "check PA all": { "findings": [1, 2] } });
    let script =
        wave_factory::transcripts::script::with_args("//\nconst A = checkArgs(args)\n", &a);
    // Started one folder up: only the script names the project.
    let above = d.root().parent().unwrap().to_path_buf();
    d.run(&above, RUN, &[agent(1, "fix PA", "Fix", 600, 660)]);
    let record = json!({ "status": "completed", "script": script, "startTime": T0 + 600_000, "durationMs": 60_000 });
    d.write(&d.record(&above, RUN), &record.to_string());
    let ctx = d.ctx();
    let rd = ctx.runs().remove(0);
    assert!(ctx.is_ours(&rd));
    let s = snapshot(&ctx.rules, &Files { ctx: &ctx, rd: &rd }, 0, T0 + HOUR);
    assert_eq!(
        (&*s.run.wave, s.run.lanes.len()),
        ("002-search", 1),
        "the same wave"
    );
    let seen: Vec<_> = s
        .agents
        .iter()
        .map(|a| (&*a.label, a.state, a.earlier))
        .collect();
    assert_eq!(
        seen,
        [
            ("build PA", State::Done, true),
            ("check PA all", State::Done, true),
            ("fix PA", State::Done, false),
        ]
    );
    // They have no times, so they do not move the wave's beginning.
    assert_eq!((s.run.start, s.agents[0].start), (T0 + 600_000, 0));
    assert_eq!(s.from, T0);
}
