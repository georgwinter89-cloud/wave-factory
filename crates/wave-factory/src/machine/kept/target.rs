//! For which target a program was built: a runner may be meant for that one alone.

use super::{Configs, DOC_TEST, cfg, host_targets};
use crate::fail::{OrBroken, Res, broken};
use crate::files;
use crate::machine::runtime;
use crate::processes;
use crate::project;
use std::ffi::{OsStr, OsString};
use std::os::unix::process::parent_id;
use std::path::{Path, PathBuf};

/// The target that the program was built for. When cargo was told one, its name is a folder in the program's path; without,
/// the program is for the computer of cargo's compiler. A doc test lies in a folder of rustdoc's own, and rustdoc, which
/// starts it, was told.
pub fn of(started: &Path, is_cargo_run: bool, configs: &Configs) -> Res<String> {
    if started.ends_with(DOC_TEST) && !is_cargo_run {
        let rustdoc = parent_id();
        let words = processes::words(rustdoc).ok_or_else(|| {
            broken(format!(
                "cannot read for which target rustdoc (pid {rustdoc}) made this doc test, and a runner may be meant for that, \
                 so the program does not start"
            ))
        })?;
        if let Some(target) = told_to(words) {
            return Ok(target);
        }
    }
    built(started, cfg!(target_env = "musl"), || kept_host(configs))
}

/// `host` asks the compiler, which takes a moment. A program for glibc need not: where it runs, cargo builds for that as
/// well. One for musl runs everywhere and knows nothing of the computer from itself.
fn built(started: &Path, is_for_musl: bool, host: impl FnOnce() -> Res<String>) -> Res<String> {
    let targets = host_targets();
    let named = |target: &String| started.iter().any(|part| part == target.as_str());
    if let Some(told) = targets.iter().find(|target| named(target)) {
        return Ok(told.clone());
    }
    if !is_for_musl {
        let [gnu, _] = targets;
        return Ok(gnu);
    }
    host().map_err(|e| {
        e.after(
            "cannot tell for which target this program was built, and a runner may be meant for that, so the program does \
             not start",
        )
    })
}

/// The target of cargo's compiler, asked once in a login for each compiler. Where a login keeps nothing it is asked every
/// time.
fn kept_host(configs: &Configs) -> Res<String> {
    let compiler = cfg::compiler(configs);
    let kept = match runtime::folder() {
        Ok(folder) => folder.join(format!("host-{}", project::short_hash(&meant(&compiler)?))),
        Err(_) => return host(&compiler),
    };
    if let Some(host) = files::text(&kept)? {
        return Ok(host);
    }
    let host = host(&compiler)?;
    // Several test programs may be the first at once, so no two write into the same file.
    files::replace_as(&kept, &host, 0o600)?;
    Ok(host)
}

/// Everything by which the same name can mean another compiler. The `rustc` of rustup goes by its variable, and without
/// that by the folder.
fn meant(compiler: &OsStr) -> Res<PathBuf> {
    let set = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty());
    let chosen = match set("RUSTUP_TOOLCHAIN") {
        Some(toolchain) => toolchain,
        None => std::env::current_dir()
            .or_broken(|| "cannot read the current folder".into())?
            .into(),
    };
    let path = set("PATH").unwrap_or_default();
    let all = [compiler, &chosen, &path];
    Ok(all.join(OsStr::new("\n")).into())
}

fn host(compiler: &OsStr) -> Res<String> {
    let said = cfg::ask(compiler, &["-vV"])?;
    let host = said.lines().find_map(|line| line.strip_prefix("host: "));
    host.map(|host| host.trim().into())
        .ok_or_else(|| broken(format!("{} -vV names no host", compiler.to_string_lossy())))
}

/// The target in a command line of rustdoc, as cargo writes it.
fn told_to(words: Vec<OsString>) -> Option<String> {
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        if word == "--target" {
            return Some(words.next()?.to_string_lossy().into_owned());
        }
        // The next word is for the test or the runner, whatever it looks like.
        if word == "--test-args" || word == "--test-runtool-arg" {
            words.next();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_program_for_musl_asks_for_which_computer_cargo_builds() {
        let [gnu, musl] = host_targets();
        let told = |target: &str| format!("/p/target/{target}/debug/deps/t-0123456789abcdef");
        let not_told = "/p/target/debug/deps/t-0123456789abcdef".to_string();
        let never = || -> Res<String> { panic!("asked without need") };
        for is_for_musl in [false, true] {
            for target in [&gnu, &musl] {
                let of = built(Path::new(&told(target)), is_for_musl, never).unwrap();
                assert_eq!(of, *target);
            }
        }
        assert_eq!(built(Path::new(&not_told), false, never).unwrap(), gnu);
        // The compiler's word counts, also for a computer of another name.
        for host in [&*gnu, &*musl, "x86_64-alpine-linux-musl"] {
            let of = built(Path::new(&not_told), true, || Ok(host.into())).unwrap();
            assert_eq!(of, host);
        }
        let none = built(Path::new(&not_told), true, || Err(broken("no rustc")));
        let why = none.unwrap_err().to_string();
        assert!(why.contains("does not start: no rustc"), "{why}");
    }

    #[test]
    fn the_compiler_says_its_host_or_it_is_an_error() {
        let host_of = |compiler: &str| host(OsStr::new(compiler));
        assert!(host_of("rustc").unwrap().contains("-linux-"));
        for wrong in ["/nowhere/rustc", "true", "false"] {
            let why = host_of(wrong).unwrap_err().to_string();
            assert!(why.contains(wrong), "{why}");
        }
    }

    #[test]
    fn a_target_is_only_what_rustdoc_itself_was_told() {
        for (line, target) in [
            (
                "rustdoc --test a.rs --target one --test-args x",
                Some("one"),
            ),
            (
                "rustdoc --test a.rs --test-args --target --test-args one",
                None,
            ),
            (
                "rustdoc --test-runtool-arg --target --target one",
                Some("one"),
            ),
            ("rustdoc --test a.rs", None),
        ] {
            let words = line.split(' ').map(OsString::from).collect();
            assert_eq!(told_to(words).as_deref(), target, "{line}");
        }
    }
}
