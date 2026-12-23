//! One memory limit and one queue for all sessions. The settings, the runtime folder and the slice of these tests are
//! their own: `World` sets the variables that lead there.

mod commands;
mod protect;
mod shell;
mod slice;
mod slot;

use crate::harness::{Ran, World, spawn, until, wait_for};
use std::path::PathBuf;
use std::process::{Child, Command};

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
    crate::harness::write(&settings_file(w), &text);
}

pub fn settings_file(w: &World) -> PathBuf {
    w.dir.path().join("config/wave-factory/machine.toml")
}

/// The folder of the queue.
pub fn runtime(w: &World) -> PathBuf {
    w.dir.path().join("run/wave-factory")
}

/// `wave-factory shell` with this line.
pub fn shell(w: &World, line: &str) -> Command {
    w.program(&w.root, &["shell", "--", line])
}

pub fn ran(command: &mut Command) -> Ran {
    Ran::of(command.output().unwrap())
}

/// A program that has a slot until `go` is there. It writes its number into the file `pid`.
pub fn holds(w: &World, name: &str) -> (Child, PathBuf) {
    let at = |end: &str| w.dir.path().join(format!("{name}.{end}"));
    let (pid, go) = (at("pid"), at("go"));
    let script = format!(
        "echo $$ > '{}'; {}",
        pid.display(),
        until(go.to_str().unwrap())
    );
    let child = spawn(
        w.program(&w.root, &["slot", "sh", "-c", &script])
            .env("WAVE_FACTORY_AGENT", name),
    );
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
