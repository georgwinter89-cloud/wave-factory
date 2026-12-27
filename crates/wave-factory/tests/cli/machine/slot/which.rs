//! Which of the processes above a test counts as its cargo. macOS ends a copy of its own shell at once, so what needs one is
//! for Linux alone.

use super::given::{copy_program, real_cargo, shell_named_cargo};
use super::{PROGRAM, cargo, count, link, notes, package, protected, ran, shell};
use crate::harness::{finish, spawn};
use std::path::Path;
use std::process::Command;

/// The outer cargo is known by its name, the one that works for the test only by what it is.
#[test]
fn a_cargo_of_another_name_counts_before_the_one_above_it() {
    let w = protected("slots = 1\nreserve_gb = 0");
    package(
        &w.root,
        &[
            ("src/lib.rs", "#[test]\nfn t() {}\n"),
            (".cargo/config.toml", "alias.strict = \"test --lib\"\n"),
        ],
    );
    let ((outer, outer_log), (inner, inner_log)) = (notes(&w, "outer"), notes(&w, "inner"));
    let copy = w.dir.path().join("cargo-1.99");
    copy_program(&real_cargo(), &copy);
    let given =
        |runner: &Path| format!("--config=target.'cfg(unix)'.runner='{}'", runner.display());
    let above = shell_named_cargo(&w);
    let line = format!(
        "'{PROGRAM}' shell -- \"'{}' $WORDS\"; exit $?",
        copy.display()
    );
    for (words, called) in [
        // Without a `--config` it is known only when its command is one that starts compilers.
        ("test -q --lib".to_string(), 0),
        ("t -q --lib".into(), 0),
        ("strict -q".into(), 0),
        (format!("test -q --lib \"{}\"", given(&inner)), 1),
    ] {
        let mut command = Command::new(&above);
        command.args(["-c", &line, "cargo", "test", &given(&outer)]);
        w.prepare(command.current_dir(&w.root));
        command.env("CARGO_HOME", w.dir.path().join("cargo"));
        finish(spawn(command.env("WORDS", &words))).expect(0, &["1 passed"]);
        assert_eq!(
            (count(&inner_log), count(&outer_log)),
            (called, 0),
            "{words}"
        );
    }
}

/// Its file does not say that it is a cargo, so only the variable can.
#[test]
#[cfg(target_os = "linux")]
fn the_program_that_the_variable_names_is_a_cargo() {
    let w = protected("slots = 1\nreserve_gb = 0");
    ran(&mut shell(&w, "true")).expect(0, &[]);
    let (runner, log) = notes(&w, "runner");
    let named = w.dir.path().join("cargo-1.99");
    copy_program(Path::new("/bin/sh"), &named);
    let line = format!(
        "'{}' /bin/echo it runs; exit $?",
        link(&w, "run-slot").display()
    );
    let given = format!("--config=target.'cfg(unix)'.runner='{}'", runner.display());
    for (variable, called) in [("/nowhere/cargo".as_ref(), 0), (named.as_path(), 1)] {
        let mut command = Command::new(&named);
        command.args(["-c", &line, "cargo", "test", &given]);
        w.prepare(command.current_dir(&w.root));
        ran(command.env("CARGO", variable)).expect(0, &["it runs"]);
        assert_eq!(count(&log), called, "{}", variable.display());
    }
}

/// Such as `cargo nextest`: it takes cargo's place and starts the tests itself. An option of its own that is called like one
/// of cargo's is no config.
#[test]
fn a_subcommand_that_starts_the_tests_is_no_cargo() {
    let w = protected("slots = 1\nreserve_gb = 0");
    ran(&mut shell(&w, "true")).expect(0, &[]);
    let run = link(&w, "run-slot").display().to_string();
    let starts = format!("'{run}' echo \"it runs with $*\"; exit $?");
    w.script(&w.dir.path().join("bin/cargo-shown"), &starts);
    for line in [
        "shown --config nowhere.toml",
        "shown test --config nowhere.toml",
    ] {
        let mut command = cargo(&w, &format!("cargo {line}"));
        finish(spawn(&mut command)).expect(0, &[&format!("it runs with {line}")]);
    }
    // This program has the words of the line as its own, and would be taken for a cargo if its file held the sign of one.
    let line = "reds rerun cargo shown --config nowhere.toml";
    let mut command = cargo(&w, &format!("'{PROGRAM}' {line}"));
    finish(spawn(&mut command)).expect(0, &["green 3 of 3"]);
    let sign = format!("Rust's {}", "package manager");
    let own = std::fs::read(PROGRAM).unwrap();
    assert!(!own.windows(sign.len()).any(|part| part == sign.as_bytes()));
}

/// Its `--config` may name a runner that locks the program in, so it is not passed over. Without one nothing is lost.
#[test]
#[cfg(target_os = "linux")]
fn a_config_of_a_program_that_cannot_be_read_stops_the_program() {
    let w = protected("slots = 1\nreserve_gb = 0");
    ran(&mut shell(&w, "true")).expect(0, &[]);
    let line = format!("'{}' echo it runs; exit $?", link(&w, "run-slot").display());
    let hidden = hidden_shell(&w);
    let with = |words: &[&str]| {
        let mut command = Command::new(&hidden);
        command.args(["-c", &line, "cargo"]).args(words);
        w.prepare(command.current_dir(&w.root));
        ran(&mut command)
    };
    with(&["test"]).expect(0, &["it runs"]);
    let why = ["cannot tell whether process", "the program does not start"];
    with(&["test", "--config", "a.b=1"]).expect(2, &why);
}

/// Only a wrapper with a relative path needs cargo's folder. Any other one is no reason to stop a build.
#[test]
#[cfg(target_os = "linux")]
fn a_program_that_cannot_be_read_stops_no_build_with_another_wrapper() {
    let w = protected("slots = 1\nreserve_gb = 0");
    ran(&mut shell(&w, "true")).expect(0, &[]);
    let hidden = hidden_shell(&w);
    let line = format!("'{}' rustc -vV; exit $?", link(&w, "rustc-slot").display());
    for (wrapper, code, word) in [
        ("/usr/bin/env", 0, "host:"),
        ("env", 0, "host:"),
        ("./env", 2, "cannot tell whether process"),
    ] {
        let mut command = Command::new(&hidden);
        command.args(["-c", &line, "cargo", "test", "--config", "a.b=1"]);
        w.prepare(command.current_dir(&w.root));
        command.env("WAVE_FACTORY_KEPT_RUSTC_WRAPPER", wrapper);
        ran(&mut command).expect(code, &[word]);
    }
}

/// A program that can be started and not read.
#[cfg(target_os = "linux")]
fn hidden_shell(w: &crate::harness::World) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let hidden = w.dir.path().join("cargo-1.99");
    copy_program(Path::new("/bin/sh"), &hidden);
    std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o111)).unwrap();
    hidden
}
