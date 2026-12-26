//! `shell`: the line runs as if nothing stood between it and Claude Code.

use super::{
    PROGRAM, host_target, link, list, package, protected, ran, runner_key, runtime, settings_file,
    shell, waits,
};
#[cfg(target_os = "linux")]
use crate::harness::finish_within;
use crate::harness::{World, finish, spawn, wait_for, write};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Stdio};

const NOTE: &str = "the shared memory limit does not hold here";

/// The note about the missing systemd is another test's.
fn quiet(w: &World) {
    ran(&mut shell(w, "true"));
}

#[test]
fn a_line_goes_through_as_it_is() {
    let w = protected("");
    quiet(&w);
    for (line, out, code) in [
        ("exit 42", "", 42),
        ("printf '%s|' \"a b\" 'c\"d' \"it's\"", "a b|c\"d|it's|", 0),
        ("echo one\necho 'two\nthree'\n", "one\ntwo\nthree\n", 0),
        ("echo grün — 猫", "grün — 猫\n", 0),
        (
            "X=1; echo ${X} $X ${Y:-no} $((1+1)) '$$' \\$X",
            "1 1 no 2 $$ $X\n",
            0,
        ),
        (
            "echo %n %% \\\\x20 * | tr -d '*' | cut -c1-9",
            "%n %% \\x2\n",
            0,
        ),
        ("pwd", &format!("{}\n", w.root.display()), 0),
        ("echo $0", "bash\n", 0),
        ("", "", 0),
    ] {
        let ran = ran(&mut shell(&w, line));
        assert_eq!(
            (ran.out.as_str(), ran.err.as_str(), ran.code),
            (out, "", code),
            "{line}"
        );
    }
    // One that looks like an option is a command nobody has.
    for line in ["-x", "--help"] {
        ran(&mut shell(&w, line)).expect(127, &[&format!("{line}: ")]);
    }
}

#[test]
fn streams_signals_and_descriptors_go_through() {
    let w = protected("");
    quiet(&w);
    let mut child = spawn(shell(&w, "cat; echo to-err >&2; kill -TERM $$").stdin(Stdio::piped()));
    let pid = child.id();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"by hand\0\xff")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.stdout, b"by hand\0\xff");
    assert_eq!(output.stderr, b"to-err\n");
    assert_eq!(
        output.status.signal(),
        Some(libc::SIGTERM),
        "it ends by the signal itself"
    );

    // No process of the program stays in between.
    let child = spawn(&mut shell(&w, "echo $$"));
    let own = child.id();
    assert_ne!(pid, own);
    finish(child).expect(0, &[&format!("{own}\n")]);

    let file = w.dir.path().join("open");
    let line = format!(
        "exec 7>'{}'; {PROGRAM} shell -- 'echo through >&7'",
        file.display()
    );
    ran(&mut shell(&w, &line)).expect(0, &[]);
    assert_eq!(std::fs::read_to_string(file).unwrap(), "through\n");
}

#[test]
fn without_systemd_the_line_runs_with_one_note() {
    let w = protected("");
    let first = ran(&mut shell(&w, "echo ran")).expect(0, &["ran\n", NOTE]);
    assert_eq!(
        first
            .err
            .lines()
            .filter(|l| l.starts_with("factory: "))
            .count(),
        1
    );
    let second = ran(&mut shell(&w, "echo ran"));
    assert_eq!((second.out.as_str(), second.err.as_str()), ("ran\n", ""));
    // The queue needs no systemd.
    ran(&mut shell(&w, "echo $RUSTC_WRAPPER")).expect(0, &["run/wave-factory/", "/rustc-slot\n"]);
}

#[cfg(target_os = "macos")]
#[test]
fn without_a_memory_limit_to_join_the_line_runs_with_one_plain_note() {
    let w = protected("");
    let first = ran(&mut shell(&w, "echo ran")).expect(
        0,
        &[
            "ran\n",
            NOTE,
            "macOS has no counterpart to the shared memory limit",
        ],
    );
    for word in ["systemctl", "systemd", "cgroup", "busctl"] {
        assert!(!first.err.contains(word), "{word}: {}", first.err);
    }
    let second = ran(&mut shell(&w, "echo ran"));
    assert_eq!((second.out.as_str(), second.err.as_str()), ("ran\n", ""));
    let slow = w.dir.path().join("slow");
    w.fake(
        "busctl",
        &format!("echo call >> '{}'; exec sleep 300", slow.display()),
    );
    let started = std::time::Instant::now();
    ran(&mut shell(&w, "echo ran")).expect(0, &["ran\n"]);
    assert!(started.elapsed().as_secs() < 2 && !slow.exists());
}

#[test]
fn whatever_is_broken_the_line_still_runs() {
    let w = protected("");
    quiet(&w);
    write(&settings_file(&w), "slots = \"many\"\n");
    ran(&mut shell(&w, "echo ran; echo $RUSTC_WRAPPER")).expect(
        0,
        &["ran\n", "machine.toml", "the defaults hold", "rustc-slot"],
    );
    assert_eq!(ran(&mut shell(&w, "echo ran")).err, "", "said once");

    // A busctl that says no, a slice's name that is none, no place for the queue.
    list(&w, "");
    std::fs::remove_dir_all(runtime(&w)).unwrap();
    #[cfg(target_os = "linux")]
    {
        w.fake("busctl", "echo no such thing >&2; exit 1");
        ran(&mut shell(&w, "echo ran")).expect(0, &["ran\n", NOTE, "no such thing"]);
        std::fs::remove_dir_all(runtime(&w)).unwrap();
    }
    ran(shell(&w, "echo ran").env("WAVE_FACTORY_SLICE", "../x.slice")).expect(0, &["ran\n", NOTE]);
    let nowhere = w.dir.path().join("nowhere");
    let bare = ran(shell(&w, "echo ran").env("XDG_RUNTIME_DIR", &nowhere)).expect(0, &["ran\n"]);
    assert_eq!(
        bare.err, "",
        "no mark can be left, so it would be said each time"
    );
    std::fs::remove_dir_all(runtime(&w)).unwrap();
    std::fs::write(runtime(&w), "in the way").unwrap();
    ran(&mut shell(&w, "echo ran")).expect(0, &["ran\n"]);
}

/// The user's systemd may hang. The first command waits a moment for it, and the next ones not at all.
#[cfg(target_os = "linux")]
#[test]
fn a_silent_systemd_holds_up_one_command_for_a_moment() {
    let w = protected("");
    let calls = w.dir.path().join("calls");
    let hangs = format!("echo call >> '{}'; exec sleep 300", calls.display());
    w.fake("busctl", &hangs);
    let first = finish_within(spawn(&mut shell(&w, "echo ran")), 20);
    let first = first.expect(0, &["ran\n", NOTE, "does not answer"]);
    assert_eq!(first.err.matches(NOTE).count(), 1, "{}", first.err);
    for _ in 0..3 {
        let next = finish_within(spawn(&mut shell(&w, "echo ran")), 20);
        assert_eq!((next.out.as_str(), next.err.as_str()), ("ran\n", ""));
    }
    let calls = std::fs::read_to_string(calls).unwrap();
    assert_eq!(calls, "call\n", "asked once");
}

/// After an update or a move the links may lead nowhere, and another copy of the program may come and go.
#[test]
fn builds_go_on_whatever_becomes_of_the_program_s_copies() {
    let w = protected("slots = 2\nreserve_gb = 0");
    package(&w.root, &[]);
    quiet(&w);
    for name in ["rustc-slot", "run-slot"] {
        let link = link(&w, name);
        std::fs::remove_file(&link).unwrap();
        symlink("/nowhere/wave-factory", &link).unwrap();
    }
    let (ready, go) = (w.dir.path().join("ready"), w.dir.path().join("go"));
    let build = format!("{}; cargo build -q --offline", waits(&ready, &go));
    let builds = spawn(&mut shell(&w, &build));
    wait_for("the line", || ready.exists().then_some(()));
    // A copy that somebody built in another folder runs once and is deleted.
    let copy = w.dir.path().join("copy/wave-factory");
    std::fs::create_dir(copy.parent().unwrap()).unwrap();
    // By a program of its own: what another test starts meanwhile would inherit the file while it is open for writing, and
    // the kernel starts no such file.
    let copied = Command::new("cp").arg(PROGRAM).arg(&copy).status();
    assert!(copied.unwrap().success());
    let mut other = Command::new(&copy);
    w.prepare(
        other
            .current_dir(&w.root)
            .args(["shell", "--", "echo $RUSTC_WRAPPER"]),
    );
    let own = link(&w, "rustc-slot");
    let theirs = ran(&mut other).expect(0, &["/rustc-slot\n"]).out;
    assert_ne!(Path::new(theirs.trim()), own);
    std::fs::remove_file(&copy).unwrap();
    std::fs::write(go, "").unwrap();
    finish(builds).expect(0, &[]);
}

#[test]
fn a_project_that_is_not_on_the_list_runs_free() {
    let w = protected("");
    let line = &format!("echo [$RUSTC_WRAPPER${}]", runner_key(&host_target()));
    ran(&mut shell(&w, line)).expect(0, &["-slot"]);
    // The next line of the same session: only the list has changed.
    write(&settings_file(&w), "slots = 3\n");
    let free = ran(&mut shell(&w, line));
    assert_eq!((free.out.as_str(), free.err.as_str()), ("[]\n", ""));

    // The script names the project, because the line may start anywhere.
    list(&w, "");
    let away = w.dir.path();
    let mut from_away = shell(&w, line);
    ran(from_away.current_dir(away)).expect(0, &["[]"]);
    ran(from_away.env("WAVE_FACTORY_PROJECT", &w.root)).expect(0, &["-slot"]);
    // The owner may have written the list by hand, and through a link.
    let by_link = w.dir.path().join("by-link");
    symlink(&w.root, &by_link).unwrap();
    let text = format!("[[project]]\npath = \"{}\"\n", by_link.display());
    write(&settings_file(&w), &text);
    ran(&mut shell(&w, line)).expect(0, &["-slot"]);
    // Without it a worktree still belongs to its project.
    w.git(&w.root, &["worktree", "add", "--quiet", "../elsewhere"]);
    let tree = w.root.parent().unwrap().join("elsewhere");
    ran(shell(&w, line).current_dir(tree)).expect(0, &["-slot"]);
}
