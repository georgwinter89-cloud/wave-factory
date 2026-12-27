//! Packages that were withdrawn from crates.io: a note, never a refusal. A registry in the temporary folder stands in for
//! crates.io.

use super::{CRATES_IO, RELEASE, Site, gated};
use crate::harness::{Ran, finish, pid_in, send, spawn, write};
use crate::release_safety::{DRY, PUBLISH};
use std::path::PathBuf;

const GIT: &str = "git+https://git.example/lexer.git#0000000000000000000000000000000000000000";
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
    commit(&s, mirror);
    s
}

fn commit(s: &Site, mirror: &str) {
    let mirror = mirror.replace("{}", &folder(s, "").display().to_string());
    let source =
        format!("[source.crates-io]\nreplace-with = \"mirror\"\n[source.mirror]\n{mirror}\n");
    s.w.write(".cargo/config.toml", &source);
    s.w.commit("It needs a package");
    gated(&s.w);
}

/// A project whose package `app`, which needs `demo`, lies in a folder; the root has no manifest yet.
fn with_app(release: &str) -> Site {
    let s = Site::new(&format!("[release]\n{release}\n"));
    for name in ["Cargo.toml", "Cargo.lock"] {
        std::fs::remove_file(s.w.root.join(name)).unwrap();
    }
    s.w.write(
        "app/Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\ndemo = \"1.0.0\"\n",
    );
    s.w.write("app/src/lib.rs", "");
    s
}

/// A second workspace beside `app`.
fn write_tool(s: &Site) {
    let tool = "[package]\nname = \"tool\"\nversion = \"0.1.0\"\n";
    s.w.write("tool/Cargo.toml", tool);
    s.w.write("tool/src/lib.rs", "");
}

fn lock_of_app(demo: &str) -> String {
    let demo = locked("demo", demo, CRATES_IO);
    format!(
        "version = 4\n\n[[package]]\nname = \"app\"\nversion = \"0.1.0\"\ndependencies = [\n \"demo\",\n]\n\n{demo}"
    )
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

fn in_target(s: &Site) -> Vec<std::ffi::OsString> {
    let target = std::fs::read_dir(s.w.root.join("target")).unwrap();
    target.map(|entry| entry.unwrap().file_name()).collect()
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
    assert_eq!(in_target(&s), ["dist"]);
    assert!(!s.w.state().join("release/withdrawn").exists());
    let ran = run(&s, &PUBLISH).expect(0, &["released v0.2.0"]);
    assert_eq!(notes(&ran), [want]);
}

/// Also when the other one is not from crates.io: cargo would refuse the bare name.
#[test]
fn of_two_versions_only_the_withdrawn_one_is_named() {
    let whole = format!("`cargo update -p '{CRATES_IO}#demo@1.0.0'`");
    for (version, source, which) in [
        ("2.0.0", CRATES_IO, "`cargo update -p demo@1.0.0`"),
        ("2.0.0", GIT, "`cargo update -p demo@1.0.0`"),
        // A copy of the project's own beside the one that another package brings along.
        ("1.0.0", GIT, &whole),
    ] {
        let both = locked("demo", "1.0.0", CRATES_IO) + &locked("demo", version, source);
        let s = site(
            "demo = \"1.0.0\"\nlater = { package = \"demo\", version = \"2.0.0\" }\n",
            &both,
            "dependencies = [\n \"demo 1.0.0\",\n \"demo 2.0.0\",\n]\n",
            MIRROR,
        );
        index(&s, &[("1.0.0", true), ("2.0.0", false)]);
        let ran = run(&s, &DRY).expect(0, &["demo 1.0.0 in Cargo.lock", which]);
        assert_eq!(notes(&ran).len(), 1, "{}", ran.out);
    }
}

/// The look can wait for the network, and its own note may lead somebody to change the lock file: no gate has seen that.
#[test]
fn a_lock_file_that_changes_while_cargo_is_asked_does_not_go_out() {
    let s = with_demo(MIRROR);
    index(&s, &[("1.0.0", true), ("1.0.1", false)]);
    let (real, lock) = (std::env::var("CARGO").unwrap(), s.w.root.join("Cargo.lock"));
    s.w.fake(
        "cargo",
        &format!(
            "[ \"$1\" = package ] && perl -pi -e 's/1\\.0\\.0/1.0.1/' '{}'\nexec '{real}' \"$@\"",
            lock.display()
        ),
    );
    let refs = |folder: &std::path::Path| s.w.git(folder, &["show-ref"]);
    let before = (refs(&s.w.root), refs(&s.remote));
    run(&s, &PUBLISH).expect(
        1,
        &["nothing was published", "Cargo.lock was changed meanwhile"],
    );
    assert_eq!((refs(&s.w.root), refs(&s.remote)), before);
    let now = std::fs::read_to_string(&lock).unwrap();
    assert!(now.contains("1.0.1") && !now.contains("0.2.0"), "{now}");
}

#[test]
fn it_is_the_workspace_s_lock_file_and_not_a_leftover_beside_the_member() {
    let s = with_app("version_file = \"app/Cargo.toml\"");
    s.w.write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"app\"]\nresolver = \"3\"\n",
    );
    s.w.write("Cargo.lock", &lock_of_app("1.0.0"));
    s.w.write("app/Cargo.lock", &lock_of_app("1.0.1"));
    commit(&s, MIRROR);
    index(&s, &[("1.0.0", true), ("1.0.1", true)]);
    for (args, end) in [(&DRY[..], "GREEN"), (&PUBLISH, "released v0.2.0")] {
        let ran = run(&s, args).expect(0, &["note: demo 1.0.0 in Cargo.lock was", end]);
        assert_eq!(notes(&ran).len(), 1, "{}", ran.out);
    }
}

/// A web page with its Rust part in a folder below.
#[test]
fn a_version_file_that_is_no_manifest_does_not_hide_the_lock_file() {
    let found = "note: demo 1.0.0 in app/Cargo.lock was";
    let both = "version_file = \"package.json\"\nmore_version_files = [\"app/Cargo.toml\"]";
    let at_root = "version_file = \"package.json\"";
    let inside = "version_file = \"app/page/package.json\"";
    for (release, page, is_alone, want) in [
        (both, "package.json", true, found),
        (inside, "app/page/package.json", true, found),
        (at_root, "package.json", true, found),
        (inside, "app/page/package.json", false, found),
        // Nothing says which package is the project's.
        (at_root, "package.json", false, NOT_FOUND_OUT),
        (
            at_root,
            "package.json",
            false,
            "of the workspaces app/, tool/",
        ),
    ] {
        let s = with_app(release);
        if !is_alone {
            write_tool(&s);
        }
        s.w.write(page, "{ \"version\": \"0.1.0\" }\n");
        s.w.write("app/Cargo.lock", &lock_of_app("1.0.0"));
        commit(&s, MIRROR);
        index(&s, &[("1.0.0", true)]);
        let ran = run(&s, &DRY).expect(0, &[want, "GREEN"]);
        assert_eq!(notes(&ran).len(), 1, "{}", ran.out);
    }
}

/// A library often keeps its lock file out of git: then no user gets it.
#[test]
fn without_a_lock_file_in_git_nothing_is_said() {
    for (file, has_tool) in [
        ("app/Cargo.toml", false),
        ("package.json", false),
        // Which of the two workspaces is the project's does not matter then.
        ("package.json", true),
    ] {
        let s = with_app(&format!("version_file = \"{file}\""));
        if file == "package.json" {
            s.w.write(file, "{ \"version\": \"0.1.0\" }\n");
        }
        if has_tool {
            write_tool(&s);
        }
        commit(&s, MIRROR);
        index(&s, &[("1.0.0", true)]);
        let ran = run(&s, &DRY).expect(0, &["GREEN"]);
        assert_eq!(notes(&ran), [""; 0], "{file} {has_tool}");
    }
}

/// The project's settings may name its target folder; cargo's look for withdrawn packages must not write there.
#[test]
fn a_target_folder_from_the_settings_gets_nothing_of_it() {
    for key in ["target-dir", "build-dir"] {
        let s = with_demo(&format!("{MIRROR}\n[build]\n{key} = \"target\""));
        index(&s, &[("1.0.0", true)]);
        run(&s, &DRY).expect(0, &["note: demo 1.0.0 in Cargo.lock", "GREEN"]);
        assert_eq!(in_target(&s), ["dist"], "{key}");
    }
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
    let private = "registry+https://registry.example/index";
    for (packages, want) in [
        (locked("lexer", "1.0.0", GIT), &[][..]),
        (
            locked("lexer", "1.0.0", GIT) + &locked("words", "1.0.0", private),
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
