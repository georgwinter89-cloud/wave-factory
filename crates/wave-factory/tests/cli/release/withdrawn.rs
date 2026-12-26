//! Packages that were withdrawn from crates.io: a note, never a refusal. A registry in the temporary folder stands in for
//! crates.io.

use super::{RELEASE, Site, gated};
use crate::harness::{Ran, finish, pid_in, send, spawn, write};
use crate::release_safety::PUBLISH;
use std::path::PathBuf;

const DRY: [&str; 3] = ["release", "dry", "0.2.0"];
const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
const NOT_FOUND_OUT: &str = "note: it could not be found out whether a package";

fn folder(s: &Site, name: &str) -> PathBuf {
    s.w.dir.path().canonicalize().unwrap().join(name)
}

fn checksum() -> String {
    "0".repeat(64)
}

/// The index of the registry: each version of `demo`, and whether it was withdrawn.
fn index(s: &Site, versions: &[(&str, bool)]) {
    let index = folder(s, "index");
    write(&index.join("config.json"), "{\"dl\": \"file:///nowhere\"}");
    let line = |(version, gone): &(&str, bool)| {
        format!(
            "{{\"name\":\"demo\",\"vers\":\"{version}\",\"deps\":[],\"cksum\":\"{}\",\"features\":{{}},\"yanked\":{gone}}}\n",
            checksum()
        )
    };
    let lines: String = versions.iter().map(line).collect();
    write(&index.join("de/mo/demo"), &lines);
    s.w.git(&index, &["init", "--quiet"]);
    s.w.commit_in(&index, "The index");
}

fn locked(name: &str, version: &str, source: &str) -> String {
    format!(
        "[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \"{source}\"\nchecksum = \"{}\"\n\n",
        checksum()
    )
}

/// The parser with `packages` in its lock file, and `mirror` as the place where its cargo looks for crates.io.
fn site(needs: &str, packages: &str, own_needs: &str, mirror: &str) -> Site {
    let s = Site::new(RELEASE);
    let manifest = std::fs::read_to_string(s.w.root.join("Cargo.toml")).unwrap();
    s.w.write(
        "Cargo.toml",
        &format!("{manifest}\n[dependencies]\n{needs}"),
    );
    s.w.write(
        "Cargo.lock",
        &format!(
            "version = 4\n\n{packages}[[package]]\nname = \"parser\"\nversion = \"0.1.0\"\n{own_needs}"
        ),
    );
    let mirror = mirror.replace("{}", &folder(&s, "").display().to_string());
    let source =
        format!("[source.crates-io]\nreplace-with = \"mirror\"\n[source.mirror]\n{mirror}\n");
    s.w.write(".cargo/config.toml", &source);
    s.w.commit("It needs a package");
    gated(&s.w);
    s
}

const MIRROR: &str = "registry = \"file://{}index\"";

/// The parser with one package of crates.io.
fn with_demo(mirror: &str) -> Site {
    site(
        "demo = \"1.0.0\"\n",
        &locked("demo", "1.0.0", CRATES_IO),
        "dependencies = [\n \"demo\",\n]\n",
        mirror,
    )
}

/// With a home of its own for cargo: nothing of the user's is read or written.
fn run(s: &Site, args: &[&str]) -> Ran {
    let mut program = s.w.program(&s.w.root, args);
    program.env("CARGO_HOME", folder(s, "cargo"));
    finish(spawn(&mut program))
}

fn notes(ran: &Ran) -> Vec<&str> {
    let lines = ran.out.lines();
    lines.filter(|l| l.contains("note:")).collect()
}

#[test]
fn each_one_is_named_with_its_version_and_the_way_and_the_release_goes_on() {
    let s = with_demo(MIRROR);
    index(&s, &[("1.0.0", true), ("1.0.1", false)]);
    let before = s.state();
    let want = "factory: note: demo 1.0.0 in Cargo.lock was withdrawn from crates.io (yanked): users will see a warning when \
                they install with --locked. `cargo update -p demo` takes another version";
    let ran = run(&s, &DRY).expect(0, &["GREEN"]);
    assert_eq!(notes(&ran), [want]);
    assert_eq!(s.state(), before);
    // Nothing of it is left, in the project's target folder or in the state folder.
    let target = std::fs::read_dir(s.w.root.join("target")).unwrap();
    let target: Vec<_> = target.map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(target, ["dist"]);
    assert!(!s.w.state().join("release/withdrawn").exists());
    let ran = run(&s, &PUBLISH).expect(0, &["released v0.2.0"]);
    assert_eq!(notes(&ran), [want]);
}

#[test]
fn of_two_versions_only_the_withdrawn_one_is_named() {
    let both = locked("demo", "1.0.0", CRATES_IO) + &locked("demo", "2.0.0", CRATES_IO);
    let s = site(
        "demo = \"1.0.0\"\nlater = { package = \"demo\", version = \"2.0.0\" }\n",
        &both,
        "dependencies = [\n \"demo 1.0.0\",\n \"demo 2.0.0\",\n]\n",
        MIRROR,
    );
    index(&s, &[("1.0.0", true), ("2.0.0", false)]);
    let ran = run(&s, &DRY).expect(
        0,
        &["demo 1.0.0 in Cargo.lock", "`cargo update -p demo@1.0.0`"],
    );
    assert_eq!(notes(&ran).len(), 1, "{}", ran.out);
}

/// From what cargo has kept, or without a word, it would look as if none was withdrawn.
#[test]
fn settings_that_keep_cargo_offline_or_quiet_do_not_hide_it() {
    let quiet = format!("{MIRROR}\n[term]\nquiet = true\n[net]\noffline = true");
    let s = with_demo(&quiet);
    index(&s, &[("1.0.0", true)]);
    run(&s, &DRY).expect(0, &["note: demo 1.0.0 in Cargo.lock", "GREEN"]);
}

#[test]
fn nothing_is_said_when_none_was_withdrawn() {
    let s = with_demo(MIRROR);
    index(&s, &[("1.0.0", false), ("1.0.1", true)]);
    let ran = run(&s, &DRY).expect(0, &["GREEN"]);
    assert_eq!(notes(&ran), [""; 0]);
}

#[test]
fn when_it_cannot_be_found_out_one_note_says_so_and_the_release_goes_on() {
    // No index is there.
    let s = with_demo(MIRROR);
    let ran = run(&s, &DRY).expect(0, &[NOT_FOUND_OUT, "cargo says: error: ", "GREEN"]);
    assert_eq!(notes(&ran).len(), 1, "{}", ran.out);
    // Vendored packages do not say whether they were withdrawn.
    let s = with_demo("directory = \"{}vendor\"");
    let vendor = folder(&s, "vendor/demo");
    write(
        &vendor.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
    );
    write(&vendor.join("src/lib.rs"), "");
    let sums = format!("{{\"files\":{{}},\"package\":\"{}\"}}", checksum());
    write(&vendor.join(".cargo-checksum.json"), &sums);
    let ran = run(&s, &DRY).expect(0, &[NOT_FOUND_OUT, "has not asked crates.io", "GREEN"]);
    assert_eq!(notes(&ran).len(), 1, "{}", ran.out);
    run(&s, &PUBLISH).expect(0, &[NOT_FOUND_OUT, "released v0.2.0"]);
}

/// Nobody can ask for them here, and what comes from git cannot be withdrawn: cargo is not even started.
#[test]
fn other_registries_and_git_make_one_note_at_the_most() {
    let git = "git+https://git.example/lexer.git#0000000000000000000000000000000000000000";
    let private = "registry+https://registry.example/index";
    for (packages, want) in [
        (locked("lexer", "1.0.0", git), &[][..]),
        (
            locked("lexer", "1.0.0", git) + &locked("words", "1.0.0", private),
            &[
                "factory: note: 1 package in Cargo.lock from another registry than crates.io could not be looked at: whether \
               one was withdrawn is not known",
            ],
        ),
    ] {
        let s = site("", &packages, "", MIRROR);
        s.w.fake(
            "cargo",
            "[ \"$1\" = locate-project ] && echo \"$PWD/Cargo.toml\" && exit 0\nexit 1",
        );
        let ran = run(&s, &DRY).expect(0, &["GREEN"]);
        assert_eq!(notes(&ran), want);
    }
}

#[test]
fn a_stop_while_cargo_is_asked_ends_the_release() {
    for args in [&DRY[..], &PUBLISH] {
        let s = with_demo(MIRROR);
        let (real, pid) = (std::env::var("CARGO").unwrap(), folder(&s, "pid"));
        s.w.fake(
            "cargo",
            &format!(
                "[ \"$1\" = package ] && echo $$ > '{}' && sleep 60\nexec '{real}' \"$@\"",
                pid.display()
            ),
        );
        let before = s.state();
        let child = s.w.start(args);
        pid_in(&pid);
        send(child.id(), "TERM");
        finish(child).expect(143, &["stopped by TERM"]);
        assert_eq!(s.state(), before);
    }
}
