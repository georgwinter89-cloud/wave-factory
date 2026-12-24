//! What cargo was given with `--config` counts for the wrapper and the runner that the queue calls in cargo's place.

use super::{cargo, link, list, most, notes, package, protected, ran, settings_file};
use crate::harness::{finish, spawn, write};
use std::path::Path;
use std::process::Command;

fn count(log: &Path) -> usize {
    if log.exists() { most(log).1 } else { 0 }
}

/// Each case runs without the queue as well: what cargo does is the measure.
#[test]
fn a_runner_and_flags_that_cargo_was_given_count_as_for_cargo() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (runner, log) = notes(&w, "runner");
    let lib = "/// ```\n/// ```\npub fn a() {}\n#[test]\nfn t() {}\n";
    package(&w.root, &[("src/lib.rs", lib)]);
    let runner = runner.display().to_string();
    let host = format!("{}-unknown-linux-gnu", std::env::consts::ARCH);
    let runs = |condition: &str| format!("[target.'cfg({condition})']\nrunner = \"{runner}\"\n");
    let given = |runner: &str| format!("--config \"target.'cfg(unix)'.runner={runner}\"");
    let (this, nowhere) = (given(&format!("'{runner}'")), given("'/nowhere/runner'"));
    let mine = "--config 'build.rustflags=[\"--cfg\", \"mine\"]'";
    let list_there = "[target.'cfg(unix)']\nrunner = [\"/nowhere/runner\", \"x\"]\n";
    // A relative path begins at cargo's folder, and one in such a file above the file's folder.
    write(
        &w.root.join("sub/given/some.toml"),
        "include = [\"more.toml\"]\n",
    );
    write(
        &w.root.join("sub/given/more.toml"),
        "[target.'cfg(unix)']\nrunner = \"./linked\"\n",
    );
    std::os::unix::fs::symlink(&runner, w.root.join("sub/linked")).unwrap();
    let mut before = 0;
    for (case, files, line, uses) in [
        (
            "a runner",
            String::new(),
            format!("cargo test -q --lib {this}"),
            true,
        ),
        (
            "before the files",
            list_there.replace("[\"/nowhere/runner\", \"x\"]", "\"/nowhere/runner\""),
            format!("cargo test -q --lib {this}"),
            true,
        ),
        (
            "a list before a list",
            list_there.into(),
            format!("cargo test -q --lib {}", given(&format!("['{runner}']"))),
            true,
        ),
        (
            "with an equals sign, before the command",
            String::new(),
            format!("cargo {} test -q --lib", this.replacen(' ', "=", 1)),
            true,
        ),
        (
            "the later one",
            String::new(),
            format!("cargo {nowhere} test -q --lib {this}"),
            true,
        ),
        (
            "a file, from a folder below",
            String::new(),
            "cd sub && cargo test -q --lib --config given/some.toml".into(),
            true,
        ),
        (
            "a doc test",
            String::new(),
            format!("cargo test -q --doc {this}"),
            true,
        ),
        (
            "flags",
            runs("mine"),
            format!("cargo test -q --lib {mine}"),
            true,
        ),
        (
            "flags beside those of a file",
            format!(
                "[build]\nrustflags = [\"--cfg\", \"other\"]\n{}",
                runs("all(mine, other)")
            ),
            format!("cargo test -q --lib {mine}"),
            true,
        ),
        (
            "flags as one text in place of a file's",
            format!("[build]\nrustflags = \"--cfg other\"\n{}", runs("other")),
            "cargo test -q --lib --config 'build.rustflags=\"--cfg mine\"'".into(),
            false,
        ),
        (
            "a target",
            format!(
                "[target.{host}]\nrustflags = [\"--cfg\", \"mine\"]\n{}",
                runs("mine")
            ),
            format!("cargo test -q --lib --config 'build.target=\"{host}\"'"),
            true,
        ),
        (
            "an alias with its own",
            format!(
                "alias.strict = [\"test\", \"--config\", 'build.rustflags=\"--cfg mine\"']\n{}",
                runs("mine")
            ),
            "cargo strict -q --lib".into(),
            true,
        ),
        // It is the test program that gets these: a name to leave out, and one to run.
        (
            "behind two dashes",
            runs("unix"),
            "cargo test -q --lib -- --skip --config t".into(),
            true,
        ),
    ] {
        write(&w.root.join(".cargo/config.toml"), &files);
        for protected in [false, true] {
            if protected {
                list(&w, "slots = 1\nreserve_gb = 0");
            } else {
                write(&settings_file(&w), "");
            }
            let mut command = cargo(&w, &line);
            // Not `expect`: the case is part of what a failure has to say.
            let ran = finish(spawn(&mut command));
            assert!(
                ran.code == 0 && ran.out.contains("1 passed"),
                "{case}, protected: {protected}: {}{}",
                ran.out,
                ran.err
            );
            let now = count(&log);
            assert_eq!(
                now - before,
                usize::from(uses),
                "{case}, protected: {protected}"
            );
            before = now;
        }
    }
}

#[test]
fn a_wrapper_that_cargo_was_given_counts_between_the_two_variables() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let names = ["variable", "given", "build", "file"];
    let all = names.map(|name| notes(&w, name));
    let path = |n: usize| all[n].0.display().to_string();
    let config = format!(
        "[alias]\ntask = \"run -q --\"\n[build]\nrustc-wrapper = \"{}\"\n",
        path(3)
    );
    package(
        &w.root,
        &[("src/main.rs", ""), (".cargo/config.toml", &config)],
    );
    let given = format!("--config 'build.rustc-wrapper=\"{}\"'", path(1));
    let mut before = [0; 4];
    for (n, (line, variables, used)) in [
        ("cargo build -q".to_string(), &[][..], 3),
        (
            "cargo build -q".into(),
            &[("CARGO_BUILD_RUSTC_WRAPPER", 2)],
            2,
        ),
        (
            format!("cargo build -q {given}"),
            &[("CARGO_BUILD_RUSTC_WRAPPER", 2)],
            1,
        ),
        (
            format!("cargo build -q {given}"),
            &[("CARGO_BUILD_RUSTC_WRAPPER", 2), ("RUSTC_WRAPPER", 0)],
            0,
        ),
        // Here it is an option of the program, and no value that cargo would take.
        ("cargo run -q input --config strict".into(), &[], 3),
        ("cargo task --config strict".into(), &[], 3),
    ]
    .into_iter()
    .enumerate()
    {
        write(
            &w.root.join("src/main.rs"),
            &format!("fn main() {{}} // {n}\n"),
        );
        for protected in [false, true] {
            if protected {
                list(&w, "slots = 1\nreserve_gb = 0");
            } else {
                write(&settings_file(&w), "");
            }
            let mut command = cargo(&w, &line);
            command.env(
                "CARGO_TARGET_DIR",
                w.dir.path().join(format!("t-{protected}")),
            );
            for (key, n) in variables {
                command.env(key, path(*n));
            }
            finish(spawn(&mut command)).expect(0, &[]);
            let now = [0, 1, 2, 3].map(|n: usize| count(&all[n].1));
            let called = [0, 1, 2, 3].map(|n: usize| now[n] > before[n]);
            assert_eq!(
                called,
                [0, 1, 2, 3].map(|n| n == used),
                "{line}, {protected}"
            );
            before = now;
        }
    }
}

/// A runner may be there to lock the program in. cargo itself refuses such a line first, so a shell of its name stands in.
#[test]
fn what_cargo_was_given_and_nobody_understands_stops_the_program() {
    let w = protected("slots = 1\nreserve_gb = 0");
    ran(&mut super::shell(&w, "true")).expect(0, &[]);
    let (run, rustc) = (link(&w, "run-slot"), link(&w, "rustc-slot"));
    std::fs::create_dir(w.dir.path().join("shells")).unwrap();
    let shell = w.dir.path().join("shells/cargo");
    std::os::unix::fs::symlink("/bin/bash", &shell).unwrap();
    let cargo = |line: &str, words: &[&str]| {
        let mut command = Command::new(&shell);
        command
            .args(["-c", &format!("{line}; exit $?")])
            .args(words);
        w.prepare(command.current_dir(&w.root));
        ran(&mut command)
    };
    let test = format!("'{}' echo it runs", run.display());
    let compile = format!("'{}' rustc --version", rustc.display());
    cargo(&test, &["--config", "a.b=1"]).expect(0, &["it runs"]);
    cargo(&test, &["--", "--config", "nowhere.toml"]).expect(0, &["it runs"]);
    for words in [
        &["--config", "nowhere.toml"][..],
        &["--config=a.token = s3cret s3cret"],
        &["--config"],
    ] {
        for line in [&test, &compile] {
            let ran = cargo(line, words).expect(2, &["--config", "the program does not start"]);
            assert_eq!(ran.out, "");
            assert!(!ran.err.contains("s3cret"), "{}", ran.err);
        }
    }
}
