//! What the program prints, where it listens, and how it ends.

use crate::harness::{Running, ends, git, program, write};
use std::io::{ErrorKind, Read};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::Output;
use std::time::Duration;
use wave_factory::transcripts::discover::slug;

/// The program refuses: exit code 2 and one reason, which names `what`.
pub fn refuses(out: &Output, what: &str) {
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{said}");
    assert!(said.contains(what), "{said}");
    assert!(out.stdout.is_empty());
}

#[test]
fn the_demo_is_served_to_this_computer_only() {
    let home = tempfile::tempdir().unwrap();
    let p = Running::start(&mut program(home.path(), &["--demo", "--port", "0"]));
    assert!(p.get("/api/info").contains("\"demo\":true"));
    assert!(p.get("/").contains("<title>Wave Factory Viewer</title>"));
    // The whole of 127.0.0.0/8 is this computer: a program that listens everywhere would answer here too.
    let other = SocketAddr::from((Ipv4Addr::new(127, 0, 0, 2), p.port));
    assert!(TcpStream::connect_timeout(&other, Duration::from_secs(5)).is_err());
}

#[test]
fn the_version_is_told_without_serving_anything() {
    let home = tempfile::tempdir().unwrap();
    let out = ends(&mut program(home.path(), &["--version"]));
    assert!(out.status.success());
    let said = String::from_utf8(out.stdout).unwrap();
    assert_eq!(said, format!("wave-viewer {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn what_cannot_be_served_ends_with_exit_code_2() {
    let home = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| ends(&mut program(home.path(), args));
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    refuses(&run(&["--demo", "--port", &port]), &port);
    refuses(&run(&["--port", "0", "--run", "wf_99"]), "wf_99");
    refuses(&run(&["--port", "0", "--claude-dir", "nowhere"]), "nowhere");
    write(&home.path().join("file"), "");
    refuses(&run(&["--port", "0", "--claude-dir", "file"]), "file");
    refuses(&run(&["--port", "0", "--project", "file"]), "file");
    refuses(&run(&["--port", "0", "--project", "nowhere"]), "nowhere");
    refuses(&run(&["--colour"]), "--colour");
}

/// The project `notes` in `home`, with a wave that Claude Code's transcripts tell of.
pub fn notes_with_a_wave(home: &Path, run: &str) {
    let root = home.join("notes");
    if !root.exists() {
        std::fs::create_dir(&root).unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
    }
    // The desk's session stands beside its folder of runs, both below the project's path with dashes.
    let runs = home.join("claude/projects").join(slug(&root));
    let run = runs.join("s-1/subagents/workflows").join(run);
    // The goal stands in the plan that `wave-factory` stored below $XDG_STATE_HOME.
    let state = wave_factory::project::state_dir(&home.join("state"), "notes", &root);
    write(
        &state.join("results/001-notes/wave.json"),
        r#"{"wave":"001-notes","size":"small","goal":"Notes can be found","lanes":[{"id":"PA","title":"Find notes"}]}"#,
    );
    let started = r#"{"type":"started","agentId":"a1","label":"build PA","phase":"Build"}"#;
    // Without the desk's own session only this label names the wave.
    let branch =
        r#"{"type":"started","agentId":"a2","label":"branch int/001-notes","phase":"Post"}"#;
    write(
        &run.join("journal.jsonl"),
        &format!("{started}\n{branch}\n"),
    );
    let first = format!(
        r#"{{"type":"user","timestamp":"2026-03-02T10:00:00.000Z","cwd":"{}","message":{{"role":"user","content":"ITEM PA: Find notes"}}}}"#,
        root.display()
    );
    write(&run.join("agent-a1.jsonl"), &format!("{first}\n"));
}

#[test]
fn a_wave_is_found_through_the_environment() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    notes_with_a_wave(&home, "wf_01");
    let p = Running::start(&mut program(&home, &["--port", "0", "--project", "notes"]));
    let runs = p.get("/api/runs");
    assert!(
        runs.contains("\"id\":\"wf_01\"") && runs.contains("Notes can be found"),
        "{runs}"
    );
    let info = p.get("/api/info");
    assert!(info.contains("\"project\":\"notes\"") && info.contains("\"lang\":\"\""));
}

#[test]
fn it_starts_with_a_language_and_with_a_run() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    notes_with_a_wave(&home, "wf_01");
    notes_with_a_wave(&home, "wf_02");
    let start = |more: &[&str]| {
        let args = [&["--port", "0", "--project", "notes"], more].concat();
        Running::start(&mut program(&home, &args))
    };
    // Whichever of the two changed last, the named one is shown.
    for run in ["wf_01", "wf_02"] {
        let p = start(&["--run", run, "--lang", "de"]);
        assert!(p.get("/api/info").contains("\"lang\":\"de\""));
        let shown = format!("\"id\":\"{run}\"");
        p.live(run, |said| said.contains(&shown));
    }
}

#[test]
fn a_page_that_stays_open_finds_the_program_started_again() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    notes_with_a_wave(&home, "wf_01");
    let start = |port: &str| {
        let args = ["--port", port, "--project", "notes"];
        Running::start(&mut program(&home, &args))
    };
    let whole = |said: &str| said.contains("event: snapshot") && said.contains("\"id\":\"wf_01\"");
    let first = start("0");
    let port = first.port;
    // The page's stream is open while the program ends, so its address is still in use for the system.
    let page = first.live("the wave", whole);
    drop(first);
    assert!(is_over(page));
    let second = start(&port.to_string());
    assert_eq!(second.port, port);
    second.live("the whole wave again", whole);
}

/// Whether the stream ends, instead of leaving the page with a board that stands still.
fn is_over(mut stream: TcpStream) -> bool {
    let mut rest = Vec::new();
    match stream.read_to_end(&mut rest) {
        Ok(_) => true,
        Err(e) => e.kind() == ErrorKind::ConnectionReset,
    }
}

#[test]
fn a_repository_named_by_the_environment_does_not_count() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let folder = |name: &str| {
        let root = home.join(name);
        std::fs::create_dir(&root).unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
        root
    };
    let (notes, other) = (folder("notes"), folder("other"));
    std::fs::create_dir(notes.join("src")).unwrap();
    // Without a config, git alone says which project a folder belongs to. It sets these for a hook that starts the
    // program.
    let mut c = program(&home, &["--port", "0", "--project", "notes/src"]);
    c.env("GIT_DIR", other.join(".git"))
        .env("GIT_WORK_TREE", &other);
    let p = Running::start(&mut c);
    assert!(p.get("/api/info").contains("\"project\":\"notes\""));
}
