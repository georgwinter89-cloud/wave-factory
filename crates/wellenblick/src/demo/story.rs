//! The invented wave: an owner wants nested lists and a watch mode in a small Markdown program.

use super::actor::{Actor, at, tests};
use super::lanes::{Crew, Lane};
use super::{Demo, ROOT, in_state};
use crate::gitlog::BranchLog;
use crate::labels::LENSES;
use serde_json::{Value, json};

const WAVE: &str = "001-lists";

const PA: Lane = Lane {
    id: "PA",
    title: "Nested lists in the parser",
    krate: "inkwell-core",
    dir: "crates/inkwell-core",
    file: "crates/inkwell-core/src/lists.rs",
    from: "main",
    worktree: "/home/alice/inkwell-wt/001-lists-PA",
};
const HT: Lane = Lane {
    id: "HT",
    title: "HTML for nested lists",
    krate: "inkwell-html",
    dir: "crates/inkwell-html",
    file: "crates/inkwell-html/src/render.rs",
    from: "lane/PA-001-lists",
    worktree: "/home/alice/inkwell-wt/001-lists-HT",
};
const CL: Lane = Lane {
    id: "CL",
    title: "Watch mode for the command line",
    krate: "inkwell",
    dir: "crates/inkwell",
    file: "crates/inkwell/src/watch.rs",
    from: "main",
    worktree: "/home/alice/inkwell-wt/001-lists-CL",
};

/// The last line of a green gate.
fn gate_said(part: &str) -> String {
    let record = in_state(&format!("results/{WAVE}/gate-{part}/run.json"));
    format!("GREEN: gate part {part}, {record}")
}

/// When the wave starts, in minutes of the demo's day.
const GO: f64 = 9.0;

pub fn wave() -> Demo {
    let mut crew = Crew::default();
    let t = PA.scout(&mut crew, GO + 0.1);
    let built = PA.build(&mut crew, t, |a| {
        a.edit("crates/inkwell-core/src/tree.rs").think(0.4);
        a.red(0.8, "cargo test -p inkwell-core lists", &tests(46, 1))
            .think(0.5);
        a.read("crates/inkwell-core/tests/lists.rs")
            .think(0.4)
            .edit(PA.file);
        a.sh(0.8, "cargo test -p inkwell-core lists", &tests(47, 0));
        a.write("crates/inkwell-core/tests/nested.rs").think(0.3);
        a.sh(0.8, "cargo test -p inkwell-core", &tests(48, 0));
    });
    let checked = PA.check(&mut crew, built, "correctness");
    let pa = PA.fix(&mut crew, checked, "correctness");

    let t = CL.scout(&mut crew, GO + 0.3);
    let built = CL.build(&mut crew, t, |a| {
        a.tool(
            0.2,
            "WebSearch",
            &json!({ "query": "debounce file change events" }),
            "10 results",
        );
        a.write(CL.file)
            .think(0.6)
            .edit("crates/inkwell/src/main.rs");
        a.sh(1.1, "cargo build -p inkwell", "Finished in 64.80s")
            .think(0.3);
        let hold =
            "wave-factory device hold pi --who 'build CL' --minutes 10 -- ssh pi inkwell --watch";
        a.sh(1.6, hold, "rebuilt 3 pages in 12 ms").think(0.4);
        a.sh(0.9, "cargo test -p inkwell", &tests(23, 0));
    });
    let cl = CL.check(&mut crew, built, "");

    let t = HT.scout(&mut crew, pa + 0.1);
    let built = HT.build(&mut crew, t, |a| {
        a.edit("crates/inkwell-html/src/escape.rs").think(0.4);
        a.sh(0.9, "cargo test -p inkwell-html", &tests(31, 0));
    });
    let checked = HT.check(&mut crew, built, "upkeep");
    let ht = HT.fix(&mut crew, checked, "upkeep");

    let joined = join(&mut crew, ht.max(cl));
    let desk = desk(joined.end);
    let commit =
        |t: f64, hash: &str, subject: &str| format!("{hash}\t{}\t0f0f0f0\t{subject}", at(t) / 1000);
    let merge = |t: f64, hash: &str, id: &str| {
        let time = at(t) / 1000;
        format!("{hash}\t{time}\t0f0f0f0 1f1f1f1\tMerge branch 'lane/{id}-{WAVE}' into int/{WAVE}")
    };
    let branch = |rail: &str, branch: String, lines: Vec<String>| BranchLog {
        rail: rail.into(),
        branch,
        lines,
    };
    let lane = |l: &Lane, lines| branch(l.id, format!("lane/{}-{WAVE}", l.id), lines);
    Demo {
        branches: vec![
            lane(
                &PA,
                vec![
                    commit(pa - 6.0, "3a91c04", PA.title),
                    commit(pa - 1.8, "5d02b7e", "Keep the marker of an empty item"),
                ],
            ),
            lane(&CL, vec![commit(cl - 4.0, "9be4410", CL.title)]),
            lane(
                &HT,
                vec![
                    commit(ht - 6.0, "71fd3c2", HT.title),
                    commit(ht - 1.8, "c06a915", "Name the indent once"),
                ],
            ),
            branch(
                "IN",
                format!("int/{WAVE}"),
                vec![
                    merge(joined.merged, "e4410a7", "PA"),
                    merge(joined.merged + 0.4, "18c9d3f", "CL"),
                    merge(joined.merged + 0.8, "b27e650", "HT"),
                ],
            ),
        ],
        gates: vec![
            gate("a", joined.gate, &[("tests", "cargo test --workspace", 96)]),
            gate(
                "b",
                desk.gate,
                &[("end to end", "./tests/end-to-end.sh", 118)],
            ),
        ],
        plan: plan(),
        agents: crew.0,
        start: at(GO),
        end: at(joined.end),
        after: at(desk.actor.t + 0.3) - at(joined.end),
        desk: desk.actor,
    }
}

fn plan() -> Value {
    let lane =
        |l: &Lane, after: Option<&str>| json!({ "id": l.id, "title": l.title, "after": after });
    json!({
        "wave": WAVE, "size": "full", "base": "0f0f0f0",
        "goal": "Nested lists work from the parser to the page, and the program rebuilds when a file changes.",
        "lanes": [lane(&PA, None), lane(&HT, Some("PA")), lane(&CL, None)],
        "integrator": { "id": "IN" }, "project": { "name": "inkwell", "root": ROOT },
    })
}

/// A finished green record of the gate that began at `start`.
fn gate(part: &str, start: f64, steps: &[(&str, &str, i64)]) -> (String, Value) {
    let seconds: i64 = steps.iter().map(|s| s.2).sum();
    let step = |(name, run, seconds): &(&str, &str, i64)| json!({ "name": name, "run": run, "exit": 0, "seconds": seconds, "warnings": 0 });
    let record = json!({
        "part": part, "wave": WAVE, "start": at(start), "end": at(start) + seconds * 1000, "exit": 0,
        "steps": steps.iter().map(step).collect::<Vec<_>>(),
    });
    (format!("gate-{part}"), record)
}

/// When the parts of the joining happened, in minutes.
struct Joined {
    merged: f64,
    gate: f64,
    end: f64,
}

fn join(crew: &mut Crew, start: f64) -> Joined {
    let task = "IN: join the lanes";
    let t = crew.agent(
        "scope IN",
        "Integrate",
        start + 0.1,
        "the files each lane changed",
        |a| {
            a.sh(
                0.1,
                "git diff --name-only main...lane/PA-001-lists",
                "3 files",
            )
            .think(0.2);
            json!({ "lanes": [{ "id": "PA" }, { "id": "HT" }, { "id": "CL" }] })
        },
    );
    let t = crew.agent("scout IN", "Integrate", t, task, |a| {
        a.read("factory/CONTRACTS.md")
            .search("ListItem", "crates")
            .think(0.7);
        json!({ "map": "where the lanes meet" })
    });
    let (mut merged, mut gate) = (t, t);
    let t = crew.agent("build IN", "Integrate", t, task, |a| {
        a.sh(
            0.1,
            "wave-factory worktree add IN 001-lists main --integrator",
            "worktree ready",
        );
        merged = a.t + 0.1;
        for id in ["PA", "CL", "HT"] {
            a.sh(
                0.28,
                &format!("git merge --no-ff lane/{id}-001-lists"),
                "Merge made",
            );
        }
        a.think(0.3).edit("crates/inkwell/Cargo.toml");
        a.sh(0.9, "cargo check --workspace", "Finished in 52.10s");
        gate = a.t + 0.05;
        a.sh(1.7, "wave-factory gate a --wave=001-lists", &gate_said("a"))
            .think(0.2);
        json!({ "done": true, "summary": "joined" })
    });
    let all = Lane {
        id: "IN",
        title: "the joined work",
        krate: "inkwell",
        ..CL
    };
    let mut end = t;
    for (i, lens) in LENSES.into_iter().enumerate() {
        let t = crew.agent(
            &format!("check IN {lens}"),
            "Integrate",
            t + 0.1 * i as f64,
            task,
            |a| {
                a.sh(
                    0.06,
                    "git diff main...int/001-lists --stat",
                    "9 files changed",
                )
                .think(0.4);
                a.read(all.file)
                    .think(0.6 + 0.3 * i as f64)
                    .search("nested", "crates")
                    .think(0.5);
                json!({ "findings": [] })
            },
        );
        end = end.max(t);
    }
    let t = crew.agent(
        "branch int/001-lists",
        "Post",
        end,
        "is the branch there?",
        |a| {
            a.sh(0.05, "git rev-parse int/001-lists", "b27e650");
            json!({ "commit": "4c1d8e2", "files": ["src/lib.rs"], "error": "" })
        },
    );
    let mut end = t;
    for lens in ["wiring", "integration"] {
        let t = crew.agent(
            &format!("check IN post {lens}"),
            "Post",
            t + 0.1,
            task,
            |a| {
                a.read("factory/CONTRACTS.md")
                    .think(0.5)
                    .read("crates/inkwell/src/main.rs");
                a.sh(1.0, "cargo test --workspace nested", &tests(12, 0))
                    .think(0.6);
                json!({ "findings": [] })
            },
        );
        end = end.max(t);
    }
    Joined { merged, gate, end }
}

/// The desk before and after the wave, and when it ran the gate's second part.
struct Desk {
    actor: Actor,
    gate: f64,
}

fn desk(wave_end: f64) -> Desk {
    let mut d = Actor::new(0, "desk", "", 0.4);
    let human = Some("human");
    d.told(
        human,
        "Nested lists come out flat. And I would like a watch mode.",
    )
    .think(0.3);
    d.read("AGENTS.md")
        .read("factory/OPEN.md")
        .read("factory/DECISIONS.md")
        .think(0.6);
    d.search("ListItem", "crates")
        .read("crates/inkwell-core/src/lists.rs")
        .think(0.5);
    let ask = |q: &str| json!({ "questions": [{ "question": q }] });
    d.tool(
        1.2,
        "AskUserQuestion",
        &ask("Which size: small, lean or full?"),
        "full",
    )
    .think(0.3);
    d.write("factory/waves/001-lists.json").think(0.2);
    d.sh(
        0.1,
        "wave-factory plan factory/waves/001-lists.json",
        "agents: at least 28 when every lane finishes and no check finds anything, at most 93",
    )
    .think(0.4);
    d.t = GO - 0.6;
    d.told(human, "Go.").think(0.5);
    d.tool(
        0.05,
        "Workflow",
        &json!({ "name": "wave-factory:wave", "args": plan() }),
        "started",
    );
    d.t = wave_end + 0.1;
    d.told(Some("task-notification"), "the wave is done")
        .think(0.5);
    let gate = d.t + 0.05;
    d.sh(2.1, "wave-factory gate b --wave=001-lists", &gate_said("b"))
        .think(0.3);
    d.sh(0.05, "wave-factory reds list", "no open rows")
        .think(0.3);
    let merge = ask("Everything is green. May it go into main?");
    d.tool(1.0, "AskUserQuestion", &merge, "Yes, merge it.")
        .think(0.1);
    d.sh(
        0.1,
        "wave-factory merge 001-lists --owner-said 'Yes, merge it.'",
        "merged",
    )
    .think(0.2);
    d.edit("factory/OPEN.md")
        .edit("factory/DECISIONS.md")
        .think(0.3);
    d.sh(
        0.9,
        "wave-factory release dry 0.2.0",
        "GREEN: release 0.2.0 can be published; nothing was changed",
    )
    .think(0.2);
    d.tool(0.8, "AskUserQuestion", &ask("Publish 0.2.0?"), "Yes.")
        .think(0.1);
    d.sh(
        0.7,
        "wave-factory release publish 0.2.0 --owner-said 'Yes.'",
        "published v0.2.0",
    )
    .think(0.4);
    d.sh(
        0.1,
        "wave-factory worktree remove 001-lists",
        "4 worktrees removed",
    )
    .think(0.3);
    Desk { actor: d, gate }
}
