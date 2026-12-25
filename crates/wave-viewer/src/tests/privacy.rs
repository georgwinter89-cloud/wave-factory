//! Nothing the project forbids may leave the program, whichever way it came in.

use super::server::{Server, of_project};
use super::{Disk, RUN, T0, agent, call, git, lines, result, told};
use crate::secrets::HIDDEN;
use serde_json::json;
use std::fs::File;

/// Matches the project's own `forbid`.
const MARK: &str = "internal-4711";

fn project() -> Disk {
    let d = Disk::configured();
    let root = d.root();
    let config = super::CONFIG.replace("on the shelf", MARK);
    d.write(&root.join("wave-factory.toml"), &config);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "start"]);
    git(&root, &["checkout", "-q", "-b", "lane/PA-002-search"]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", MARK]);

    let mut a = agent(1, "build PA", "Build", 0, 60);
    a.lines = vec![
        told(0, "x", &format!("ITEM PA: {MARK}")),
        call(
            1,
            "toolu_1",
            "Bash",
            json!({ "command": format!("ls {MARK}") }),
        ),
        result(2, "toolu_1", &format!("found {MARK}"), false),
        call(
            3,
            "toolu_2",
            "Read",
            json!({ "file_path": format!("src/{MARK}.rs") }),
        ),
        result(4, "toolu_2", &format!("// {MARK}"), false),
        call(
            5,
            "toolu_3",
            "WebFetch",
            json!({ "url": format!("https://{MARK}.example.org/{MARK}?q={MARK}") }),
        ),
        result(6, "toolu_3", MARK, false),
        call(7, "toolu_4", "WebSearch", json!({ "query": MARK })),
        call(
            8,
            "toolu_5",
            "Grep",
            json!({ "pattern": MARK, "path": MARK }),
        ),
        call(9, "toolu_6", MARK, json!({})),
        call(10, "toolu_7", "Agent", json!({ "description": MARK })),
        call(
            11,
            "toolu_8",
            "Bash",
            json!({ "command": format!("cargo test -p {MARK}") }),
        ),
        call(
            12,
            "toolu_9",
            "Bash",
            json!({ "command": format!("wave-factory device hold {MARK} -- ls") }),
        ),
    ];
    a.answer = None;
    d.run(&root, RUN, &[a]);

    let plan = json!({
        "wave": "002-search", "size": "full", "goal": MARK, "base": "",
        "lanes": [{ "id": "PA", "title": MARK }], "lenses": [{ "key": MARK, "text": MARK }],
        "integrator": { "id": "IN" }, "project": { "root": root },
    });
    let results = d.project().results().join("002-search");
    d.write(&results.join("wave.json"), &plan.to_string());
    d.launched(&root, RUN, plan);
    super::append(
        &d.desk(&root),
        &lines(&[told(3, "human", &format!("Hide {MARK}."))]),
    );
    let gate = json!({ "part": "a", "start": T0 + 1000, "end": null, "exit": null, "steps": [
        { "name": MARK, "run": format!("./{MARK}.sh"), "exit": 0, "seconds": 1, "warnings": 0 }] });
    d.write(&results.join("gate-a/run.json"), &gate.to_string());
    let holder = format!("pid=1\nwho={MARK}\n");
    d.write(&d.project().locks().join("gate.lock"), &holder);
    d
}

#[test]
fn a_forbidden_word_never_leaves_the_program() {
    let d = project();
    let gate = File::open(d.project().locks().join("gate.lock")).unwrap();
    gate.lock().unwrap();
    let s: Server = of_project(&d);
    let id = "a0000001";
    let answers = [
        ("/api/info", 1),
        ("/api/runs", 3),
        (&*format!("/api/replay?run={RUN}&after=1"), 16),
        (&*format!("/api/agent?run={RUN}&id={id}"), 10),
    ];
    for (path, places) in answers {
        let (status, _, body) = s.get(path);
        assert_eq!(status, 200, "{path}");
        assert!(!body.contains(MARK), "{path}: {body}");
        let hidden = body.matches(HIDDEN).count();
        assert!(hidden >= places, "{path} hides {hidden} places: {body}");
    }
    let seen = s
        .live()
        .wait_for(&["snapshot", "\"held\"", "rail:PA", "act.gate_step"]);
    assert!(!seen.contains(MARK), "{seen}");
    gate.unlock().unwrap();
}
