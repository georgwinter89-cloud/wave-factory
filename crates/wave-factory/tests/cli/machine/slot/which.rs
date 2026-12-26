//! Which of the processes above a test counts as its cargo.

use super::given::{real_cargo, shell_named_cargo};
use super::{PROGRAM, cargo, count, link, notes, package, protected, ran, shell};
use crate::harness::{finish, spawn};
use std::path::Path;
use std::process::Command;

/// The outer cargo is known by its name, the one that works for the test only by what it is.
#[test]
fn a_cargo_of_another_name_counts_before_the_one_above_it() {
    let w = protected("slots = 1\nreserve_gb = 0");
    package(&w.root, &[("src/lib.rs", "#[test]\nfn t() {}\n")]);
    let ((outer, outer_log), (inner, inner_log)) = (notes(&w, "outer"), notes(&w, "inner"));
    let copy = w.dir.path().join("cargo-1.99");
    std::fs::copy(real_cargo(), &copy).unwrap();
    let given =
        |runner: &Path| format!("--config=target.'cfg(unix)'.runner='{}'", runner.display());
    let above = shell_named_cargo(&w);
    let line = format!(
        "'{PROGRAM}' shell -- \"'{}' test -q --lib $OWN\"; exit $?",
        copy.display()
    );
    for (own, called) in [(String::new(), 0), (format!("\"{}\"", given(&inner)), 1)] {
        let mut command = Command::new(&above);
        command.args(["-c", &line, "cargo", "test", &given(&outer)]);
        w.prepare(command.current_dir(&w.root));
        command.env("CARGO_HOME", w.dir.path().join("cargo"));
        finish(spawn(command.env("OWN", &own))).expect(0, &["1 passed"]);
        assert_eq!((count(&inner_log), count(&outer_log)), (called, 0), "{own}");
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
}

/// Its `--config` may name a runner that locks the program in, so it is not passed over. Without one nothing is lost.
#[test]
fn a_config_of_a_program_that_cannot_be_read_stops_the_program() {
    use std::os::unix::fs::PermissionsExt;
    let w = protected("slots = 1\nreserve_gb = 0");
    ran(&mut shell(&w, "true")).expect(0, &[]);
    let line = format!("'{}' echo it runs; exit $?", link(&w, "run-slot").display());
    let hidden = w.dir.path().join("cargo-1.99");
    std::fs::copy("/bin/sh", &hidden).unwrap();
    std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o111)).unwrap();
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
