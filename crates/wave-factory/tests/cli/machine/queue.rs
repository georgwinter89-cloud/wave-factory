//! Who gets a slot and when, and that nobody waits for ever.

mod paused;

use super::{
    PROGRAM, cargo, computes, holds, host_target, list, most, notes, package, protected, ran,
    runner_key, runtime, shows, waits,
};
use crate::harness::{World, finish, finish_within, pid_in, runs, send, spawn, wait_for, write};
use std::process::Command;
use std::time::Duration;

fn started(w: &World, name: &str) -> bool {
    w.dir.path().join(format!("{name}.pid")).exists()
}

/// Waits until that many stand in the queue: only then the next one is behind them.
#[track_caller]
fn waiting(w: &World, n: usize) {
    shows(w, &[&format!(", {n} waiting")]);
    // The first of them has the queue's lock, the others wait for it in the kernel.
    let line = runtime(w).join("queue.lock");
    wait_for("the kernel's list", || {
        (blocked_on(&line) + 1 >= n).then_some(())
    });
}

#[cfg(target_os = "linux")]
fn blocked_on(line: &std::path::Path) -> usize {
    let inode = std::os::unix::fs::MetadataExt::ino(&line.metadata().unwrap());
    let locks = std::fs::read_to_string("/proc/locks").unwrap();
    locks
        .lines()
        .filter(|l| l.contains("->") && l.contains(&format!(":{inode} ")))
        .count()
}

#[cfg(target_os = "macos")]
fn blocked_on(line: &std::path::Path) -> usize {
    crate::harness::have_open(line).saturating_sub(1)
}

#[test]
fn two_cargos_together_never_have_more_than_the_slots() {
    two_cargos_never_have_more_than_two_slots(protected("slots = 2\nreserve_gb = 0"));
}

#[cfg(target_os = "macos")]
#[test]
fn two_cargos_of_a_project_that_was_protected_by_command_never_have_more_than_the_slots() {
    let w = World::named("parser", crate::harness::PLAIN);
    write(&super::settings_file(&w), "slots = 2\nreserve_gb = 0\n");
    w.run(&["machine", "protect", w.root.to_str().unwrap()])
        .expect(0, &[]);
    two_cargos_never_have_more_than_two_slots(w);
}

fn two_cargos_never_have_more_than_two_slots(w: World) {
    let (wrapper, log) = notes(&w, "sccache");
    let other = w.root.parent().unwrap().join("other");
    for root in [&w.root, &other] {
        let members = ["a", "b", "c", "d"];
        write(
            &root.join("Cargo.toml"),
            "[workspace]\nresolver = \"3\"\nmembers = [\"a\", \"b\", \"c\", \"d\"]\n",
        );
        for name in members {
            let toml =
                format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
            write(&root.join(name).join("Cargo.toml"), &toml);
            write(&root.join(name).join("src/lib.rs"), "#[test]\nfn t() {}\n");
        }
    }
    let line = "cargo test -q --lib --workspace";
    let key = runner_key(&host_target());
    let both = [&w.root, &other].map(|root| {
        let mut command = cargo(&w, line);
        // The same script for both, so that tests count beside compilers.
        command
            .current_dir(root)
            .env("WAVE_FACTORY_PROJECT", &w.root);
        spawn(command.env("RUSTC_WRAPPER", &wrapper).env(&key, &wrapper))
    });
    for child in both {
        finish(child).expect(0, &["1 passed"]);
    }
    let (most, all) = most(&log);
    assert_eq!(
        all, 16,
        "a compiler and a test program for each crate, all through the wrapper that was set"
    );
    assert_eq!(most, 2);
}

#[test]
fn who_came_first_is_served_first_and_a_killed_one_gives_its_slot_back() {
    let w = protected("slots = 1\nreserve_gb = 0");
    // Its program would go on for longer than this test waits.
    let pid = w.dir.path().join("first.pid");
    let never = computes(&w, &w.dir.path().join("never"));
    let script = format!("echo $$ > '{}'; {never}", pid.display());
    let mut first = w.program(&w.root, &["slot", "sh", "-c", &script]);
    let mut first = spawn(first.env("WAVE_FACTORY_AGENT", "first"));
    let program = pid_in(&pid);
    let (second, second_go) = holds(&w, "second");
    waiting(&w, 1);
    let (mut gone, _) = holds(&w, "gone");
    waiting(&w, 2);
    let (last, last_go) = holds(&w, "last");
    waiting(&w, 3);
    let seen = shows(
        &w,
        &[
            "holds: parser, first: sh (pid ",
            "waits: parser, second: sh",
        ],
    );
    assert!(
        seen.contains(&format!("(pid {}, since", first.id())),
        "{seen}"
    );
    assert!(!started(&w, "second"));

    // One that is killed while it waits holds nobody up.
    send(gone.id(), "KILL");
    gone.wait().unwrap();
    send(first.id(), "KILL");
    first.wait().unwrap();
    pid_in(&w.dir.path().join("second.pid"));
    let gone = || (!runs(program)).then_some(());
    let ended = std::panic::catch_unwind(|| wait_for("the end of the killed one's program", gone));
    if ended.is_err() {
        send(program, "KILL");
    }
    ended.unwrap();
    assert!(!started(&w, "last") && !started(&w, "gone"));
    std::fs::write(second_go, "").unwrap();
    finish(second).expect(0, &[]);
    pid_in(&w.dir.path().join("last.pid"));
    std::fs::write(last_go, "").unwrap();
    finish(last).expect(0, &[]);
    let left = std::fs::read_dir(runtime(&w)).unwrap();
    let left = left.filter(|f| {
        f.as_ref()
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("wait-")
    });
    assert_eq!(left.count(), 0, "nobody's place in the queue stays");
}

/// Whoever is paused, with Ctrl-Z perhaps, waits for nobody's place but its own.
#[test]
fn one_that_is_paused_holds_nobody_up() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (first, first_go) = holds(&w, "first");
    pid_in(&w.dir.path().join("first.pid"));
    let (second, second_go) = holds(&w, "second");
    waiting(&w, 1);
    let (paused, paused_go) = holds(&w, "paused");
    waiting(&w, 2);
    let (last, last_go) = holds(&w, "last");
    waiting(&w, 3);
    send(paused.id(), "STOP");
    let done = std::panic::catch_unwind(|| {
        for (child, go, next) in [(first, first_go, "second"), (second, second_go, "last")] {
            std::fs::write(go, "").unwrap();
            finish(child).expect(0, &[]);
            pid_in(&w.dir.path().join(format!("{next}.pid")));
        }
        assert!(!started(&w, "paused"));
    });
    send(paused.id(), "CONT");
    done.unwrap();
    for (child, go) in [(last, last_go), (paused, paused_go)] {
        std::fs::write(go, "").unwrap();
        finish(child).expect(0, &[]);
    }
}

#[cfg(target_os = "linux")]
fn memory_in_kb() -> (u64, u64) {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap();
    let kb = |name: &str| -> u64 {
        let line = text.lines().find(|l| l.starts_with(name)).unwrap();
        line.split_whitespace().nth(1).unwrap().parse().unwrap()
    };
    (kb("MemTotal:"), kb("MemAvailable:"))
}

#[cfg(target_os = "macos")]
fn memory_in_kb() -> (u64, u64) {
    let said = |program: &str, args: &[&str]| {
        let out = Command::new(program).args(args).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let total: u64 = said("sysctl", &["-n", "hw.memsize"])
        .trim()
        .parse()
        .unwrap();
    let pages = said("vm_stat", &[]);
    let size: u64 = pages
        .split("page size of ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|size| size.parse().ok())
        .unwrap();
    let count = |name: &str| -> u64 {
        let line = pages.lines().find(|l| l.starts_with(name)).unwrap();
        line.rsplit(':')
            .next()
            .unwrap()
            .trim()
            .trim_end_matches('.')
            .parse()
            .unwrap()
    };
    let free = count("Pages free") + count("Pages inactive") + count("Pages purgeable");
    (total / 1024, free * size / 1024)
}

/// Settings that ask for as much free memory as may be asked for: a computer that runs these tests has less.
fn no_room() -> Option<String> {
    let (total, available) = memory_in_kb();
    let all = (total * 1024).div_ceil(1 << 30);
    if available >> 20 >= all - 1 {
        eprintln!("not tested: nearly all of this computer's memory is free");
        return None;
    }
    Some(format!("memory_gb = {all}\nreserve_gb = {}", all - 1))
}

/// A test holds a slot and waits for cargo's lock on a build folder; the cargo that has the lock waits for a slot. Its
/// three crates have to wait only once.
#[track_caller]
fn gets_out_of_a_standstill(settings: &str) {
    let w = protected(settings);
    let (ready, go) = (w.dir.path().join("test.pid"), w.dir.path().join("go"));
    let test = format!(
        "#[test]\nfn builds() {{\n    let done = std::process::Command::new(\"sh\")\n        \
         .args([\"-c\", r#\"{}; cargo build -q --release\"#]).status().unwrap();\n    assert!(done.success());\n}}\n",
        waits(&ready, &go)
    );
    let main = "fn main() {}\n";
    package(
        &w.root,
        &[
            ("src/lib.rs", ""),
            ("src/bin/one.rs", main),
            ("src/bin/two.rs", main),
            ("tests/it.rs", &test),
        ],
    );
    let first = spawn(&mut cargo(&w, "cargo test -q --test it"));
    pid_in(&ready);
    let second = spawn(&mut cargo(&w, "cargo build --release -j 1"));
    waiting(&w, 1);
    std::fs::write(go, "").unwrap();
    let start = std::time::Instant::now();
    let second = finish_within(second, 60).expect(0, &["Finished"]);
    finish_within(first, 60).expect(0, &["1 passed"]);
    let took = start.elapsed().as_secs();
    // cargo would keep a compiler's words and show them again at every later build. So the next command says them, once.
    let note = "did not get on";
    assert!(!second.err.contains(note), "{}", second.err);
    let again = ran(&mut cargo(&w, "cargo build --release -j 1")).expect(0, &["Finished"]);
    assert_eq!(again.err.matches(note).count(), 1, "{}", again.err);
    let again = ran(&mut cargo(&w, "cargo build --release -j 1")).expect(0, &["Finished"]);
    assert!(!again.err.contains(note), "{}", again.err);
    assert!(
        (5..30).contains(&took),
        "one wait of ten seconds and not three: {took} s"
    );
}

#[test]
fn a_test_that_waits_for_a_waiting_cargo_does_not_stop_everything() {
    gets_out_of_a_standstill("slots = 1\nreserve_gb = 0");
}

#[test]
fn nor_does_it_with_free_slots_and_too_little_memory() {
    if let Some(no_room) = no_room() {
        gets_out_of_a_standstill(&format!("slots = 16\n{no_room}"));
    }
}

/// A queue that cannot be used stops no build. The next command says so, once: a compiler's own words cargo repeats. When it
/// had worked in between it is said again.
#[test]
fn builds_go_on_without_the_queue_and_that_is_said() {
    let w = protected("slots = 1\nreserve_gb = 0");
    package(&w.root, &[("src/lib.rs", "")]);
    std::fs::create_dir_all(runtime(&w).join("queue.lock")).unwrap();
    let note = "compilers and tests do not wait for each other here: ";
    let build = || {
        let built = finish(spawn(&mut cargo(&w, "cargo build"))).expect(0, &["Finished"]);
        assert!(!built.err.contains(note), "{}", built.err);
    };
    build();
    let said = || w.run(&["machine"]).expect(0, &[]).err;
    let first = said();
    assert_eq!(first.matches(note).count(), 1, "{first}");
    assert!(first.contains("queue.lock"), "{first}");
    assert!(!said().contains(note));
    // It works for one build, and breaks again.
    let line = runtime(&w).join("queue.lock");
    std::fs::remove_dir(&line).unwrap();
    write(&w.root.join("src/lib.rs"), "pub fn a() {}\n");
    build();
    assert!(!said().contains(note));
    std::fs::remove_file(&line).unwrap();
    std::fs::create_dir(&line).unwrap();
    write(&w.root.join("src/lib.rs"), "pub fn a() {}\npub fn b() {}\n");
    build();
    let second = said();
    assert_eq!(second.matches(note).count(), 1, "{second}");
}

/// The owner's change reaches also those that wait already.
#[test]
fn more_and_fewer_slots_count_from_now_on() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let slots = |n: &str| w.run(&["machine", "set", "--slots", n]).expect(0, &[]);
    let (mut first, first_go) = holds(&w, "first");
    pid_in(&w.dir.path().join("first.pid"));
    let (second, second_go) = holds(&w, "second");
    waiting(&w, 1);
    slots("2");
    pid_in(&w.dir.path().join("second.pid"));
    assert!(first.try_wait().unwrap().is_none(), "it still has its slot");
    // Two run and one is allowed: when one of them ends there is no slot for a third.
    slots("1");
    let (third, third_go) = holds(&w, "third");
    waiting(&w, 1);
    std::fs::write(first_go, "").unwrap();
    finish(first).expect(0, &[]);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!started(&w, "third"));
    std::fs::write(second_go, "").unwrap();
    let second = finish(second).expect(0, &[]);
    assert_eq!(
        second.err, "",
        "it had a slot, and did not start for a standstill"
    );
    pid_in(&w.dir.path().join("third.pid"));
    std::fs::write(third_go, "").unwrap();
    finish(third).expect(0, &[]);
}

#[test]
fn without_room_nothing_new_starts_but_one_always_does() {
    let Some(no_room) = no_room() else {
        return;
    };
    let w = protected(&format!("slots = 8\n{no_room}"));
    let (first, first_go) = holds(&w, "first");
    pid_in(&w.dir.path().join("first.pid"));
    let (second, second_go) = holds(&w, "second");
    waiting(&w, 1);
    // Many looks of the one that waits.
    std::thread::sleep(Duration::from_millis(300));
    assert!(!started(&w, "second"));
    std::fs::write(first_go, "").unwrap();
    finish(first).expect(0, &[]);
    pid_in(&w.dir.path().join("second.pid"));
    // With room the next one starts beside it.
    list(&w, "slots = 8\nreserve_gb = 0");
    let (third, third_go) = holds(&w, "third");
    pid_in(&w.dir.path().join("third.pid"));
    for (child, go) in [(second, second_go), (third, third_go)] {
        std::fs::write(go, "").unwrap();
        finish(child).expect(0, &[]);
    }
}

#[test]
fn a_slot_ends_with_its_program_and_a_waiting_one_with_its_cargo() {
    let w = protected("slots = 1\nreserve_gb = 0");
    // What a program leaves running has no slot.
    let daemon = w.dir.path().join("daemon");
    let setsid = if cfg!(target_os = "macos") {
        "perl -MPOSIX -e 'POSIX::setsid(); exec \"sleep\", \"60\"'"
    } else {
        "setsid sleep 60"
    };
    let script = format!(
        "{setsid} >/dev/null 2>&1 & echo $! > '{}'",
        daemon.display()
    );
    ran(&mut w.program(&w.root, &["slot", "sh", "-c", &script])).expect(0, &[]);
    let left = pid_in(&daemon);
    assert!(runs(left));
    shows(&w, &["slots: 1, 0 held"]);
    send(left, "KILL");

    let (holder, go) = holds(&w, "holder");
    pid_in(&w.dir.path().join("holder.pid"));
    // As cargo starts it, which is then killed.
    let never = w.dir.path().join("never");
    let script = format!("'{PROGRAM}' slot touch '{}'; true", never.display());
    let mut command = Command::new("sh");
    w.prepare(command.current_dir(&w.root).args(["-c", &script]));
    let mut parent = spawn(&mut command);
    waiting(&w, 1);
    send(parent.id(), "KILL");
    parent.wait().unwrap();
    shows(&w, &[", 0 waiting"]);
    std::fs::write(go, "").unwrap();
    finish(holder).expect(0, &[]);
    assert!(!never.exists());
}
