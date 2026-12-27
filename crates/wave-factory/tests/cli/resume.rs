//! `resume`: which answers of which run go on.

use crate::harness::{finish, plugin_test, spawn, write};
use crate::stopped::{RUN, Stopped, WAVE, a_finding, answered, built, started};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::time::{Duration, SystemTime};

const NEXT: &str = "wf_0f";

#[test]
fn a_full_wave_goes_on_twice_and_nobody_who_finished_starts_again() {
    let s = Stopped::new(
        "full",
        &[("PA", "src/a.rs"), ("FE", "src/b.rs"), ("RE", "src/c.rs")],
    );
    let out = Command::new("node")
        .arg(plugin_test("journal.mjs"))
        .output()
        .unwrap();
    let journal: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let (first, second) = (journal.len() / 3, journal.len() * 2 / 3);
    let is_answer = |v: &&Value| v["type"] == "result";
    let answers = |upto: usize| journal[..upto].iter().filter(is_answer).count();
    s.launched(RUN, json!({ "name": "wave", "args": s.args }));
    s.journal(RUN, &journal[..first]);
    s.resume(0, &[&format!("{} answers taken over", answers(first))]);
    let have = |v: &Value| {
        v["have"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    let before = have(&s.written());
    assert_eq!(before.len(), answers(first));
    assert!(s.starts().iter().all(|l| !before.contains(l)));

    // The second run began with that script, and its record keeps it. It is newer, though its folder has fewer answers.
    let next = NEXT;
    let first_script = std::fs::read_to_string(s.script()).unwrap();
    let labels: Vec<Value> = journal[..first]
        .iter()
        .filter(|v| v["type"] == "started")
        .cloned()
        .collect();
    let restarted = labels
        .iter()
        .filter(|l| !before.contains(&l["label"].as_str().unwrap().to_string()));
    let lines: Vec<Value> = restarted
        .cloned()
        .chain(journal[first..second].to_vec())
        .collect();
    s.journal(next, &lines);
    s.age(RUN, 90);
    s.record(next, json!({ "status": "killed", "script": first_script }));
    s.resume(
        0,
        &[next, &format!("{} answers taken over", answers(second))],
    );
    let after = have(&s.written_of(next));
    assert!(before.iter().all(|l| after.contains(l)));
    assert!(s.starts_of(next).iter().all(|l| !after.contains(l)));

    // By name also the earlier one.
    s.resume_with(
        &["--run", RUN],
        0,
        &[RUN, "wf_0f is newer, and its answers are not used"],
    );
    assert_eq!(have(&s.written()), before);
}

#[test]
fn claude_code_s_folder_comes_from_its_own_variable() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA")]);
    let mut program = s.w.program(&s.w.root, &["resume", WAVE]);
    finish(spawn(program.env("CLAUDE_CONFIG_DIR", s.claude())))
        .expect(0, &["build PA (it was cut off)"]);
}

/// What the program and the viewer know a run of this wave by.
#[test]
fn labels_come_from_the_agents_own_files_too_and_a_foreign_one_hides_nothing() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "args": s.args }));
    let bare = |id: &str| json!({ "type": "started", "agentId": id });
    s.journal(
        RUN,
        &[bare("a1"), answered("a1", built()), bare("a2"), bare("a3")],
    );
    for (id, label) in [
        ("a1", "build PA"),
        ("a2", "tidy up"),
        ("a3", "check PA all"),
    ] {
        let file = s.run_dir(RUN).join(format!("agent-{id}.meta.json"));
        write(&file, &json!({ "description": label }).to_string());
    }
    s.age(RUN, 60);
    s.resume(
        0,
        &[
            "1 answer taken over: build PA",
            "starts again: check PA all (it was cut off)",
        ],
    );
}

#[test]
fn a_newer_run_is_asked_too_whichever_was_named() {
    let s = Stopped::small();
    let lane = s.w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "// half\n");
    for run in [RUN, NEXT] {
        s.launched(run, json!({ "args": s.args }));
        s.journal(run, &[started("a1", "build PA")]);
    }
    s.age(RUN, 90);
    let untouched = || {
        assert_eq!(
            s.w.git(&lane, &["status", "--porcelain"]),
            "?? src/new.rs",
            "nothing was committed"
        );
        assert!(!s.script().exists());
    };
    let older = &["--run", RUN];
    s.age(NEXT, 3);
    s.resume_with(older, 1, &["wf_0f still changes"]);
    untouched();
    s.age(NEXT, 60);
    s.record(
        NEXT,
        json!({ "status": "completed", "args": s.args, "result": { "done": true } }),
    );
    s.resume_with(older, 1, &["the newer run wf_0f of this wave is done"]);
    untouched();
    // Cut off, it may have said the same.
    let record = s.sessions().join("s1/workflows/wf_0f.json");
    write(&record, "{ \"status\": \"compl");
    s.resume_with(older, 1, &["cannot be read", record.to_str().unwrap()]);
    untouched();
    s.record(NEXT, json!({ "status": "killed", "args": s.args }));
    s.resume_with(older, 0, &["wf_0f is newer, and its answers are not used"]);
}

#[test]
fn every_newer_run_is_asked_whether_it_is_at_work() {
    let s = Stopped::small();
    // The run that changed last has ended, and the one before it has not.
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA")]);
    s.age(RUN, 3);
    s.launched(NEXT, json!({ "args": s.args }));
    s.journal(NEXT, &[started("b1", "build PA")]);
    s.age(NEXT, 2);
    s.record(NEXT, json!({ "status": "killed", "args": s.args }));
    s.resume(1, &[&format!("{RUN} still changes")]);
    assert!(!s.script_of(NEXT).exists());
}

#[test]
fn a_newer_run_that_has_not_started_an_agent_is_passed_over_once_it_is_quiet() {
    let s = Stopped::small();
    let lane = s.w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "// half\n");
    s.launched(RUN, json!({ "args": s.args }));
    let lines = [
        started("a1", "build PA"),
        answered("a1", built()),
        started("a2", "check PA all"),
    ];
    s.journal(RUN, &lines);
    s.age(RUN, 90);
    s.launched(NEXT, json!({ "args": s.args }));
    // It has begun a moment ago, and nothing is written yet.
    std::fs::create_dir(s.run_dir(NEXT)).unwrap();
    s.resume(1, &["wf_0f still changes"]);
    assert_eq!(s.w.git(&lane, &["status", "--porcelain"]), "?? src/new.rs");
    assert!(!s.script().exists());
    s.journal(NEXT, &[json!({ "type": "launched" })]);
    s.resume(0, &[RUN, "1 answer taken over: build PA"]);
}

#[test]
fn each_run_has_a_script_of_its_own_that_a_later_one_leaves_alone() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA"), answered("a1", built())]);
    s.age(RUN, 90);
    s.resume(0, &[]);
    let first = std::fs::read_to_string(s.script()).unwrap();
    // The next run is started from that file and has no record; only the file says what it took over.
    s.launched(NEXT, json!({ "scriptPath": s.script() }));
    s.journal(
        NEXT,
        &[
            started("b1", "check PA all"),
            answered("b1", a_finding()),
            started("b2", "fix PA"),
        ],
    );
    let both = "2 answers taken over: build PA, check PA all";
    // Left by a run that was stopped while it wrote.
    let beside = s.script_of(NEXT).with_extension("new");
    write(&beside, "half");
    for _ in 0..2 {
        s.resume(0, &[NEXT, both]);
        assert_eq!(std::fs::read_to_string(s.script()).unwrap(), first);
    }
    assert!(!beside.exists());
    let mode = std::fs::metadata(s.script_of(NEXT)).unwrap().permissions();
    assert_eq!(mode.mode() & 0o777, 0o600, "it holds what agents said");
    assert_eq!(s.starts_of(NEXT), ["fix PA"]);
}

/// The build rules and the points of the checker for upkeep are those of the base, also after a stop, and a run that an earlier
/// version started knew neither of them nor of programs.
#[test]
fn a_run_of_an_earlier_version_goes_on_from_its_base() {
    let s = Stopped::small();
    let mut old = s.args.clone();
    let all = old.as_object_mut().unwrap();
    for new in ["programs", "has_build_rules", "has_upkeep"] {
        assert!(all.remove(new).is_some(), "{new}");
    }
    s.launched(RUN, json!({ "args": old }));
    s.journal(RUN, &[started("a1", "build PA"), answered("a1", built())]);
    s.w.write("factory/BUILD-RULES.md", "# Rules\n\n1. **New.** x\n");
    s.w.commit("Agree on a rule while the wave stands still");
    s.resume(0, &["1 answer taken over: build PA"]);
    let written = s.written();
    assert_eq!(written["base"], s.args["base"]);
    assert_eq!(
        (&written["programs"], &written["has_build_rules"]),
        (&json!([]), &json!(true))
    );
    assert_eq!(written["has_upkeep"], true);
    assert!(s.starts().contains(&"check PA all".to_string()));
}

#[test]
fn a_record_ends_a_run_only_when_it_is_the_last_word() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "args": s.args }));
    s.journal(RUN, &[started("a1", "build PA")]);
    s.age(RUN, 0);
    s.record(RUN, json!({ "status": "killed", "args": s.args }));
    let written = |seconds: u64| {
        let file = s.sessions().join(format!("s1/workflows/{RUN}.json"));
        let file = std::fs::File::options().append(true).open(file).unwrap();
        let then = SystemTime::now() - Duration::from_secs(seconds);
        file.set_modified(then).unwrap();
    };
    // It was taken up again with the tool's own resume, and the record is that of the time before.
    written(60);
    s.resume(1, &["still changes"]);
    // A few files come a moment after the record.
    written(2);
    s.resume(0, &["build PA (it was cut off)"]);
}

#[test]
fn what_does_not_fit_into_a_script_is_said() {
    let lanes = [("PA", "src/a.rs"), ("FE", "src/b.rs")];
    let s = Stopped::new("full", &lanes);
    s.launched(RUN, json!({ "args": s.args }));
    let map = |id| answered(id, json!({ "map": "m".repeat(300_000) }));
    let mut lines = vec![
        started("a1", "scout PA"),
        started("a2", "scout FE"),
        map("a1"),
        map("a2"),
        started("a3", "build PA"),
        answered("a3", built()),
    ];
    s.journal(RUN, &lines);
    let gone = "so these maps were left out; their builders have answered: scout PA\n";
    s.resume(0, &[gone, "3 answers taken over"]);
    lines[5] = json!({ "type": "failed", "agentId": "a3" });
    s.journal(RUN, &lines);
    s.resume(0, &["scout PA (its map is too large)"]);

    // A lens that was lost while the work went on.
    let lost = [
        started("b1", "check PA safety"),
        json!({ "type": "failed", "agentId": "b1" }),
        started("b2", "fix PA"),
        answered("b2", built()),
    ];
    lines[5] = answered("a3", built());
    s.journal(RUN, &[&lines[2..], &lost[..]].concat());
    s.resume(
        0,
        &["stays lost, because the work went on without it: check PA safety, check PA safety retry"],
    );
}

#[test]
fn a_run_that_cannot_be_taken_over_leaves_the_way_to_start_again() {
    let s = Stopped::small();
    s.launched(RUN, json!({ "args": s.args }));
    let mut large = built();
    large["summary"] = "s".repeat(600_000).into();
    s.journal(
        RUN,
        &[
            started("a1", "build PA"),
            answered("a1", large),
            started("a2", "fix PA"),
        ],
    );
    let lane = s.w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "// half\n");
    let plan = s.w.state().join(format!("results/{WAVE}/wave.json"));
    let said = s.resume(
        1,
        &[
            "cannot be taken over",
            "is committed there",
            "goes on from what is on its branch",
            "start the wave with its stored arguments",
            plan.to_str().unwrap(),
        ],
    );
    assert!(plan.is_file() && !s.script().exists(), "{said}");
    let subject = s.w.git(&lane, &["log", "-1", "--format=%s"]);
    assert!(subject.starts_with("WIP: fix PA"), "{subject}");
}
