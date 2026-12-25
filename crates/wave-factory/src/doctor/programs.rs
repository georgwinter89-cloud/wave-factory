//! The programs that `doctor` asks for their version, and whether what belongs together has the same one.

use super::State;
use serde_json::Value;
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

/// Where the programs are installed from.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const VERSION: &str = env!("CARGO_PKG_VERSION");

const RUSTUP: &str = "https://rustup.rs";

/// What a program that was asked for its version did.
enum Asked {
    /// The first line it said.
    Said(String),
    /// It is there and failed; the first line of its complaint.
    Failed(String),
    Gone,
}

fn ask(file: &str, args: &[&str]) -> Asked {
    let out = Command::new(file)
        .args(args)
        // The cargo of rustup would else fetch the toolchain that a project names, which takes minutes and the network.
        .env("RUSTUP_AUTO_INSTALL", "0")
        .stdin(Stdio::null())
        .output();
    let first = |bytes: &[u8]| {
        let text = String::from_utf8_lossy(bytes);
        let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
        lines.next().map(str::to_string)
    };
    match out {
        Ok(out) if out.status.success() => Asked::Said(first(&out.stdout).unwrap_or_default()),
        Ok(out) => Asked::Failed(first(&out.stderr).unwrap_or_else(|| out.status.to_string())),
        Err(e) if e.kind() == ErrorKind::NotFound => Asked::Gone,
        Err(e) => Asked::Failed(e.to_string()),
    }
}

/// The first line the program says, None when it is missing or fails.
pub fn starts(file: &str, args: &[&str]) -> Option<String> {
    match ask(file, args) {
        Asked::Said(line) => Some(line),
        Asked::Failed(_) | Asked::Gone => None,
    }
}

pub fn program(name: &'static str, args: &[&str], repair: &str) -> (&'static str, State) {
    let state = starts(name, args).map_or(State::Missing(repair.into()), State::Ok);
    (name, state)
}

/// cargo, and what of it the steps of a project call. Those are asked through cargo as well, so without a cargo that works
/// they get no line: whatever it said about them would lead astray.
pub fn toolchain() -> Vec<(&'static str, State)> {
    let has_rustup = || starts("rustup", &["--version"]).is_some();
    let cargo = match ask("cargo", &["--version"]) {
        Asked::Said(line) => State::Ok(line),
        Asked::Gone => State::Missing(format!("install Rust from {RUSTUP}")),
        Asked::Failed(why) => State::Missing(if has_rustup() {
            format!(
                "it is there, but fails: `{why}`; run: rustup default stable; or, when rust-toolchain.toml names a \
                 toolchain for this project: rustup toolchain install"
            )
        } else {
            format!("it is there, but fails: `{why}`; install Rust anew from {RUSTUP}")
        }),
    };
    let works = matches!(cargo, State::Ok(_));
    let mut lines = vec![("cargo", cargo)];
    if works {
        for (name, word, component) in [
            ("cargo clippy", "clippy", "clippy"),
            ("rustfmt", "fmt", "rustfmt"),
        ] {
            let state = starts("cargo", &[word, "--version"]).map_or_else(
                || {
                    State::Missing(if has_rustup() {
                        format!("run: rustup component add {component}")
                    } else {
                        format!(
                            "install Rust from {RUSTUP}, which brings {component}, or your distribution's package of it"
                        )
                    })
                },
                State::Ok,
            );
            lines.push((name, state));
        }
    }
    lines
}

/// The live view, which a wave can do without.
pub fn viewer() -> State {
    let Some(said) = starts("wave-viewer", &["--version"]) else {
        return State::Note(format!(
            "the live view: `cargo install --locked --git {REPOSITORY} --tag v{VERSION} wave-viewer`"
        ));
    };
    match said.split_whitespace().last() {
        Some(VERSION) => State::Ok(said),
        version => State::Note(format!(
            "it is {}, this program {VERSION}: run /wave-factory:setup, it installs the fitting one",
            version.unwrap_or("of an unknown version")
        )),
    }
}

/// Whether the plugin in this folder has our version. Its skills name commands that another version may not have.
pub fn fits(plugin: &Path) -> State {
    let file = plugin.join(".claude-plugin/plugin.json");
    match version_in(&file) {
        Ok(version) if version == VERSION => {
            State::Ok(format!("the plugin and this program are {VERSION}"))
        }
        Ok(version) => State::Missing(format!(
            "the plugin is {version}, this program {VERSION}: run /wave-factory:setup, it installs the fitting one"
        )),
        Err(why) => State::Missing(format!(
            "{}: {why}, so nobody knows whether the plugin fits this program ({VERSION}): give the plugin's own folder with \
             --plugin; if that was it, install the plugin again",
            file.display()
        )),
    }
}

fn version_in(file: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let json: Value = serde_json::from_str(&text).map_err(|e| format!("no valid JSON ({e})"))?;
    let version = json["version"].as_str().ok_or("it names no version")?;
    Ok(version.into())
}
