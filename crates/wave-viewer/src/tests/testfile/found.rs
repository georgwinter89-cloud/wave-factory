//! Where a test is found.

use super::super::server::of_demo;
use super::*;
use crate::testfile::State;
use crate::testfile::modules::find;
use crate::testfile::rust::{What, items};
use std::cell::RefCell;

#[test]
fn every_kind_of_test_is_found_in_its_file() {
    let mut p = Project::new();
    let hash = p.commit(100);
    let table = [
        // The same name in two modules, one in the file and one in a file of its own.
        (
            "store_kit",
            "parse::lists::tests::finds",
            vec![place("src/parse.rs", 10, 16)],
        ),
        (
            "store_kit",
            "parse::tests::finds",
            vec![place("src/parse/tests.rs", 8, 11)],
        ),
        // The library and the program have one name, and only one of them has the test.
        ("store_kit", "only_here", vec![place("src/main.rs", 2, 3)]),
        (
            "store_kit",
            "moved::inner::try",
            vec![place("src/odd/inner.rs", 1, 2)],
        ),
        // A macro made it: the program's own file, of which there are two here.
        (
            "store_kit",
            "parse::tests::made_here",
            vec![whole("src/lib.rs"), whole("src/main.rs")],
        ),
        (
            "cli",
            "write::keeps_order",
            vec![place("tests/cli/write.rs", 2, 4)],
        ),
        ("cli", "starts", vec![place("tests/cli/main.rs", 2, 2)]),
        ("cli", "case::made", vec![whole("tests/cli/main.rs")]),
        ("links", "follows", vec![place("tests/links.rs", 1, 2)]),
        ("far", "reaches", vec![place("checks/far.rs", 1, 2)]),
        (
            "documentation",
            "crates/s/src/lib.rs - (line 1)",
            vec![place("src/lib.rs", 1, 3)],
        ),
        (
            "documentation",
            "src/lib.rs - deep::S (line 1)",
            vec![place("src/lib.rs", 1, 3)],
        ),
        // The text of a file that this one brings in: the line is not one of this file.
        (
            "documentation",
            "crates/s/src/lib.rs - (line 4)",
            vec![whole("src/lib.rs")],
        ),
        ("cli", "", vec![whole("tests/cli/main.rs")]),
    ];
    for (i, (target, name, _)) in table.iter().enumerate() {
        let (krate, names) = ("store-kit", &[*name][..]);
        let names = if name.is_empty() { &[] } else { names };
        p.ran(
            200 + i as i64,
            &hash,
            false,
            &Ran {
                krate,
                target,
                names,
            },
        );
    }
    let s = p.serve();
    for (target, name, want) in table {
        let v = s.json(&address(RUN, "store-kit", target, name));
        assert_eq!(places(&v), want, "{target} {name}");
        assert_eq!(
            (&v["exact"], &v["commit"]),
            (&json!(true), &json!(hash[..7]))
        );
        assert_eq!(v["files"][0]["cut"], false);
    }
    let v = s.json(&address(RUN, "store-kit", "cli", "write::keeps_order"));
    assert_eq!(v["files"][0]["text"], "\n#[test]\nfn keeps_order() {\n}\n");
}

#[test]
fn a_program_without_a_crate_can_be_of_several() {
    let mut p = Project::new();
    let hash = p.commit(100);
    let names = &["follows"];
    p.ran(
        200,
        &hash,
        false,
        &Ran {
            krate: "",
            target: "links",
            names,
        },
    );
    let v = p.serve().json(&address(RUN, "", "links", "follows"));
    let paths: Vec<String> = places(&v).into_iter().map(|(p, ..)| p).collect();
    assert_eq!(
        paths,
        ["crates/other/tests/links.rs", "crates/s/tests/links.rs"]
    );
}

#[test]
fn every_test_of_the_demo_has_a_file() {
    let s = of_demo();
    let run = s.json("/api/runs")[0]["id"].as_str().unwrap().to_string();
    let tests = s.json(&format!("/api/tests?run={run}"));
    let word = |t: &Value, key: &str| t[key].as_str().unwrap().to_string();
    for t in tests["tests"].as_array().unwrap() {
        let name = word(t, "name");
        let v = s.json(&address(&run, &word(t, "crate"), &word(t, "target"), &name));
        assert_eq!(v["exact"], true, "{v}");
        let f = &v["files"][0];
        let line = f["line"].as_u64().unwrap() as usize;
        let text: Vec<&str> = f["text"].as_str().unwrap().lines().collect();
        assert_eq!(
            (text[line - 1], text[line]),
            ("#[test]", &*format!("fn {name}() {{"))
        );
    }
}

/// Everything in the file but what is looked for is passed over: an agent's file can hold any number of modules and
/// functions, as deep as it likes.
#[test]
fn a_file_of_nothing_but_modules_is_not_kept() {
    let many = 20_000;
    let text = "mod a {".repeat(many) + &"fn b();".repeat(many);
    assert_eq!(items(&text, &["a", "a", "b"]), []);
    let text =
        "mod a { fn b() {} fn c() {} mod b; mod x { fn b() {} } } fn b() {}".to_string() + &text;
    let found = items(&text, &["a", "b"]);
    let [one] = &found[..] else {
        panic!("{}", found.len());
    };
    assert_eq!(
        (one.deep, &one.what),
        (1, &What::Function { first: 1, last: 1 })
    );
}

/// Such a file compiles nowhere, but an agent can commit it, and every other answer waits for this one.
#[test]
fn a_module_that_is_named_many_times_is_read_once() {
    let read = RefCell::new(Vec::new());
    let text = |path: &str| {
        read.borrow_mut().push(path.to_string());
        Some(match path {
            "src/lib.rs" => "mod a;\n".repeat(300).into_bytes(),
            "src/a.rs" => "fn x() {}\n".repeat(5_000).into_bytes(),
            _ => "mod a;\n".repeat(300).into_bytes(),
        })
    };
    let files = ["src/lib.rs", "src/a.rs", "src/b.rs"].map(String::from);
    let state = State::new(files, text, None, true);
    assert_eq!(find(&state, "src/lib.rs", "a::x").len(), 5);
    assert_eq!(read.take(), ["src/lib.rs", "src/a.rs"]);
    // Nor is it read again where the name is not found.
    assert_eq!(find(&state, "src/lib.rs", "a::y"), []);
    assert_eq!(read.take(), ["src/lib.rs", "src/a.rs"]);
}
