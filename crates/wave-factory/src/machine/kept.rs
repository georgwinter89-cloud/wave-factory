//! What the owner had set for cargo before the queue took its place: a wrapper such as sccache, and a runner for test
//! programs. Both still get every call, inside the slot. A setting in the environment is found under another name, where
//! `shell` put it; one in a `config.toml` is looked up as cargo does it, from the folder that cargo runs in.

mod cfg;

use super::runtime;
use crate::fail::Res;
use crate::processes;
use cfg::Facts;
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
    target_key(target, "RUNNER")
}

/// cargo's variable for what a config has as `[target.<target>]`.
fn target_key(target: &str, key: &str) -> String {
    let target = target.to_uppercase().replace('-', "_");
    format!("CARGO_TARGET_{target}_{key}")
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
    let found = set.or_else(|| build_program(&configs(), "rustc-wrapper"));
    found.filter(|w| !w.is_empty() && !runtime::is_own(w))
}

/// The words to put before the program that cargo would run. An error when nobody can say which: a runner may be there to
/// lock the program in, so it is never left out by a guess.
pub fn runner(started: &Path) -> Res<Vec<OsString>> {
    let target = target_of(started);
    let words = match std::env::var_os(name(&runner_key(&target))) {
        Some(set) => {
            let set = set.to_string_lossy();
            set.split_whitespace().map(OsString::from).collect()
        }
        None => {
            let configs = configs();
            configured_runner(&target, &configs, || cfg::of(&target, &configs))?.unwrap_or_default()
        }
    };
    Ok(match words.first() {
        Some(first) if !runtime::is_own(first) => words,
        _ => Vec::new(),
    })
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

/// The table of the target itself counts before one with `cfg(...)`. `facts` asks the compiler, which takes a moment, so
/// it is only called when there is such a table with a runner.
fn configured_runner(
    target: &str,
    configs: &[Config],
    facts: impl FnOnce() -> Res<Facts>,
) -> Res<Option<Vec<OsString>>> {
    let mut runners = Vec::new();
    for (folder, config) in configs {
        let targets = config.get("target").and_then(Value::as_table);
        for (name, table) in targets.into_iter().flatten() {
            if let Some(words) = table.get("runner").and_then(|r| words(folder, r)) {
                runners.push((name, words));
            }
        }
    }
    if let Some((_, words)) = runners.iter().find(|(name, _)| *name == target) {
        return Ok(Some(words.clone()));
    }
    runners.retain(|(name, _)| cfg::is_condition(name));
    let Some((first, _)) = runners.first() else {
        return Ok(None);
    };
    let facts = facts().map_err(|e| {
        e.after(&format!(
            "cannot tell whether the runner of [target.{first:?}] is meant, so the program does not start"
        ))
    })?;
    let mut runners = runners.into_iter();
    Ok(runners.find_map(|(name, words)| cfg::holds(name, &facts).then_some(words)))
}

/// The program that `[build]` names in the nearest config that has the key.
fn build_program(configs: &[Config], key: &str) -> Option<OsString> {
    configs.iter().find_map(|(folder, config)| {
        let value = config.get("build")?.get(key)?.as_str()?;
        Some(program(folder, value))
    })
}

/// The words of a value that is one text with spaces or a list. cargo has refused any other.
fn split(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => text.split_whitespace().collect(),
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// The words of a runner.
fn words(folder: &Path, runner: &Value) -> Option<Vec<OsString>> {
    let words = split(runner);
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

/// A config file's content, with the folder its paths begin at.
type Config = (PathBuf, Table);

/// The config files that count where cargo runs, the nearest first. One that cannot be read is left out: cargo has refused
/// it before it called anybody.
fn configs() -> Vec<Config> {
    let Some(from) = cargo_s_folder() else {
        return Vec::new();
    };
    let set = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty());
    let home = set("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(Path::new(&set("HOME")?).join(".cargo")));
    let mut folders: Vec<PathBuf> = from.ancestors().map(|a| a.join(".cargo")).collect();
    folders.extend(home.filter(|home| !folders.contains(home)));
    let mut all = Vec::new();
    for folder in folders {
        let mut files = ["config", "config.toml"]
            .map(|name| folder.join(name))
            .into_iter();
        if let Some(file) = files.find(|file| file.is_file()) {
            read(&file, 0, &mut all);
        }
    }
    all
}

/// Deeper than anybody nests; cargo itself refuses a circle.
const DEEPEST: usize = 16;

/// Adds the file and what it includes. As for cargo the file itself counts before those, and of those the last one first.
fn read(file: &Path, depth: usize, all: &mut Vec<Config>) {
    let text = std::fs::read_to_string(file).ok();
    let table = text.and_then(|text| text.parse::<Table>().ok());
    let (Some(table), Some(folder)) = (table, file.parent()) else {
        return;
    };
    let included: Vec<PathBuf> = match table.get("include") {
        Some(Value::Array(list)) => list.iter().filter_map(included).collect(),
        Some(one) => included(one).into_iter().collect(),
        None => Vec::new(),
    };
    // Paths in a config begin at the folder that holds the file's own folder, which is usually `.cargo`.
    all.push((folder.parent().unwrap_or(folder).into(), table));
    if depth < DEEPEST {
        for path in included.iter().rev() {
            read(&folder.join(path), depth + 1, all);
        }
    }
}

/// An entry of `include`: a path, or a table that has it as `path`.
fn included(entry: &Value) -> Option<PathBuf> {
    let path = entry.as_str().or_else(|| entry.get("path")?.as_str())?;
    Some(path.into())
}

/// cargo gives rustc and the tests folders of their own, so its own is asked for. For `cargo run` it is this process that
/// was cargo, and the folder is still the same.
fn cargo_s_folder() -> Option<PathBuf> {
    let parent = std::os::unix::process::parent_id();
    let cargo = (processes::name(parent) == "cargo").then_some(parent);
    cargo
        .and_then(processes::folder)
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
        let facts = || Ok(["unix", "target_os=\"linux\""].map(String::from).into());
        let words = configured_runner("x86_64-unknown-linux-gnu", &configs, facts).unwrap()?;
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

    #[test]
    fn the_compiler_is_asked_only_when_it_matters_and_no_answer_is_an_error() {
        let ask = |text: &str| {
            let configs = [(PathBuf::from("/"), text.parse().unwrap())];
            configured_runner("x86_64-unknown-linux-gnu", &configs, || {
                Err(crate::fail::broken("no rustc"))
            })
        };
        for fine in [
            "",
            "[target.'cfg(unix)']\nlinker = \"cc\"\n",
            "[target.x86_64-unknown-linux-gnu]\nrunner = \"r\"\n[target.'cfg(unix)']\nrunner = \"r\"\n",
        ] {
            ask(fine).unwrap();
        }
        let why = ask("[target.'cfg(unix)']\nrunner = \"r\"\n").unwrap_err();
        let why = why.to_string();
        assert!(
            why.contains("cfg(unix)") && why.contains("no rustc"),
            "{why}"
        );
    }
}
