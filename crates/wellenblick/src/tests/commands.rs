use super::rules;
use crate::classify::{Call, bank_of, classify, judge};
use crate::model::Kind;
use crate::say::{Arg, Key};
use serde_json::json;

fn bash(cmd: &str, desk: bool) -> Call {
    classify(&rules(), "Bash", &json!({ "command": cmd }), desk)
}

fn words(c: &Call) -> Vec<&str> {
    c.say
        .args
        .values()
        .filter_map(|a| {
            if let Arg::Text(t) = a {
                Some(t.as_str())
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn an_agents_commands_go_to_their_machines() {
    let table = [
        (
            "cargo build --release",
            Kind::Build,
            "m:compiler",
            Key::BuildAll,
            "",
        ),
        (
            "cargo check -p store",
            Kind::Build,
            "m:compiler",
            Key::Check,
            "store",
        ),
        (
            "cargo clippy --all-targets",
            Kind::Build,
            "m:compiler",
            Key::ClippyAll,
            "",
        ),
        (
            "cargo test -p store search",
            Kind::Test,
            "m:tests",
            Key::Test,
            "store",
        ),
        (
            "cargo test --workspace",
            Kind::Test,
            "m:tests",
            Key::Step,
            "tests",
        ),
        (
            "cargo fmt --all --check",
            Kind::Precheck,
            "m:precheck",
            Key::Step,
            "format",
        ),
        ("cargo fmt", Kind::Write, "m:files", Key::Fmt, ""),
        ("cargo tree", Kind::Build, "m:compiler", Key::Cargo, "tree"),
        (
            "wave-factory precheck",
            Kind::Precheck,
            "m:precheck",
            Key::Precheck,
            "",
        ),
        (
            "wave-factory gate a --wave search-2",
            Kind::Test,
            "g:A",
            Key::Gate,
            "A",
        ),
        (
            "wave-factory worktree add PA 002-search main",
            Kind::Git,
            "m:git",
            Key::Worktree,
            "",
        ),
        (
            "wave-factory device status",
            Kind::Read,
            "",
            Key::DeviceStatus,
            "",
        ),
        ("wave-factory reds", Kind::Read, "b:reds", Key::RedsList, ""),
        (
            "wave-factory reds rerun cargo test one",
            Kind::Test,
            "g:reds",
            Key::RedsRerun,
            "",
        ),
        (
            "wave-factory doctor",
            Kind::Other,
            "",
            Key::Factory,
            "doctor",
        ),
        (
            "git commit -m 'store: find'",
            Kind::Git,
            "m:git",
            Key::Commits,
            "",
        ),
        (
            "git merge --no-ff lane/PA-002-search",
            Kind::Git,
            "m:git",
            Key::Merges,
            "lane/PA-002-search",
        ),
        (
            "git -C /home/alice/notes log --oneline",
            Kind::Read,
            "m:git",
            Key::GitLog,
            "",
        ),
        ("gh pr list", Kind::Web, "m:web", Key::GitHub, ""),
        (
            "curl -s https://example.org",
            Kind::Web,
            "m:web",
            Key::Fetches,
            "",
        ),
        (
            "timeout 540 tail --pid=4711 -f /dev/null",
            Kind::Wait,
            "",
            Key::Waits,
            "",
        ),
        (
            "cat src/lib.rs",
            Kind::Read,
            "m:files",
            Key::Reads,
            "lib.rs",
        ),
        (
            "cat factory/DECISIONS.md",
            Kind::Read,
            "b:decisions",
            Key::Reads,
            "DECISIONS.md",
        ),
        (
            "grep -rn open src",
            Kind::Read,
            "m:files",
            Key::Searches,
            "",
        ),
        (
            "sed -i 's/a/b/' src/lib.rs",
            Kind::Write,
            "m:files",
            Key::Edits,
            "lib.rs",
        ),
        (
            "echo x >> factory/OPEN.md",
            Kind::Write,
            "b:open",
            Key::Writes,
            "OPEN.md",
        ),
        ("true", Kind::Other, "", Key::Shell, ""),
    ];
    for (cmd, kind, target, key, word) in table {
        let c = bash(cmd, false);
        assert_eq!(
            (c.kind, c.target.as_str(), c.say.key),
            (kind, target, key),
            "{cmd}"
        );
        assert_eq!(words(&c).join(" "), word, "{cmd}");
    }
}

#[test]
fn what_stands_before_the_command_is_peeled_off() {
    for cmd in [
        "cd /home/alice/notes-wt/002-search-PA && export WAVE_FACTORY_AGENT='build PA' CARGO_BUILD_JOBS=4 && nice -n 19 cargo test -p store",
        "CARGO_TARGET_DIR=target timeout 600 cargo test -p store 2>&1 | tail -20",
        "setsid nohup sh -c 'cargo test -p store > target/t.log 2>&1; echo $? > target/t.exit' &",
        "timeout 1h cargo test -p store",
        "timeout -k 5 1.5d nice -n 19 cargo test -p store",
        "# don't use the default target\ncargo test -p store",
        "cargo test -p store # it's the quick one; cargo build",
        "nice -n 19 \\\n  cargo test \\\n  -p store",
    ] {
        let c = bash(cmd, false);
        assert_eq!(
            (c.target.as_str(), c.say.key),
            ("m:tests", Key::Test),
            "{cmd}"
        );
        assert_eq!(words(&c), ["store"], "{cmd}");
    }
    assert!(bash("nohup cargo test > log 2>&1 &", false).bg);
}

#[test]
fn a_quote_in_a_comment_or_behind_a_backslash_opens_nothing() {
    assert_eq!(bash("# don't\ncurl x", false).target, "m:web");
    let c = bash(r"git commit -m 'fix: it'\''s done; cargo test'", false);
    assert_eq!(c.say.key, Key::Commits);
    let c = bash(r#"git commit -m "say \"no\"; cargo test""#, false);
    assert_eq!(c.say.key, Key::Commits);
    let c = bash("cargo test -p store tests::issue#12", false);
    assert!(c.detail.ends_with("issue#12"), "{}", c.detail);
    let words = crate::bash::words(r#"a\ b "c \"d\" \n" 'e\f' ''"#);
    assert_eq!(words, ["a b", r#"c "d" \n"#, r"e\f", ""]);
}

#[test]
fn only_the_host_of_an_address_is_shown() {
    for url in [
        "https://example.org/a?key=1",
        "https://alice:hunter2@example.org/x",
        "https://hunter2@example.org?x=@y",
        "example.org/a",
    ] {
        let c = classify(&rules(), "WebFetch", &json!({ "url": url }), false);
        assert_eq!(words(&c), ["example.org"], "{url}");
    }
}

#[test]
fn a_held_device_shows_the_machine_its_command_uses() {
    let c = bash(
        "wave-factory device hold pi --who 'build PA' --minutes 10 -- cargo test -p store",
        false,
    );
    assert_eq!((c.kind, c.target.as_str()), (Kind::Device, "m:dev-pi"));
    assert_eq!(c.also, [(Kind::Device, "m:tests".to_string())]);
    let c = bash(
        "wave-factory device hold --minutes=5 --who me pi -- ssh pi uname",
        false,
    );
    assert_eq!((c.target.as_str(), c.also.len()), ("m:dev-pi", 0));
}

#[test]
fn the_desks_commands_light_the_way_out() {
    let table = [
        ("cargo test --workspace", "g:A", None),
        ("./load.sh", "g:B", None),
        ("wave-factory gate all --wave search-2", "g:A", Some("g:B")),
        (
            "wave-factory merge 002-search --owner-said 'yes'",
            "r:main",
            Some("r:yes"),
        ),
        ("wave-factory release dry 0.2.0", "r:dry", None),
        (
            "wave-factory release publish 0.2.0 --owner-said 'go'",
            "r:publish",
            None,
        ),
        (
            "wave-factory plan factory/waves/002-search.json",
            "x:next",
            Some("b:waves"),
        ),
        ("git merge --no-ff int/002-search", "r:main", None),
    ];
    for (cmd, target, also) in table {
        let c = bash(cmd, true);
        assert_eq!(c.target, target, "{cmd}");
        let first = c.also.first().map(|(_, target)| target.as_str());
        assert_eq!(first, also, "{cmd}");
    }
}

#[test]
fn tools_go_to_their_places() {
    let r = rules();
    let table = [
        (
            "Read",
            json!({ "file_path": "/home/alice/notes/AGENTS.md" }),
            false,
            Kind::Read,
            "b:agents",
        ),
        (
            "Edit",
            json!({ "file_path": "/home/alice/notes/src/a.rs" }),
            false,
            Kind::Write,
            "m:files",
        ),
        (
            "Write",
            json!({ "file_path": "factory/waves/003.json" }),
            true,
            Kind::Write,
            "b:waves",
        ),
        (
            "Grep",
            json!({ "pattern": "x" }),
            false,
            Kind::Read,
            "m:files",
        ),
        (
            "WebFetch",
            json!({ "url": "https://example.org/a" }),
            false,
            Kind::Web,
            "m:web",
        ),
        ("StructuredOutput", json!({}), false, Kind::Msg, "next"),
        ("SendMessage", json!({}), false, Kind::Msg, "desk"),
        ("SendMessage", json!({}), true, Kind::Msg, "helper"),
        ("AskUserQuestion", json!({}), true, Kind::Msg, "owner"),
        (
            "Workflow",
            json!({ "name": "wave" }),
            true,
            Kind::Msg,
            "script",
        ),
        ("SomethingNew", json!(["odd", 1]), false, Kind::Other, ""),
    ];
    for (tool, input, desk, kind, target) in table {
        let c = classify(&r, tool, &input, desk);
        assert_eq!((c.kind, c.target.as_str()), (kind, target), "{tool}");
    }
}

#[test]
fn only_the_projects_knowledge_files_are_banks() {
    assert_eq!(
        bank_of("/home/alice/notes/factory/KNOWN-REDS.md"),
        Some("b:reds")
    );
    assert_eq!(bank_of("factory/BUILD-RULES.md"), Some("b:rules"));
    assert_eq!(bank_of("factory/UPKEEP.md"), Some("b:upkeep"));
    assert_eq!(bank_of("factory/CONTRACTS.md"), Some("b:contracts"));
    assert_eq!(bank_of("factory/waves/001.json"), Some("b:waves"));
    assert_eq!(bank_of("/x/factory/SPEC.md"), Some("b:spec"));
    assert_eq!((bank_of("SPEC.md"), bank_of("/x/SPEC.md")), (None, None));
    assert_eq!(bank_of("docs/OPEN.md"), None);
    assert_eq!(bank_of("factory/src/main.rs"), None);
    assert_eq!(bank_of(""), None);
}

#[test]
fn an_answer_tells_success_and_the_test_counts() {
    let green = "test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
12:test result: ok. 5 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s";
    let o = judge(Kind::Test, green, false);
    assert_eq!((o.ok, o.pass, o.fail), (true, Some(12), Some(0)));
    let red = "Exit code 101\ntest result: FAILED. 6 passed; 1 failed; 0 ignored";
    let o = judge(Kind::Test, red, true);
    assert_eq!((o.ok, o.pass, o.fail), (false, Some(6), Some(1)));
    assert!(!judge(Kind::Build, "error: could not compile `store`", false).ok);
    assert!(!judge(Kind::Build, "error[E0308]: mismatched types", false).ok);
    let own = "In all 7 passed and 2 failed: 3 passed, 1 failed\ntest result: bad. 3 passed; 1 failed; 0 ignored";
    assert_eq!(
        judge(Kind::Test, own, false).pass,
        None,
        "not cargo's words"
    );
    let o = judge(Kind::Build, "Finished", false);
    assert_eq!((o.ok, o.pass), (true, None));
}
