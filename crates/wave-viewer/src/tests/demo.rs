use super::server::of_demo;
use crate::demo::{ctx, wave};
use crate::model::State;
use crate::notes::Note;
use serde_json::{Value, json};
use std::collections::HashSet;
use wave_factory::wavefile::WaveFile;

#[test]
fn the_demo_is_a_whole_full_wave() {
    let ctx = ctx();
    let s = wave(ctx.computer.clone()).snapshot(&ctx.rules);
    assert_eq!(
        (s.run.size.as_str(), s.run.lanes.len(), s.skipped),
        ("full", 3, 0)
    );
    assert_eq!(s.run.lanes[1].after, "PA", "one lane starts after another");
    assert!(
        s.agents
            .iter()
            .all(|a| a.state == State::Done && a.start > 0 && a.end > a.start)
    );
    let roles: HashSet<_> = s.agents.iter().map(|a| a.role.as_str()).collect();
    assert_eq!(roles.len(), 8, "every role takes part");
    let lit: HashSet<_> = s.events.iter().map(|e| e.target.as_str()).collect();
    for part in [
        "m:compiler",
        "m:tests",
        "m:precheck",
        "m:dev-pi",
        "m:web",
        "m:files",
        "m:git",
        "g:A",
        "g:B",
        "r:main",
        "r:yes",
        "r:dry",
        "r:publish",
        "owner",
        "script",
        "b:open",
        "rail:PA",
        "join:HT>IN",
    ] {
        assert!(lit.contains(part), "nothing ever reaches {part}");
    }
    assert!(
        s.events.iter().any(|e| e.fail.is_some_and(|n| n > 0)),
        "a red test"
    );
    assert_eq!(ctx.project.devices.len(), 1);
}

/// What an owner can meet in a wave of their own is there to be seen before.
#[test]
fn the_demo_shows_programs_a_crash_and_two_waves() {
    let s = of_demo();
    let info = s.json("/api/info");
    assert_eq!(info["programs"][0]["name"], "Pandoc");
    let run = s.json("/api/runs")[0]["id"].as_str().unwrap().to_string();
    let shot = s.json(&format!("/api/replay?run={run}"));
    assert_eq!(shot["noticed"], json!([{ "name": "vnu", "calls": 3 }]));
    let ends = (&shot["run"]["start"], &shot["run"]["end"]);
    let (start, end) = (ends.0.as_i64().unwrap(), ends.1.as_i64().unwrap());
    let calls = |target: &str| {
        let all = shot["events"].as_array().unwrap().iter();
        let its = all.filter(|e| e["target"] == target);
        its.filter_map(|e| e["t"].as_i64()).collect::<Vec<_>>()
    };
    assert!(!calls("m:app-Pandoc").is_empty());
    let seen = calls("m:app-vnu");
    assert!(seen.iter().all(|t| start < *t && *t < end), "{seen:?}");

    let tests = s.json(&format!("/api/tests?run={run}"));
    assert_eq!(tests["protected"], true);
    let runs = tests["runs"].as_array().unwrap();
    let at = runs.iter().position(|r| r["complete"] == false).unwrap();
    let crashed = &runs[at];
    assert_eq!(crashed["running"].as_array().unwrap().len(), 1);
    assert!(crashed["total"].as_u64() > crashed["passed"].as_u64());
    let is_later = |r: &&Value| r["crate"] == crashed["crate"] && r["total"] == crashed["total"];
    let later = runs[at + 1..].iter().find(is_later).unwrap();
    assert_eq!(
        (&later["complete"], &later["whole"]),
        (&json!(true), &json!(true))
    );

    let notes = s.json("/api/notes");
    assert_eq!(
        (&notes["building"]["wave"], &notes["wave"]["name"]),
        (&json!("001-lists"), &json!("002-pages"))
    );
    assert_eq!(
        (&notes["wrong"], &notes["changes"]),
        (&json!([]), &json!([]))
    );
}

/// One lane has a last fixer: what its second look found has an answer, and its commit is on the lane's branch.
#[test]
fn the_demo_shows_a_last_fixer() {
    let s = of_demo();
    let run = s.json("/api/runs")[0]["id"].as_str().unwrap().to_string();
    let shot = s.json(&format!("/api/replay?run={run}"));
    let agents = shot["agents"].as_array().unwrap();
    let last: Vec<&Value> = agents
        .iter()
        .filter(|a| a["label"].as_str().unwrap().ends_with(" last"))
        .collect();
    let [last] = last[..] else {
        panic!("one: {last:?}")
    };
    assert_eq!(
        (&last["lane"], &last["role"]),
        (&json!("HT"), &json!("fix"))
    );
    let id = last["id"].as_str().unwrap();
    let report = s.json(&format!("/api/report?run={run}&id={id}"));
    assert_eq!(report["findings_for"].as_array().unwrap().len(), 1);
    assert_eq!(report["findings_for"][0]["lens"], "upkeep");
    assert_eq!(report["data"]["verdicts"][0]["verdict"], "fixed");
    let changes = s.json(&format!("/api/changes?run={run}"));
    let mut files = changes["files"].as_array().unwrap().iter();
    let page = files.find(|f| f["path"].as_str().unwrap().ends_with("render.rs"));
    let by = page.unwrap()["by"].as_array().unwrap();
    assert!(by.contains(&last["id"]), "{by:?}");
}

/// The file of the wave is a text of its own beside the arguments that the workflow got.
#[test]
fn the_demo_s_wave_is_the_one_in_its_file() {
    let ctx = ctx();
    let shot = wave(ctx.computer.clone()).snapshot(&ctx.rules);
    let file = Note::Wave(shot.run.wave.clone());
    let text = ctx.computer.note(&file).unwrap().unwrap();
    let file = WaveFile::parse(&text).unwrap();
    assert_eq!(file.goal, shot.run.goal);
    let lanes = file
        .lanes
        .iter()
        .map(|l| (&l.id, &l.title, l.after.as_deref()));
    let shown = shot.run.lanes.iter();
    let shown = shown.map(|l| (&l.id, &l.title, Some(&*l.after).filter(|a| !a.is_empty())));
    assert!(lanes.eq(shown));
}

#[test]
fn the_demo_is_the_same_every_time() {
    let shot = || {
        let ctx = ctx();
        serde_json::to_string(&wave(ctx.computer.clone()).snapshot(&ctx.rules)).unwrap()
    };
    assert_eq!(shot(), shot());
}
