//! Programs of their own: which word of a command is one, and which of them a wave called often enough for a card.

use super::live::Page;
use super::{Agent, CONFIG, Disk, RUN, agent, append, args, call, lines, result, rules};
use crate::classify::{Call, classify};
use crate::model::Kind;
use crate::programs;
use crate::runs::snapshot;
use crate::secrets::HIDDEN;
use crate::shell::{READERS, WRITERS};
use crate::source::Files;
use serde_json::{Value, json};

fn bash(cmd: &str) -> Call {
    classify(&rules(), "Bash", &json!({ "command": cmd }), false)
}

/// The program that a command shows; none when it shows something else.
fn shown(cmd: &str) -> Option<String> {
    let c = bash(cmd);
    let name = c.target.strip_prefix("m:app-").map(String::from);
    assert_eq!(name.is_some(), c.kind == Kind::App, "{cmd}: {c:?}");
    if let Some(name) = &name {
        let say = serde_json::to_value(&c.say).unwrap();
        assert_eq!(
            say,
            json!({ "key": "act.program", "args": { "name": name } })
        );
    }
    name
}

#[test]
fn a_program_of_its_own_is_found_behind_what_starts_it() {
    for (cmd, name) in [
        ("blender -b a.blend -o out.png", "blender"),
        (
            "/opt/blender-5.0/blender -b a.blend > render.log 2>&1",
            "blender",
        ),
        ("~/apps/godot --headless", "godot"),
        (
            "cd /home/alice/notes && nice -n 19 timeout 600 ffmpeg -i a.mp4 b.gif",
            "ffmpeg",
        ),
        (
            "sudo -u alice env -u DISPLAY ffmpeg -i a.mp4 b.gif",
            "ffmpeg",
        ),
        (
            "xvfb-run -a -s '-screen 0 1280x720x24' blender -b a.blend",
            "blender",
        ),
        (
            "xvfb-run --server-args='-screen 0 1x1x24' -- blender -b a.blend",
            "blender",
        ),
        (
            "flatpak run --branch stable --filesystem=home org.blender.Blender -b a.blend",
            "Blender",
        ),
        (
            "flatpak --user run org.inkscape.Inkscape//stable a.svg",
            "Inkscape",
        ),
        ("for f in *.blend; do blender -b \"$f\"; done", "blender"),
        ("if ! blender -b a.blend; then exit 1; fi", "blender"),
        ("(blender -b a.blend)", "blender"),
        ("OUT=$(blender --version | head -1); echo $OUT", "blender"),
        ("OUT=\"$(blender --version)\"", "blender"),
        (
            "render() { blender -b \"$1\"; }; render a.blend; render b.blend",
            "blender",
        ),
        (
            "bash -c 'mkdir -p out && blender -b a.blend' && cat out/log",
            "blender",
        ),
        ("cat a.txt | ffmpeg -i - b.gif | tee log", "ffmpeg"),
        ("blender -b a.blend & sleep 5; wait", "blender"),
        (
            "cp a.blend b.blend && sed -i s/a/b/ x && blender -b b.blend",
            "blender",
        ),
    ] {
        assert_eq!(shown(cmd).as_deref(), Some(name), "{cmd}");
    }
}

#[test]
fn a_word_that_is_no_program_of_its_own_gets_no_card() {
    for cmd in [
        "./load-it a b",
        "tools/render a.blend",
        "/home/alice/notes/tools/render a",
        "/home/alice/notes-wt/002-search-PA/tools/render a",
        "/tmp/build/render a",
        "/opt/other/target/release/render a",
        "/home/alice/.local/../notes/tools/render a",
        "bash render.sh",
        "sh -x ./render.sh",
        "$TOOL -b a.blend",
        "${TOOL} -b a.blend",
        "`which blender` -b a.blend",
        "command -v blender ffmpeg",
        "which blender",
        "flatpak install org.blender.Blender",
        "flatpak list",
        "HEAD=$(git rev-parse HEAD)",
        "files=(one two three); echo ${files[@]}",
        "files=(\n  one\n  two\n)\necho",
        "case $x in blender) echo yes;; esac",
        "for blender in a b; do echo $blender; done",
        "render() { cat \"$1\"; }; render a; render b",
        "function render { cat \"$1\"; }; render a",
        "[[ -f blender ]] && echo yes",
        "python3.12 render.py",
        "/usr/bin/node render.js",
        "/usr/bin/tar xf a.tar",
        "ssh pi blender -b a.blend",
        "npm run render",
        "internal-42 a",
        "cat > note.md <<'EOF'\nblender -b a.blend\nEOF",
    ] {
        assert_eq!(shown(cmd), None, "{cmd}");
    }
    for name in READERS.iter().chain(&WRITERS) {
        assert_eq!(shown(&format!("{name} a")), None, "{name}");
    }
}

/// A build, a test, a held device and what goes to git or the web tell more than a program; files tell less.
#[test]
fn a_more_telling_command_beside_a_program_decides() {
    for (cmd, target) in [
        ("blender -b a.blend && cargo build", "m:compiler"),
        ("cargo test -p store; blender -b a.blend", "m:tests"),
        (
            "wave-factory device hold pi --who me -- blender -b a.blend",
            "m:dev-pi",
        ),
        ("blender -b a.blend && git commit -m x", "m:git"),
        ("cargo fmt && blender -b a.blend", "m:app-blender"),
        ("blender -b a.blend && cat factory/OPEN.md", "m:app-blender"),
    ] {
        let c = bash(cmd);
        assert_eq!(c.target, target, "{cmd}");
        assert!(c.also.iter().all(|(_, t)| !t.starts_with("m:app-")));
    }
    let c = bash("blender -b a.blend && cat factory/OPEN.md");
    assert_eq!(c.also, [(Kind::Read, "b:open".to_string())]);
}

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
