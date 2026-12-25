//! `--programs`: what a wave used, as text for another program. No page, no port, and nothing written.

use crate::harness::{ends, git, program, write};
use crate::serve::{notes_with_a_wave, refuses};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use wave_factory::transcripts::discover::slug;

/// Every file below a folder.
fn files(folder: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path());
    let mut found: Vec<PathBuf> = all
        .flat_map(|p| if p.is_dir() { files(&p) } else { vec![p] })
        .collect();
    found.sort();
    found
}

#[test]
fn the_programs_of_the_newest_wave_are_listed_and_nothing_is_written() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    std::fs::create_dir(home.join("empty")).unwrap();
    git(&home.join("empty"), &["init", "-q", "-b", "main"]);
    let told = |args: &[&str]| -> Value {
        let out = ends(&mut program(&home, &[&["--programs"], args].concat()));
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    // No wave ran here, and Claude Code has no folder yet.
    assert_eq!(told(&["--project", "empty"]), json!([]));

    notes_with_a_wave(&home, "wf_01");
    let runs = home.join("claude/projects").join(slug(&home.join("notes")));
    let agent = runs.join("s-1/subagents/workflows/wf_01/agent-a1.jsonl");
    let mut text = std::fs::read_to_string(&agent).unwrap();
    for n in 1..5 {
        let time = format!("2026-03-02T10:00:0{n}.000Z");
        let input = json!({ "command": format!("blender -b {n}.blend") });
        let call =
            json!({ "type": "tool_use", "id": format!("t{n}"), "name": "Bash", "input": input });
        let said = json!({ "type": "tool_result", "tool_use_id": format!("t{n}"), "content": "", "is_error": n == 2 });
        for (who, block) in [("assistant", call), ("user", said)] {
            let line = json!({ "type": who, "timestamp": time, "message": { "role": who, "content": [block] } });
            text += &format!("{line}\n");
        }
    }
    write(&agent, &text);
    let before = files(&home);
    let want = json!([{ "name": "blender", "calls": 4, "failed": 1, "agents": ["build PA"], "example": "blender -b 1.blend" }]);
    assert_eq!(told(&["--project", "notes"]), want);
    assert_eq!(told(&["--project", "notes", "--run", "wf_01"]), want);
    // The config names it, so there is nothing to ask about.
    write(
        &home.join("notes/wave-factory.toml"),
        "[project]\nname = \"notes\"\n[[program]]\nname = \"Blender\"\n",
    );
    assert_eq!(told(&["--project", "notes"]), json!([]));
    std::fs::remove_file(home.join("notes/wave-factory.toml")).unwrap();
    assert_eq!(files(&home), before);

    let run = |args: &[&str]| ends(&mut program(&home, args));
    refuses(
        &run(&["--programs", "--project", "notes", "--run", "wf_99"]),
        "wf_99",
    );
    refuses(&run(&["--programs", "--port", "0"]), "--port");
    refuses(&run(&["--programs", "--demo"]), "--demo");
}
