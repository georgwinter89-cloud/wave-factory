//! Packages of the project that were withdrawn from crates.io (yanked): they still build, but every user sees a warning at
//! `cargo install --locked`. A hint, which never refuses a release.
//!
//! Of cargo's commands only `cargo package` says it, and it refuses some projects and writes to the target folder. So it is
//! asked about a stand-in: an empty package that needs exactly what the project's lock file holds of crates.io.

use super::checks::Plan;
use super::lock_files::{self, LockFile, Locked};
use super::remote::without_login;
use crate::fail::{Fail, OrBroken, Res, broken, stopped};
use crate::files;
use crate::locks::Lock;
use crate::out;
use crate::project::Project;
use crate::shell::quote;
use crate::supervise::{self, Output, Stop};
use crate::workspaces;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// With a connection it takes a second or two; without one cargo gives up much sooner, unless the line is dead.
const LIMIT: Duration = Duration::from_secs(60);

const CRATES_IO: [&str; 2] = [
    "registry+https://github.com/rust-lang/crates.io-index",
    "sparse+https://index.crates.io/",
];

/// Prints a note for each. The error is that somebody stopped the program.
pub fn look(p: &Project, plan: &Plan, lock: &Lock) -> Res<()> {
    let notes = match notes(p, plan, lock) {
        Err(stop @ Fail::Stopped { .. }) => return Err(stop),
        Err(why) => vec![format!(
            "it could not be found out whether a package the project uses was withdrawn from crates.io: {why}"
        )],
        Ok(notes) => notes,
    };
    for note in notes {
        out::say(format!("note: {note}"));
    }
    Ok(())
}

fn notes(p: &Project, plan: &Plan, lock: &Lock) -> Res<Vec<String>> {
    let Some(name) = lock_file(&p.root, plan)? else {
        return Ok(Vec::new());
    };
    let mut locked = lock_files::read(&p.root, &name)?;
    let mut notes = Vec::new();
    // What comes from git cannot be withdrawn.
    let is_from = |p: &Locked, what: fn(&str) -> bool| p.source.as_deref().is_some_and(what);
    let elsewhere = |s: &str| !CRATES_IO.contains(&s) && !s.starts_with("git+");
    let elsewhere = locked.package.iter().filter(|p| is_from(p, elsewhere));
    match elsewhere.count() {
        0 => {}
        n => notes.push(format!(
            "{} in {name} from another registry than crates.io could not be looked at: whether one was withdrawn is not \
             known",
            out::count(n, "package")
        )),
    }
    let all = locked.package.clone();
    locked
        .package
        .retain(|p| is_from(p, |s| CRATES_IO.contains(&s)));
    if locked.package.is_empty() {
        return Ok(notes);
    }
    let folder = super::folder(p)?.join("withdrawn");
    // A run that was killed may have left it.
    remove(&folder)?;
    let beside = p.root.join(&name);
    let asked =
        stand_in(&folder, &locked).and_then(|()| ask(question(&folder, &beside), LIMIT, lock));
    remove(&folder)?;
    let withdrawn = withdrawn(&asked?, &locked)?;
    notes.extend(withdrawn.into_iter().map(|gone| {
        let which = only(gone, &all);
        format!(
            "{} {} in {name} was withdrawn from crates.io (yanked): users will see a warning when they install with \
             --locked. `cargo update -p {which}` takes another version",
            gone.name, gone.version
        )
    }));
    Ok(notes)
}

/// How cargo is told of this one alone: it refuses words that fit another one in the lock file, wherever that comes from.
fn only(package: &Locked, all: &[Locked]) -> String {
    let (name, version) = (&package.name, &package.version);
    let of_name = || all.iter().filter(|p| p.name == *name);
    let is_twice = of_name().filter(|p| p.version == *version).count() > 1;
    match &package.source {
        Some(source) if is_twice => quote(&format!("{source}#{name}@{version}")),
        _ if of_name().count() > 1 => format!("{name}@{version}"),
        _ => name.clone(),
    }
}

/// The lock file of the project's workspace, None when git does not track it: then no user gets it.
fn lock_file(root: &Path, plan: &Plan) -> Res<Option<String>> {
    let mut manifests = plan.version_files.iter().filter(|f| f.is_manifest());
    let manifest = match manifests.next() {
        Some(file) => file.shown().to_string(),
        None => match workspace(root, plan)? {
            Some(folder) => folder.join("Cargo.toml").display().to_string(),
            None => return Ok(None),
        },
    };
    lock_files::of_workspace(root, &manifest)
}

/// The folder of the workspace of a project whose version stands in JSON files alone; None when it has none, or when no
/// lock file is in git: then it does not matter which one it is.
fn workspace(root: &Path, plan: &Plan) -> Res<Option<PathBuf>> {
    let mut all = workspaces::all(root)?;
    if all.len() < 2 {
        return Ok(all.pop());
    }
    let holds = |folder: &&PathBuf| {
        let first = plan.version_files.first();
        first.is_some_and(|file| Path::new(file.shown()).starts_with(folder))
    };
    if let Some(folder) = all.iter().find(holds) {
        return Ok(Some(folder.clone()));
    }
    if lock_files::tracked(root)?.is_empty() {
        return Ok(None);
    }
    let names: Vec<String> = all.iter().map(|f| format!("{}/", f.display())).collect();
    Err(broken(format!(
        "no version file is a Cargo.toml and the first one lies in none of the workspaces {}, so it is not known which \
         Cargo.lock is the project's",
        names.join(", ")
    )))
}

fn remove(folder: &Path) -> Res<()> {
    match std::fs::remove_dir_all(folder) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(e).or_broken(|| format!("cannot remove {}", folder.display()))
        }
        _ => Ok(()),
    }
}

/// A package that builds nothing and depends on exactly these packages. It is a program, because not every cargo looks at
/// the lock file of a library.
fn stand_in(folder: &Path, locked: &LockFile) -> Res<()> {
    let mut needs = toml::Table::new();
    for (at, package) in locked.package.iter().enumerate() {
        // What follows a plus says nothing about which version is wanted, and cargo would warn of it.
        let version = package.version.split('+').next().unwrap_or_default();
        let mut need = toml::toml! { default-features = false };
        need.insert("package".into(), package.name.clone().into());
        need.insert("version".into(), format!("={version}").into());
        needs.insert(format!("d{at}"), need.into());
    }
    let mut manifest = toml::toml! {
        [package]
        name = "wave-factory-stand-in"
        version = "0.0.0"
        edition = "2021"
        [workspace]
    };
    manifest.insert("dependencies".into(), needs.into());
    let doing = || format!("cannot write below {}", folder.display());
    files::make_folder(&folder.join("src"))?;
    for (name, text) in [
        ("Cargo.toml", toml::to_string(&manifest).or_broken(doing)?),
        ("Cargo.lock", toml::to_string(locked).or_broken(doing)?),
        ("src/main.rs", "fn main() {}\n".into()),
    ] {
        std::fs::write(folder.join(name), text).or_broken(doing)?;
    }
    Ok(())
}

/// Asked where the project's lock file lies, so that the project's toolchain and its settings for cargo hold, a mirror of
/// crates.io perhaps. It writes into the stand-in's folder alone.
fn question(stand_in: &Path, lock_file: &Path) -> Command {
    let target: PathBuf = stand_in.join("target");
    let mut cargo = Command::new("cargo");
    cargo
        .args(["package", "--no-verify", "--allow-dirty", "--manifest-path"])
        .arg(stand_in.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .env("CARGO_BUILD_BUILD_DIR", &target)
        .env("LC_ALL", "C")
        .env("CARGO_TERM_COLOR", "never")
        .env("CARGO_TERM_QUIET", "false")
        .env("CARGO_NET_RETRY", "1")
        // Offline cargo would answer from what it has kept, however old, and say nothing of that.
        .env("CARGO_NET_OFFLINE", "false");
    if let Some(folder) = lock_file.parent() {
        cargo.current_dir(folder);
    }
    cargo
}

/// Gives cargo's words, when it has done what it was asked for.
fn ask(cargo: Command, limit: Duration, lock: &Lock) -> Res<String> {
    let mut words = Vec::new();
    let mut keep = |bytes: &[u8]| words.extend_from_slice(bytes);
    let ended = supervise::run(cargo, Some(lock), Some(limit), Output::To(&mut keep))
        .or_broken(|| "cannot run cargo".into())?;
    let words = String::from_utf8_lossy(&words).into_owned();
    match ended.stopped {
        Some(Stop::Signal(signal)) => Err(stopped(signal)),
        Some(Stop::Deadline) => Err(broken(format!(
            "cargo gave no answer within {}",
            out::count(limit.as_secs() as usize, "second")
        ))),
        None if ended.exit == 0 => Ok(words),
        None => Err(broken(format!("cargo says: {}", core_of(&words)))),
    }
}

/// The error and its deepest cause, on one line and without a login in an address.
fn core_of(words: &str) -> String {
    let lines = || words.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines().find(|l| l.starts_with("error"));
    let last = lines().next_back().filter(|l| Some(*l) != first);
    let both = [first, last].into_iter().flatten();
    let shown = |line: &str| {
        let words: Vec<String> = line.split_whitespace().map(without_login).collect();
        words.join(" ")
    };
    both.map(shown).collect::<Vec<_>>().join(": ")
}

/// Those of the project's packages that cargo calls withdrawn, by name.
fn withdrawn<'a>(words: &str, locked: &'a LockFile) -> Res<Vec<&'a Locked>> {
    let mut gone: Vec<(&str, &str)> = Vec::new();
    for line in words.lines() {
        let named = line.trim().strip_prefix("warning: package `");
        let named = named.and_then(|l| l.split_once("` in Cargo.lock is yanked in registry"));
        gone.extend(named.and_then(|(package, _)| package.split_once(" v")));
    }
    // A mirror in a folder is not asked for anything new, and a vendored package does not say that it was withdrawn.
    let has_asked = words.lines().any(|l| l.trim().starts_with("Updating "));
    if gone.is_empty() && !has_asked {
        return Err(broken(
            "cargo takes the packages from a folder here, as its settings say, and has not asked crates.io",
        ));
    }
    let package = locked.package.iter();
    Ok(package
        .filter(|p| gone.contains(&(&p.name, &p.version)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(line: &str) -> Command {
        let mut sh = Command::new("sh");
        sh.args(["-c", line]);
        sh
    }

    #[test]
    fn a_cargo_that_gives_no_answer_in_time_is_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let lock = Lock::take(&dir.path().join("lock"), "a release", "the test").unwrap();
        let limit = Duration::from_secs(1);
        let why = ask(sh("sleep 600"), limit, &lock).unwrap_err().to_string();
        assert_eq!(why, "cargo gave no answer within 1 second");
        // This one has to end, however busy the computer is.
        let words = ask(sh("echo a; echo b >&2"), LIMIT, &lock).unwrap();
        assert_eq!(words, "a\nb\n");
    }

    #[test]
    fn a_failure_is_told_in_one_line_without_a_login() {
        let words = "   Packaging x\nerror: failed to load `https://alice:word@example.com/x`\n\nCaused by:\n  a\n\n\
                     Caused by:\n  no route\n";
        let told = "error: failed to load `https://example.com/x`: no route";
        assert_eq!(core_of(words), told);
        assert_eq!(
            core_of("error: no such command\n"),
            "error: no such command"
        );
        assert_eq!(core_of(""), "");
    }
}
