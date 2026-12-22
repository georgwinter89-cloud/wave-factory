//! Reading `git log -p` line by line, for the lines each commit adds.

use crate::fail::{OrBroken, Res, broken};
use crate::git;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

/// A line that a commit added.
pub struct Added<'a> {
    pub commit: &'a str,
    pub path: &'a str,
    pub number: usize,
    pub text: &'a str,
}

const COMMIT: &str = "commit ";

/// Calls `each` for every line the commits of `range` add. A merge is compared with its first parent: a secret can
/// also come in while a conflict is resolved.
pub fn added_lines(root: &Path, range: &str, mut each: impl FnMut(Added)) -> Res<()> {
    let log = ["-c", "log.showRoot=true", "log", "--format=commit %H", "-p"];
    read(
        git::command(root)
            .args(log)
            .arg("--diff-merges=first-parent")
            .args(PATCH)
            .args([range, "--"]),
        &mut each,
    )
}

/// The same for the changes that tracked files of a worktree have over its commit.
pub fn uncommitted_lines(worktree: &Path, mut each: impl FnMut(Added)) -> Res<()> {
    let mut git = git::command(worktree);
    read(git.arg("diff").args(PATCH).args(["HEAD", "--"]), &mut each)
}

/// A patch as [`State`] reads it, whatever the user's git is set to.
const PATCH: [&str; 7] = [
    "-U0",
    "--text",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

fn read(git: &mut Command, each: &mut impl FnMut(Added)) -> Res<()> {
    let doing = || "cannot read what git changed".to_string();
    let mut log = git.stdout(Stdio::piped()).spawn().or_broken(doing)?;
    let mut lines = BufReader::new(log.stdout.take().expect("piped"));
    let mut state = State::default();
    let mut raw = Vec::new();
    loop {
        raw.clear();
        if lines.read_until(b'\n', &mut raw).or_broken(doing)? == 0 {
            break;
        }
        state.line(
            String::from_utf8_lossy(&raw).trim_end_matches(['\n', '\r']),
            each,
        );
    }
    let status = log.wait().or_broken(doing)?;
    if status.success() {
        Ok(())
    } else {
        Err(broken("git failed: its changes were not scanned"))
    }
}

#[derive(Default)]
struct State {
    commit: String,
    path: String,
    /// Lines of the hunk still to come: old, new. Only they tell an added `++ x` from the head of the next file.
    left: (usize, usize),
    number: usize,
}

impl State {
    fn line(&mut self, line: &str, each: &mut impl FnMut(Added)) {
        if self.left != (0, 0) {
            match line.bytes().next() {
                Some(b'+') => {
                    each(Added {
                        commit: &self.commit,
                        path: &self.path,
                        number: self.number,
                        text: &line[1..],
                    });
                    self.left.1 = self.left.1.saturating_sub(1);
                    self.number += 1;
                }
                Some(b'-') => self.left.0 = self.left.0.saturating_sub(1),
                // "\ No newline at end of file" belongs to the line before.
                Some(b'\\') => {}
                _ => {
                    self.left = (self.left.0.saturating_sub(1), self.left.1.saturating_sub(1));
                    self.number += 1;
                }
            }
        } else if let Some(hash) = line.strip_prefix(COMMIT) {
            self.commit = hash.into();
        } else if let Some(path) = line.strip_prefix("+++ ") {
            // git ends a name with spaces in it with a tab.
            self.path = path
                .strip_prefix("b/")
                .unwrap_or(path)
                .trim_end_matches('\t')
                .into();
        } else if let Some((old, new, number)) = hunk(line) {
            self.left = (old, new);
            self.number = number;
        }
    }
}

/// `@@ -3,0 +4,2 @@`: old lines, new lines, the number of the first new one.
fn hunk(line: &str) -> Option<(usize, usize, usize)> {
    let mut words = line.strip_prefix("@@ ")?.split(' ');
    let side = |word: &str, sign: char| -> Option<(usize, usize)> {
        let word = word.strip_prefix(sign)?;
        let (start, count) = word.split_once(',').unwrap_or((word, "1"));
        Some((start.parse().ok()?, count.parse().ok()?))
    };
    let (_, old) = side(words.next()?, '-')?;
    let (start, new) = side(words.next()?, '+')?;
    Some((old, new, start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn added_lines_are_told_from_file_heads() {
        let log = "commit aa11\n\ndiff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1,2 @@\n-old\n+++ b/no file\n+two\n\
                   \\ No newline at end of file\ndiff --git a/b c b/b c\n--- /dev/null\n+++ b/b c\t\n@@ -0,0 +7 @@ fn x\n+seven\n\
                   commit bb22\n";
        let mut seen = Vec::new();
        let mut state = State::default();
        for line in log.lines() {
            state.line(line, &mut |a: Added| {
                seen.push(format!("{} {}:{} {}", a.commit, a.path, a.number, a.text))
            });
        }
        assert_eq!(
            seen,
            [
                "aa11 a.txt:1 ++ b/no file",
                "aa11 a.txt:2 two",
                "aa11 b c:7 seven"
            ]
        );
        assert_eq!(state.commit, "bb22");
    }
}
