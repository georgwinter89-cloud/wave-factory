//! Embeds what `wave-factory init` writes: `templates/files.txt` lists `<template file> -> <path in the project>`,
//! and include_str! alone cannot follow a list.

use std::fmt::Write;
use std::path::{Component, Path};
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=templates");
    let templates =
        Path::new(&env::var("CARGO_MANIFEST_DIR").expect("set by cargo")).join("templates");
    let list = templates.join("files.txt");
    let mut code = String::from("&[\n");
    let lines = fs::read_to_string(&list)
        .unwrap_or_else(|e| panic!("{} cannot be read: {e}", list.display()));
    for line in lines.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (from, to) = line
            .split_once("->")
            .unwrap_or_else(|| panic!("files.txt: no -> in {line:?}"));
        let (from, to) = (templates.join(from.trim()), to.trim());
        assert!(from.is_file(), "files.txt: {} is missing", from.display());
        let inside = Path::new(to)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        assert!(
            inside && !to.is_empty(),
            "files.txt: {to:?} is no path below the project"
        );
        writeln!(code, "    ({to:?}, include_str!({from:?})),").expect("a string takes everything");
    }
    code.push_str("]\n");
    let out = Path::new(&env::var("OUT_DIR").expect("set by cargo")).join("templates.rs");
    fs::write(out, code).expect("OUT_DIR can be written");
}
