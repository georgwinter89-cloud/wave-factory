//! What the owner had set for cargo before the queue took its place: a wrapper such as sccache, and a runner for test
//! programs. Both still get every call, inside the slot. A setting in the environment is found under another name, where
//! `shell` put it; one in a `config.toml` is looked up as cargo does it, from the folder that cargo runs in; one that cargo
//! was given with `--config` stands on its command line.

mod cfg;
mod given;
mod target;

use super::runtime;
use crate::fail::{OrBroken, Res, broken};
use crate::processes;
use cfg::Facts;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

pub const RUSTC_WRAPPER: &str = "RUSTC_WRAPPER";

/// What rustdoc calls every program it makes of a doc test.
pub const DOC_TEST: &str = "rust_out";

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
pub fn wrapper() -> Res<Option<OsString>> {
    let key = "rustc-wrapper";
    let found = match std::env::var_os(name(RUSTC_WRAPPER)) {
        Some(set) => Some(set),
        None => {
            let configs = Configs::of_cargo(given::cargo()?)?;
            build_program(&configs.given, key)
                .or_else(|| std::env::var_os("CARGO_BUILD_RUSTC_WRAPPER"))
                .or_else(|| build_program(&configs.files, key))
        }
    };
    Ok(found.filter(|w| !w.is_empty() && !runtime::is_own(w)))
}

/// The words to put before the program that cargo would run. An error when nobody can say which: a runner may be there to
/// lock the program in, so it is never left out by a guess. For `cargo run` this process itself was cargo, and what that was
/// given is gone: a cargo above is another one.
pub fn runner(started: &Path, is_cargo_run: bool) -> Res<Vec<OsString>> {
    let cargo = if is_cargo_run { None } else { given::cargo()? };
    let configs = Configs::of_cargo(cargo)?;
    let kept = |target: &str| std::env::var_os(name(&runner_key(target)));
    let target = || target::of(started, is_cargo_run, &configs);
    let words = runner_for(&configs, kept, target)?;
    Ok(match words.first() {
        Some(first) if !runtime::is_own(first) => words,
        _ => Vec::new(),
    })
}

/// The runner for the target, from what the variables kept and the configs have. `target` may ask the compiler, so it is only
/// called when there is a runner for any target at all.
fn runner_for(
    configs: &Configs,
    kept: impl Fn(&str) -> Option<OsString>,
    target: impl FnOnce() -> Res<String>,
) -> Res<Vec<OsString>> {
    let is_kept = host_targets().iter().any(|target| kept(target).is_some());
    let mut configured = runners(&configs.given).chain(runners(&configs.files));
    if !is_kept && configured.next().is_none() {
        return Ok(Vec::new());
    }
    let target = target()?;
    if let Some(set) = kept(&target) {
        let set = set.to_string_lossy();
        return Ok(set.split_whitespace().map(OsString::from).collect());
    }
    let words = configured_runner(&target, configs, || cfg::of(&target, configs))?;
    Ok(words.unwrap_or_default())
}

/// Every runner in these configs, with the name of its table.
fn runners(configs: &[Config]) -> impl Iterator<Item = (&String, Vec<OsString>)> {
    let tables = configs.iter().filter_map(|(folder, config)| {
        let targets = config.get("target")?.as_table()?;
        Some(
            targets
                .iter()
                .map(move |(name, table)| (folder, name, table)),
        )
    });
    let tables = tables.flatten();
    tables.filter_map(|(folder, name, table)| Some((name, words(folder, table.get("runner")?)?)))
}

/// The table of the target itself counts before one with `cfg(...)`. `facts` asks the compiler, which takes a moment, so
/// it is only called when there is such a table with a runner.
fn configured_runner(
    target: &str,
    configs: &Configs,
    facts: impl FnOnce() -> Res<Facts>,
) -> Res<Option<Vec<OsString>>> {
    // Not looked for in what cargo was given: that one cargo calls itself, in place of ours.
    let exact = runners(&configs.files).find_map(|(name, words)| (name == target).then_some(words));
    if exact.is_some() {
        return Ok(exact);
    }
    let both = runners(&configs.given).chain(runners(&configs.files));
    let mut runners = both.filter(|(name, _)| cfg::is_condition(name)).peekable();
    let Some((first, _)) = runners.peek() else {
        return Ok(None);
    };
    let facts = facts().map_err(|e| {
        e.after(&format!(
            "cannot tell whether the runner of [target.{first:?}] is meant, so the program does not start"
        ))
    })?;
    Ok(runners.find_map(|(name, words)| cfg::holds(name, &facts).then_some(words)))
}

/// The program that `[build]` names in the nearest config that has the key.
fn build_program(configs: &[Config], key: &str) -> Option<OsString> {
    configs.iter().find_map(|(folder, config)| {
        let value = config.get("build")?.get(key)?.as_str()?;
        Some(program(folder, value.as_ref()))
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
        std::iter::once(program(folder, first.as_ref()))
            .chain(rest)
            .collect(),
    )
}

/// A program that is set for cargo: a bare name is looked up on PATH, a path begins at this folder. For a config file that is
/// the one that holds `.cargo`.
fn program(folder: &Path, value: &OsStr) -> OsString {
    if value.as_bytes().contains(&b'/') {
        folder.join(value).into()
    } else {
        value.into()
    }
}

/// A config file's content, with the folder its paths begin at.
type Config = (PathBuf, Table);

/// Everything that sets something for cargo but the variables, which count between the two; in each what counts first is in
/// front.
#[derive(Default)]
struct Configs {
    /// The one that cargo runs in.
    folder: PathBuf,
    /// From `cargo --config`.
    given: Vec<Config>,
    files: Vec<Config>,
}

impl Configs {
    /// Without a cargo the current folder counts: for `cargo run` it is this process that was cargo.
    fn of_cargo(cargo: Option<u32>) -> Res<Configs> {
        // cargo gives rustc and the tests folders of their own, so its own is asked for.
        let folder = match cargo {
            Some(cargo) => processes::folder(cargo)
                .ok_or_else(|| broken(format!("cannot read the folder of cargo (pid {cargo})")))?,
            None => {
                std::env::current_dir().or_broken(|| "cannot read the current folder".into())?
            }
        };
        let files = files(&folder);
        let given = match cargo {
            Some(cargo) => given::configs(cargo, &folder, &files)?,
            None => Vec::new(),
        };
        Ok(Configs {
            folder,
            given,
            files,
        })
    }

    fn all(&self) -> impl Iterator<Item = &Table> {
        self.given.iter().chain(&self.files).map(|(_, table)| table)
    }
}

/// The config files that count where cargo runs, the nearest first. One that cannot be read is left out: cargo has refused
/// it before it called anybody.
fn files(from: &Path) -> Vec<Config> {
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

/// Adds the file and what it includes.
fn read(file: &Path, depth: usize, all: &mut Vec<Config>) {
    let text = std::fs::read_to_string(file).ok();
    if let Some(table) = text.and_then(|text| text.parse().ok()) {
        add_file(file, table, depth, all);
    }
}

/// Adds what stands in the file, and what it includes.
fn add_file(file: &Path, table: Table, depth: usize, all: &mut Vec<Config>) {
    let folder = file.parent().unwrap_or(file);
    // Paths in a config begin at the folder that holds the file's own folder, which is usually `.cargo`.
    add(table, folder.parent().unwrap_or(folder), folder, depth, all);
}

/// Adds a config whose paths begin at `base`, and what it includes from `folder`. As for cargo it counts itself before those,
/// and of those the last one first.
fn add(table: Table, base: &Path, folder: &Path, depth: usize, all: &mut Vec<Config>) {
    let included: Vec<PathBuf> = match table.get("include") {
        Some(Value::Array(list)) => list.iter().filter_map(included).collect(),
        Some(one) => included(one).into_iter().collect(),
        None => Vec::new(),
    };
    all.push((base.into(), table));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn runner_in(files: &[&str]) -> Option<Vec<String>> {
        let configs: Vec<_> = files
            .iter()
            .map(|text| (PathBuf::from("/home/alice/parser"), text.parse().unwrap()))
            .collect();
        let configs = Configs {
            files: configs,
            ..Configs::default()
        };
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

    /// To find the target the compiler may be asked, and when that fails no test starts.
    #[test]
    fn the_target_is_looked_for_only_when_there_is_a_runner() {
        let [gnu, _] = host_targets();
        let configs = |text: &str| vec![(PathBuf::from("/"), text.parse().unwrap())];
        let mine = format!("[target.{gnu}]\nrunner = \"r\"\n");
        let never = || -> Res<String> { panic!("looked for without need") };
        let none = |_: &str| None;
        for text in ["", "[target.'cfg(unix)']\nlinker = \"cc\"\n"] {
            let files = Configs {
                files: configs(text),
                ..Configs::default()
            };
            assert_eq!(runner_for(&files, none, never).unwrap(), [""; 0], "{text}");
        }
        let files = Configs {
            files: configs(&mine),
            ..Configs::default()
        };
        assert_eq!(runner_for(&files, none, || Ok(gnu.clone())).unwrap(), ["r"]);
        let kept = |target: &str| (target == gnu).then(|| "k -v".into());
        let of = runner_for(&files, kept, || Ok(gnu.clone())).unwrap();
        assert_eq!(of, ["k", "-v"], "what the variable kept counts first");
        // Here cargo calls the runner itself, but whether another one is meant hangs on the target.
        let given = Configs {
            given: configs(&mine),
            ..Configs::default()
        };
        for (configs, kept) in [
            (&given, &none as &dyn Fn(&str) -> Option<OsString>),
            (&Configs::default(), &kept),
        ] {
            runner_for(configs, kept, || Err(broken("no rustc"))).unwrap_err();
        }
    }

    #[test]
    fn the_compiler_is_asked_only_when_it_matters_and_no_answer_is_an_error() {
        let ask = |text: &str| {
            let configs = Configs {
                files: vec![(PathBuf::from("/"), text.parse().unwrap())],
                ..Configs::default()
            };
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
