//! `slot`, and cargo sent through it by `shell`.

use super::{holds, list, protected, protected_in, ran, runtime, shell, shows};
use crate::harness::{Ran, World, finish, pid_in, runs, send, spawn, wait_for, write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const PROGRAM: &str = env!("CARGO_BIN_EXE_wave-factory");

/// A line with cargo, which finds no settings and no crates of the developer.
fn cargo(w: &World, line: &str) -> Command {
    let mut command = shell(w, line);
    command
        .env("CARGO_HOME", w.dir.path().join("cargo"))
        .env("CARGO_NET_OFFLINE", "true");
    command
}

fn started(w: &World, name: &str) -> bool {
    w.dir.path().join(format!("{name}.pid")).exists()
}

/// Waits until that many stand in the queue: only then the next one is behind them.
#[track_caller]
fn waiting(w: &World, n: usize) {
    shows(w, &[&format!(", {n} waiting")]);
    // The first of them has the queue's lock, the others wait for it in the kernel.
    let line = runtime(w).join("queue.lock");
    let inode = std::os::unix::fs::MetadataExt::ino(&line.metadata().unwrap());
    wait_for("the kernel's list", || {
        let locks = std::fs::read_to_string("/proc/locks").unwrap();
        let blocked = locks
            .lines()
            .filter(|l| l.contains("->") && l.contains(&format!(":{inode} ")));
        (blocked.count() + 1 >= n).then_some(())
    });
}

/// A package that needs no other one.
fn package(folder: &Path, files: &[(&str, &str)]) {
    write(
        &folder.join("Cargo.toml"),
        "[package]\nname = \"tiny\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[workspace]\n",
    );
    for (name, text) in files {
        write(&folder.join(name), text);
    }
}

/// A wrapper or a runner that writes down when a program starts and ends.
fn notes(w: &World, name: &str) -> (PathBuf, PathBuf) {
    let (script, log) = (
        w.dir.path().join(name),
        w.dir.path().join(format!("{name}.log")),
    );
    let text = format!(
        "case \"$*\" in *-vV*|*___*) exec \"$@\";; esac\n\
         echo \"start $*\" >> '{0}'; sleep 0.05; \"$@\"; code=$?; echo end >> '{0}'; exit $code",
        log.display()
    );
    w.script(&script, &text);
    (script, log)
}

/// How many ran at the same time at most, and how many there were.
fn most(log: &Path) -> (i32, usize) {
    let text = std::fs::read_to_string(log).unwrap();
    let (mut now, mut most) = (0, 0);
    for line in text.lines() {
        now += if line == "end" { -1 } else { 1 };
        most = most.max(now);
    }
    assert_eq!(now, 0, "each has ended:\n{text}");
    (most, text.lines().filter(|l| *l != "end").count())
}

#[test]
fn two_cargos_together_never_have_more_than_the_slots() {
    let w = protected("slots = 2\nreserve_gb = 0");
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
    let key = format!(
        "CARGO_TARGET_{}_UNKNOWN_LINUX_GNU_RUNNER",
        std::env::consts::ARCH.to_uppercase()
    );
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
    let (mut first, _) = holds(&w, "first");
    let program = pid_in(&w.dir.path().join("first.pid"));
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
    wait_for("the end of the killed one's program", || {
        (!runs(program)).then_some(())
    });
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

#[test]
fn without_room_nothing_new_starts_but_one_always_does() {
    let kb = |name: &str| -> u64 {
        let text = std::fs::read_to_string("/proc/meminfo").unwrap();
        let line = text.lines().find(|l| l.starts_with(name)).unwrap();
        line.split_whitespace().nth(1).unwrap().parse().unwrap()
    };
    // As much as may be asked for: a computer that runs this test has less free.
    let reserve = (kb("MemTotal:") * 1024).div_ceil(1 << 30) - 1;
    if kb("MemAvailable:") >> 20 >= reserve {
        eprintln!("not tested: nearly all of this computer's memory is free");
        return;
    }
    let w = protected(&format!("slots = 8\nreserve_gb = {reserve}"));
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
fn a_question_and_cargo_run_need_no_slot() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let main = "fn main() { println!(\"it runs\") }\n";
    package(
        &w.root,
        &[("src/main.rs", main), ("examples/shown.rs", main)],
    );
    ran(&mut cargo(&w, "cargo build -q --bins --examples")).expect(0, &[]);
    let (holder, go) = holds(&w, "holder");
    pid_in(&w.dir.path().join("holder.pid"));
    // Everything is built, so cargo only asks rustc and starts the program.
    for line in ["cargo run -q", "cargo run -q --example shown"] {
        finish(spawn(&mut cargo(&w, line))).expect(0, &["it runs"]);
    }
    let link = runtime(&w).join("rustc-slot");
    for question in ["-vV", "--print=cfg"] {
        let mut command = w.program(&w.root, &["slot", "rustc", question]);
        finish(spawn(&mut command)).expect(0, &[]);
        let mut called = Command::new(&link);
        w.prepare(called.current_dir(&w.root).args(["rustc", question]));
        finish(spawn(&mut called)).expect(0, &[]);
    }
    std::fs::write(go, "").unwrap();
    finish(holder).expect(0, &[]);
}

#[test]
fn a_test_that_starts_cargo_has_one_slot_for_all_of_it() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let test = "#[test]\nfn builds() {\n    let done = std::process::Command::new(\"cargo\")\n        \
                .args([\"test\", \"-q\"]).current_dir(\"inner\").status().unwrap();\n    assert!(done.success());\n}\n";
    package(&w.root, &[("src/lib.rs", ""), ("tests/it.rs", test)]);
    package(
        &w.root.join("inner"),
        &[("src/lib.rs", "#[test]\nfn inner() {}\n")],
    );
    finish(spawn(&mut cargo(&w, "cargo test -q --test it"))).expect(0, &["1 passed"]);
}

#[test]
fn clippy_and_doc_tests_go_through_the_queue_with_what_was_set() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let lib = "/// ```\n/// assert_eq!(tiny::two(), 2);\n/// ```\npub fn two() -> u8 {\n    2\n}\n";
    let (wrapper, compiled) = notes(&w, "wrapper");
    let (runner, tested) = notes(&w, "runner");
    let config = format!(
        "[build]\nrustc-wrapper = \"{}\"\n[target.'cfg(unix)']\nrunner = [\"{}\"]\n",
        wrapper.display(),
        runner.display()
    );
    package(
        &w.root,
        &[("src/lib.rs", lib), (".cargo/config.toml", &config)],
    );
    finish(spawn(&mut cargo(&w, "cargo clippy -q"))).expect(0, &[]);
    let text = std::fs::read_to_string(&compiled).unwrap();
    assert!(
        text.contains("clippy-driver") && text.contains("--crate-name tiny"),
        "{text}"
    );
    finish(spawn(&mut cargo(&w, "cargo test -q --doc"))).expect(0, &["1 passed"]);
    let text = std::fs::read_to_string(&tested).unwrap();
    assert!(text.contains("rust_out"), "{text}");
    // A wrapper that is taken away for one command is away.
    std::fs::remove_file(&compiled).unwrap();
    write(&w.root.join("src/lib.rs"), "");
    let mut without = cargo(&w, "cargo build -q");
    finish(spawn(without.env("RUSTC_WRAPPER", ""))).expect(0, &[]);
    assert!(!compiled.exists());
}

#[test]
fn a_program_in_a_slot_ends_as_it_would_alone() {
    let w = protected("");
    let slot = |script: &str| -> Command { w.program(&w.root, &["slot", "sh", "-c", script]) };
    let ended = ran(&mut slot("echo out; echo err >&2; exit 7"));
    assert_eq!(
        (ended.out.as_str(), ended.err.as_str(), ended.code),
        ("out\n", "err\n", 7)
    );
    let status = slot("kill -SEGV $$").status().unwrap();
    assert_eq!(
        std::os::unix::process::ExitStatusExt::signal(&status),
        Some(libc::SIGSEGV)
    );
    // A shell says 128 and the number, as always; without a full slice there is no word about memory.
    let line = format!("{PROGRAM} slot sh -c 'kill -KILL $$'; echo $?");
    let killed = ran(&mut shell(&w, &line)).expect(0, &["137\n"]);
    assert!(
        !killed.err.contains("memory limit. The code"),
        "{}",
        killed.err
    );

    // A signal to the one that waits reaches the program.
    let ready = w.dir.path().join("ready");
    let script = format!(
        "trap 'echo asked; exit 5' TERM; echo $$ > '{}'; while :; do sleep 0.02; done",
        ready.display()
    );
    let child = spawn(&mut slot(&script));
    let program = pid_in(&ready);
    assert_ne!(program, child.id());
    send(child.id(), "TERM");
    finish(child).expect(5, &["asked"]);

    let adj = ran(&mut slot("cat /proc/self/oom_score_adj; ulimit -c")).out;
    let first: i32 = adj.lines().next().unwrap().parse().unwrap();
    assert!(first >= 800, "a build is the first to go: {first}");
    ran(&mut w.program(&w.root, &["slot", "/nowhere/program"])).expect(2, &["cannot start"]);
}

#[test]
fn a_slot_ends_with_its_program_and_a_waiting_one_with_its_cargo() {
    let w = protected("slots = 1\nreserve_gb = 0");
    // What a program leaves running has no slot.
    let daemon = w.dir.path().join("daemon");
    let script = format!(
        "setsid sleep 60 >/dev/null 2>&1 & echo $! > '{}'",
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

#[test]
fn a_project_with_a_space_in_its_path_builds() {
    let w = protected_in("My Project", "slots = 2");
    package(&w.root, &[("src/lib.rs", "#[test]\nfn t() {}\n")]);
    let done: Ran = finish(spawn(&mut cargo(&w, "cargo test -q")));
    done.expect(0, &["1 passed"]);
}
