//! What the owner had set for cargo before the queue took its place: a wrapper such as sccache, and a runner for test
//! programs. Both still get every call, inside the slot. A setting in the environment is found under another name, where
//! `shell` put it; one in a `config.toml` is looked up as cargo does it, from the folder that cargo runs in.

mod cfg;

use super::runtime;
use crate::processes;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

pub const RUSTC_WRAPPER: &str = "RUSTC_WRAPPER";

/// The variable that keeps the value which `key` had.
pub fn name(key: &str) -> String {
    format!("WAVE_FACTORY_KEPT_{key}")
}

/// cargo's variable for the runner of a target.
pub fn runner_key(target: &str) -> String {
    let target = target.to_uppercase().replace('-', "_");
    format!("CARGO_TARGET_{target}_RUNNER")
}

/// The names cargo may have for programs of this computer. To ask rustc would cost time at every command.
pub fn host_targets() -> [String; 2] {
    let arch = match std::env::consts::ARCH {
        "riscv64" => "riscv64gc",
        "x86" => "i686",
        arch => arch,
    };
    ["gnu", "musl"].map(|libc| format!("{arch}-unknown-linux-{libc}"))
}

/// The wrapper to put before rustc. Set and empty means none, as for cargo.
pub fn wrapper() -> Option<OsString> {
    let set = std::env::var_os(name(RUSTC_WRAPPER))
        .or_else(|| std::env::var_os("CARGO_BUILD_RUSTC_WRAPPER"));
    let found = set.or_else(|| {
        configs().iter().find_map(|(folder, config)| {
            let value = config.get("build")?.get("rustc-wrapper")?.as_str()?;
            Some(program(folder, value))
        })
    });
    found.filter(|w| !w.is_empty() && !runtime::is_own(w))
}

/// The words to put before the program that cargo would run.
pub fn runner(started: &Path) -> Vec<OsString> {
    let target = target_of(started);
    let words = match std::env::var_os(name(&runner_key(&target))) {
        Some(set) => {
            let set = set.to_string_lossy();
            set.split_whitespace().map(OsString::from).collect()
        }
        None => configured_runner(&target, &configs()).unwrap_or_default(),
    };
    match words.first() {
        Some(first) if !runtime::is_own(first) => words,
        _ => Vec::new(),
    }
}

/// With `--target` its name is a folder in the program's path; without, the program is for this computer.
fn target_of(started: &Path) -> String {
    let [gnu, musl] = host_targets();
    let named = |target: &str| started.iter().any(|part| part == target);
    if named(&musl) || (cfg!(target_env = "musl") && !named(&gnu)) {
        musl
    } else {
        gnu
    }
}

/// The table of the target itself counts before one with `cfg(...)`.
fn configured_runner(target: &str, configs: &[(PathBuf, Table)]) -> Option<Vec<OsString>> {
    let of = |fits: &dyn Fn(&str) -> bool| {
        configs.iter().find_map(|(folder, config)| {
            let targets = config.get("target")?.as_table()?;
            let mut runners = targets.iter().filter(|(name, _)| fits(name));
            runners.find_map(|(_, table)| words(folder, table.get("runner")?))
        })
    };
    of(&|name| name == target).or_else(|| of(&|name| cfg::holds(name, target)))
}

/// A runner is one text with spaces or a list of words.
fn words(folder: &Path, runner: &Value) -> Option<Vec<OsString>> {
    let words: Vec<&str> = match runner {
        Value::String(text) => text.split_whitespace().collect(),
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => return None,
    };
    let (first, rest) = words.split_first()?;
    let rest = rest.iter().map(OsString::from);
    Some(
        std::iter::once(program(folder, first))
            .chain(rest)
            .collect(),
    )
}

/// A program in a config: a bare name is looked up on PATH, a path begins at the folder that holds `.cargo`.
fn program(folder: &Path, value: &str) -> OsString {
    if value.contains('/') {
        folder.join(value).into()
    } else {
        value.into()
    }
}

/// The config files that count where cargo runs, the nearest first, each with the folder its paths begin at. One that
/// cannot be read is left out: cargo has refused it before it called anybody.
fn configs() -> Vec<(PathBuf, Table)> {
    let Some(from) = cargo_s_folder() else {
        return Vec::new();
    };
    let set = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty());
    let home = set("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(Path::new(&set("HOME")?).join(".cargo")));
    let mut folders: Vec<PathBuf> = from.ancestors().map(|a| a.join(".cargo")).collect();
    folders.extend(home.filter(|home| !folders.contains(home)));
    let read = |folder: PathBuf| {
        let mut files = ["config", "config.toml"]
            .map(|name| folder.join(name))
            .into_iter();
        let text = files.find_map(|file| std::fs::read_to_string(file).ok())?;
        Some((folder.parent()?.into(), text.parse().ok()?))
    };
    folders.into_iter().filter_map(read).collect()
}

/// cargo gives rustc and the tests folders of their own, so its own is asked for. For `cargo run` it is this process that
/// was cargo, and the folder is still the same.
fn cargo_s_folder() -> Option<PathBuf> {
    let parent = std::os::unix::process::parent_id();
    let cargo = (processes::name(parent) == "cargo").then(|| format!("/proc/{parent}/cwd"));
    cargo
        .and_then(|link| std::fs::read_link(link).ok())
        .or_else(|| std::env::current_dir().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runner_in(files: &[&str]) -> Option<Vec<String>> {
        let configs: Vec<_> = files
            .iter()
            .map(|text| (PathBuf::from("/home/alice/parser"), text.parse().unwrap()))
            .collect();
        let words = configured_runner("x86_64-unknown-linux-gnu", &configs)?;
        Some(
            words
                .into_iter()
                .map(|w| w.into_string().unwrap())
                .collect(),
        )
    }

    #[test]
    fn a_runner_is_found_as_cargo_finds_it() {
        let text = "[target.x86_64-unknown-linux-gnu]\nrunner = \"tools/run  -v\"\n";
        let list = "[target.'cfg(unix)']\nrunner = [\"sudo-less\", \"a b\"]\n";
        let other = "[target.thumbv7em-none-eabihf]\nrunner = \"probe\"\n\
                     [target.'cfg(target_os = \"none\")']\nrunner = \"probe\"\n";
        let plain = Some(vec!["/home/alice/parser/tools/run".into(), "-v".into()]);
        assert_eq!(runner_in(&[text]), plain);
        assert_eq!(
            runner_in(&[list, text]),
            plain,
            "the exact name counts first"
        );
        let cfg = Some(vec!["sudo-less".into(), "a b".into()]);
        assert_eq!(runner_in(&[other, list]), cfg);
        assert_eq!(runner_in(&[other, "[target.x]\nlinker = \"cc\"\n"]), None);
    }
}
