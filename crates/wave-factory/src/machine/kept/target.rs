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
    // The nearest folder is cargo's own; one above may have such a name as well.
    let mut parts = started.iter().rev();
    let told = parts.find_map(|part| targets.iter().find(|target| part == target.as_str()));
    if let Some(told) = told {
        return Ok(told.clone());
    }
    if !is_for_musl {
        return Ok(targets[0].clone());
    }
    host().map_err(|e| {
        e.after(
            "cannot tell for which target this program was built, and a runner may be meant for that, so the program does \
             not start",
        )
    })
}

/// The target of cargo's compiler, asked once in a login for each compiler.
fn kept_host(configs: &Configs) -> Res<String> {
    let set = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty());
    let compiler = cfg::compiler(configs);
    let folder = std::env::current_dir().or_broken(|| "cannot read the current folder".into())?;
    let path = set("PATH").unwrap_or_default();
    let meant = meant(&compiler, set("RUSTUP_TOOLCHAIN"), &folder, &path);
    kept_in(runtime::folder().ok().as_deref(), &meant, || {
        host(&compiler)
    })
}

/// The answer for this compiler that lies in the folder, or else a new one. Where a login keeps nothing there is no folder, and
/// it is asked every time.
fn kept_in(folder: Option<&Path>, meant: &Path, ask: impl FnOnce() -> Res<String>) -> Res<String> {
    let Some(folder) = folder else {
        return ask();
    };
    let kept = folder.join(format!("host-{}", project::short_hash(meant)));
    if let Some(host) = files::text(&kept)? {
        return Ok(host);
    }
    let host = ask()?;
    // Several test programs may be the first at once, so no two write into the same file.
    files::replace_as(&kept, &host, 0o600)?;
    Ok(host)
}

/// Everything by which the same name can mean another compiler. The `rustc` of rustup goes by its variable, and without
/// that by the folder.
fn meant(compiler: &OsStr, toolchain: Option<OsString>, folder: &Path, path: &OsStr) -> PathBuf {
    let chosen = toolchain.unwrap_or_else(|| folder.into());
    [compiler, &chosen, path].join(OsStr::new("\n")).into()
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
    #[cfg(target_os = "macos")]
    fn a_program_on_a_mac_is_for_the_mac_and_nobody_is_asked() {
        let never = || -> Res<String> { panic!("asked without need") };
        let mac = &host_targets()[0];
        for started in [
            "/p/target/debug/deps/t".to_string(),
            format!("/p/target/{mac}/debug/deps/t"),
        ] {
            assert_eq!(built(Path::new(&started), false, never).unwrap(), *mac);
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn only_a_program_for_musl_asks_for_which_computer_cargo_builds() {
        let [gnu, musl] = host_targets().try_into().unwrap();
        let told = |target: &str| format!("/p/target/{target}/debug/deps/t-0123456789abcdef");
        let not_told = "/p/target/debug/deps/t-0123456789abcdef".to_string();
        let never = || -> Res<String> { panic!("asked without need") };
        for is_for_musl in [false, true] {
            for target in [&gnu, &musl] {
                let of = built(Path::new(&told(target)), is_for_musl, never).unwrap();
                assert_eq!(of, *target);
            }
        }
        // A folder above may be called like the other one.
        for (above, target) in [(&gnu, &musl), (&musl, &gnu)] {
            let started = format!("/cache/{above}/{target}/debug/deps/t-0123456789abcdef");
            for is_for_musl in [false, true] {
                let of = built(Path::new(&started), is_for_musl, never).unwrap();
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
    fn the_answer_is_kept_for_one_compiler_and_no_other() {
        let dir = tempfile::tempdir().unwrap();
        let asked = std::cell::Cell::new(0);
        let ask = |folder: Option<&Path>, meant: &Path| {
            let host = || {
                asked.set(asked.get() + 1);
                Ok(format!("host {}", asked.get()))
            };
            kept_in(folder, meant, host).unwrap()
        };
        let of = |compiler: &str, toolchain: Option<&str>, folder: &str, path: &str| {
            let (compiler, path) = (OsStr::new(compiler), OsStr::new(path));
            meant(
                compiler,
                toolchain.map(OsString::from),
                Path::new(folder),
                path,
            )
        };
        let all = [
            of("rustc", None, "/p", "/bin"),
            of("rustc-1.99", None, "/p", "/bin"),
            of("rustc", Some("nightly"), "/p", "/bin"),
            of("rustc", None, "/q", "/bin"),
            of("rustc", None, "/p", "/usr/bin"),
        ];
        for _ in 0..2 {
            for (n, meant) in all.iter().enumerate() {
                let host = format!("host {}", n + 1);
                assert_eq!(ask(Some(dir.path()), meant), host, "{meant:?}");
            }
        }
        assert_eq!(asked.get(), all.len());
        assert_eq!(
            [ask(None, &all[0]), ask(None, &all[0])],
            ["host 6", "host 7"]
        );
    }

    #[test]
    fn the_compiler_says_its_host_or_it_is_an_error() {
        let host_of = |compiler: &str| host(OsStr::new(compiler));
        let system = if cfg!(target_os = "macos") {
            "-darwin"
        } else {
            "-linux-"
        };
        assert!(host_of("rustc").unwrap().contains(system));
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
