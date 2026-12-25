use super::{T0, call, iso, result, rules, told};
use crate::model::{Dir, Event, Kind};
use crate::say::{Arg, Key};
use crate::secrets::HIDDEN;
use crate::transcript::Parser;
use serde_json::{Value, json};

fn feed(desk: bool, lines: &[String]) -> (Parser, Vec<Event>) {
    let mut p = Parser::new(if desk { "desk" } else { "a1" }, desk, rules());
    let mut out = Vec::new();
    for l in lines {
        p.feed(l, &mut out);
    }
    (p, out)
}

fn text(v: &[Value]) -> Vec<String> {
    v.iter().map(Value::to_string).collect()
}

#[test]
fn a_call_and_its_result_are_a_pair_of_events() {
    let (p, ev) = feed(
        false,
        &text(&[
            told(0, "x", "Rules first.\nITEM PA: Find notes\nMore."),
            call(
                5,
                "toolu_abc",
                "Bash",
                json!({ "command": "cargo test -p store" }),
            ),
            result(
                65,
                "toolu_abc",
                "running 7 tests\ntest result: FAILED. 6 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s",
                true,
            ),
        ]),
    );
    assert_eq!(ev.len(), 3);
    assert_eq!(
        (ev[0].target.as_str(), ev[0].say.key),
        ("script", Key::Item)
    );
    assert_eq!(ev[0].detail, "Find notes");
    let (out, back) = (&ev[1], &ev[2]);
    assert_eq!((out.dir, back.dir), (Dir::Out, Dir::Back));
    assert_eq!((out.t, back.t), (T0 + 5000, T0 + 65_000));
    assert_eq!(out.call, back.call);
    assert_eq!(out.target, "m:tests");
    assert_eq!(
        (back.ok, back.pass, back.fail),
        (Some(false), Some(6), Some(1))
    );
    assert_eq!((p.first, p.last), (Some(T0), Some(T0 + 65_000)));
    assert_eq!((p.tools, p.tokens, p.skipped), (1, 15, 0));
}

#[test]
fn an_agent_begins_with_its_task_and_not_with_the_owners_request() {
    let request = "[Workflow harness — user request] The harness relays:\n  Go.";
    let task =
        "[Workflow harness — computed task] The task follows:\n  Rules.\n  ITEM PA: Find notes";
    let lines = text(&[told(0, "x", request), told(90, "x", task)]);
    let (p, ev) = feed(false, &lines);
    assert_eq!((p.first, p.skipped), (Some(T0 + 90_000), 0));
    assert_eq!(ev.len(), 1);
    assert_eq!(
        (ev[0].t, ev[0].detail.as_str()),
        (T0 + 90_000, "Find notes")
    );

    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("agent-a1.jsonl");
    std::fs::write(&file, lines.join("\n")).unwrap();
    assert_eq!(crate::source::first_time(&file), Some(T0 + 90_000));
}

#[test]
fn odd_lines_are_counted_only_when_they_matter() {
    let (p, ev) = feed(
        false,
        &[
            // Broken, or a message in an unknown shape: counted.
            r#"{"type":"user","timestamp":"2026-03-02T10:00"#.into(),
            "no json at all".into(),
            r#"{"type":"assistant","message":{"content":[]}}"#.into(),
            format!(
                r#"{{"type":"user","timestamp":"{}","message":{{"content":42}}}}"#,
                iso(1)
            ),
            // Other records and empty lines: not counted.
            r#"{"type":"file-snapshot","files":{"a":1}}"#.into(),
            r#"{"type":"something-new","note":"user"}"#.into(),
            r#"{"type":"something-new","message":7,"by":"assistant","kind":"user"}"#.into(),
            String::new(),
            // Unknown blocks inside a good message: not counted either.
            format!(
                r#"{{"type":"assistant","timestamp":"{}","message":{{"content":[{{"type":"hologram","x":[]}}]}}}}"#,
                iso(2)
            ),
        ],
    );
    assert_eq!(p.skipped, 4);
    assert!(ev.is_empty());
}

#[test]
fn a_result_without_its_call_and_a_call_without_a_result_do_no_harm() {
    let (p, ev) = feed(
        false,
        &text(&[
            result(1, "toolu_gone", "late", false),
            call(2, "toolu_open", "Read", json!({ "file_path": "src/a.rs" })),
        ]),
    );
    assert_eq!((ev.len(), p.skipped), (1, 0));
}

#[test]
fn the_desk_hears_the_owner_and_the_wave_script() {
    let mut own_note = told(3, "x", "<command-name>/clear</command-name>");
    own_note.as_object_mut().unwrap().remove("origin");
    let mut plain = told(4, "x", "And one more thing.");
    plain.as_object_mut().unwrap().remove("origin");
    let (_, ev) = feed(
        true,
        &text(&[
            told(1, "human", "Please merge it."),
            told(
                2,
                "task-notification",
                "<task-notification>done</task-notification>",
            ),
            own_note,
            plain,
            told(5, "peer", "from another session"),
        ]),
    );
    let seen: Vec<_> = ev
        .iter()
        .map(|e| (e.target.as_str(), e.say.key, e.detail.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            ("owner", Key::OwnerWrites, "Please merge it."),
            ("script", Key::Notice, ""),
            ("owner", Key::OwnerWrites, "And one more thing."),
        ]
    );
}

#[test]
fn what_a_command_prints_is_hidden_when_it_may_hold_secrets() {
    let (_, ev) = feed(
        false,
        &text(&[
            call(1, "toolu_1", "Bash", json!({ "command": "cat .env" })),
            result(2, "toolu_1", "hunter2", false),
            call(
                3,
                "toolu_2",
                "Bash",
                json!({ "command": "tool --token hunter2" }),
            ),
        ]),
    );
    assert_eq!(ev[1].detail, HIDDEN);
    assert!(!serde_json::to_string(&ev).unwrap().contains("hunter2"));
}

#[test]
fn what_a_tool_reads_from_a_secret_file_is_hidden() {
    let table = [
        ("Read", json!({ "file_path": "/home/alice/notes/.env" })),
        ("Read", json!({ "file_path": "/home/alice/.netrc" })),
        // A line that a search has numbered looks the same.
        ("Read", json!({ "file_path": "01-ca.key" })),
        (
            "Read",
            json!({ "file_path": "/home/alice/.cargo/credentials.toml" }),
        ),
        (
            "NotebookEdit",
            json!({ "notebook_path": "/home/alice/passwords.ipynb" }),
        ),
        (
            "Grep",
            json!({ "pattern": "STRIPE", "path": "/home/alice/notes/.env" }),
        ),
        ("Grep", json!({ "pattern": "STRIPE", "glob": "**/.env" })),
        ("Bash", json!({ "command": "cat server.key" })),
        (
            "Grep",
            json!({ "pattern": "x.key", "path": "/home/alice/notes/server.key" }),
        ),
        ("Glob", json!({ "pattern": "**/*.key" })),
    ];
    for (tool, input) in table {
        let (_, ev) = feed(
            false,
            &text(&[
                call(1, "toolu_1", tool, input.clone()),
                result(2, "toolu_1", "\n1 STRIPE=plainvalue77", false),
            ]),
        );
        assert_eq!(ev[1].detail, HIDDEN, "{tool} {input}");
        assert!(!serde_json::to_string(&ev).unwrap().contains("plainvalue77"));
    }
}

#[test]
fn a_search_that_finds_a_secret_file_shows_nothing_of_it() {
    let (_, ev) = feed(
        false,
        &text(&[
            call(1, "toolu_1", "Grep", json!({ "pattern": "STRIPE" })),
            result(2, "toolu_1", ".env:1:STRIPE=plainvalue77", false),
            call(
                3,
                "toolu_2",
                "Bash",
                json!({ "command": "grep -rn STRIPE ." }),
            ),
            result(4, "toolu_2", "./.env:1:STRIPE=plainvalue77", false),
        ]),
    );
    assert_eq!([&*ev[1].detail, &*ev[3].detail], [HIDDEN, HIDDEN]);
}

#[test]
fn a_field_of_source_code_is_no_secret_file() {
    for (tool, input) in [
        ("Bash", json!({ "command": "grep -rn 'x.key' src/" })),
        ("Grep", json!({ "pattern": "x\\.key", "path": "src" })),
    ] {
        let line = "src/lib.rs:12: sort(x.key, y)";
        let (_, ev) = feed(
            false,
            &text(&[
                call(1, "toolu_1", tool, input),
                result(2, "toolu_1", line, false),
            ]),
        );
        assert_eq!(ev[1].detail, line, "{tool}");
    }
}

#[test]
fn a_command_that_fills_a_secret_file_is_hidden_itself() {
    for cmd in [
        "echo 'STRIPE=plainvalue77' >> .env",
        "echo STRIPE=plainvalue77 | tee .env",
        "sed -i 's/STRIPE=.*/STRIPE=plainvalue77/' .env",
    ] {
        let line = call(1, "toolu_1", "Bash", json!({ "command": cmd }));
        let (_, ev) = feed(false, &text(&[line]));
        assert_eq!(ev[0].detail, HIDDEN, "{cmd}");
    }
}

#[test]
fn an_answer_in_several_lines_is_counted_once() {
    let part = |id: Option<&str>, output: u64| {
        json!({ "type": "assistant", "timestamp": iso(1), "message": {
            "id": id, "content": [], "usage": { "input_tokens": 100, "output_tokens": output } } })
    };
    let (p, _) = feed(
        false,
        &text(&[
            part(Some("msg_1"), 1),
            part(Some("msg_1"), 7),
            part(Some("msg_2"), 5),
            part(Some("msg_1"), 7),
            part(None, 2),
            part(None, 2),
        ]),
    );
    assert_eq!(p.tokens, 107 + 105 + 102 + 102);
}

#[test]
fn a_task_and_an_answer_may_come_in_blocks() {
    let block = |t: &str| json!({ "type": "text", "text": t });
    let mut task = told(0, "x", "");
    task["message"]["content"] = json!([block("Rules.\nITEM PA: Find notes")]);
    let mut answer = result(9, "toolu_1", "", false);
    answer["message"]["content"][0]["content"] = json!([
        block(
            "running 7 tests\ntest result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s"
        ),
        block(
            "running 5 tests\ntest result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s"
        ),
    ]);
    let run = json!({ "command": "cargo test", "run_in_background": true });
    let (_, ev) = feed(
        false,
        &text(&[task, call(1, "toolu_1", "Bash", run), answer]),
    );
    assert_eq!((ev[0].say.key, &*ev[0].detail), (Key::Item, "Find notes"));
    assert!(ev[1].bg);
    assert_eq!((ev[2].pass, ev[2].fail), (Some(12), Some(0)));
}

#[test]
fn a_number_beyond_all_measure_stops_nothing() {
    let wait = json!({ "command": "timeout 9223372036854775807h tail --pid=1 -f /dev/null" });
    let (_, ev) = feed(
        false,
        &text(&[
            call(1, "toolu_1", "Bash", wait),
            result(2, "toolu_1", "", false),
        ]),
    );
    assert!(ev[1].over);
}

#[test]
fn a_background_run_lasts_until_its_wait_ends_early() {
    let start = "setsid nohup sh -c 'cargo test --release' > target/t.log 2>&1 & echo $!";
    let wait = json!({ "command": "timeout 540 tail --pid=4711 -f /dev/null" });
    let (_, ev) = feed(
        false,
        &text(&[
            call(0, "toolu_1", "Bash", json!({ "command": start })),
            result(1, "toolu_1", "4711", false),
            call(2, "toolu_2", "Bash", wait.clone()),
            result(542, "toolu_2", "", false),
            call(543, "toolu_3", "Bash", wait),
            result(700, "toolu_3", "", false),
        ]),
    );
    assert!(ev[0].bg && !ev[1].over);
    assert_eq!(ev[2].kind, Kind::Wait);
    assert!(matches!(ev[2].say.args.get("job"), Some(Arg::Say(j)) if j.key == Key::TestAll));
    assert!(!ev[3].over, "the full nine minutes: still running");
    assert!(ev[5].over, "it ended before the time was up");
}

#[test]
fn an_own_script_shows_what_it_runs_and_its_output_is_no_verdict() {
    let script = "#!/bin/bash\nfor c in store page; do\n  sed -i s/a/b/ src/$c.rs\n  cargo test -p $c || true\ndone\n";
    let (_, ev) = feed(
        false,
        &text(&[
            call(
                1,
                "toolu_1",
                "Write",
                json!({ "file_path": "/tmp/faults.sh", "content": script }),
            ),
            result(2, "toolu_1", "ok", false),
            call(
                3,
                "toolu_2",
                "Bash",
                json!({ "command": "bash /tmp/faults.sh 2>&1 | tail -5" }),
            ),
            result(
                9,
                "toolu_2",
                "running 7 tests\ntest result: FAILED. 3 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s",
                false,
            ),
            call(
                10,
                "toolu_3",
                "Bash",
                json!({ "command": "python3 - <<'E'\nprint('cargo test')\nE" }),
            ),
        ]),
    );
    let (out, back) = (&ev[2], &ev[3]);
    assert_eq!(
        (out.target.as_str(), out.say.key),
        ("m:tests", Key::OwnScript)
    );
    assert!(matches!(out.say.args.get("work"), Some(Arg::Say(w)) if w.key == Key::Test));
    assert_eq!(
        (back.ok, back.fail),
        (Some(true), None),
        "the faults it plants are not the agent's reds"
    );
    assert_ne!(
        ev[4].target, "m:tests",
        "a script that only prints a command runs none"
    );
}
