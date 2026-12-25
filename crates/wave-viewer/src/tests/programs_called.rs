//! Which programs of their own a wave called often enough for a card, by which names, and what `--programs` tells of them.

use super::live::{Page, shown_runs};
use super::{Agent, CONFIG, Disk, RUN, agent, append, args, call, changed_at, lines, result};
use crate::classify::classify;
use crate::live::now_ms;
use crate::programs;
use crate::runs::snapshot;
use crate::secrets::HIDDEN;
use crate::source::Files;
use serde_json::{Value, json};

const PROGRAMS: &str = r#"
[[program]]
name = "Blender"
note = "draws, see internal-7"
[[program]]
name = "render"
command = "tools/render-all"
[[program]]
name = "../x"
"#;

fn with_programs() -> Disk {
    let d = Disk::configured();
    let config = format!("{CONFIG}{PROGRAMS}");
    d.write(&d.root().join("wave-factory.toml"), &config);
    d
}

#[test]
fn a_program_of_the_config_has_its_name_however_it_is_called() {
    let d = with_programs();
    let rules = d.ctx().rules;
    let target = |cmd: &str| {
        let c = classify(&rules, "Bash", &json!({ "command": cmd }), false);
        c.target
    };
    for (cmd, name) in [
        ("blender -b a.blend", "m:app-Blender"),
        ("/opt/blender-5.0/blender -b a.blend", "m:app-Blender"),
        ("flatpak run org.blender.Blender a.blend", "m:app-Blender"),
        // Its own script, which no other project would be asked about.
        ("./tools/render-all a", "m:app-render"),
        // Between two of them the one that the config names tells more.
        (
            "ffmpeg -i a.mp4 b.gif && blender -b a.blend",
            "m:app-Blender",
        ),
        ("cargo build && blender -b a.blend", "m:compiler"),
    ] {
        assert_eq!(target(cmd), name, "{cmd}");
    }
}

/// An agent that calls each of these programs: the command, what it said, and whether that was an error.
fn caller(n: usize, label: &str, calls: &[(&str, bool)]) -> Agent {
    let mut a = agent(n, label, "Build", n as i64 * 100, n as i64 * 100 + 90);
    for (i, (cmd, failed)) in calls.iter().enumerate() {
        let (id, t) = (format!("toolu_{n}_{i}"), n as i64 * 100 + 2 + i as i64);
        a.lines
            .push(call(t, &id, "Bash", json!({ "command": cmd })));
        a.lines.push(result(t, &id, "said", *failed));
    }
    a
}

fn wave(d: &Disk) -> std::path::PathBuf {
    d.launched(
        &d.root(),
        RUN,
        args("lean", &d.root(), &[("PA", ""), ("HT", "")]),
    );
    let agents = [
        caller(
            1,
            "build PA",
            &[
                ("ffmpeg --key x < .env", false),
                ("Inkscape a.svg", true),
                ("ffmpeg -i a.mp4 b.gif", true),
                ("gimp a.xcf", false),
                ("blender -b a.blend", false),
                ("blender -b b.blend", false),
                ("blender -b c.blend", false),
            ],
        ),
        caller(
            2,
            "build HT",
            &[
                ("ffmpeg -i /home/x.mp4 internal-42.gif", false),
                ("inkscape b.svg", false),
                ("flatpak run org.inkscape.Inkscape c.svg", false),
                ("gimp a.xcf", false),
            ],
        ),
    ];
    d.run(&d.root(), RUN, &agents)
}

#[test]
fn three_calls_of_whomever_make_a_program_noticed() {
    let d = with_programs();
    wave(&d);
    let ctx = d.ctx();
    let rd = ctx.wave(RUN).unwrap();
    let shot = snapshot(
        &ctx.rules,
        &Files { ctx: &ctx, rd: &rd },
        0,
        super::T0 + 3_600_000,
    );
    let noticed = serde_json::to_value(&shot.noticed).unwrap();
    let want = json!([{ "name": "ffmpeg", "calls": 3 }, { "name": "Inkscape", "calls": 3 }]);
    assert_eq!(
        noticed, want,
        "gimp has two calls, and the config names Blender"
    );
    // Each spelling has the name of the first call, so that one card has all of them.
    let mut targets: Vec<&str> = shot.events.iter().map(|e| &*e.target).collect();
    targets.retain(|t| t.starts_with("m:app-"));
    targets.sort();
    targets.dedup();
    assert_eq!(
        targets,
        [
            "m:app-Blender",
            "m:app-Inkscape",
            "m:app-ffmpeg",
            "m:app-gimp"
        ]
    );

    let told: Value = serde_json::from_str(&programs::report(&ctx, None).unwrap()).unwrap();
    assert_eq!(
        told,
        json!([
            { "name": "ffmpeg", "calls": 3, "failed": 1, "agents": ["build PA", "build HT"],
              // The first call reads a file of secrets and is no example.
              "example": "ffmpeg -i a.mp4 b.gif" },
            { "name": "Inkscape", "calls": 3, "failed": 1, "agents": ["build PA", "build HT"], "example": "Inkscape a.svg" },
        ])
    );
}

#[test]
fn the_newest_wave_is_listed_and_the_desk_is_among_the_callers() {
    let d = Disk::configured();
    let thrice = |cmd: &'static str| [(cmd, false); 3];
    d.run(
        &d.root(),
        "wf_01",
        &[caller(1, "build PA", &thrice("gimp a.xcf"))],
    );
    d.finished(&d.root(), "wf_01", 5);
    d.launched(&d.root(), "wf_02", args("small", &d.root(), &[("PA", "")]));
    let calls = |n: i64| {
        let input = json!({ "command": "ffmpeg -i a b" });
        call(86_400 + n, &format!("toolu_{n}"), "Bash", input)
    };
    append(&d.desk(&d.root()), &lines(&[calls(1), calls(2), calls(3)]));
    let mut later = agent(2, "build PA", "Build", 86_400, 86_460);
    later.lines.push(calls(4));
    d.run(&d.root(), "wf_02", &[later]);
    let record = json!({ "status": "completed", "startTime": super::T0 + 86_400_000, "durationMs": 300_000 });
    d.write(&d.record(&d.root(), "wf_02"), &record.to_string());
    let ctx = d.ctx();
    let told = |run: Option<&str>| {
        let list = programs::report(&ctx, run).unwrap();
        let list: Value = serde_json::from_str(&list).unwrap();
        let all = list.as_array().unwrap().iter();
        all.map(|p| (p["name"].clone(), p["calls"].clone(), p["agents"].clone()))
            .collect::<Vec<_>>()
    };
    let newest = [(json!("ffmpeg"), json!(4), json!(["desk", "build PA"]))];
    assert_eq!(told(None), newest);
    assert_eq!(told(Some("wf_02")), newest);
    let older = [(json!("gimp"), json!(3), json!(["build PA"]))];
    assert_eq!(told(Some("wf_01")), older);
}

#[test]
fn an_example_is_short_and_hides_what_is_to_stay_hidden() {
    let d = Disk::configured();
    let long = format!("ffmpeg -i internal-42.mp4 {}", "a b ".repeat(80));
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let calls = [(&*long, false); 3];
    d.run(&d.root(), RUN, &[caller(1, "build PA", &calls)]);
    let told: Value =
        serde_json::from_str(&programs::report(&d.ctx(), Some(RUN)).unwrap()).unwrap();
    let example = told[0]["example"].as_str().unwrap();
    assert!(
        example.starts_with(&format!("ffmpeg -i {HIDDEN}.mp4 a")),
        "{example}"
    );
    assert_eq!(example.chars().count(), 160);
}

#[test]
fn without_a_wave_there_is_no_program() {
    let d = Disk::configured();
    assert_eq!(programs::report(&d.ctx(), None).as_deref(), Ok("[]"));
    let e = programs::report(&d.ctx(), Some("wf_99")).unwrap_err();
    assert!(e.starts_with("wf_99 is no wave of the project in "), "{e}");
}

#[test]
fn the_live_board_tells_of_a_program_once_it_was_called_three_times() {
    let d = Disk::configured();
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let two = [("ffmpeg -i a b", false), ("ffmpeg -i a c", false)];
    let dir = d.run(&d.root(), RUN, &[caller(1, "build PA", &two)]);
    let mut p = Page::new(&d, None);
    let sent = p.look(8);
    assert!(!sent.contains(&"noticed".to_string()), "{sent:?}");
    assert_eq!(p.state().noticed, []);
    let more = |n: usize| {
        let call = call(
            200 + n as i64,
            &format!("toolu_{n}"),
            "Bash",
            json!({ "command": "ffmpeg -i a d" }),
        );
        append(&dir.join("agent-a0000001.jsonl"), &lines(&[call]));
    };
    for calls in [3, 4] {
        more(calls);
        assert!(p.look(1).contains(&"noticed".to_string()));
        let noticed = serde_json::to_value(p.state().noticed).unwrap();
        assert_eq!(noticed, json!([{ "name": "ffmpeg", "calls": calls }]));
    }
    assert!(
        !p.look(4).contains(&"noticed".to_string()),
        "only when it changed"
    );
}

/// Three calls in one wave: what the last one called counts for nothing in the next.
#[test]
fn the_next_wave_on_the_live_board_counts_anew() {
    let d = Disk::configured();
    let one = ("ffmpeg -i a b", false);
    let first = d.run(&d.root(), "wf_01", &[caller(1, "build PA", &[one, one])]);
    changed_at(&first, now_ms() - 60_000);
    let mut p = Page::new(&d, None);
    p.look(4);
    let calls = |p: &Page| {
        let events = p.state().events.into_iter();
        events.filter(|e| e.target == "m:app-ffmpeg").count()
    };
    assert_eq!(
        (shown_runs(&p).as_deref(), calls(&p)),
        (Some("wf_01"), 4),
        "with their results"
    );
    d.run(&d.root(), "wf_02", &[caller(2, "build CL", &[one])]);
    p.look(24);
    assert_eq!((shown_runs(&p).as_deref(), calls(&p)), (Some("wf_02"), 2));
    assert_eq!(p.state().noticed, []);
}
