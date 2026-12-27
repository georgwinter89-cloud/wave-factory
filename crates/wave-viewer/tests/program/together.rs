//! The board against files and locks that the real `wave-factory` makes.

use crate::harness::{Running, at_home, git, program, wave_factory, write};
use std::path::Path;
use std::process::{Child, Command};
use wave_factory::transcripts::discover::slug;

const CONFIG: &str = r#"
[project]
name = "notes"
[areas.notes]
paths = ["src/"]
[[gate.a]]
name = "slow tests"
run = "n=0; while [ ! -e ../go ] && [ $n -lt 1000 ]; do sleep 0.02; n=$((n+1)); done; test -e ../go"
[gate]
min_free_gb = 0
[[device]]
name = "pi"
"#;

const MANIFEST: &str =
    "[package]\nname = \"notes\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[workspace]\n";

const WAVE: &str = r#"{"wave":"001-notes","size":"small","goal":"Notes can be found","base":"main",
"lanes":[{"id":"PA","title":"Find notes","areas":["notes"],"owned":["src/"],"text":"Do it."}]}"#;

/// Stops the program if the test ends before it does.
struct Stopped(Child);

impl Drop for Stopped {
    fn drop(&mut self) {
        // It has ended when all went well; there is nothing to stop then.
        let _ = self.0.kill();
        self.0.wait().unwrap();
    }
}

fn now() -> String {
    let out = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%S.000Z"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().into()
}

/// The transcripts of a wave whose desk and first agent have just started.
fn transcripts(home: &Path, root: &Path) {
    let run = home
        .join("claude/projects")
        .join(slug(root))
        .join("s-1/subagents/workflows/wf_01");
    let started = |id: &str, label: &str| {
        format!(r#"{{"type":"started","agentId":"{id}","label":"{label}","phase":"Build"}}"#)
    };
    let journal = [
        started("a1", "build PA"),
        started("a2", "branch int/001-notes"),
    ];
    write(&run.join("journal.jsonl"), &(journal.join("\n") + "\n"));
    let first = format!(
        r#"{{"type":"user","timestamp":"{}","cwd":"{}","message":{{"role":"user","content":"ITEM PA: Find notes"}}}}"#,
        now(),
        root.display()
    );
    write(&run.join("agent-a1.jsonl"), &format!("{first}\n"));
}

/// A lane asks the desk with the real command, the desk answers and lets the lane edit a file that the plan gave to nobody:
/// the open page gets each by itself, and the file stands at that lane.
fn messages(home: &Path, root: &Path, board: &Running) {
    let talk = |args: &[&str], agent: Option<&str>| {
        let mut c = at_home(home, wave_factory(), args);
        c.current_dir(root).env("WAVE_FACTORY_WAVE", "001-notes");
        if let Some(agent) = agent {
            c.env("WAVE_FACTORY_AGENT", agent);
        }
        assert!(c.status().unwrap().success(), "{args:?}");
    };
    let ask = ["talk", "ask", "--to", "desk", "Are empty notes found?"];
    talk(&ask, Some("build PA"));
    board.live("the question", |said| {
        said.contains(r#""kind":"ask","from":"build PA","lane":"PA","to":"desk","re":null"#)
            && said.contains("Are empty notes found?")
    });
    talk(&["talk", "answer", "1", "No, they are left out."], None);
    board.live("the answer", |said| {
        said.contains(r#""kind":"answer","from":"desk","lane":"desk","to":"PA","re":1"#)
    });
    let why = "No other lane needs it.";
    let file = "docs/empty.md";
    talk(&["talk", "allow", "--to", "PA", "--why", why, file], None);
    board.live("the leave", |said| {
        said.contains(r#""kind":"allow","from":"desk","lane":"desk","to":"PA","re":null"#)
            && said.contains(why)
            && said.contains(file)
    });
    let page = board.get("/api/messages?run=wf_01");
    let allowed = format!(r#""allowed":[{{"path":"{file}","changed":false,"n":3}}]"#);
    assert!(page.contains(&allowed), "{page}");
    assert!(page.contains(r#""missing":false"#), "{page}");
    assert!(
        page.contains(r#""owned":[{"path":"src/","changed":false}]"#),
        "{page}"
    );
}

#[test]
fn the_board_shows_what_wave_factory_writes_and_holds() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let root = home.join("notes");
    write(&root.join("wave-factory.toml"), CONFIG);
    write(&root.join("Cargo.toml"), MANIFEST);
    write(
        &root.join("src/lib.rs"),
        "#[test]\nfn a_note_is_found() {}\n",
    );
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "Start"]);
    write(&home.join("wave.json"), WAVE);
    let factory = |folder: &Path, args: &[&str]| {
        let mut c = at_home(&home, wave_factory(), args);
        c.current_dir(folder);
        c
    };
    let run = |args: &[&str]| assert!(factory(&root, args).status().unwrap().success());
    run(&["plan", "../wave.json"]);
    transcripts(&home, &root);

    let board = Running::start(&mut program(&home, &["--port", "0", "--project", "notes"]));
    let lock = |id: &str, state: &str, who: &str| {
        format!(r#"{{"id":"{id}","state":"{state}","who":"{who}"#)
    };
    let free = [lock("gate", "free", ""), lock("dev-pi", "free", "")];
    board.live("the goal and two free locks", |said| {
        said.contains("Notes can be found") && free.iter().all(|l| said.contains(l))
    });

    messages(&home, &root, &board);

    let waits = "until [ -e go ]; do sleep 0.02; done";
    let hold = [
        "device",
        "hold",
        "pi",
        "--who",
        "build PA",
        "--minutes",
        "1",
    ];
    let mut hold = factory(&home.join("notes"), &hold);
    hold.args(["--", "sh", "-c", waits]).current_dir(&root);
    let gate = ["gate", "a", "--wave", "001-notes"];
    let mut held = [&mut hold, &mut factory(&root, &gate)].map(|c| Stopped(c.spawn().unwrap()));
    let both = [
        lock("gate", "held", "gate a of "),
        lock("dev-pi", "held", "build PA"),
    ];
    board.live("two held locks", |said| {
        both.iter().all(|l| said.contains(l))
    });

    write(&home.join("go"), "");
    write(&root.join("go"), "");
    let [device, gate] = &mut held;
    assert!(device.0.wait().unwrap().success());
    // `go` is a new file in the checkout: the gate ends, and it is red.
    assert_eq!(gate.0.wait().unwrap().code(), Some(1));
    board.live("the steps of the gate's record", |said| {
        said.contains("known reds") && said.contains("slow tests") && said.contains("act.gate_red")
    });

    // A test that cargo runs through the program leaves its record.
    let runner = format!("{} slot", wave_factory().display());
    let mut tests = at_home(&home, Path::new(env!("CARGO")), &["test", "--lib"]);
    let arch = std::env::consts::ARCH.to_uppercase();
    let system = if cfg!(target_os = "macos") {
        "APPLE_DARWIN"
    } else {
        "UNKNOWN_LINUX_GNU"
    };
    tests
        .current_dir(&root)
        .env(format!("CARGO_TARGET_{arch}_{system}_RUNNER"), runner)
        .env("CARGO_TARGET_DIR", home.join("target"))
        .env("CARGO_HOME", home.join("cargo"))
        .env("WAVE_FACTORY_WAVE", "001-notes")
        .env("WAVE_FACTORY_AGENT", "build PA");
    // rustup would look for its toolchains in the test's home.
    if let Some(real) =
        std::env::var_os("HOME").filter(|_| std::env::var_os("RUSTUP_HOME").is_none())
    {
        tests.env("RUSTUP_HOME", Path::new(&real).join(".rustup"));
    }
    assert!(tests.status().unwrap().success());
    let tests = board.get("/api/tests?run=wf_01");
    assert!(tests.contains(r#""name":"a_note_is_found""#), "{tests}");
    assert!(tests.contains(r#""who":"build PA""#), "{tests}");

    let after = Running::start(&mut program(&home, &["--port", "0", "--project", "notes"]));
    after.live("free locks again", |said| {
        free.iter().all(|l| said.contains(l))
    });
}
