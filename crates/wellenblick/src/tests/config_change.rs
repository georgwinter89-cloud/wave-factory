//! A wave-factory.toml that changes while the board is open: it holds at once, for every page, without a new start.

use super::computer::Test;
use super::live::Page;
use super::server::{Server, of_ctx};
use super::{CONFIG, Disk, RUN, agent, append, args, call, lines};
use crate::ctx::Ctx;
use crate::live::Shared;
use crate::secrets::HIDDEN;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A project whose wave runs, on a computer that reads the file from the disk.
struct Open {
    d: Disk,
    /// The transcript of the wave's only agent.
    agent: PathBuf,
}

impl Open {
    fn new() -> Open {
        let d = Disk::configured();
        let mut plan = args("small", &d.root(), &[("PA", "")]);
        plan["goal"] = json!("Find what Contoso wrote");
        d.launched(&d.root(), RUN, plan);
        let dir = d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
        let agent = dir.join("agent-a0000001.jsonl");
        Open { d, agent }
    }

    fn ctx(&self) -> Ctx {
        self.d.ctx_on(Arc::new(Test::on_disk(&self.d.root())))
    }

    fn page(&self) -> Page {
        Page::on(self.d.standing(self.ctx()), None)
    }

    fn says(&self, config: &str) {
        self.d
            .write(&self.d.root().join("wave-factory.toml"), config);
    }

    /// The agent calls something more.
    fn calls(&self, n: i64, cmd: &str) {
        let one = call(
            100 + n,
            &format!("toolu_{n}"),
            "Bash",
            json!({ "command": cmd }),
        );
        append(&self.agent, &lines(&[one]));
    }
}

/// The messages with this name among those that a page got.
fn told(p: &mut Page, times: usize, name: &str) -> usize {
    p.look(times).iter().filter(|m| *m == name).count()
}

fn info(p: &Page) -> Value {
    serde_json::to_value(p.standing.info()).unwrap()
}

fn all(s: &Shared) -> String {
    serde_json::to_string(s).unwrap()
}

const MORE: &str =
    "\n[[device]]\nname = \"tablet\"\n[[program]]\nname = \"Blender\"\nnote = \"draws\"\n";

#[test]
fn a_new_device_or_program_is_on_the_board_and_the_wave_goes_on() {
    let o = Open::new();
    let mut p = o.page();
    for n in 0..3 {
        o.calls(n, "blender -b a.blend");
    }
    p.look(4);
    let before = p.state();
    assert_eq!(before.noticed[0].name, "blender");
    let hidden = p.standing.ctx().hides;
    o.says(&format!("{CONFIG}{MORE}"));
    o.calls(5, "Blender -b b.blend");
    let sent = p.look(1);
    assert_eq!(sent.iter().filter(|m| *m == "info").count(), 1, "{sent:?}");
    let now = p.state();
    let ids: Vec<&str> = now.locks.iter().map(|l| &*l.id).collect();
    assert_eq!(ids, ["gate", "dev-pi", "dev-tablet"]);
    assert_eq!(
        now.events.len(),
        before.events.len() + 1,
        "none is lost or there twice"
    );
    // The config has another spelling than the calls had: all of them have its name now, and it is no longer noticed.
    let its = now.events.iter().filter(|e| e.target == "m:app-Blender");
    assert_eq!((its.count(), now.noticed.len()), (4, 0));
    assert_eq!(p.standing.ctx().hides, hidden);
    assert_eq!(
        info(&p)["programs"],
        json!([{ "name": "Blender", "note": "draws" }])
    );
    // Nothing more is told while nothing more changes, and a comment is no news for the wave.
    assert_eq!(told(&mut p, 8, "info"), 0);
    o.says(&format!("{CONFIG}{MORE}# a word\n"));
    assert_eq!(told(&mut p, 8, "reload"), 0);
}

/// A gate step and a quick check change what the calls of before say.
#[test]
fn another_step_sorts_the_whole_wave_anew() {
    let o = Open::new();
    o.calls(1, "make check");
    let mut p = o.page();
    p.look(4);
    let target = |p: &Page| p.state().events.last().unwrap().target.clone();
    let n = p.state().events.len();
    assert_eq!(target(&p), "m:app-make");
    o.says(&CONFIG.replace("cargo fmt --all --check", "make check"));
    let sent = p.look(4);
    assert!(sent.contains(&"reload".to_string()), "{sent:?}");
    assert_eq!(
        (target(&p), p.state().events.len()),
        ("m:precheck".into(), n)
    );
    assert_eq!(p.state().locks.len(), 2, "what a new page gets is whole");
}

/// The calls that are there may belong to another machine then, and those of before are read again.
#[test]
fn another_command_of_a_program_sorts_the_wave_anew() {
    let o = Open::new();
    let program = "\n[[program]]\nname = \"Blender\"\ncommand = \"b5\"\n";
    o.says(&format!("{CONFIG}{program}"));
    o.calls(1, "b5 -b a.blend");
    o.calls(2, "b6 -b a.blend");
    let mut p = o.page();
    p.look(4);
    let targets = |p: &Page| {
        let events = p.state().events.into_iter();
        let all = events.map(|e| e.target).filter(|t| t.starts_with("m:app-"));
        all.collect::<Vec<_>>()
    };
    assert_eq!(targets(&p), ["m:app-Blender", "m:app-b6"]);
    o.says(&format!("{CONFIG}{}", program.replace("b5", "b6")));
    let sent = p.look(4);
    assert!(sent.contains(&"reload".to_string()), "{sent:?}");
    // What the page knows of the project is old as well.
    assert!(sent.contains(&"info".to_string()), "{sent:?}");
    assert_eq!(targets(&p), ["m:app-b5", "m:app-Blender"]);
}

fn answers(s: &Server) -> [String; 4] {
    let replay = format!("/api/replay?run={RUN}");
    let [runs, replay] = ["/api/runs", &replay].map(|path| s.get(path).2);
    [runs, replay, snapshot(s), s.get("/api/notes").2]
}

/// What a page that opens now gets first. The head of the answer has a `data:` as well.
fn snapshot(s: &Server) -> String {
    s.live().wait_for(&["event: snapshot", "data: {"])
}

#[test]
fn a_new_pattern_hides_in_the_very_next_answer() {
    let o = Open::new();
    o.d.finished(&o.d.root(), RUN, 5);
    let s = of_ctx(&o.d, o.ctx());
    // The first two are kept from now on, because the wave is over.
    let before = answers(&s);
    assert!(before[0].contains("Contoso") && before[1].contains("Contoso"));
    // The watch has to have the wave, or there is nothing to hide.
    let end = Instant::now() + Duration::from_secs(20);
    while !snapshot(&s).contains("Contoso") {
        assert!(Instant::now() < end, "the wave never came");
        std::thread::sleep(Duration::from_millis(20));
    }
    for _ in 0..5 {
        o.says(&CONFIG.replace("[\"internal", "[\"Contoso\", \"internal"));
        // The live one first: the watch must not have had the time to begin anew.
        assert!(!snapshot(&s).contains("Contoso"));
        for answer in answers(&s) {
            assert!(!answer.contains("Contoso"), "{answer}");
        }
        assert!(answers(&s)[1].contains(HIDDEN));
        o.says(&CONFIG.replace("[\"internal", "[\"nobody\", \"internal"));
        // It is gone from the file, and hides on until that is sure.
        assert!(!s.get("/api/runs").2.contains("Contoso"));
    }
}

/// A page asks which rules hold, and the watch can take over newer ones before it gets its first message. What those have
/// hidden is hidden enough, and nothing would tell the page to load again.
#[test]
fn a_board_hidden_by_newer_rules_is_shown_and_one_by_older_ones_is_not() {
    let o = Open::new();
    let mut p = o.page();
    p.look(3);
    let s = Shared {
        hides: 5,
        ..p.state()
    };
    let events = |asked: u64| {
        let first: Value = serde_json::from_str(&s.first(asked).unwrap()).unwrap();
        first["events"].as_array().unwrap().len()
    };
    assert!(events(4) > 0 && events(5) > 0);
    assert_eq!(events(6), 0);
}

#[test]
fn the_live_board_begins_anew_with_a_new_pattern() {
    let o = Open::new();
    let mut p = o.page();
    p.look(3);
    assert!(all(&p.state()).contains("Contoso"));
    o.says(&CONFIG.replace("[\"internal", "[\"Contoso\", \"internal"));
    // This is no look at which the text is counted, and yet nothing goes out by the old rules.
    let sent = p.look(1);
    assert!(sent.contains(&"reload".to_string()), "{sent:?}");
    let now = p.state();
    assert!(!all(&now).contains("Contoso") && all(&now).contains(HIDDEN));
    assert_eq!(now.hides, p.standing.ctx().hides);
}

#[test]
fn a_pattern_that_is_gone_goes_on_hiding_until_that_is_sure() {
    let o = Open::new();
    let standing = o.d.standing(o.ctx());
    let hides = || {
        let ctx = standing.ctx();
        ctx.rules.red.redact("internal-7") == HIDDEN
    };
    let without = CONFIG.replace("[\"internal-[0-9]+\"]", "[\"else\"]");
    o.says(&without);
    // Answers do not count, however many there are.
    assert!((0..9).all(|_| hides()));
    standing.look();
    assert!(hides());
    // Half of the file, for a moment.
    o.says(&without[..without.len() / 2]);
    standing.look();
    o.says(&without);
    standing.look();
    assert!(hides(), "it began to count again");
    standing.look();
    assert!(!hides());

    // One that is no pattern may be what was meant to take the place of the old one.
    o.says(CONFIG);
    assert!(hides());
    o.says(&CONFIG.replace("[\"internal-[0-9]+\"]", "[\"internal-(\"]"));
    assert!((0..9).all(|_| {
        standing.look();
        hides()
    }));
    let notes = serde_json::to_value(standing.info()).unwrap()["notes"].clone();
    assert_eq!(
        notes,
        json!([{ "key": "note.bad_pattern", "args": { "n": 1 } }])
    );
}

#[test]
fn a_broken_file_changes_nothing_and_is_told_until_it_is_good() {
    let o = Open::new();
    let file = o.d.root().join("wave-factory.toml");
    let mut p = o.page();
    p.look(4);
    let good = info(&p);
    let events = p.state().events.len();
    // An editor that is halfway through for one look.
    o.says("[project\nname = ");
    assert_eq!(told(&mut p, 4, "info"), 0);
    o.says(CONFIG);
    assert_eq!(told(&mut p, 4, "info"), 0);

    type Break<'a> = (&'a str, &'a dyn Fn());
    let breaks: [Break; 5] = [
        ("unclosed table", &|| {
            o.says("[project\nname = \"internal-7\"")
        }),
        ("[project] has no name", &|| o.says("[wave]\n")),
        ("there is no wave-factory.toml", &|| o.says("")),
        ("there is no wave-factory.toml", &|| {
            fs::remove_file(&file).unwrap()
        }),
        ("no text of at most", &|| {
            fs::remove_file(&file)
                .and_then(|()| fs::create_dir(&file))
                .unwrap()
        }),
    ];
    for (why, breaks) in breaks {
        breaks();
        assert_eq!(told(&mut p, 8, "info"), 1, "{why}");
        let mut now = info(&p);
        let note = now["notes"].as_array_mut().unwrap().pop().unwrap();
        assert_eq!(note["key"], "note.old_config");
        let said = note["args"]["error"].as_str().unwrap();
        assert!(
            said.contains(why) && !said.contains("internal"),
            "{why}: {said}"
        );
        assert_eq!(now, good, "the rest is as before");
        assert_eq!(told(&mut p, 8, "info"), 0);
        if file.is_dir() {
            fs::remove_dir(&file).unwrap();
        }
        if why == "[project] has no name" {
            // From one broken text to the next the note stays, with the reason of now.
            continue;
        }
        o.says(CONFIG);
        assert_eq!(told(&mut p, 4, "info"), 1, "{why}");
        assert_eq!(info(&p), good);
    }
    assert_eq!(p.state().events.len(), events, "the wave was read once");
}

#[test]
fn a_project_that_gets_its_config_has_it() {
    let d = Disk::new();
    let standing = d.standing(d.ctx_on(Arc::new(Test::on_disk(&d.root()))));
    let notes = || {
        standing.look();
        let v = serde_json::to_value(standing.info()).unwrap();
        (v["notes"].clone(), v["devices"].as_array().unwrap().len())
    };
    for _ in 0..3 {
        assert_eq!(notes(), (json!([{ "key": "note.no_config" }]), 0));
    }
    // Another name has another folder of locks and records.
    d.write(
        &d.root().join("wave-factory.toml"),
        &CONFIG.replace("\"notes\"", "\"papers\""),
    );
    assert_eq!(notes(), (json!([]), 1));
    let p = &standing.ctx().project;
    assert!(p.name == "papers" && p.locks().to_str().unwrap().contains("/papers-"));
}

/// What the page saves holds with the next answer, and every open page hears of it.
#[test]
fn a_device_saved_on_the_page_is_told_to_every_page() {
    let o = Open::new();
    let s = of_ctx(&o.d, o.d.ctx());
    let mut live = s.live();
    live.wait_for(&["event: snapshot"]);
    let seen = s.json("/api/settings")["seen"].clone();
    let device = json!([{ "name": "pi", "note": "" }, { "name": "tablet", "note": "a new one" }]);
    let body = json!({ "seen": seen, "project": { "devices": device } }).to_string();
    let origin = s.host().replace("Host: ", "Origin: http://");
    let headers = format!("{origin}Content-Type: application/json\r\n");
    let (status, said) = s.post("/api/settings", &headers, &body);
    assert_eq!(status, 200, "{said}");
    let info = s.json("/api/info");
    assert_eq!(
        info["devices"][1],
        json!({ "name": "tablet", "note": "a new one" })
    );
    let told = live.wait_for(&["event: info", "a new one"]);
    let data = told.lines().filter_map(|l| l.strip_prefix("data: "));
    let sent: Vec<Value> = data.filter_map(|d| serde_json::from_str(d).ok()).collect();
    assert!(sent.contains(&info), "the event has the same object");
}
