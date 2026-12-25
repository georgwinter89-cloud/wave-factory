//! Scripts an agent wrote itself. `python3 run.py` says nothing about what runs; the text it wrote into run.py a
//! moment before does, so the call shows as the build or test inside it.

use crate::bash::{Simple, drop_heredocs, heredocs, simple_commands};
use crate::classify::Call;
use crate::json::text;
use crate::model::Kind;
use crate::quotes::{segments, words};
use crate::rules::Rules;
use crate::say::{Key, Say};
use crate::shell::{Pick, pick};
use serde_json::Value;
use std::collections::HashMap;

/// File name → the most telling command inside; scripts that neither build nor test are not kept.
#[derive(Default)]
pub struct Scripts(HashMap<String, Call>);

impl Scripts {
    /// Remembers what this tool call writes: a Write, or a heredoc into a file.
    pub fn note(&mut self, rules: &Rules, tool: &str, input: &Value) {
        match tool {
            "Write" => self.keep(rules, text(input, "file_path"), text(input, "content")),
            "Bash" => {
                for (file, body) in heredocs(text(input, "command")) {
                    if let Some(f) = file {
                        self.keep(rules, &f, &body);
                    }
                }
            }
            _ => {}
        }
    }

    fn keep(&mut self, rules: &Rules, path: &str, body: &str) {
        match work_in(rules, body, false) {
            Some(c) => self.0.insert(name_of(path).to_string(), c),
            None => self.0.remove(name_of(path)),
        };
    }

    /// The call as the script's work when the command runs an own script and says nothing more telling itself.
    pub fn resolve(&self, rules: &Rules, cmd: &str, call: Call) -> Call {
        if !matches!(
            call.kind,
            Kind::Read | Kind::Other | Kind::Write | Kind::Wait
        ) {
            return call;
        }
        let known = simple_commands(cmd).iter().find_map(|sc| {
            Some((
                self.0.get(name_of(script_of(&sc.words)?))?.clone(),
                sc.background,
            ))
        });
        let Some((work, bg)) = known.or_else(|| Some((inline(rules, cmd)?, false))) else {
            return call;
        };
        let mut also = call.also;
        if call.target.starts_with("b:") {
            also.insert(0, (call.kind, call.target));
        }
        let say = Say::new(Key::OwnScript).with("work", work.say);
        Call {
            say,
            kind: work.kind,
            target: work.target,
            also,
            bg,
            script: true,
            ..call
        }
    }
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn is_interpreter(head: &str) -> bool {
    head.starts_with("python") || matches!(head, "sh" | "bash" | "zsh")
}

/// The script file a simple command runs: `python3 -I x.py`, `bash x.sh`, `./x.sh`.
fn script_of(w: &[String]) -> Option<&str> {
    let head = w.first()?;
    if is_interpreter(name_of(head)) {
        return w
            .iter()
            .skip(1)
            .map(String::as_str)
            .find(|x| !x.starts_with('-'));
    }
    Some(head)
}

/// A script fed straight into an interpreter (`python3 - <<EOF`).
fn inline(rules: &Rules, cmd: &str) -> Option<Call> {
    let interpreted = |sc: &Simple| sc.words.first().is_some_and(|h| is_interpreter(name_of(h)));
    if !simple_commands(cmd).iter().any(interpreted) {
        return None;
    }
    heredocs(cmd)
        .into_iter()
        .filter(|(f, _)| f.is_none())
        .find_map(|(_, b)| work_in(rules, &b, true))
}

/// Whether a line of Python starts another program.
fn starts_program(s: &str) -> bool {
    ["subprocess", "os.system", "popen", "run("]
        .iter()
        .any(|x| s.contains(x))
}

/// The most telling build or test in a script's text, shell or Python (`["cargo", "test"]`). Python fed `inline`
/// mostly edits files, so there the line itself must run the command.
fn work_in(rules: &Rules, body: &str, inline: bool) -> Option<Call> {
    let python = body
        .lines()
        .any(|l| l.trim_start().starts_with("import ") || l.starts_with("from "));
    if python && !starts_program(body) {
        return None; // it edits text that names commands, it runs none
    }
    let body = if python {
        body.to_string()
    } else {
        drop_heredocs(body)
    };
    let mut best: Option<Pick> = None;
    for l in body.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        if python && inline && !starts_program(l) {
            continue;
        }
        let plain: String = l
            .chars()
            .map(|c| if "\"'`,()[]".contains(c) { ' ' } else { c })
            .collect();
        for (seg, _) in segments(&plain) {
            if let Some(w) = work_words(&seg, l, python)
                && let Some(p) = pick(
                    rules,
                    &Simple {
                        words: w,
                        background: false,
                        writes_to: None,
                    },
                    false,
                )
                && best.as_ref().is_none_or(|b| p.prio > b.prio)
            {
                best = Some(p);
            }
        }
    }
    best.map(|p| p.call)
}

/// The words of a build or test in one piece of a script's line, starting with the program.
fn work_words(seg: &str, line: &str, python: bool) -> Option<Vec<String>> {
    const WORK: [&str; 6] = ["test", "nextest", "build", "check", "clippy", "rustc"];
    let mut w = words(seg);
    if matches!(
        w.first().map(String::as_str),
        Some("echo" | "printf" | "print" | "grep" | "pgrep")
    ) {
        return None;
    }
    let at = w
        .iter()
        .position(|x| matches!(name_of(x), "cargo" | "wave-factory"))?;
    w.drain(..at);
    w[0] = name_of(&w[0]).to_string();
    if w[0] == "cargo" && !w.get(1).is_some_and(|x| WORK.contains(&x.as_str())) {
        return None;
    }
    // A name the script fills in (`-p {crate}`, `-p $c`) is not known here.
    for x in w.iter_mut().filter(|x| x.contains(['$', '{'])) {
        *x = "…".into();
    }
    if let Some(i) = w
        .iter()
        .position(|x| x == "-p")
        .filter(|i| python && i + 1 < w.len())
    {
        let name = &w[i + 1];
        let named = [
            format!("-p {name}"),
            format!("\"{name}\""),
            format!("'{name}'"),
        ];
        if !named.iter().any(|n| line.contains(n)) {
            w[i + 1] = "…".into(); // a variable in an argument list
        }
    }
    Some(w)
}
