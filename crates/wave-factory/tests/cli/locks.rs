use crate::harness::{World, finish, first_word, pid_in, runs, send, until, wait_for};

const WAVE: &str = "001-parser";

/// A gate whose step runs until the file `go` is there.
fn waiting_world() -> World {
    let step = format!("echo $$ > target/pid; {}", until("target/go"));
    let w = World::new(&format!("[[gate.a]]\nname = \"waits\"\nrun = \"{step}\"\n"));
    std::fs::create_dir(w.root.join("target")).unwrap();
    w
}

#[test]
fn a_second_run_waits_and_says_for_whom() {
    let w = waiting_world();
    let first = w.start(&["gate", "a", "--wave", WAVE]);
    pid_in(&w.root.join("target/pid"));
    let mut second = w.start(&["gate", "a", "--wave", "002-lexer"]);
    let said = first_word(&mut second);
    assert!(
        said.contains(&format!("waiting for the gate: gate a of wave {WAVE}")),
        "{said}"
    );
    assert!(said.contains(&format!("pid {}", first.id())), "{said}");
    assert!(second.try_wait().unwrap().is_none(), "it waits");
    w.write("target/go", "");
    finish(first).expect(0, &["GREEN"]);
    finish(second).expect(0, &["GREEN"]);
    let (one, two) = (w.record("001-parser/gate-a"), w.record("002-lexer/gate-a"));
    assert!(
        two["start"].as_u64() >= one["end"].as_u64(),
        "one after the other"
    );
}

#[test]
fn a_killed_run_keeps_the_lock_only_as_long_as_its_children_live() {
    let w = waiting_world();
    let mut first = w.start(&["gate", "a", "--wave", WAVE]);
    let step = pid_in(&w.root.join("target/pid"));
    send(first.id(), "KILL");
    first.wait().unwrap();
    assert!(runs(step), "the step outlives its run");

    let mut second = w.start(&["gate", "a", "--wave", "002-lexer"]);
    let said = first_word(&mut second);
    assert!(said.contains("left running when it ended"), "{said}");
    assert!(said.contains(&step.to_string()), "{said}");
    assert!(second.try_wait().unwrap().is_none());

    // Now the lock's file still names the dead run, and nothing else is in the way.
    w.write("target/go", "");
    wait_for("the end of the step", || (!runs(step)).then_some(()));
    finish(second).expect(0, &["GREEN"]);
    let record = w.record("001-parser/gate-a");
    assert!(record["end"].is_null(), "a killed run has no end: {record}");
}

#[test]
fn a_run_that_waits_can_be_ended() {
    let w = waiting_world();
    let first = w.start(&["gate", "a", "--wave", WAVE]);
    pid_in(&w.root.join("target/pid"));
    let mut second = w.start(&["gate", "a", "--wave", "002-lexer"]);
    first_word(&mut second);
    send(second.id(), "INT");
    assert!(!second.wait().unwrap().success());
    assert!(!w.state().join("results/002-lexer").exists());
    w.write("target/go", "");
    finish(first).expect(0, &["GREEN"]);
}

#[test]
fn after_the_wait_the_worktree_is_read_anew() {
    let w = waiting_world();
    let first = w.start(&["gate", "a", "--wave", WAVE]);
    pid_in(&w.root.join("target/pid"));
    let mut second = w.start(&["gate", "a", "--wave", "002-lexer"]);
    first_word(&mut second);
    let config = std::fs::read_to_string(w.root.join("wave-factory.toml")).unwrap();
    w.write(
        "wave-factory.toml",
        &format!("{config}[[gate.a]]\nname = \"new\"\nrun = \"echo a new step\"\n"),
    );
    let head = w.commit("One more step");
    w.write("target/go", "");
    finish(first).expect(1, &["the run changed the worktree"]);
    finish(second).expect(0, &["a new step"]);
    assert_eq!(w.record("002-lexer/gate-a")["commit"], head);
}
