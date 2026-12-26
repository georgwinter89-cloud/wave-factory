//! A wrapper that a variable names by a path begins at cargo's folder, as for cargo alone, and cargo starts rustc in others.

use super::{cargo, count, notes, protected, without_and_with_the_queue};
use crate::harness::{World, finish, spawn, write};
use std::os::unix::fs::symlink;
use std::path::PathBuf;

const VARIABLES: [&str; 2] = ["RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER"];

/// A workspace whose member needs a package outside of it: rustc runs in the root for the one, and in its own folder for the
/// other.
fn workspace(w: &World) {
    let package = |name: &str, needs: &str| {
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\n{needs}"
        )
    };
    let root = "[workspace]\nmembers = [\"m\"]\nresolver = \"3\"\n";
    w.write("Cargo.toml", root);
    w.write(
        "m/Cargo.toml",
        &package("m", "other = { path = \"../../other\" }\n"),
    );
    w.write("m/src/lib.rs", "");
    let other = w.root.with_file_name("other");
    write(&other.join("Cargo.toml"), &package("other", ""));
    write(&other.join("src/lib.rs"), "");
}

#[test]
fn a_wrapper_with_a_path_begins_at_the_folder_of_cargo() {
    let w = protected("slots = 1\nreserve_gb = 0");
    workspace(&w);
    // Of the same name in the root and in the member, so that the wrong one is seen.
    let scripts = [
        ("root", w.root.join("w")),
        ("root-sub", w.root.join("sub/w")),
        ("member", w.root.join("m/w")),
        ("member-sub", w.root.join("m/sub/w")),
        ("path", w.dir.path().join("bin/w")),
    ];
    let logs: Vec<(&str, PathBuf)> = scripts
        .into_iter()
        .map(|(name, at)| {
            let (script, log) = notes(&w, name);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            symlink(script, at).unwrap();
            (name, log)
        })
        .collect();
    let mut target = 0;
    for key in VARIABLES {
        for (line, value, used) in [
            ("cargo build -q", "./w", "root"),
            ("cargo build -q", "sub/w", "root-sub"),
            ("cargo build -q", "w", "path"),
            ("cd m && cargo build -q", "./w", "member"),
            ("cd m && cargo build -q", "sub/w", "member-sub"),
            ("cd m && cargo build -q", "../w", "root"),
            ("cd m && cargo build -q", "w", "path"),
        ] {
            without_and_with_the_queue(&w, |protected| {
                for (_, log) in &logs {
                    let _ = std::fs::remove_file(log);
                }
                // A folder for each build, so that rustc runs.
                target += 1;
                let mut command = cargo(&w, line);
                command.env(
                    "CARGO_TARGET_DIR",
                    w.dir.path().join(format!("target-{target}")),
                );
                let ran = finish(spawn(command.env(key, value)));
                let case = format!("{key}={value} {line}, protected: {protected}");
                assert_eq!(ran.code, 0, "{case}: {}{}", ran.out, ran.err);
                let called = logs.iter().filter(|(_, log)| count(log) > 0);
                let called: Vec<&str> = called.map(|(name, _)| *name).collect();
                assert_eq!(called, [used], "{case}");
            });
        }
    }
}

/// It is an error for cargo as well; another file of that name, where rustc runs, is not taken for it.
#[test]
fn a_wrapper_that_is_not_in_the_folder_of_cargo_is_an_error() {
    let w = protected("slots = 1\nreserve_gb = 0");
    workspace(&w);
    let (script, log) = notes(&w, "root");
    symlink(script, w.root.join("w")).unwrap();
    for key in VARIABLES {
        without_and_with_the_queue(&w, |_| {
            let mut command = cargo(&w, "cd m && cargo build -q");
            finish(spawn(command.env(key, "./w"))).expect(101, &["/m/./w"]);
        });
    }
    assert_eq!(count(&log), 0);
}
