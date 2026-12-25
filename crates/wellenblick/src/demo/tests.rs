//! The records of the invented test runs.

use super::actor::{Actor, TestRun};
use super::story::WAVE;
use crate::json::{number, text};
use crate::testfile::State;
use serde_json::{Value, json};

const WHAT: [&str; 8] = [
    "a_list",
    "an_item",
    "a_nested_item",
    "a_number",
    "a_marker",
    "a_quote",
    "a_table",
    "a_heading",
];
const DOES: [&str; 7] = [
    "keeps_its_order",
    "ends_at_an_empty_line",
    "may_be_empty",
    "keeps_its_indent",
    "closes_its_parents",
    "holds_a_code_block",
    "survives_a_tab",
];

/// The name of a crate's test number `n`.
fn name(n: u32) -> String {
    let n = n as usize;
    format!(
        "{}_{}",
        WHAT[n % WHAT.len()],
        DOES[n / WHAT.len() % DOES.len()]
    )
}

/// The crates that the gate tests, with how many tests each has at the end.
const ALL: [(&str, u32); 3] = [("inkwell", 23), ("inkwell-core", 49), ("inkwell-html", 32)];

pub fn records(agents: &[Actor], gates: &[(String, Value)]) -> Vec<Value> {
    let mut out: Vec<Value> = agents.iter().flat_map(|a| &a.runs).map(record).collect();
    // The gate's first part runs every test once more, one crate after the other.
    for (_, gate) in gates.iter().filter(|(_, g)| text(g, "part") == "a") {
        let start = number(gate, "start").unwrap_or(0);
        for (i, (krate, pass)) in (0..).zip(ALL) {
            let start = start + 20_000 * (i + 1);
            out.push(record(&TestRun {
                who: "gate a".into(),
                krate: krate.into(),
                start,
                end: start + 12_000,
                pass,
                fail: 0,
                crashed: None,
            }));
        }
    }
    out
}

/// The commit that the gate tests: the last one of the wave.
const JOINED: &str = "b27e650";

/// The crates' test programs, for whoever wants to see where a test stands.
pub fn state(commit: &str) -> State<'static> {
    let mut files = Vec::new();
    for (krate, count) in ALL {
        let folder = format!("crates/{krate}");
        let manifest = format!("[package]\nname = \"{krate}\"\nversion = \"0.2.0\"\n");
        files.push((format!("{folder}/Cargo.toml"), manifest));
        files.push((format!("{folder}/tests/lists.rs"), program(krate, count)));
    }
    let names: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
    let read = move |path: &str| {
        let file = files.iter().find(|(p, _)| p == path);
        file.map(|(_, text)| text.clone().into_bytes())
    };
    let is_known = !commit.is_empty();
    let commit = if is_known { commit } else { JOINED };
    State::new(names, read, Some(commit.into()), is_known)
}

/// A test program with all the tests of a crate.
fn program(krate: &str, count: u32) -> String {
    let krate = krate.replace('-', "_");
    let mut text = format!(
        "//! What `{krate}` makes of a list.\n\nmod common;\n\nuse common::{{ITEMS, first}};\n"
    );
    for n in 0..count {
        let name = name(n);
        text += &format!(
            "\n#[test]\nfn {name}() {{\n    let page = {krate}::page(ITEMS[{n}].text);\n    assert_eq!(first(&page), ITEMS[{n}].html);\n}}\n"
        );
    }
    text
}

fn record(r: &TestRun) -> Value {
    // Whoever changes code tests before the commit; a checker and the gate have nothing of their own beside it.
    let is_open = r.who.starts_with("build ") || r.who.starts_with("fix ");
    let one = |n: u32| {
        let is_red = n >= r.pass;
        let why =
            "assertion `left == right` failed\n  left: \"<li>one</li>\"\n right: \"<li></li>\"";
        json!({ "name": name(n), "outcome": if is_red { "failed" } else { "ok" }, "message": if is_red { why } else { "" } })
    };
    json!({
        "format": "wave-factory/tests/1", "wave": WAVE, "agent": r.who, "commit": if is_open { "" } else { JOINED }, "dirty": is_open, "crate": r.krate,
        "target": "lists", "args": if r.crashed.is_some() { vec!["--test-threads=1"] } else { Vec::new() },
        "start": r.start, "end": r.end,
        "exit": match r.crashed {
            // The signal of a program that ends itself.
            Some(_) => 134,
            None if r.fail > 0 => 101,
            None => 0,
        },
        "total": r.crashed.unwrap_or(r.pass + r.fail),
        "running": r.crashed.iter().map(|_| name(r.pass)).collect::<Vec<_>>(),
        "passed": r.pass, "failed": r.fail, "ignored": 0, "names": true,
        "tests": (0..r.pass + r.fail).map(one).collect::<Vec<_>>(),
    })
}
