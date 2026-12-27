//! A wrapper that a variable names by a path begins at cargo's folder, as for cargo alone, and cargo starts rustc in others.

use super::{cargo, count, notes, package, protected, without_and_with_the_queue};
use crate::harness::{World, finish, spawn, write};
use std::os::unix::fs::symlink;
use std::path::PathBuf;

const VARIABLES: [&str; 2] = ["RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER"];

/// A workspace whose member needs a package outside of it: rustc runs in the root for the one, and in its own folder for the
/// other.
fn workspace(w: &World) {
    let manifest = |name: &str, needs: &str| {
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\n{needs}"
        )
    };
    let root = "[workspace]\nmembers = [\"m\"]\nresolver = \"3\"\n";
    w.write("Cargo.toml", root);
    w.write(
        "m/Cargo.toml",
        &manifest("m", "other = { path = \"../../other\" }\n"),
    );
    w.write("m/src/lib.rs", "");
    let other = w.root.with_file_name("other");
    write(&other.join("Cargo.toml"), &manifest("other", ""));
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

/// cargo gives its build script the wrapper with its whole path, so a cargo that the script starts elsewhere has the same one,
/// before what is set there. Only when nothing was set for the outer cargo does the setting there count.
#[test]
fn a_cargo_that_a_build_script_starts_has_the_wrapper_of_the_outer_one() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let ((outer, outer_log), (inner, inner_log)) = (notes(&w, "outer"), notes(&w, "inner"));
    let other = w.root.with_file_name("other");
    let script = "fn main() {\n    let mut cargo = std::process::Command::new(\"cargo\");\n    \
                  cargo.args([\"build\", \"-q\"]).current_dir(\"../other\");\n    \
                  if let Ok(set) = std::env::var(\"FOR_INNER\") { cargo.env(\"CARGO_BUILD_RUSTC_WRAPPER\", set); }\n    \
                  assert!(cargo.env(\"CARGO_TARGET_DIR\", std::env::var(\"INNER\").unwrap()).status().unwrap().success());\n}\n";
    package(&w.root, &[("src/lib.rs", ""), ("build.rs", script)]);
    package(&other, &[("src/lib.rs", "")]);
    let config = |wrapper: &str| format!("[build]\nrustc-wrapper = \"{wrapper}\"\n");
    write(&other.join(".cargo/config.toml"), &config("./w"));
    symlink(outer, w.root.join("w")).unwrap();
    symlink(inner, other.join("w")).unwrap();
    let mut target = 0;
    for (set, own, for_inner, calls) in [
        (Some((VARIABLES[0], "./w")), None, None, (3, 0)),
        (Some((VARIABLES[1], "./w")), None, None, (3, 0)),
        (None, Some("./w"), None, (3, 0)),
        (None, None, None, (0, 1)),
        // What the script sets for the inner one says nothing about the outer one.
        (None, None, Some("./w"), (0, 1)),
        (None, None, Some(""), (0, 0)),
        (None, Some("./w"), Some(""), (3, 0)),
        // Set and empty is a setting as well: no wrapper, for both.
        (Some((VARIABLES[0], "")), None, None, (0, 0)),
        (Some((VARIABLES[1], "")), None, None, (0, 0)),
        (None, Some(""), None, (0, 0)),
    ] {
        write(
            &w.root.join(".cargo/config.toml"),
            &own.map_or(String::new(), config),
        );
        without_and_with_the_queue(&w, |protected| {
            for log in [&outer_log, &inner_log] {
                let _ = std::fs::remove_file(log);
            }
            target += 1;
            let folder = |of: &str| w.dir.path().join(format!("{of}-{target}"));
            let mut command = cargo(&w, "cargo build -q");
            command.env("CARGO_TARGET_DIR", folder("target"));
            command.env("INNER", folder("inner"));
            let for_inner = for_inner.map(|value| ("FOR_INNER", value));
            command.envs(set.into_iter().chain(for_inner));
            let ran = finish(spawn(&mut command));
            let case = format!("{set:?} {own:?} {for_inner:?}, protected: {protected}");
            assert_eq!(ran.code, 0, "{case}: {}{}", ran.out, ran.err);
            assert_eq!((count(&outer_log), count(&inner_log)), calls, "{case}");
        });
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
