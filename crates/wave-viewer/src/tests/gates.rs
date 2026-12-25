use super::{Disk, T0, rules};
use crate::gates::{events, records};
use crate::model::Dir;
use crate::say::Key;
use serde_json::{Value, json};

fn record(exit: Value, warnings: i64) -> Value {
    json!({ "part": "a", "commit": "0".repeat(40), "branch": "int/002-search", "dirty": false, "wave": "002-search",
            "start": T0, "end": if exit.is_null() { Value::Null } else { json!(T0 + 90_000) }, "exit": exit,
            "steps": [
                { "name": "known reds", "run": "wave-factory reds check", "exit": 0, "seconds": 0.2, "warnings": 0 },
                { "name": "tests", "run": "cargo test --workspace", "exit": 0, "seconds": 60.4, "warnings": warnings },
            ] })
}

fn keys(v: &Value) -> Vec<(Key, i64, Option<bool>, bool)> {
    let ev = events(&rules().red, "gate-a", v);
    assert!(ev.iter().all(|e| e.who == "gate" && e.target == "g:A"));
    ev.iter()
        .map(|e| (e.say.key, (e.t - T0) / 1000, e.ok, e.over))
        .collect()
}

#[test]
fn a_running_gate_has_begun_and_shows_its_finished_steps() {
    assert_eq!(
        keys(&record(Value::Null, 0)),
        [
            (Key::GateBegan, 0, None, false),
            (Key::GateStep, 0, Some(true), false),
            (Key::GateStep, 60, Some(true), false),
        ]
    );
}

#[test]
fn green_needs_exit_zero_and_no_warning() {
    let end = |v: Value| *keys(&v).last().unwrap();
    assert_eq!(
        end(record(json!(0), 0)),
        (Key::GateGreen, 90, Some(true), true)
    );
    assert_eq!(
        end(record(json!(1), 0)),
        (Key::GateRed, 90, Some(false), true)
    );
    assert_eq!(
        end(record(json!(0), 2)),
        (Key::GateRed, 90, Some(false), true)
    );
}

#[test]
fn a_record_in_another_shape_shows_nothing_or_what_it_has() {
    let red = &rules().red;
    for v in [
        json!(null),
        json!([1]),
        json!({ "part": "c", "start": 1 }),
        json!({ "part": "a" }),
    ] {
        assert!(events(red, "gate-a", &v).is_empty(), "{v}");
    }
    let odd = json!({ "part": "B", "start": T0, "steps": [7, { "exit": 0, "seconds": -1e300 }, "x"], "exit": "zero" });
    let ev = events(red, "gate-b", &odd);
    assert_eq!(
        (ev.len(), ev[0].target.as_str(), ev[0].dir),
        (2, "g:B", Dir::Out)
    );
}

#[test]
fn a_start_at_the_end_of_time_stops_nothing() {
    let mut late = record(json!(0), 0);
    late["start"] = json!(i64::MAX - 5);
    assert_eq!(events(&rules().red, "gate-a", &late).len(), 4);
}

#[test]
fn records_lie_in_the_waves_folder() {
    let d = Disk::configured();
    let results = d.project().results();
    let write = |name: &str, text: &str| {
        d.write(
            &results.join("002-search").join(name).join("run.json"),
            text,
        )
    };
    write("gate-a", &record(json!(1), 0).to_string());
    write("gate-a-2", &record(json!(0), 0).to_string());
    write("gate-b", "{ \"part\": \"b\", \"sta");
    write("notes", "{}");
    d.write(&results.join("002-search/wave.json"), "{}");
    let found = records(&results, "002-search");
    assert_eq!(
        found.iter().map(|(n, _)| &**n).collect::<Vec<_>>(),
        ["gate-a", "gate-a-2"]
    );
    assert!(records(&results, "009-none").is_empty());
}
