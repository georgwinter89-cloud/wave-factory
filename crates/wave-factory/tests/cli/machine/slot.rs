//! `slot`, and cargo sent through it by `shell`.

mod given;
mod which;
mod wrapper;

use super::{
    PROGRAM, cargo, holds, link, list, most, notes, package, protected, protected_in, ran,
    settings_file, shell,
};
use crate::harness::{Ran, World, finish, pid_in, runs, send, spawn, wait_for, write};
use std::path::Path;
use std::process::Command;

/// Runs it without the queue and then with it, and tells it which: what cargo does alone is the measure.
fn without_and_with_the_queue(w: &World, mut run: impl FnMut(bool)) {
    write(&settings_file(w), "");
    run(false);
    list(w, "slots = 1\nreserve_gb = 0");
    run(true);
}

/// How many programs a script of [`notes`] has started.
fn count(log: &Path) -> usize {
    if log.exists() { most(log).1 } else { 0 }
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
    let link = link(&w, "rustc-slot");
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

/// cargo's settings may lie in a file that another one includes, or in the folder cargo was started in and not in that of
/// the workspace, or in the environment. A runner may have a condition that only the compiler knows.
#[test]
fn what_was_set_for_cargo_is_found_wherever_cargo_finds_it() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (included, included_log) = notes(&w, "included");
    let (nearer, nearer_log) = notes(&w, "nearer");
    let (runner, tested) = notes(&w, "runner");
    let include = format!(
        "[build]\nrustc-wrapper = \"{}\"\n[target.'cfg(target_has_atomic = \"8\")']\nrunner = \"{}\"\n\
         [target.'cfg(invented)']\nrunner = \"/nowhere/runner\"\n",
        included.display(),
        runner.display()
    );
    package(
        &w.root,
        &[
            ("src/lib.rs", "#[test]\nfn t() {}\n"),
            (
                ".cargo/config.toml",
                "include = [\"../inc/first.toml\", { path = \"../inc/last.toml\" }]\n",
            ),
            (
                "inc/first.toml",
                "[build]\nrustc-wrapper = \"/nowhere/wrapper\"\n",
            ),
            ("inc/last.toml", &include),
            (
                "sub/.cargo/config.toml",
                &format!("[build]\nrustc-wrapper = \"{}\"\n", nearer.display()),
            ),
        ],
    );
    finish(spawn(&mut cargo(&w, "cargo test -q --lib"))).expect(0, &["1 passed"]);
    assert_eq!((most(&included_log).1, most(&tested).1), (1, 1));
    finish(spawn(&mut cargo(&w, "cd sub && cargo build -q"))).expect(0, &[]);
    assert_eq!((most(&included_log).1, most(&nearer_log).1), (1, 1));
    // The environment counts before the files.
    let mut set = cargo(&w, "cargo build -q --release");
    set.env("CARGO_BUILD_RUSTC_WRAPPER", &nearer);
    finish(spawn(&mut set)).expect(0, &[]);
    assert_eq!((most(&included_log).1, most(&nearer_log).1), (1, 2));
}

/// Whether a runner under a condition holds depends on the compiler's flags, and cargo takes those from many places. Each
/// case runs without the queue as well: what cargo does is the measure.
#[test]
fn a_runner_whose_condition_hangs_on_the_flags_is_found() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (runner, log) = notes(&w, "runner");
    package(&w.root, &[("src/lib.rs", "#[test]\nfn t() {}\n")]);
    let host = super::host_target();
    let of_host = host.to_uppercase().replace('-', "_");
    let of_host = format!("CARGO_TARGET_{of_host}_RUSTFLAGS");
    let mine = "rustflags = [\"--cfg\", \"mine\"]\n";
    let target = format!("[target.{host}]\n{mine}");
    let target_other = target.replace("mine", "other");
    let build = format!("[build]\n{mine}");
    let other = "[build]\nrustflags = [\"--cfg\", \"other\"]\n";
    let condition = format!("[target.'cfg(unix)']\n{mine}");
    let none = ("NOTHING", "");
    let mut before = 0;
    for (case, own, home, (key, value), uses) in [
        (
            "the target's variable",
            "",
            "",
            (&*of_host, "--cfg mine"),
            true,
        ),
        ("two files", other, &*build, none, true),
        (
            "the target before the build's variable",
            &target,
            "",
            ("CARGO_BUILD_RUSTFLAGS", "--cfg other"),
            true,
        ),
        (
            "the build's variable beside a file",
            other,
            "",
            ("CARGO_BUILD_RUSTFLAGS", "--cfg mine"),
            true,
        ),
        (
            "the encoded variable before all",
            &target_other,
            "",
            ("CARGO_ENCODED_RUSTFLAGS", "--cfg\x1fmine"),
            true,
        ),
        ("a table with a condition", &condition, "", none, true),
        (
            "RUSTFLAGS before all",
            &target,
            "",
            ("RUSTFLAGS", ""),
            false,
        ),
        ("no such flag", other, "", none, false),
    ] {
        let runs = format!("[target.'cfg(mine)']\nrunner = \"{}\"\n", runner.display());
        write(&w.root.join(".cargo/config.toml"), &format!("{own}{runs}"));
        write(&w.dir.path().join("cargo/config.toml"), home);
        without_and_with_the_queue(&w, |protected| {
            let mut command = cargo(&w, "cargo test -q --lib");
            finish(spawn(command.env(key, value))).expect(0, &["1 passed"]);
            let now = count(&log);
            assert_eq!(
                now - before,
                usize::from(uses),
                "{case}, protected: {protected}"
            );
            before = now;
        });
    }
}

/// A path to the compiler in a variable begins at cargo's folder, and the tests of a member run in that of the member.
#[test]
fn a_compiler_with_a_path_is_asked_from_the_folder_of_cargo() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (runner, log) = notes(&w, "runner");
    write(
        &w.root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m\"]\nresolver = \"3\"\n",
    );
    let member = "[package]\nname = \"m\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
    write(&w.root.join("m/Cargo.toml"), member);
    write(&w.root.join("m/src/lib.rs"), "#[test]\nfn t() {}\n");
    let runs = format!("[target.'cfg(unix)']\nrunner = \"{}\"\n", runner.display());
    write(&w.root.join(".cargo/config.toml"), &runs);
    w.script(&w.root.join("compiler"), "exec rustc \"$@\"");
    let mut before = 0;
    for key in ["RUSTC", "CARGO_BUILD_RUSTC"] {
        without_and_with_the_queue(&w, |protected| {
            let mut command = cargo(&w, "cargo test -q -p m --lib");
            finish(spawn(command.env(key, "./compiler"))).expect(0, &["1 passed"]);
            let now = count(&log);
            assert_eq!(now - before, 1, "{key}, protected: {protected}");
            before = now;
        });
    }
}

/// A program that was built for musl cannot know from itself for which target cargo builds here. That matters only when there
/// is a runner, for whatever target.
#[test]
fn only_a_program_for_musl_asks_the_compiler_for_its_host_and_that_once() {
    let w = protected("slots = 1\nreserve_gb = 0");
    package(&w.root, &[("src/lib.rs", "#[test]\nfn t() {}\n")]);
    let (compiler, log) = (w.dir.path().join("compiler"), w.dir.path().join("asked"));
    // cargo asks the same, so only what comes from our runner counts.
    let text = format!(
        "[ \"$*\" != -vV ] || cat /proc/$PPID/comm >> '{}'; exec rustc \"$@\"",
        log.display()
    );
    w.script(&compiler, &text);
    let asked = || {
        let mut command = cargo(&w, "cargo test -q --lib");
        finish(spawn(command.env("RUSTC", &compiler))).expect(0, &["1 passed"]);
        let all = std::fs::read_to_string(&log).unwrap();
        all.lines().filter(|name| *name == "run-slot").count()
    };
    assert_eq!(asked(), 0, "no runner");
    let other = "[target.thumbv7em-none-eabihf]\nrunner = \"/nowhere/runner\"\n";
    write(&w.root.join(".cargo/config.toml"), other);
    let once = usize::from(cfg!(target_env = "musl"));
    assert_eq!((asked(), asked()), (once, once));
}

/// Usual for an agent of a protected session: it runs `wave-factory precheck`, and that sends cargo to the queue again.
#[test]
fn a_command_of_the_program_inside_a_line_builds_once_through_the_queue() {
    let w = protected("slots = 1\nreserve_gb = 0");
    package(&w.root, &[("src/lib.rs", "#[test]\nfn t() {}\n")]);
    let line = format!("'{PROGRAM}' shell -- 'cargo test -q --lib'");
    finish(spawn(&mut cargo(&w, &line))).expect(0, &["1 passed"]);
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

    #[cfg(target_os = "linux")]
    {
        let line = format!("trap '' HUP; exec '{PROGRAM}' slot grep SigIgn /proc/self/status");
        let ignored = ran(&mut shell(&w, &line)).expect(0, &[]).out;
        let ignored = ignored.trim().trim_start_matches("SigIgn:").trim();
        assert_eq!(
            u64::from_str_radix(ignored, 16).unwrap() & 1,
            1,
            "{ignored}"
        );
        let adj = ran(&mut slot("cat /proc/self/oom_score_adj; ulimit -c")).out;
        let first: i32 = adj.lines().next().unwrap().parse().unwrap();
        assert!(first >= 800, "a build is the first to go: {first}");
    }
    #[cfg(target_os = "macos")]
    {
        let says = "perl -e 'print $SIG{HUP} // q(default), q( ), $SIG{INT} // q(default)'";
        let line = format!("trap '' HUP; exec '{PROGRAM}' slot {says}");
        ran(&mut shell(&w, &line)).expect(0, &["IGNORE default"]);
    }
    ran(&mut w.program(&w.root, &["slot", "/nowhere/program"])).expect(2, &["cannot start"]);
}

fn with_the_words(marker: &str) -> usize {
    let listed = ran(Command::new("ps").args(["-axo", "command="]));
    listed
        .out
        .lines()
        .filter(|line| line.contains(marker))
        .count()
}

#[test]
fn a_killed_slot_ends_its_program_and_leaves_nothing_behind() {
    let w = protected("");
    let ready = w.dir.path().join("ready");
    let marker = w
        .dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let script = format!(
        "echo $$ > '{}'; while :; do sleep 0.02; done; : {marker}",
        ready.display()
    );
    let mut child = spawn(&mut w.program(&w.root, &["slot", "sh", "-c", &script]));
    let program = pid_in(&ready);
    assert!(with_the_words(&marker) >= 2);
    send(child.id(), "KILL");
    child.wait().unwrap();
    wait_for("the program to end with its slot", || {
        (!runs(program)).then_some(())
    });
    wait_for("nothing of the run to be left", || {
        (with_the_words(&marker) == 0).then_some(())
    });
}

#[test]
fn a_project_with_a_space_in_its_path_builds() {
    let w = protected_in("My Project", "slots = 2");
    package(&w.root, &[("src/lib.rs", "#[test]\nfn t() {}\n")]);
    let done: Ran = finish(spawn(&mut cargo(&w, "cargo test -q")));
    done.expect(0, &["1 passed"]);
}
