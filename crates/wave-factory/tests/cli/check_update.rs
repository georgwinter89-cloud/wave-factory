//! `check-update` against a git of the test's own: nothing here reaches the network. What a git that hangs leaves behind is
//! tested in src/newer/ask.rs, with a shorter limit.

use crate::harness::{Ran, World, finish_within, pid_in, runs, send, spawn, wait_for, write};
use std::collections::HashMap;
use std::path::PathBuf;

const REPOSITORY: &str = "https://github.com/georgwinter89-cloud/wave-factory";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const HASH: &str = "0123456789abcdef0123456789abcdef01234567";
const COMMAND: [&str; 1] = ["check-update"];

/// Notes how git was called, before anything else in the script.
fn noting(w: &World) -> String {
    let at = |name: &str| w.dir.path().join(name).display().to_string();
    format!(
        "echo call >> '{}'; env > '{}'; pwd > '{}'; for a in \"$@\"; do echo \"$a\"; done > '{}'\n",
        at("calls"),
        at("env"),
        at("pwd"),
        at("args")
    )
}

/// A folder without a project, and a git that gives this answer.
fn world(answer: &str) -> World {
    let w = World::empty();
    let file = w.dir.path().join("answer");
    write(&file, answer);
    w.fake("git", &format!("{}cat '{}'", noting(&w), file.display()));
    w
}

fn tags(names: &[&str]) -> String {
    let line = |name: &&str| format!("{HASH}\trefs/tags/{name}\n");
    names.iter().map(line).collect()
}

fn noted(w: &World, name: &str) -> String {
    std::fs::read_to_string(w.dir.path().join(name)).unwrap_or_default()
}

/// One line on standard output, which says that it could not be found out, and why.
#[track_caller]
fn is_unknown(ran: Ran, why: &str) {
    let ran = ran.expect(0, &[why]);
    assert_eq!(ran.out.lines().count(), 1, "{}", ran.out);
    assert!(
        ran.out
            .starts_with("factory: it could not be found out whether there is a newer version: "),
        "{}",
        ran.out
    );
    assert_eq!(ran.err, "");
}

/// This program's version with another first number.
fn major(by: u64) -> u64 {
    VERSION.split('.').next().unwrap().parse::<u64>().unwrap() + by
}

#[test]
fn the_newest_version_is_named_with_what_is_new_and_the_way_to_update() {
    let next = major(1);
    // As texts the last one of these is v<next>.9.0.
    let names = [".10.0", ".2.0", ".9.0", ".11.0-rc.1"].map(|end| format!("v{next}{end}"));
    let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
    let own = format!("v{VERSION}");
    names.insert(0, &own);
    let w = world(&tags(&names));
    let ran = w.run(&COMMAND).expect(
        0,
        &[
            &format!("factory: Wave Factory {next}.10.0 is there, you have {VERSION}\n"),
            &format!("{REPOSITORY}/releases/tag/v{next}.10.0\n"),
            "claude plugin marketplace update wave-factory\n",
            "claude plugin update wave-factory@wave-factory\n",
            "/wave-factory:setup",
            "when no wave runs",
        ],
    );
    assert_eq!(ran.err, "");
    assert_eq!(noted(&w, "calls"), "call\n", "it asks once");
    // It writes nothing: no state, and no file where it stands.
    assert!(!w.dir.path().join("state").exists() && !w.dir.path().join("config").exists());
    assert_eq!(std::fs::read_dir(&w.root).unwrap().count(), 0);
}

#[test]
fn the_same_or_an_older_version_is_one_line() {
    for newest in [VERSION, "0.0.1"] {
        let w = world(&tags(&[&format!("v{newest}")]));
        assert_eq!(
            w.run(&COMMAND).expect(0, &[]).out,
            format!(
                "factory: there is no newer version: you have {VERSION}, the newest one is {newest}\n"
            )
        );
    }
}

#[test]
fn an_answer_without_a_published_version_is_none() {
    let pre = format!("v{}.0.0-beta.1", major(1));
    let hostile = format!("v{}.0.0\u{1b}[2J", major(1));
    for answer in [
        String::new(),
        tags(&[&pre]),
        tags(&["vnext", "version-1", &hostile]),
    ] {
        let ran = world(&answer).run(&COMMAND);
        assert!(!ran.out.contains('\u{1b}') && !ran.out.contains("next"));
        is_unknown(ran, "the answer names no published version");
    }
    // Beside a good one they are passed over.
    let w = world(&tags(&[&pre, "vnext", &hostile, &format!("v{VERSION}")]));
    w.run(&COMMAND).expect(0, &["there is no newer version"]);
}

#[test]
fn an_answer_that_is_far_too_long_is_not_believed() {
    let w = world(&tags(&[&format!("v{}.0.0", major(1))]).repeat(20_000));
    is_unknown(w.run(&COMMAND), "far longer than a list of versions");
}

#[test]
fn a_git_that_fails_or_is_missing_is_a_line_and_no_error() {
    let w = World::empty();
    // What it has printed before it failed does not count.
    let begun = tags(&[&format!("v{}.0.0", major(1))]);
    w.fake(
        "git",
        &format!(
            "printf '{begun}'\nprintf 'fatal: unable to access: \\033[31mCould not resolve host\\n' >&2; exit 128"
        ),
    );
    let ran = w.run(&COMMAND);
    assert!(!ran.out.contains('\u{1b}'), "{:?}", ran.out);
    is_unknown(ran, "Could not resolve host");

    let mut command = w.program(&w.root, &COMMAND);
    command.env("PATH", w.dir.path().join("run"));
    is_unknown(
        Ran::of(command.output().unwrap()),
        "git is missing, which asks for it",
    );
}

#[test]
fn turned_off_or_called_by_an_agent_it_asks_nobody() {
    let w = world(&tags(&[&format!("v{}.0.0", major(1))]));
    let with = |key: &str, value: &str| {
        let mut command = w.program(&w.root, &COMMAND);
        Ran::of(command.env(key, value).output().unwrap())
    };
    let switch = "WAVE_FACTORY_UPDATE_CHECK";
    let ran = with(switch, "off").expect(0, &["WAVE_FACTORY_UPDATE_CHECK=off"]);
    assert_eq!(ran.out.lines().count(), 1, "{}", ran.out);
    for wrong in ["0", "OFF", "on", "no"] {
        let ran = with(switch, wrong).expect(2, &["only `WAVE_FACTORY_UPDATE_CHECK=off` is known"]);
        assert_eq!(ran.out, "");
    }
    with("WAVE_FACTORY_AGENT", "build PA").expect(1, &["the desk's alone", "build PA"]);
    assert_eq!(noted(&w, "calls"), "", "git was called");
    // Empty is as good as not set.
    with(switch, "").expect(0, &[&format!("{}.0.0 is there", major(1))]);
    assert_eq!(noted(&w, "calls"), "call\n");
}

/// Settings that would send the question elsewhere, or a login with it: from the user's file, the project's and the
/// environment.
fn hostile(w: &World) -> std::process::Command {
    let settings = "[url \"https://elsewhere.invalid/\"]\ninsteadOf = https://github.com/\n\
                    [http]\nextraHeader = \"Authorization: Basic word\"\n[credential]\nhelper = store\n";
    let home = w.dir.path().join("home");
    for file in [w.dir.path().join("gitconfig"), home.join(".gitconfig")] {
        write(&file, settings);
    }
    write(
        &home.join(".netrc"),
        "machine github.com login alice password word\n",
    );
    let project = w.root.join(".git/config");
    let head = std::fs::read_to_string(&project).unwrap();
    write(&project, &format!("{head}{settings}"));
    let mut command = w.program(&w.root, &COMMAND);
    command
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .env("HOME", &home)
        .env("GIT_DIR", w.root.join(".git"))
        .env(
            "GIT_CONFIG_PARAMETERS",
            "'http.proxy'='http://elsewhere.invalid'",
        )
        .env("GIT_CONFIG_COUNT", "1")
        .env(
            "GIT_CONFIG_KEY_0",
            "url.https://elsewhere.invalid/.insteadOf",
        )
        .env("GIT_CONFIG_VALUE_0", "https://github.com/")
        .env("GIT_ASKPASS", "/bin/false")
        .env("SSH_ASKPASS", "/bin/false")
        .env("GIT_TERMINAL_PROMPT", "1")
        .env("GIT_ALLOW_PROTOCOL", "file:http:https:ssh")
        .env("GIT_HTTP_USER_AGENT", "alice")
        .env("GIT_SSL_NO_VERIFY", "1")
        .env("GIT_TRACE", w.dir.path().join("trace"))
        .env("GIT_SSL_CAINFO", "/etc/our-own.pem")
        .env("LANGUAGE", "de_AT:de")
        .env("https_proxy", "http://proxy.invalid:3128");
    command
}

fn project() -> World {
    let w = World::empty();
    w.git(&w.root, &["init", "--quiet"]);
    w
}

#[test]
fn nothing_of_the_user_goes_along_but_the_proxy() {
    let w = project();
    // `$GIT` is the real one, which would ask the network.
    let answer = format!("{HASH}\\trefs/tags/v{VERSION}\\n");
    let mut command = hostile(&w);
    w.fake("git", &format!("{}printf '{answer}'", noting(&w)));
    Ran::of(command.output().unwrap()).expect(0, &["there is no newer version"]);

    let args = ["ls-remote", "--tags", "--refs", REPOSITORY, "refs/tags/v*"];
    assert_eq!(noted(&w, "args").lines().collect::<Vec<_>>(), args);
    assert_eq!(noted(&w, "pwd"), "/\n");
    let env = noted(&w, "env");
    let env: HashMap<&str, &str> = env.lines().filter_map(|l| l.split_once('=')).collect();
    let mut of_git: Vec<_> = env.iter().filter(|(k, _)| k.starts_with("GIT_")).collect();
    of_git.sort();
    let want = [
        ("GIT_ALLOW_PROTOCOL", "https"),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_DIR", "/dev/null"),
        ("GIT_SSL_CAINFO", "/etc/our-own.pem"),
        ("GIT_TERMINAL_PROMPT", "0"),
    ];
    assert_eq!(of_git, want.iter().map(|(k, v)| (k, v)).collect::<Vec<_>>());
    assert_eq!(env.get("SSH_ASKPASS"), None);
    assert_eq!(env.get("LANGUAGE"), None);
    assert_eq!(env["HOME"], "/dev/null");
    assert_eq!(env["https_proxy"], "http://proxy.invalid:3128");
}

/// The real git, with a stand-in for its part that speaks https: what that is told is the address that would be asked.
#[test]
fn the_real_git_asks_the_right_address_in_spite_of_hostile_settings() {
    let w = project();
    let mut command = hostile(&w);
    let parts: PathBuf = w.dir.path().join("parts");
    let asked = w.dir.path().join("asked");
    let version = format!("{}.0.0", major(1));
    w.script(
        &parts.join("git-remote-https"),
        &format!(
            "echo \"$2\" > '{}'\nwhile read -r line; do case $line in\n\
             capabilities) printf 'fetch\\n\\n';;\n\
             list*) printf '{HASH} refs/tags/v{version}\\n{HASH} refs/heads/v9999.0.0\\n\\n';;\n\
             *) exit 0;;\nesac; done",
            asked.display()
        ),
    );
    w.fake_git(&format!("export GIT_EXEC_PATH='{}'", parts.display()));
    let ran = Ran::of(command.output().unwrap());
    ran.expect(0, &[&format!("Wave Factory {version} is there")]);
    assert_eq!(noted(&w, "asked"), format!("{REPOSITORY}\n"));
    assert!(!w.dir.path().join("trace").exists());
}

#[test]
fn stopped_while_it_waits_it_leaves_no_git_behind() {
    let w = World::empty();
    let pid = |name: &str| w.dir.path().join(name);
    w.fake(
        "git",
        &format!(
            "sleep 600 & echo $! > '{}'\necho $$ > '{}'\nwait",
            pid("child").display(),
            pid("git").display()
        ),
    );
    let child = spawn(&mut w.program(&w.root, &COMMAND));
    let pids = [pid_in(&pid("child")), pid_in(&pid("git"))];
    send(child.id(), "TERM");
    finish_within(child, 20).expect(143, &["stopped by TERM"]);
    for pid in pids {
        wait_for("its end", || (!runs(pid)).then_some(()));
    }
}
