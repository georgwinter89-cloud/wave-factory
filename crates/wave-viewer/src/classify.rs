//! A tool call becomes a `Call`: which machine or bank it talks to and what it does.

use crate::documents::BANKS;
use crate::fields;
use crate::json::text;
use crate::model::Kind;
use crate::rules::Rules;
use crate::say::{Key, Say};
use crate::{secrets, shell};
use serde_json::Value;
use wave_factory::libtest::Programs;

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub kind: Kind,
    /// The main board part; empty for calls that talk to nothing (a tool search).
    pub target: String,
    /// More parts the same call reads, writes or uses, each with what it does to that one.
    pub also: Vec<(Kind, String)>,
    pub say: Say,
    pub detail: String,
    pub size: u64,
    pub bg: bool,
    /// The output may hold secrets: never show it.
    pub secret: bool,
    /// Runs a script the agent wrote: its test counts may come from faults it plants on purpose.
    pub script: bool,
}

impl Call {
    pub fn new(kind: Kind, target: &str, say: impl Into<Say>) -> Self {
        Call {
            kind,
            target: target.to_string(),
            also: Vec::new(),
            say: say.into(),
            detail: String::new(),
            size: 0,
            bg: false,
            secret: false,
            script: false,
        }
    }

    fn with_detail(mut self, detail: String) -> Self {
        self.detail = detail;
        self
    }
}

/// The bank a path belongs to, if it is one of the project's knowledge files. Git names a file of a commit with it in front:
/// `git show 1a2b3c:factory/OPEN.md`.
pub fn bank_of(path: &str) -> Option<&'static str> {
    let path = path.rsplit(':').next().unwrap_or(path);
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let last = *parts.last()?;
    if matches!(last, "AGENTS.md" | "CLAUDE.md") {
        return Some("b:agents");
    }
    let name = match parts.iter().rposition(|p| *p == "factory") {
        Some(i) => *parts.get(i + 1)?,
        // The project's root has a file of this name, too.
        None if parts.len() == 1 && !matches!(last, "waves" | "SPEC.md") => last,
        None => return None,
    };
    let is_it = |file: &str| {
        file.strip_prefix("factory/")
            .map(|f| f.trim_end_matches('/'))
            == Some(name)
    };
    BANKS.iter().find(|(_, f)| is_it(f)).map(|(part, _)| *part)
}

pub fn base_name(rules: &Rules, p: &str) -> String {
    let p = p.trim_end_matches('/');
    let name = p.rsplit('/').next().unwrap_or(p);
    rules.red.line(if name.is_empty() { p } else { name }, 48)
}

/// The host of an address, without a name and password before it.
fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    authority.rsplit('@').next().unwrap_or("")
}

/// Whether a tool names a file that may hold secrets. Bash is judged by its whole command.
fn names_secrets(tool: &str, input: &Value) -> bool {
    let pattern = text(input, "pattern");
    let pattern = match tool {
        "Grep" => fields::leave_out_of_search(pattern),
        _ => pattern.into(),
    };
    ["file_path", "notebook_path", "path", "glob"]
        .iter()
        .any(|k| secrets::is_secret_file(text(input, k)))
        || secrets::touches(&pattern)
}

/// Classifies one tool call. `desk` is true for the main session's own calls.
pub fn classify(rules: &Rules, name: &str, input: &Value, desk: bool) -> Call {
    let s = |key: &str| text(input, key);
    let file = |kind: Kind, key: Key| {
        let p = Some(s("file_path")).filter(|p| !p.is_empty());
        let p = p.unwrap_or(s("notebook_path"));
        let say = Say::new(key).with("file", base_name(rules, p));
        Call::new(kind, bank_of(p).unwrap_or("m:files"), say).with_detail(rules.red.line(p, 160))
    };
    let msg = |to: &str, key: Key| Call::new(Kind::Msg, to, key);
    let mut c = match name {
        "Bash" => shell::classify(rules, s("command"), desk),
        "Read" => file(Kind::Read, Key::Reads),
        "Edit" | "MultiEdit" | "NotebookEdit" => file(Kind::Write, Key::Edits),
        "Write" => file(Kind::Write, Key::Writes),
        "Grep" | "Glob" | "LS" => {
            let p = s("path");
            Call::new(Kind::Read, bank_of(p).unwrap_or("m:files"), Key::Searches)
                .with_detail(rules.red.line(&format!("{} {p}", s("pattern")), 160))
        }
        "WebSearch" => Call::new(Kind::Web, "m:web", Key::WebSearch)
            .with_detail(rules.red.line(s("query"), 160)),
        "WebFetch" => {
            let host = rules.red.line(host_of(s("url")), 60);
            Call::new(
                Kind::Web,
                "m:web",
                Say::new(Key::WebPage).with("host", host),
            )
        }
        "Agent" | "Task" => {
            let what = rules.red.line(s("description"), 60);
            Call::new(
                Kind::Msg,
                "helper",
                Say::new(Key::StartsHelper).with("what", what),
            )
        }
        "Workflow" => msg("script", Key::StartsWave)
            .with_detail(rules.red.line(&[s("name"), s("scriptPath")].join(" "), 160)),
        "SendMessage" if desk => msg("helper", Key::ToHelper),
        "SendMessage" => msg("desk", Key::ToDesk),
        "AskUserQuestion" => msg("owner", Key::AsksOwner),
        "StructuredOutput" => msg("next", Key::HandsIn),
        "Monitor" | "TaskOutput" | "BashOutput" => Call::new(Kind::Wait, "", Key::Waits),
        n if n.to_ascii_lowercase().contains("browser") || n.contains("chrome") => {
            Call::new(Kind::Web, "m:web", Key::Browser)
        }
        n => Call::new(
            Kind::Other,
            "",
            Say::new(Key::Tool).with("name", rules.red.line(n, 60)),
        ),
    };
    c.size = input.to_string().len() as u64;
    c.secret |= names_secrets(name, input);
    c
}

/// What a result says: success, and test counts where visible.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub ok: bool,
    pub pass: Option<u32>,
    pub fail: Option<u32>,
}

pub fn judge(kind: Kind, text: &str, is_error: bool) -> Outcome {
    let (counts, is_red) = test_counts(text);
    let compile_failed = text.contains("error: could not compile") || text.contains("error[E");
    let exit_bad = text.starts_with("Exit code ") && !text.starts_with("Exit code 0");
    let red =
        matches!(kind, Kind::Test | Kind::Device) && (is_red || counts.is_some_and(|(_, f)| f > 0));
    Outcome {
        ok: !is_error && !exit_bad && !compile_failed && !red,
        pass: counts.map(|c| c.0),
        fail: counts.map(|c| c.1),
    }
}

/// Passed and failed of all test programs together, and whether one says FAILED whose numbers prove nothing. A line can stand
/// behind a name or a number that `grep` put there. cargo-nextest prints what a failed test said, and the test programs' own
/// sums in it, before a summary that has them all: of the sums above a summary only those count that stood there before that
/// run began.
fn test_counts(text: &str) -> (Option<(u32, u32)>, bool) {
    let add = |sum: &mut Option<(u32, u32)>, (passed, failed): (u32, u32)| {
        let (a, b) = sum.unwrap_or((0, 0));
        *sum = Some((passed.saturating_add(a), failed.saturating_add(b)));
    };
    let (mut sum, mut is_red) = (None, false);
    // Those that a summary may still take in.
    let mut programs = Programs::default();
    let settle = |sum: &mut _, programs: &mut Programs| {
        let programs = std::mem::take(programs);
        for t in programs.results() {
            add(sum, (number(t.passed), number(t.failed)));
        }
        programs.is_red()
    };
    for line in text.lines() {
        if begins_nextest(line) {
            is_red |= settle(&mut sum, &mut programs);
        } else if let Some(counts) = of_nextest(line) {
            add(&mut sum, counts);
            programs = Programs::default();
        } else if let Some(at) = line.find("test result: ").or(line.rfind("running ")) {
            programs.line(&line[at..]);
        }
    }
    is_red |= settle(&mut sum, &mut programs);
    (sum, is_red)
}

/// The line that cargo-nextest writes before its first test: `Starting 3 tests across 1 binary (2 tests skipped)`.
fn begins_nextest(line: &str) -> bool {
    let Some(at) = line.find("Starting ") else {
        return false;
    };
    let words: Vec<&str> = line[at..].split_whitespace().take(4).collect();
    matches!(words[..], ["Starting", n, "test" | "tests", "across"] if n.parse::<usize>().is_ok())
}

fn number(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The last line of cargo-nextest, which has a form of its own:
/// `Summary [   0.005s] 4/9 tests run: 2 passed (1 slow), 1 failed, 1 timed out, 0 skipped`. What it does not name is none.
/// One that ran out of time or could not be started has failed as well.
fn of_nextest(line: &str) -> Option<(u32, u32)> {
    let (_, rest) = line.split_once("Summary [")?;
    let (_, rest) = rest.split_once("] ")?;
    let (ran, rest) = rest.split_once(" run: ")?;
    if !ran.ends_with(" test") && !ran.ends_with(" tests") {
        return None;
    }
    // Between brackets it says more about the ones before: `2 passed (1 slow, 1 flaky)`.
    let mut depth = 0;
    let plain: String = rest
        .chars()
        .filter(|c| {
            depth += i32::from(*c == '(');
            let is_plain = depth == 0;
            depth -= i32::from(*c == ')');
            is_plain
        })
        .collect();
    let (mut passed, mut failed) = (0, 0);
    for part in plain.split(',') {
        let (n, what) = part.trim().split_once(' ')?;
        let n = number(n.parse().ok()?);
        match what.trim() {
            "passed" => passed = n,
            "failed" | "timed out" | "exec failed" => failed = n.saturating_add(failed),
            _ => {}
        }
    }
    Some((passed, failed))
}
