//! What cargo was given with `--config`. No variable and no file says it, so cargo's own command line is read, as cargo reads
//! it. cargo has refused whatever it did not understand before it called anybody: what is not understood here is a gap of
//! this program, and an error, because a runner may stand there that locks the program in.

use super::{Config, DEEPEST, add, add_file, split};
use crate::fail::{OrBroken, Res, broken};
use crate::machine::runtime::{RUN_LINK, RUSTC_LINK};
use crate::processes;
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::parent_id;
use std::path::Path;
use toml::Table;

/// So many processes up it is looked for: rustdoc stands between for a doc test, and a script or two perhaps.
const FARTHEST: usize = 32;

/// The commands of cargo itself that start a compiler. An alias of the same name does not count for cargo.
const OWN: [&str; 12] = [
    "bench", "build", "check", "doc", "fix", "install", "package", "publish", "run", "rustc",
    "rustdoc", "test",
];

/// cargo's own short names for some of them.
const SHORT: [&str; 5] = ["b", "c", "d", "r", "t"];

/// The options whose value is the next word, as far as they may stand before the command or belong to `run`. What stands
/// behind the first other word of `run` is for the program.
const WITH_VALUE: [&str; 18] = [
    "--color",
    "-C",
    "-Z",
    "-p",
    "--package",
    "--bin",
    "--example",
    "-F",
    "--features",
    "-j",
    "--jobs",
    "--profile",
    "--target",
    "--target-dir",
    "--manifest-path",
    "--lockfile-path",
    "--message-format",
    "--artifact-dir",
];

/// The cargo that this process works for: the nearest one above. One behind another program in a slot is not meant: it has
/// started a test, and whatever runs in there does not know its options. None is no error: a subcommand such as
/// `cargo nextest` takes cargo's place and starts the tests itself.
///
/// It is known by its name, by the variable `CARGO`, or by what its file holds. A cargo whose file has another name, such as
/// `cargo-1.99`, names that in `CARGO`, but only where nothing stood there before: below another cargo it names the other.
pub fn cargo() -> Res<Option<u32>> {
    let told = std::env::var_os("CARGO").and_then(|file| Path::new(&file).canonicalize().ok());
    for (pid, name) in above(Some(parent_id())) {
        let is_told = || told.is_some() && processes::program(pid) == told;
        if name == "cargo" || is_told() || is_cargo(pid, processes::user())? {
            return Ok(Some(pid));
        }
    }
    Ok(None)
}

/// This process and those above it, each with its name, up to a program in a slot: whatever runs in there belongs to a test or
/// a compiler, and gets nothing that was set for the cargo behind it.
fn above(first: Option<u32>) -> impl Iterator<Item = (u32, String)> {
    std::iter::successors(first, |pid| processes::parent(*pid))
        .take(FARTHEST)
        .map(|pid| (pid, processes::name(pid)))
        .take_while(|(_, name)| name != RUSTC_LINK && name != RUN_LINK)
}

/// How the name of a build script's program begins: up to cargo 1.99, and since.
const SCRIPTS: [&str; 2] = ["build-script-", "build_script_"];

/// The cargo whose build script started this one. It is the script's parent, and the script is known by its name, which cargo
/// gives it: any other program above, such as a test, does not get cargo's wrapper.
pub fn outer(cargo: u32) -> Option<u32> {
    let is_script = |name: &str| SCRIPTS.iter().any(|start| name.starts_with(start));
    let (script, _) = above(processes::parent(cargo)).find(|(_, name)| is_script(name))?;
    processes::parent(script)
}

/// Whether the process is a cargo, whatever its file is called. The file says it, and that is read only when the command line
/// could be one of cargo's: this runs for every compiler, with a shell or a build script in between perhaps. `user` is whom
/// this program runs for.
fn is_cargo(pid: u32, user: u32) -> Res<bool> {
    let words = processes::words(pid).unwrap_or_default();
    let (has_config, command) = match line(words.get(1..).unwrap_or_default()) {
        Ok(line) => (!line.values.is_empty(), line.command),
        // It ends with `--config`.
        Err(_) => (true, None),
    };
    let starts_compilers = |name: &str| {
        let files = || processes::folder(pid).map_or(Vec::new(), |folder| super::files(&folder));
        OWN.contains(&name) || SHORT.contains(&name) || alias(name, &files()).is_some()
    };
    if !has_config && !command.is_some_and(|(_, name)| starts_compilers(&name)) {
        return Ok(false);
    }
    match processes::file(pid).and_then(|file| holds_sign(BufReader::new(file))) {
        Ok(is_cargo) => Ok(is_cargo),
        // Nothing would be lost but its folder.
        Err(_) if !has_config => Ok(false),
        // Such as the service that started the login, with a `--config` of its own: no cargo that works for us.
        Err(_) if processes::owner(pid) != Some(user) => Ok(false),
        Err(e) => Err(e).or_broken(|| {
            format!(
                "cannot tell whether process {pid} is a cargo, whose --config may name a runner or a wrapper, so the program \
                 does not start"
            )
        }),
    }
}

/// The first line of cargo's help, in all versions, but for its `R`; from right to left, so that it does not stand in this
/// program's own file: `wave-factory reds rerun cargo ...` is no cargo.
const SIGN: &[u8] = b"reganam egakcap s'tsu";

/// Whether this is a cargo's program. The sign is looked for piece by piece, each up to the next `R`, because the file has
/// 36 MB.
fn holds_sign(mut file: impl BufRead) -> std::io::Result<bool> {
    let mut piece = Vec::new();
    file.read_until(b'R', &mut piece)?;
    while piece.ends_with(b"R") {
        piece.clear();
        file.read_until(b'R', &mut piece)?;
        if piece.len() >= SIGN.len() && piece.iter().zip(SIGN.iter().rev()).all(|(a, b)| a == b) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The configs that this cargo was given, the one that counts first in front. `folder` is cargo's, and `files` are its config
/// files, which may know the alias it was called by.
pub fn configs(cargo: u32, folder: &Path, files: &[Config]) -> Res<Vec<Config>> {
    let read = || {
        let words = processes::words(cargo)
            .ok_or_else(|| broken(format!("its command line cannot be read (pid {cargo})")))?;
        let mut all = Vec::new();
        let given = values(words.get(1..).unwrap_or_default(), &|name| {
            alias(name, files)
        })?;
        for value in given.iter().rev() {
            config(value, folder, &mut all)?;
        }
        Ok(all)
    };
    read().map_err(|e: crate::fail::Fail| {
        e.after(
            "cannot tell what cargo was given with --config, which may name a runner or a wrapper, so the program does not \
             start",
        )
    })
}

/// The words of a cargo alias: the variable, then the files.
fn alias(name: &str, files: &[Config]) -> Option<Vec<OsString>> {
    let key = format!("CARGO_ALIAS_{}", name.to_uppercase().replace('-', "_"));
    if let Ok(set) = std::env::var(key) {
        return Some(set.split_whitespace().map(OsString::from).collect());
    }
    let set = files
        .iter()
        .find_map(|(_, config)| config.get("alias")?.get(name))?;
    Some(split(set).into_iter().map(OsString::from).collect())
}

/// The value of every `--config` that is for cargo, in the order they stand. `words` begin behind the program.
fn values(
    words: &[OsString],
    alias: &impl Fn(&str) -> Option<Vec<OsString>>,
) -> Res<Vec<OsString>> {
    let mut words = words.to_vec();
    for _ in 0..DEEPEST {
        let Line { values, command } = line(&words)?;
        let Some((at, name)) = command else {
            return Ok(values);
        };
        let Some(meant) = Some(name)
            .filter(|name| !OWN.contains(&name.as_str()))
            .and_then(|name| alias(&name))
        else {
            return Ok(values);
        };
        words.splice(at..=at, meant);
    }
    Err(broken("its aliases lead in a circle"))
}

/// What a command line of cargo says, as it stands there.
struct Line {
    /// Of `--config`.
    values: Vec<OsString>,
    /// Where the command stands among the words, and its name.
    command: Option<(usize, String)>,
}

fn line(words: &[OsString]) -> Res<Line> {
    let mut values = Vec::new();
    let mut command: Option<(usize, String)> = None;
    let mut at = 0;
    while let Some(word) = words.get(at).filter(|word| *word != "--") {
        if word == "--config" {
            at += 1;
            let value = words
                .get(at)
                .ok_or_else(|| broken("--config has no value"))?;
            values.push(value.clone());
        } else if let Some(value) = word.as_bytes().strip_prefix(b"--config=") {
            values.push(OsStr::from_bytes(value).into());
        } else if WITH_VALUE.iter().any(|option| word == option) {
            at += 1;
        } else if !word.as_bytes().starts_with(b"-") {
            match &command {
                None => command = Some((at, word.to_string_lossy().into_owned())),
                Some((_, name)) if name == "run" || name == "r" => break,
                Some(_) => {}
            }
        }
        at += 1;
    }
    Ok(Line { values, command })
}

/// Adds the config that one value means, with what it includes: a file when there is one of that name, else `KEY=VALUE`,
/// whose paths begin at cargo's folder. The message does not show a value: it may be a token.
fn config(value: &OsStr, folder: &Path, all: &mut Vec<Config>) -> Res<()> {
    let file = folder.join(value);
    if !value.is_empty() && file.exists() {
        let doing = || format!("cannot read {}", file.display());
        if !file.is_file() {
            return Err(broken(format!(
                "{} is no file that can be read a second time",
                file.display()
            )));
        }
        let text = std::fs::read_to_string(&file).or_broken(doing)?;
        add_file(&file, text.parse().or_broken(doing)?, 0, all);
        return Ok(());
    }
    let shown = value.to_string_lossy();
    let key = shown.split('=').next().unwrap_or_default().trim();
    let table = value.to_str().and_then(|text| text.parse::<Table>().ok());
    match table.filter(|table| !table.is_empty()) {
        Some(table) => {
            add(table, folder, folder, 0, all);
            Ok(())
        }
        None => Err(broken(format!(
            "{key:?} is neither a file in {} nor KEY=VALUE as in a config file",
            folder.display()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(line: &str) -> Vec<String> {
        let words: Vec<OsString> = line.split_whitespace().map(OsString::from).collect();
        let alias = |name: &str| {
            let words = match name {
                "chores" => "run --package chores --",
                "strict" => "--config strict.toml test",
                "deep" => "strict --lib",
                "test" => "run --",
                "circle" => "circle",
                _ => return None,
            };
            Some(words.split_whitespace().map(OsString::from).collect())
        };
        let values = values(&words, &alias).unwrap();
        values
            .into_iter()
            .map(|v| v.into_string().unwrap())
            .collect()
    }

    #[test]
    fn only_what_is_for_cargo_counts() {
        for (line, values) in [
            ("test", &[][..]),
            ("--config a test --config=b x --config c", &["a", "b", "c"]),
            ("test --config a -- --config b", &["a"]),
            ("-C sub --color never test --config a", &["a"]),
            ("run --config a input --config b", &["a"]),
            ("r -p tiny --bin two --config a input --config b", &["a"]),
            // An alias may end with the two dashes, or bring its own.
            ("--config a chores build --config b", &["a"]),
            ("deep --config a", &["strict.toml", "a"]),
            // cargo's own command counts before an alias of its name.
            ("test --config a", &["a"]),
        ] {
            assert_eq!(given(line), values, "{line}");
        }
        for wrong in [&["test", "--config"][..], &["circle"]] {
            let words: Vec<OsString> = wrong.iter().map(OsString::from).collect();
            values(&words, &|_| Some(vec!["circle".into()])).unwrap_err();
        }
    }

    #[test]
    fn a_cargo_is_known_by_what_its_file_holds() {
        for (text, is_cargo) in [
            ("Rust's package manager\n\nUsage: cargo", true),
            ("RUSTC RRust's package manager", true),
            ("RUSTC Rust's package", false),
            ("Rust's own package manager", false),
            ("ust's package manager", false),
            ("", false),
        ] {
            assert_eq!(holds_sign(text.as_bytes()).unwrap(), is_cargo, "{text}");
        }
    }

    /// A process of another user cannot be made here, so the test says that it is somebody else.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_program_that_cannot_be_read_is_an_error_only_when_it_is_ours() {
        let dir = tempfile::tempdir().unwrap();
        let hidden = dir.path().join("service");
        // Not copied by this process: another test's child could still hold the file open, and then it does not start.
        let mut copy = std::process::Command::new("install");
        copy.args(["-m", "0111", "/bin/sh"]).arg(&hidden);
        assert!(copy.status().unwrap().success());
        let mut service = std::process::Command::new(&hidden)
            .args([
                "-c",
                "echo up; read end",
                "service",
                "--config",
                "/etc/some.yaml",
            ])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        // For a moment after its start a program has no command line yet.
        let mut up = String::new();
        let mut said = BufReader::new(service.stdout.take().unwrap());
        said.read_line(&mut up).unwrap();
        let (ours, theirs) = (processes::user(), processes::user() + 1);
        let found = [ours, theirs].map(|user| is_cargo(service.id(), user));
        drop(service.stdin.take());
        service.wait().unwrap();
        let [ours, theirs] = found;
        let why = ours.unwrap_err().to_string();
        assert!(why.contains("cannot tell whether process"), "{why}");
        assert!(!theirs.unwrap());
    }

    #[test]
    fn a_value_is_a_file_or_a_line_of_one_and_else_an_error_that_does_not_show_it() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("sub");
        std::fs::create_dir(&folder).unwrap();
        // A file counts first, whatever its name looks like.
        std::fs::write(folder.join("a.b=1"), "[build]\nrustc = \"./r\"\n").unwrap();
        std::fs::write(folder.join("broken.toml"), "[build\n").unwrap();
        let read = |value: &str| {
            let mut all = Vec::new();
            config(OsStr::new(value), &folder, &mut all).map(|()| all)
        };
        let one = |value: &str| {
            let (from, table) = read(value).unwrap().remove(0);
            super::super::build_program(&[(from, table)], "rustc")
        };
        // Paths in a file begin above the file's folder, as if that were `.cargo`.
        assert_eq!(one("a.b=1"), Some(dir.path().join("./r").into()));
        assert_eq!(one("build.rustc='./r'"), Some(folder.join("./r").into()));
        for wrong in [
            "",
            "nowhere.toml",
            "broken.toml",
            "a.token=s3cret s3cret",
            "# x",
        ] {
            let why = read(wrong).unwrap_err().to_string();
            assert!(!why.contains("s3cret"), "{why}");
        }
    }
}
