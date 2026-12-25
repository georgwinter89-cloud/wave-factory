//! `doctor` on a computer where something is missing. What it says about a project is in config.rs, and about the shared
//! memory in machine/commands.rs.

use crate::harness::{PLAIN, Ran, World, finish, spawn, write};
use std::os::unix::fs::symlink;
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A computer with git and what the test puts into `bin`, and nothing else.
fn bare(w: &World, args: &[&str]) -> Command {
    let bin = w.dir.path().join("bin");
    let git = bin.join("git");
    if !git.exists() {
        let path = std::env::var("PATH").unwrap();
        let mut all = std::env::split_paths(&path).map(|folder| folder.join("git"));
        symlink(all.find(|file| file.is_file()).unwrap(), &git).unwrap();
    }
    let mut command = w.program(&w.root, args);
    command
        .env("PATH", bin)
        .env("HOME", w.dir.path().join("home"));
    command
}

fn doctor(w: &World) -> Ran {
    finish(spawn(&mut bare(w, &["doctor"])))
}

/// The line that begins with this, without it.
#[track_caller]
fn line<'a>(ran: &'a Ran, begin: &str) -> &'a str {
    let mut lines = ran.out.lines().filter_map(|line| line.strip_prefix(begin));
    lines
        .next()
        .unwrap_or_else(|| panic!("{begin:?} is not in:\n{}", ran.out))
}

/// cargo as rustup or a distribution brings it; `without` is the part that is not installed.
fn fake_cargo(w: &World, without: &str) {
    w.fake(
        "cargo",
        &format!(
            "case $1 in\n--version) echo cargo 1.99.0;;\n{without}) echo \"error: no such command: $1\" >&2; exit 101;;\n\
             *) echo $1 1.99.0;;\nesac"
        ),
    );
}

#[test]
fn the_identity_for_commits_is_asked_for_and_never_shown() {
    let w = World::new(PLAIN);
    let ran = doctor(&w);
    line(&ran, "ok      git identity: ");
    assert!(!ran.out.contains("alice"), "{}", ran.out);

    // Without that setting git makes an address of the computer's name, on some computers.
    write(
        &w.dir.path().join("gitconfig"),
        "[user]\nuseConfigOnly = true\n",
    );
    let mut command = bare(&w, &["doctor"]);
    let ran = finish(spawn(command.env_remove("EMAIL")));
    assert_eq!(ran.code, 1);
    assert_eq!(
        line(&ran, "missing git identity: "),
        "run git config --global user.name \"...\" and git config --global user.email \"...\""
    );
    assert!(!ran.out.contains('@'), "{}", ran.out);

    // Each repository may have its own.
    w.git(&w.root, &["config", "user.name", "alice"]);
    w.git(&w.root, &["config", "user.email", "alice@example.com"]);
    line(&doctor(&w), "ok      git identity: ");

    // With settings that git cannot read it fails alike, and another name would not help.
    let file = w.root.join(".git/config");
    let whole = std::fs::read_to_string(&file).unwrap();
    write(&file, &format!("{whole}[broken\n"));
    let ran = doctor(&w);
    let said = line(&ran, "missing git identity: ");
    assert!(
        said.contains("cannot read its settings") && said.contains(".git/config"),
        "{said}"
    );
    assert!(
        !said.contains("user.name") && !ran.out.contains('@'),
        "{}",
        ran.out
    );
}

#[test]
fn a_git_that_is_old_or_gone_comes_with_what_to_do() {
    let w = World::new(PLAIN);
    w.fake("git", "echo git version 2.30.1");
    let ran = doctor(&w);
    let said = line(&ran, "missing git: ");
    assert!(
        said.starts_with("git version 2.30.1 is too old")
            && said.ends_with("install a newer one with your distribution's package manager"),
        "{said}"
    );
    let w = World::empty();
    w.fake("git", "exit 127");
    let ran = doctor(&w);
    line(
        &ran,
        "missing git: install git with your distribution's package manager",
    );
    assert!(
        !ran.out.contains("identity"),
        "its own line says enough: {}",
        ran.out
    );
}

#[test]
fn a_cargo_that_fails_is_not_a_cargo_that_is_missing() {
    let w = World::new(PLAIN);
    let ran = doctor(&w);
    assert_eq!(
        line(&ran, "missing cargo: "),
        "install Rust from https://rustup.rs"
    );
    // They are asked through cargo: about them nobody knows anything.
    assert!(
        !ran.out.contains("clippy") && !ran.out.contains("rustfmt"),
        "{}",
        ran.out
    );

    // rustup without a toolchain. It must not be let to fetch one either.
    w.fake(
        "cargo",
        "[ \"$RUSTUP_AUTO_INSTALL\" = 0 ] || exit 3\n\
         echo 'error: rustup could not choose a version of cargo to run' >&2; echo 'help: more' >&2; exit 1",
    );
    w.fake("rustup", "echo rustup 1.29.3");
    let ran = doctor(&w);
    let said = line(&ran, "missing cargo: ");
    assert!(
        said.contains("`error: rustup could not choose a version of cargo to run`")
            && said.contains("rustup default stable")
            && !said.contains("https"),
        "{said}"
    );
    assert!(
        !ran.out.contains("clippy") && !ran.out.contains("rustfmt"),
        "{}",
        ran.out
    );
    std::fs::remove_file(w.dir.path().join("bin/rustup")).unwrap();
    let ran = doctor(&w);
    let said = line(&ran, "missing cargo: ");
    assert!(
        said.contains("https://rustup.rs") && !said.contains("rustup default"),
        "{said}"
    );
}

#[test]
fn a_part_of_rust_that_is_missing_comes_from_where_rust_came_from() {
    let w = World::new(PLAIN);
    for (without, begin, component) in [
        ("clippy", "missing cargo clippy: ", "clippy"),
        ("fmt", "missing rustfmt: ", "rustfmt"),
    ] {
        fake_cargo(&w, without);
        w.fake("rustup", "echo rustup 1.29.3");
        let ran = doctor(&w);
        line(&ran, "ok      cargo: cargo 1.99.0");
        assert_eq!(
            line(&ran, begin),
            format!("run: rustup component add {component}")
        );
        std::fs::remove_file(w.dir.path().join("bin/rustup")).unwrap();
        let ran = doctor(&w);
        let said = line(&ran, begin);
        assert!(
            said.contains("or your distribution's package") && !said.contains("rustup component"),
            "{said}"
        );
    }
}

#[test]
fn the_viewer_has_the_version_of_the_program_or_a_word_about_it() {
    let w = World::new(PLAIN);
    fake_cargo(&w, "none");
    let ran = doctor(&w).expect(0, &[]);
    let said = line(&ran, "note    wave-viewer: ");
    assert!(
        said.contains(&format!(" --tag v{VERSION} wave-viewer`")),
        "{said}"
    );
    w.fake("wave-viewer", "echo wave-viewer 0.0.7");
    let ran = doctor(&w).expect(0, &[]);
    assert_eq!(
        line(&ran, "note    wave-viewer: "),
        format!(
            "it is 0.0.7, this program {VERSION}: run /wave-factory:setup, it installs the fitting one"
        )
    );
    w.fake("wave-viewer", &format!("echo wave-viewer {VERSION}"));
    line(
        &doctor(&w),
        &format!("ok      wave-viewer: wave-viewer {VERSION}"),
    );
}

#[test]
fn a_plugin_of_another_version_is_named_with_the_way_out() {
    let w = World::new(PLAIN);
    fake_cargo(&w, "none");
    let plugin = w.dir.path().join("my plugin");
    let file = plugin.join(".claude-plugin/plugin.json");
    let asked = || {
        let args = ["doctor", "--plugin", plugin.to_str().unwrap()];
        finish(spawn(&mut bare(&w, &args)))
    };
    write(
        &file,
        "{\"name\": \"wave-factory\", \"version\": \"7.2.0\"}",
    );
    let ran = asked().expect(1, &[]);
    assert_eq!(
        line(&ran, "missing versions: "),
        format!(
            "the plugin is 7.2.0, this program {VERSION}: run /wave-factory:setup, it installs the fitting one"
        )
    );
    write(&file, &format!("{{\"version\": \"{VERSION}\"}}"));
    line(&asked().expect(0, &[]), "ok      versions: ");
    for text in ["{", "[]", "{\"version\": 1}"] {
        write(&file, text);
        let ran = asked().expect(1, &["--plugin"]);
        assert!(
            line(&ran, "missing versions: ").contains("plugin.json: "),
            "{}",
            ran.out
        );
    }
    std::fs::remove_file(&file).unwrap();
    line(&asked().expect(1, &[]), "missing versions: ");
    // The one of this repository, as its skills call it, from any folder.
    let own = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugin");
    let ran = finish(spawn(&mut bare(&w, &["doctor", "--plugin", own])));
    line(&ran.expect(0, &[]), "ok      versions: ");
    assert!(!doctor(&w).out.contains("versions"), "nobody asked");
}

/// A note names the command while something is missing, and is gone after `--add`.
#[test]
fn the_permissions_have_a_line_until_they_are_there() {
    let w = World::new(PLAIN);
    fake_cargo(&w, "none");
    let ran = doctor(&w).expect(0, &[]);
    let said = line(&ran, "note    permissions: ");
    assert!(said.contains("`wave-factory permissions --add`"), "{said}");
    w.run(&["permissions", "--add"]).expect(0, &[]);
    line(&doctor(&w).expect(0, &[]), "ok      permissions: ");
}
