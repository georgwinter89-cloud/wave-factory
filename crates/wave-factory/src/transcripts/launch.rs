//! The desk's calls that started workflows: when, and with which arguments. The desk's transcript is large, so it is
//! read once and then only where it grew.

use super::json::text;
use super::lines::{is_message_line, parse_time, result_text};
use super::script;
use super::tail::Tail;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub t: i64,
    pub args: Option<Value>,
    /// The script's own file, when the desk named one.
    pub script: Option<PathBuf>,
}

/// What a run was started with. Its record holds the script as it ran, so that comes first.
pub fn args_of(record: Option<&Value>, launch: Option<&Launch>) -> Option<Value> {
    let recorded = |r: &Value| script::args_in(text(r, "script")).or(r.get("args").cloned());
    record
        .and_then(recorded)
        .filter(Value::is_object)
        .or_else(|| launch?.args.clone().filter(Value::is_object))
}

#[derive(Default)]
pub struct Launches(HashMap<PathBuf, Index>);

impl Launches {
    pub fn find(&mut self, session: &Path, run: &str) -> Option<Launch> {
        let index = self
            .0
            .entry(session.to_path_buf())
            .or_insert_with(|| Index::new(Tail::new(session.to_path_buf())));
        index.catch_up();
        index.runs.get(run).cloned()
    }
}

struct Index {
    tail: Tail,
    /// Calls without their answer yet: the answer names the run.
    open: HashMap<String, Launch>,
    runs: HashMap<String, Launch>,
}

impl Index {
    fn new(tail: Tail) -> Self {
        Index {
            tail,
            open: HashMap::new(),
            runs: HashMap::new(),
        }
    }

    fn catch_up(&mut self) {
        loop {
            let from = self.tail.offset();
            for l in self.tail.lines() {
                if is_message_line(&l)
                    && (l.contains("\"Workflow\"") || l.contains("wf_"))
                    && let Ok(v) = serde_json::from_str::<Value>(&l)
                {
                    self.note(&v, parse_time(text(&v, "timestamp")).unwrap_or(0));
                }
            }
            if self.tail.offset() == from {
                return;
            }
        }
    }

    fn note(&mut self, v: &Value, t: i64) {
        let blocks = v
            .pointer("/message/content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten();
        for b in blocks {
            if text(b, "type") == "tool_use" && text(b, "name") == "Workflow" {
                let input = b.get("input").unwrap_or(&Value::Null);
                self.open.insert(
                    text(b, "id").to_string(),
                    Launch {
                        t,
                        args: self.args_of(input),
                        script: script_of(input),
                    },
                );
            } else if text(b, "type") == "tool_result"
                && let Some(launch) = self.open.remove(text(b, "tool_use_id"))
                && let Some(run) = run_id(v, b)
            {
                self.runs.insert(run, launch);
            }
        }
    }

    /// The arguments, an object or a JSON text; a resumed run without any keeps those it had, and a script may bring
    /// its own.
    fn args_of(&self, input: &Value) -> Option<Value> {
        match input.get("args") {
            Some(Value::String(s)) => serde_json::from_str(s).ok(),
            Some(Value::Null) | None => {
                if let Some(from) = input.get("resumeFromRunId").and_then(Value::as_str) {
                    return self.runs.get(from)?.args.clone();
                }
                // `resume` names the file after the run it goes on from. Written again since, it has the same answers.
                script::args_in(&std::fs::read_to_string(script_of(input)?).ok()?)
            }
            Some(v) => Some(v.clone()),
        }
    }
}

fn script_of(input: &Value) -> Option<PathBuf> {
    input
        .get("scriptPath")
        .and_then(Value::as_str)
        .map(PathBuf::from)
}

fn run_id(line: &Value, result: &Value) -> Option<String> {
    if let Some(id) = line.pointer("/toolUseResult/runId").and_then(Value::as_str) {
        return Some(id.to_string());
    }
    let said = result_text(result.get("content"));
    let at = said.find("Run ID: ")? + "Run ID: ".len();
    Some(
        said[at..]
            .chars()
            .take_while(|c| !c.is_whitespace())
            .collect(),
    )
}
