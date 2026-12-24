use crate::harness::{
    PLAIN, World, finish, finish_within, pid_in, runs, send, until, wait_for, write,
};
use std::time::{Duration, Instant};

const WAVE: &str = "001-parser";

fn steps(part: &str, steps: &[(&str, &str)]) -> String {
    steps
        .iter()
        .map(|(name, run)| format!("[[gate.{part}]]\nname = \"{name}\"\nrun = '''{run}'''\n"))
        .collect()
}

#[test]
fn a_green_run_is_recorded() {
    let w = World::new(&steps("a", &[("tests", "echo tested"), ("lint", "true")]));
    let ran = w.run(&["gate", "a", "--wave", WAVE]).expect(0, &["tested"]);
    assert!(
        ran.last_line().starts_with("GREEN: ")
            && ran.last_line().ends_with("001-parser/gate-a/run.json")
    );
    let r = w.record("001-parser/gate-a");
    assert_eq!(
        (r["part"].as_str(), r["wave"].as_str(), r["branch"].as_str()),
        (Some("a"), Some("001-parser"), Some("main"))
    );
    assert_eq!(r["commit"], w.git(&w.root, &["rev-parse", "HEAD"]));
    assert_eq!(
        (r["exit"].as_i64(), r["dirty"].as_bool()),
        (Some(0), Some(false))
    );
    assert!(r["end"].as_u64().unwrap() >= r["start"].as_u64().unwrap());
    let names: Vec<&str> = r["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["known reds", "notes", "tests", "lint"]);
    assert_eq!(r["steps"][2]["run"], "echo tested");
}

#[test]
fn every_step_runs_after_a_red_one_and_each_run_has_its_folder() {
    let w = World::new(&steps(
        "a",
        &[("bad", "echo seen; exit 7"), ("later", "echo later")],
    ));
    for run in ["gate-a", "gate-a-2"] {
        let ran = w.run(&["gate", "a", "--wave", WAVE]).expect(1, &["later"]);
        assert!(
            ran.last_line()
                .starts_with("RED: gate part a: bad (exit 7)"),
            "{}",
            ran.out
        );
        let r = w.record(&format!("001-parser/{run}"));
        assert_eq!(
            (r["exit"].as_i64(), r["steps"][2]["exit"].as_i64()),
            (Some(1), Some(7))
        );
        assert_eq!(r["steps"][3]["exit"], 0);
    }
}

#[test]
fn a_warning_makes_the_gate_red() {
    let w = World::new(&steps(
        "a",
        &[("tests", "echo 'warning: field is never read'")],
    ));
    w.run(&["gate", "a", "--wave", WAVE])
        .expect(1, &["RED", "tests (1 warning)"]);
    assert_eq!(w.record("001-parser/gate-a")["steps"][2]["warnings"], 1);
}

#[test]
fn all_runs_both_parts_with_a_record_each() {
    let config = steps("a", &[("fast", "exit 1")]) + &steps("b", &[("slow", "echo slow one")]);
    let w = World::new(&config);
    w.run(&["gate", "all", "--wave", WAVE])
        .expect(1, &["slow one", "RED"]);
    assert_eq!(w.record("001-parser/gate-a")["exit"], 1);
    assert_eq!(w.record("001-parser/gate-b")["exit"], 0);
}

#[test]
fn output_that_is_no_text_goes_through() {
    let w = World::new(&steps(
        "a",
        &[("odd", r"printf 'a\377b\n\001\033[31mred\n'")],
    ));
    w.run(&["gate", "a", "--wave", WAVE])
        .expect(0, &["a\u{fffd}b", "  red\n"]);
    let log = std::fs::read(w.state().join("results/001-parser/gate-a/run.log")).unwrap();
    assert!(
        log.windows(3).any(|b| b == b"a\xffb"),
        "the log keeps the bytes"
    );
}

#[test]
fn long_output_is_cut_on_the_terminal_and_whole_in_the_log() {
    let w = World::new(&steps("a", &[("long", "seq 1000 1999; exit 1")]));
    let ran = w
        .run(&["gate", "a", "--wave", WAVE])
        .expect(1, &["  1000\n", "  1999\n"]);
    assert!(
        !ran.out.contains("  1500\n"),
        "the middle is only in the log"
    );
    let log = std::fs::read_to_string(w.state().join("results/001-parser/gate-a/run.log")).unwrap();
    assert!(log.contains("\n1500\n"));
}

#[test]
fn a_dirty_tree_is_refused_and_one_made_dirty_is_red() {
    let w = World::new(&steps("a", &[("writes", "echo x > left-over")]));
    w.run(&["gate", "a", "--wave", WAVE])
        .expect(1, &["RED", "the run changed the worktree", "left-over"]);
    assert_eq!(w.record("001-parser/gate-a")["dirty"], true);
    w.run(&["gate", "a", "--wave", WAVE])
        .expect(1, &["uncommitted changes", "left-over"]);
    assert!(
        !w.state().join("results/001-parser/gate-a-2").exists(),
        "a refused run leaves no record"
    );
}

#[test]
fn too_little_space_is_refused() {
    let w = World::new(PLAIN);
    let config = std::fs::read_to_string(w.root.join("wave-factory.toml")).unwrap();
    w.write(
        "wave-factory.toml",
        &config.replace("min_free_gb = 0", "min_free_gb = 9000000"),
    );
    w.commit("A large demand");
    w.run(&["gate", "a", "--wave", WAVE]).expect(
        1,
        &[
            "9000000",
            &format!("GB free on the disk of {} and ", w.root.display()),
            &format!("GB free on the disk of {},", w.state().display()),
        ],
    );
}

#[test]
fn a_bad_table_of_known_reds_is_red() {
    let w = World::new(PLAIN);
    w.write("factory/KNOWN-REDS.md", "# nothing\n");
    w.commit("No table");
    w.run(&["gate", "a", "--wave", WAVE])
        .expect(1, &["no table", "known reds (exit 1)", "tested"]);
}

#[test]
fn a_part_without_steps_and_a_bad_name_are_wrong_use() {
    let w = World::new(PLAIN);
    w.run(&["gate", "b", "--wave", WAVE])
        .expect(2, &["no [[gate.b]]"]);
    w.run(&["gate", "a", "--wave", "../x"])
        .expect(2, &["wave name"]);
    w.run(&["gate", "a"]).expect(2, &["--wave"]);
    World::new("")
        .run(&["gate", "all", "--wave", WAVE])
        .expect(2, &["nothing to run"]);
}

#[test]
fn a_signal_stops_the_whole_step_and_the_record_gets_its_end() {
    for (signal, name, exit) in [
        ("TERM", "TERM", 143),
        ("INT", "Ctrl-C", 130),
        ("QUIT", "Ctrl-\\", 131),
        ("HUP", "a closed terminal", 129),
    ] {
        // The step's grandchild would run for a minute; the step after it must not start.
        let hangs = "sleep 60 & echo $! > target/pid; wait";
        let w = World::new(&steps(
            "a",
            &[("hangs", hangs), ("never", "touch target/never")],
        ));
        std::fs::create_dir(w.root.join("target")).unwrap();
        let child = w.start(&["gate", "a", "--wave", WAVE]);
        let grandchild = pid_in(&w.root.join("target/pid"));
        assert!(runs(grandchild));
        send(child.id(), signal);
        let sent = Instant::now();
        let ran = finish(child).expect(exit, &[&format!("stopped by {name}")]);
        assert!(
            sent.elapsed() < Duration::from_secs(20),
            "it did not wait for the step's own end"
        );
        assert!(ran.last_line().starts_with("RED: "), "{}", ran.out);
        wait_for("the end of the grandchild", || {
            (!runs(grandchild)).then_some(())
        });
        let r = w.record("001-parser/gate-a");
        assert_eq!(r["exit"], exit);
        assert!(
            r["end"].is_u64() && r["steps"].as_array().unwrap().len() == 3,
            "{r}"
        );
        assert!(!w.root.join("target/never").exists());
    }
}

#[test]
fn a_process_a_step_leaves_behind_is_stopped() {
    let w = World::new(&steps(
        "a",
        &[("server", "sleep 60 & echo $! > target/pid")],
    ));
    std::fs::create_dir(w.root.join("target")).unwrap();
    w.run(&["gate", "a", "--wave", WAVE])
        .expect(0, &["left processes running"]);
    assert!(!runs(pid_in(&w.root.join("target/pid"))));
}

#[test]
fn a_gate_or_a_rerun_inside_another_is_refused_instead_of_waiting_for_ever() {
    let program = env!("CARGO_BIN_EXE_wave-factory");
    for again in [&format!("gate a --wave {WAVE}"), "reds rerun true"] {
        let w = World::new(&steps("a", &[("again", &format!("'{program}' {again}"))]));
        finish_within(w.start(&["gate", "a", "--wave", WAVE]), 20)
            .expect(1, &["wait for itself", "again (exit 2)"]);
    }
    let w = World::new(PLAIN);
    let outer = ["reds", "rerun", program, "gate", "a", "--wave", WAVE];
    finish_within(w.start(&outer), 20).expect(1, &["wait for itself", "real: "]);
}

#[test]
fn outside_of_a_lane_the_gate_runs_only_in_the_main_checkout() {
    let w = World::new(PLAIN);
    let other = w.dir.path().join("other");
    let add = ["worktree", "add", "--quiet", "--detach"];
    w.git(&w.root, &[&add[..], &[other.to_str().unwrap()]].concat());
    w.run_in(&other, &["gate", "a", "--wave", WAVE])
        .expect(1, &["RED: run `gate a` in the main checkout"]);
    assert!(!w.state().join("results").exists());
}

#[test]
fn the_record_grows_with_every_step_while_the_run_goes_on() {
    let waits = until("target/go");
    let w = World::new(&steps("a", &[("first", "true"), ("second", &waits)]));
    std::fs::create_dir(w.root.join("target")).unwrap();
    let child = w.start(&["gate", "a", "--wave", WAVE]);
    let file = w.state().join("results/001-parser/gate-a/run.json");
    let record = wait_for("the record of the first step", || {
        let text = std::fs::read_to_string(&file).ok()?;
        let record: serde_json::Value = serde_json::from_str(&text).unwrap();
        (record["steps"].as_array()?.len() == 3).then_some(record)
    });
    assert_eq!(record["steps"][2]["name"], "first");
    assert!(record["end"].is_null() && record["exit"].is_null());
    w.write("target/go", "");
    finish(child).expect(0, &[]);
}

#[test]
fn nobody_else_can_read_what_a_run_leaves() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::new(PLAIN);
    let state = w.state();
    let closed = || std::fs::metadata(&state).unwrap().permissions().mode() & 0o077 == 0;
    w.run(&["gate", "a", "--wave", WAVE]).expect(0, &[]);
    assert!(closed());
    // One that an older version or a person has opened is closed again.
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o755)).unwrap();
    w.run(&["reds", "rerun", "true"]).expect(0, &[]);
    assert!(closed());
}

#[test]
fn an_agent_runs_only_part_a_of_the_wave_s_result() {
    let w = World::new(&(PLAIN.to_string() + &steps("b", &[("slow", "true")])));
    w.plan(
        "001-parser",
        "lean",
        &[("PA", "src/a.rs"), ("PB", "src/b.rs")],
    )
    .expect(0, &[]);
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(0, &[]);
    w.run(&[
        "worktree",
        "add",
        "IN",
        "001-parser",
        "main",
        "--integrator",
    ])
    .expect(0, &[]);
    let (lane, joined) = (
        w.worktree("001-parser", "PA"),
        w.worktree("001-parser", "IN"),
    );
    let gate = |part| ["gate", part, "--wave", WAVE];
    w.run_as_agent(&joined, &gate("a")).expect(0, &["GREEN"]);
    for part in ["b", "all"] {
        w.run_as_agent(&joined, &gate(part))
            .expect(1, &["the desk's alone", "build PA"]);
        w.run_in(&joined, &gate(part)).expect(0, &["GREEN"]);
    }
    w.run_as_agent(&w.root, &gate("a"))
        .expect(1, &["the desk's alone"]);
    // Not even the desk tests a lane that is not the result.
    w.run_in(&lane, &gate("a"))
        .expect(1, &["where the wave's result is"]);
    w.run_in(&joined, &["gate", "a", "--wave", "002-other"])
        .expect(1, &[&format!("worktree of wave {WAVE}")]);
}

#[test]
fn the_only_lane_of_a_small_wave_is_its_result() {
    let w = World::new(PLAIN);
    w.plan("001-parser", "small", &[("PA", "src/")])
        .expect(0, &[]);
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(0, &[]);
    let lane = w.worktree("001-parser", "PA");
    w.run_as_agent(&lane, &["gate", "a", "--wave", WAVE])
        .expect(0, &["GREEN"]);
    assert_eq!(
        w.record("001-parser/gate-a")["branch"],
        "lane/PA-001-parser"
    );
}

#[test]
fn the_gate_runs_the_steps_of_the_worktree_it_is_in() {
    let w = World::new(PLAIN);
    w.run(&[
        "worktree",
        "add",
        "IN",
        "001-parser",
        "main",
        "--integrator",
    ])
    .expect(0, &[]);
    let joined = w.worktree("001-parser", "IN");
    let config = std::fs::read_to_string(joined.join("wave-factory.toml")).unwrap();
    write(
        &joined.join("wave-factory.toml"),
        &config.replace("echo tested", "echo tested anew"),
    );
    w.commit_in(&joined, "Another step");
    w.run_in(&joined, &["gate", "a", "--wave", WAVE])
        .expect(0, &["tested anew"]);
}
