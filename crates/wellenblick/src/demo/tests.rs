//! The records of the invented test runs.

use super::actor::{Actor, TestRun};
use super::story::WAVE;
use crate::json::{number, text};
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
            }));
        }
    }
    out
}

fn record(r: &TestRun) -> Value {
    let one = |n: u32| {
        let is_red = n >= r.pass;
        let why =
            "assertion `left == right` failed\n  left: \"<li>one</li>\"\n right: \"<li></li>\"";
        json!({ "name": name(n), "outcome": if is_red { "failed" } else { "ok" }, "message": if is_red { why } else { "" } })
    };
    json!({
        "format": "wave-factory/tests/1", "wave": WAVE, "agent": r.who, "commit": "", "dirty": true, "crate": r.krate,
        "target": "lists", "args": [], "start": r.start, "end": r.end, "exit": if r.fail > 0 { 101 } else { 0 },
        "passed": r.pass, "failed": r.fail, "ignored": 0, "names": true,
        "tests": (0..r.pass + r.fail).map(one).collect::<Vec<_>>(),
    })
}
