//! One memory limit and one queue for all sessions. The settings, the runtime folder and the slice of these tests are
//! their own: `World` sets the variables that lead there.

mod commands;
#[cfg(target_os = "linux")]
mod protect;
mod queue;
mod shell;
#[cfg(target_os = "linux")]
mod slice;
mod slot;

use crate::harness::{Ran, World, spawn, until, wait_for, write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

pub const PROGRAM: &str = env!("CARGO_BIN_EXE_wave-factory");

#[cfg(target_os = "linux")]
pub fn host_targets() -> Vec<String> {
    let arch = std::env::consts::ARCH;
    ["gnu", "musl"]
        .map(|libc| format!("{arch}-unknown-linux-{libc}"))
        .into()
}

#[cfg(target_os = "macos")]
pub fn host_targets() -> Vec<String> {
    vec![format!("{}-apple-darwin", std::env::consts::ARCH)]
}

pub fn host_target() -> String {
    host_targets().remove(0)
}

pub fn runner_key(target: &str) -> String {
    format!(
        "CARGO_TARGET_{}_RUNNER",
        target.to_uppercase().replace('-', "_")
    )
}

/// A project on the list of protected ones, with these settings for the computer.
pub fn protected(settings: &str) -> World {
    protected_in("parser", settings)
}

pub fn protected_in(folder: &str, settings: &str) -> World {
    let w = World::named(folder, crate::harness::PLAIN);
    list(&w, settings);
    w
}

/// Writes machine.toml with the world's project on the list.
pub fn list(w: &World, settings: &str) {
    let root = w.root.display();
    let text = format!("{settings}\n[[project]]\npath = \"{root}\"\n");
    write(&settings_file(w), &text);
}

pub fn settings_file(w: &World) -> PathBuf {
    w.dir.path().join("config/wave-factory/machine.toml")
}

/// The folder of the queue.
pub fn runtime(w: &World) -> PathBuf {
    w.dir.path().join("run/wave-factory")
}

/// A link that cargo gets, as the first command has made it.
pub fn link(w: &World, name: &str) -> PathBuf {
    let folders = std::fs::read_dir(runtime(w)).unwrap();
    let mut links = folders.map(|f| f.unwrap().path().join(name));
    links.find(|link| link.is_symlink()).expect("a link")
}

/// `wave-factory shell` with this line.
pub fn shell(w: &World, line: &str) -> Command {
    w.program(&w.root, &["shell", "--", line])
}

pub fn ran(command: &mut Command) -> Ran {
    Ran::of(command.output().unwrap())
}

/// Shell words that write their process's number into `pid` and wait for `go`.
pub fn waits(pid: &Path, go: &Path) -> String {
    let until = until(go.to_str().unwrap());
    format!("echo $$ > '{}'; {until}", pid.display())
}

/// Shell words that compute until `go` is there. Whoever sleeps instead stands still for the queue, and after ten seconds the
/// next one starts beside it: on a busy computer a test needs longer than that. They end with the test, too.
pub fn computes(w: &World, go: &Path) -> String {
    format!(
        "while [ ! -e '{}' ] && [ -d '{}' ] && kill -0 {}; do :; done",
        go.display(),
        w.root.display(),
        std::process::id()
    )
}

/// A program that has a slot and works until `go` is there. It writes its number into the file `<name>.pid`.
pub fn holds(w: &World, name: &str) -> (Child, PathBuf) {
    let at = |end: &str| w.dir.path().join(format!("{name}.{end}"));
    let go = at("go");
    let script = format!("echo $$ > '{}'; {}", at("pid").display(), computes(w, &go));
    let mut slot = w.program(&w.root, &["slot", "sh", "-c", &script]);
    let child = spawn(slot.env("WAVE_FACTORY_AGENT", name));
    (child, go)
}

/// Waits until the listing of `wave-factory machine` has all these words, and gives it.
#[track_caller]
pub fn shows(w: &World, words: &[&str]) -> String {
    wait_for(&format!("{words:?}"), || {
        let out = w.run(&["machine"]).expect(0, &[]).out;
        words.iter().all(|word| out.contains(word)).then_some(out)
    })
}

/// A line with cargo, which finds no settings and no crates of the developer.
pub fn cargo(w: &World, line: &str) -> Command {
    let mut command = shell(w, line);
    command
        .env("CARGO_HOME", w.dir.path().join("cargo"))
        .env("CARGO_NET_OFFLINE", "true");
    command
}

/// A package that needs no other one.
pub fn package(folder: &Path, files: &[(&str, &str)]) {
    write(
        &folder.join("Cargo.toml"),
        "[package]\nname = \"tiny\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[workspace]\n",
    );
    for (name, text) in files {
        write(&folder.join(name), text);
    }
}

/// A wrapper or a runner that writes down when a program starts and ends.
pub fn notes(w: &World, name: &str) -> (PathBuf, PathBuf) {
    let (script, log) = (
        w.dir.path().join(name),
        w.dir.path().join(format!("{name}.log")),
    );
    let text = format!(
        "case \"$*\" in *-vV*|*___*) exec \"$@\";; esac\n\
         echo \"start $*\" >> '{0}'; sleep 0.05; \"$@\"; code=$?; echo end >> '{0}'; exit $code",
        log.display()
    );
    w.script(&script, &text);
    (script, log)
}

/// How many ran at the same time at most, and how many there were.
pub fn most(log: &Path) -> (i32, usize) {
    let text = std::fs::read_to_string(log).unwrap();
    let (mut now, mut most) = (0, 0);
    for line in text.lines() {
        now += if line == "end" { -1 } else { 1 };
        most = most.max(now);
    }
    assert_eq!(now, 0, "each has ended:\n{text}");
    (most, text.lines().filter(|l| *l != "end").count())
}
