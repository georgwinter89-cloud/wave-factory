//! What the program prints. A closed terminal must not stop a run before its record is complete, so a failed write
//! to it is let go: there is nobody left to tell.

use std::io::Write;

/// A line of the program itself, on standard output.
pub fn say(text: impl AsRef<str>) {
    plain(own(text.as_ref()));
}

/// The prefix stands once; further lines are set in below it.
fn own(text: &str) -> String {
    format!("factory: {}", text.replace('\n', "\n  "))
}

/// A line without the prefix: a table, a step's output, the last line GREEN or RED.
pub fn plain(text: impl AsRef<str>) {
    let _ = writeln!(std::io::stdout(), "{}", text.as_ref());
}

/// A line of the program itself, on standard error: errors, and everything beside a command whose output is data.
pub fn note(text: impl AsRef<str>) {
    plain_note(own(text.as_ref()));
}

pub fn plain_note(text: impl AsRef<str>) {
    let _ = writeln!(std::io::stderr(), "{}", text.as_ref());
}

/// The last line of a check, and its exit code. It is one line whatever the text holds: scripts and agents read it.
pub fn verdict(green: bool, text: impl AsRef<str>) -> u8 {
    let text: Vec<&str> = text.as_ref().lines().map(str::trim).collect();
    plain(format!(
        "{}: {}",
        if green { "GREEN" } else { "RED" },
        text.join(" ")
    ));
    if green { 0 } else { 1 }
}

/// `1 step`, `2 steps`.
pub fn count(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

/// The names as a list, `none` when there is none.
pub fn known<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}
