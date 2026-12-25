//! What may stand before a program in a shell command: words of the shell, wrappers such as `nice` with their options, and
//! values that are set.

use crate::waits::seconds;

/// Programs that start the one behind them, each with those of its options that take the next word as their value.
pub const WRAPPERS: [(&str, &[&str]); 10] = [
    ("nice", &["-n", "--adjustment"]),
    ("timeout", &["-k", "--kill-after", "-s", "--signal"]),
    ("time", &["-f", "-o"]),
    ("nohup", &[]),
    ("setsid", &[]),
    ("env", &["-u", "--unset", "-C", "--chdir"]),
    ("exec", &["-a"]),
    ("command", &[]),
    ("sudo", &["-u", "--user", "-g", "--group", "-D", "--chdir"]),
    (
        "xvfb-run",
        &[
            "-n",
            "--server-num",
            "-e",
            "--error-file",
            "-f",
            "--auth-file",
            "-p",
            "--xauth-protocol",
            "-s",
            "--server-args",
            "-w",
            "--wait",
        ],
    ),
];

/// Those of `flatpak run`.
const FLATPAK: [&str; 7] = [
    "--arch",
    "--branch",
    "--command",
    "--cwd",
    "--runtime",
    "--runtime-version",
    "--commit",
];

/// What the shell lets stand before a command: `if blender …`, `do cargo test`, `{ …`.
pub const OPENERS: [&str; 9] = ["do", "then", "else", "elif", "if", "while", "!", "{", "("];

/// The place of the first word behind a wrapper's options and numbers (`nice -n 19`, `timeout 540`).
pub fn behind_options(w: &[String], mut i: usize, valued: &[&str]) -> usize {
    while let Some(x) = w.get(i) {
        if x.starts_with('-') {
            i += if valued.contains(&x.as_str()) { 2 } else { 1 };
        } else if seconds(x).is_some() {
            i += 1;
        } else {
            break;
        }
    }
    i
}

/// Where the application of a `flatpak run` stands; none for its other commands.
pub fn flatpak_app(w: &[String], at: usize) -> Option<usize> {
    let run = (at + 1..w.len()).find(|i| !w[*i].starts_with('-'))?;
    let app = behind_options(w, run + 1, &FLATPAK);
    (w[run] == "run" && app < w.len()).then_some(app)
}

/// Takes the bracket away that closes what was opened before the first word.
pub fn close(w: &mut [String]) {
    if let Some(last) = w.last_mut()
        && last.ends_with(')')
        && !last.contains('(')
    {
        last.pop();
    }
}

/// The value of `NAME=value`.
pub fn assigned(x: &str) -> Option<&str> {
    let (name, value) = x.split_once('=')?;
    let is_name = !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !name.starts_with(|c: char| c.is_ascii_digit());
    is_name.then_some(value)
}
