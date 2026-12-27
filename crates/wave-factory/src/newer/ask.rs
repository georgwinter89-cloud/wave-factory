//! Asking a repository on the web which versions it has, without telling it anything of the user.

use crate::fail::{OrBroken, Res, broken, stopped};
use crate::out;
use crate::release::Version;
use crate::signals;
use crate::supervise::{self, Output, Stop};
use std::io::ErrorKind;
use std::process::Command;
use std::time::Duration;

/// git has no limit of its own for making a connection. An answer takes less than a second, and the command shall end after
/// ten in every case: up to three more pass when something of git has to be killed (`supervise::run_with_grace`).
pub const LIMIT: Duration = Duration::from_secs(7);
/// git has nothing to save here.
const GRACE: Duration = Duration::from_millis(500);

/// Room for more than ten thousand versions.
const MOST: usize = 1024 * 1024;
/// So much of git's complaint is shown.
const SHOWN: usize = 200;

/// What git needs to work at all on some computers: where its parts lie, and whom to trust in a network with a certificate of
/// its own.
const KEPT: [&str; 3] = ["GIT_EXEC_PATH", "GIT_SSL_CAINFO", "GIT_SSL_CAPATH"];

/// Not [`crate::git::command`], which asks about a repository on this computer with the user's settings. Those could lead the
/// question to another address, or add a stored login to it, or wait for a password. A proxy counts from the environment.
pub fn question(repository: &str) -> Command {
    let mut git = Command::new("git");
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        if name.starts_with("GIT_") && !KEPT.contains(&&*name) {
            git.env_remove(key);
        }
    }
    git.args(["ls-remote", "--tags", "--refs", repository, "refs/tags/v*"])
        // Neither the folder nor the variable leads to a repository: even `/` can be one.
        .current_dir("/")
        .env("GIT_DIR", "/dev/null")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_ALLOW_PROTOCOL", "https")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("SSH_ASKPASS")
        // curl would take a login from the file .netrc there.
        .env("HOME", "/dev/null")
        // Its complaint in English. git would send the languages of the other one along.
        .env("LC_ALL", "C")
        .env_remove("LANGUAGE");
    git
}

/// The newest version that the answer names. The error says in plain words why there is none, or that somebody stopped the
/// program.
pub fn newest(git: Command, limit: Duration) -> Res<Version> {
    // git runs in a group of its own: Ctrl-C would end this program alone, and leave it behind.
    signals::watch();
    let mut words = Vec::new();
    // One byte more shows that it was too much.
    let output = Output::Kept(&mut words, MOST + 1);
    let ended = match supervise::run_with_grace(git, None, Some(limit), GRACE, output) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(broken("git is missing, which asks for it"));
        }
        ended => ended.or_broken(|| "cannot run git".into())?,
    };
    if let Some(Stop::Signal(signal)) = ended.stopped {
        return Err(stopped(signal));
    }
    if words.len() > MOST {
        return Err(broken(
            "the answer is far longer than a list of versions can be",
        ));
    }
    if ended.stopped.is_some() {
        return Err(broken(format!(
            "there was no answer within {}",
            out::count(limit.as_secs() as usize, "second")
        )));
    }
    if ended.exit != 0 {
        return Err(broken(format!(
            "git got no answer, perhaps there is no network ({})",
            complaint(&words).unwrap_or_else(|| format!("it ended with {}", ended.exit))
        )));
    }
    let versions = words.split(|b| *b == b'\n').filter_map(version);
    versions
        .max()
        .ok_or_else(|| broken("the answer names no published version"))
}

/// The version of a line `<hash>\trefs/tags/v<version>`. Anything else is passed over, a pre-release too.
fn version(line: &[u8]) -> Option<Version> {
    let (hash, name) = std::str::from_utf8(line).ok()?.split_once('\t')?;
    if hash.len() < 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let version: Version = name.strip_prefix("refs/tags/v")?.parse().ok()?;
    (!version.is_pre()).then_some(version)
}

/// git's last complaint in one short line. A word with an @ can hold the login of a proxy.
fn complaint(words: &[u8]) -> Option<String> {
    let words = String::from_utf8_lossy(words);
    let mut lines = words.lines().rev().map(str::trim);
    let line = lines.find(|l| l.starts_with("fatal:") || l.starts_with("error:"))?;
    let plain = line.replace(|c: char| c.is_control(), " ");
    let shown = plain
        .split_whitespace()
        .map(|word| if word.contains('@') { "..." } else { word });
    let line = shown.collect::<Vec<_>>().join(" ");
    Some(line.chars().take(SHOWN).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::processes;
    use std::time::Instant;

    /// What SPEC.md, 3.3 says of the whole command.
    const PROMISED: Duration = Duration::from_secs(10);

    fn sh(line: &str) -> Command {
        let mut sh = Command::new("sh");
        sh.args(["-c", line]);
        sh
    }

    fn why(line: &str, limit: Duration) -> String {
        newest(sh(line), limit).unwrap_err().to_string()
    }

    /// Both ignore the friendly signal, so that nothing but the hard one ends them.
    #[test]
    fn a_git_that_hangs_is_stopped_with_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        let pids = dir.path().join("pids");
        let line = format!(
            "trap '' TERM; sh -c 'while :; do sleep 1; done' & echo $$ $! > '{}'; while :; do sleep 1; done",
            pids.display()
        );
        let limit = Duration::from_secs(1);
        let started = Instant::now();
        assert_eq!(why(&line, limit), "there was no answer within 1 second");
        // With LIMIT in the place of this limit it stays within what is promised.
        assert!(started.elapsed() < limit + (PROMISED - LIMIT));
        let pids = std::fs::read_to_string(pids).unwrap();
        let pids: Vec<u32> = pids
            .split_whitespace()
            .map(|p| p.parse().unwrap())
            .collect();
        assert_eq!(pids.len(), 2);
        for pid in pids {
            assert_eq!(processes::words(pid), None, "{pid} still runs");
        }
    }

    /// The longest case: git ends just before the limit and leaves something behind that only the hard signal ends.
    #[test]
    fn the_times_add_up_to_no_more_than_what_is_promised() {
        assert!(LIMIT + supervise::LINGER + 2 * GRACE <= PROMISED);
    }

    /// How much of it is kept, supervise.rs tests.
    #[test]
    fn an_answer_without_an_end_is_not_read_until_the_limit() {
        let limit = Duration::from_secs(60);
        let started = Instant::now();
        assert_eq!(
            why("exec cat /dev/zero", limit),
            "the answer is far longer than a list of versions can be"
        );
        assert!(started.elapsed() < limit);
    }

    #[test]
    fn only_a_line_with_a_plain_version_counts() {
        let hash = "0123456789abcdef0123456789abcdef01234567";
        let of = |line: &str| version(line.as_bytes()).map(|v| v.to_string());
        assert_eq!(
            of(&format!("{hash}\trefs/tags/v1.10.0")).as_deref(),
            Some("1.10.0")
        );
        for name in [
            "refs/tags/1.10.0",
            "refs/heads/v1.10.0",
            "refs/tags/v1.10",
            "refs/tags/v1.10.0-rc.1",
            "refs/tags/v1.10.0\u{1b}[2J",
            "refs/tags/v1.10.0\r",
            "refs/tags/v1.10.0 ",
            "refs/tags/v99999999999999999999.0.0",
        ] {
            assert_eq!(of(&format!("{hash}\t{name}")), None, "{name:?}");
        }
        assert_eq!(of("warning: \trefs/tags/v1.10.0"), None);
        assert_eq!(version(b"\xff\trefs/tags/v1.10.0"), None);
    }

    #[test]
    fn a_complaint_is_short_and_shows_no_login_and_no_control_characters() {
        let of = |words: &str| complaint(words.as_bytes());
        assert_eq!(
            of("warning: a\nfatal: \u{1b}[31mbad proxy 'alice:word@example.com'\u{7}\nmore\n")
                .as_deref(),
            Some("fatal: [31mbad proxy ...")
        );
        assert_eq!(
            of(&format!("error: {}", "a".repeat(9999))).unwrap().len(),
            SHOWN
        );
        assert_eq!(of("a riddle\n"), None);
    }
}
