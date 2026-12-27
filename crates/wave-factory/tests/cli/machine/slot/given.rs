//! What cargo was given with `--config` counts for the wrapper and the runner that the queue calls in cargo's place.

use super::{cargo, count, link, notes, package, protected, ran, without_and_with_the_queue};
use crate::harness::{World, finish, spawn, write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The file of the cargo that the tests use, and not the one of rustup that finds it.
pub fn real_cargo() -> PathBuf {
    let mut rustc = Command::new("rustc");
    let ran = ran(rustc.args(["--print", "sysroot"])).expect(0, &[]);
    Path::new(ran.out.trim()).join("bin/cargo")
}

/// Not copied by this process: another test's child could still hold the file open, and then it does not start.
pub fn copy_program(from: &Path, to: &Path) {
    ran(Command::new("cp").args([from, to])).expect(0, &[]);
}

/// Stands in for cargo where that would not do what a test needs. What is above the test itself is another cargo.
pub fn shell_named_cargo(w: &World) -> PathBuf {
    let shell = w.dir.path().join("shells/cargo");
    std::fs::create_dir(shell.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("/bin/bash", &shell).unwrap();
    shell
}

/// Each case runs without the queue as well: what cargo does is the measure.
#[test]
fn a_runner_and_flags_that_cargo_was_given_count_as_for_cargo() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (runner, log) = notes(&w, "runner");
    let lib = "/// ```\n/// ```\npub fn a() {}\n#[test]\nfn t() {}\n";
    package(&w.root, &[("src/lib.rs", lib)]);
    let runner = runner.display().to_string();
    let host = super::super::host_target();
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
    let other_name = w.dir.path().join("cargo-1.99");
    std::os::unix::fs::symlink(real_cargo(), &other_name).unwrap();
    // cargo names itself in CARGO, over what stood there, only when its file is called `cargo`. A copy is not.
    let copy = w.dir.path().join("copies/cargo-1.99");
    std::fs::create_dir(copy.parent().unwrap()).unwrap();
    copy_program(&real_cargo(), &copy);
    let any_name = copy.with_file_name("builder");
    std::fs::hard_link(&copy, &any_name).unwrap();
    let (copy, any_name) = (copy.display(), any_name.display());
    let compiler = w.dir.path().join("compiler");
    let says_more =
        "case \"$*\" in *--print*cfg*) rustc \"$@\" && echo mine;; *) exec rustc \"$@\";; esac";
    w.script(&compiler, says_more);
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
        (
            "an alias of a variable with its own",
            runs("mine"),
            "CARGO_ALIAS_STRICT='test --config build.rustflags=[\"--cfg\",\"mine\"]' cargo strict -q --lib".into(),
            true,
        ),
        (
            "a compiler that says something else",
            runs("mine"),
            format!(
                "cargo test -q --lib --config 'build.rustc=\"{}\"'",
                compiler.display()
            ),
            true,
        ),
        (
            "a cargo of another name",
            String::new(),
            format!(
                "env -u CARGO '{}' test -q --lib {this}",
                other_name.display()
            ),
            true,
        ),
        (
            "a copy below the cargo of this test",
            String::new(),
            format!("'{copy}' test -q --lib {this}"),
            true,
        ),
        (
            "a copy, and CARGO names nothing that is there",
            String::new(),
            format!("CARGO=/nowhere/cargo '{copy}' t -q --lib {this}"),
            true,
        ),
        (
            "a copy of any name, called by an alias",
            "alias.strict = \"test --lib\"\n".into(),
            format!("'{any_name}' {this} strict -q"),
            true,
        ),
        (
            "a copy, and a script between",
            String::new(),
            format!("sh -c '\"$@\"; exit $?' sh '{copy}' test -q --doc {this}"),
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
        without_and_with_the_queue(&w, |protected| {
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
        });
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
        without_and_with_the_queue(&w, |protected| {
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
        });
    }
}

/// A test may build something as well. What cargo was given for the test itself is not for that.
#[test]
fn what_a_test_starts_does_not_get_the_wrapper_of_the_cargo_above() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let test = "#[test]\nfn t() {\n    let rustc = std::env::var(\"RUSTC_WRAPPER\").unwrap();\n    \
                let done = std::process::Command::new(rustc).args([\"rustc\", \"--version\"]).status();\n    \
                assert!(done.unwrap().success());\n}\n";
    package(&w.root, &[("src/lib.rs", test)]);
    let (wrapper, log) = notes(&w, "wrapper");
    let line = format!(
        "cargo test -q --lib --config 'build.rustc-wrapper=\"{}\"'",
        wrapper.display()
    );
    finish(spawn(&mut cargo(&w, &line))).expect(0, &["1 passed"]);
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(
        text.contains("--crate-name tiny") && !text.contains("--version"),
        "{text}"
    );
}

/// The path of a doc test does not say for which target it is. rustdoc knows it, so a shell stands in for that: whether the
/// computer has the other target's library must not matter.
#[test]
fn a_doc_test_gets_the_runner_of_its_target() {
    let w = protected("slots = 1\nreserve_gb = 0");
    ran(&mut super::shell(&w, "true")).expect(0, &[]);
    let run = link(&w, "run-slot");
    let targets = super::super::host_targets();
    let runners: Vec<_> = targets.iter().map(|target| notes(&w, target)).collect();
    let tables = runners.iter().zip(&targets).map(|((runner, _), target)| {
        format!("[target.{target}]\nrunner = \"{}\"\n", runner.display())
    });
    write(
        &w.root.join(".cargo/config.toml"),
        &tables.collect::<String>(),
    );
    let program = w.dir.path().join("rustdoctestGGVm3C/rust_out");
    w.script(&program, "echo it runs");
    let line = format!("'{}' '{}'; exit $?", run.display(), program.display());
    let cargo = shell_named_cargo(&w);
    for (n, target) in targets.iter().enumerate() {
        let before: Vec<_> = runners.iter().map(|(_, log)| count(log)).collect();
        let mut command = Command::new(&cargo);
        command.args(["-c", "bash -c \"$@\"; exit $?", "cargo", &line]);
        command.args(["rustdoc", "--test", "--target", target]);
        w.prepare(command.current_dir(&w.root));
        ran(&mut command).expect(0, &["it runs"]);
        let now: Vec<_> = runners.iter().map(|(_, log)| count(log)).collect();
        let called: Vec<_> = (0..targets.len()).map(|at| now[at] > before[at]).collect();
        let expected: Vec<_> = (0..targets.len()).map(|at| at == n).collect();
        assert_eq!(called, expected, "{target}");
    }
}

/// What came through a pipe cargo has read, and nobody can read it again.
#[test]
fn a_config_from_a_pipe_stops_the_program() {
    let w = protected("slots = 1\nreserve_gb = 0");
    package(&w.root, &[("src/lib.rs", "#[test]\nfn t() {}\n")]);
    let line =
        "cargo test -q --lib --config <(echo \"target.'cfg(unix)'.runner = '/nowhere/runner'\")";
    finish(spawn(&mut cargo(&w, line))).expect(101, &["the program does not start", "second time"]);
}

/// A runner may be there to lock the program in. cargo itself refuses such a line first, so a shell of its name stands in.
#[test]
fn what_cargo_was_given_and_nobody_understands_stops_the_program() {
    let w = protected("slots = 1\nreserve_gb = 0");
    ran(&mut super::shell(&w, "true")).expect(0, &[]);
    let (run, rustc) = (link(&w, "run-slot"), link(&w, "rustc-slot"));
    let shell = shell_named_cargo(&w);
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
