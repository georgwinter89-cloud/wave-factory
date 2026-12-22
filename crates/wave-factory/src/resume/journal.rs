//! What a run's journal says about each agent: started, answered, or neither.

use crate::transcripts::discover::valid_agent;
use crate::transcripts::json::{list, text};
use crate::transcripts::labels;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// An answer and the lines of the journal at which its agent began and ended.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub value: Value,
    pub began: usize,
    pub came: usize,
}

/// The agents of one label, all their starts together.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Work {
    /// Where the last start stands, and where the last end; 0 is before the journal, in an earlier run.
    pub started: usize,
    pub ended: usize,
    /// The newest answer. A start after it does not take it away.
    pub answer: Option<Answer>,
}

impl Work {
    /// Whether the last of them never answered.
    pub fn is_open(&self) -> bool {
        self.answer.as_ref().is_none_or(|a| a.came < self.started)
    }

    /// Whether it ended without an answer, rather than being cut off with the run.
    pub fn is_lost(&self) -> bool {
        self.is_open() && self.ended >= self.started
    }

    /// Where the last thing stands that others could have built on.
    pub fn last(&self) -> usize {
        self.answer
            .as_ref()
            .map_or(self.started.max(self.ended), |a| a.came)
    }
}

pub struct Works {
    pub by_label: BTreeMap<String, Work>,
    /// Lines nobody understands.
    pub skipped: usize,
}

/// Reads a journal; `args` are those of the run, which may hold the answers of a run before it.
pub fn read(journal: &str, args: Option<&Value>) -> Works {
    let mut by_label: BTreeMap<String, Work> = BTreeMap::new();
    if let Some(args) = args {
        for label in list(args, "lost").filter_map(Value::as_str) {
            by_label.insert(label.into(), Work::default());
        }
        for (label, value) in args
            .get("have")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            by_label.entry(label.clone()).or_default().answer = answer(value, 0, 0);
        }
    }
    by_label.retain(|label, _| labels::parse(label).is_some());
    let mut agents: HashMap<String, (String, usize)> = HashMap::new();
    let mut skipped = 0;
    for (line, at) in journal.lines().zip(1..) {
        let v: Value = serde_json::from_str(line).unwrap_or_default();
        let id = text(&v, "agentId");
        let known = match text(&v, "type") {
            "launched" => Some(()),
            "started" if valid_agent(id) => {
                let label = Some(text(&v, "label")).filter(|l| labels::parse(l).is_some());
                label.map(|label| {
                    by_label.entry(label.into()).or_default().started = at;
                    agents.insert(id.into(), (label.into(), at));
                })
            }
            kind @ ("result" | "failed") => agents.get(id).map(|(label, began)| {
                let work = by_label.entry(label.clone()).or_default();
                work.ended = at;
                let value = v.get("result").filter(|_| kind == "result");
                if let Some(new) = value.and_then(|v| answer(v, *began, at)) {
                    work.answer = Some(new);
                }
            }),
            _ => None,
        };
        skipped += usize::from(known.is_none());
    }
    Works { by_label, skipped }
}

/// Every agent of a wave answers with an object; anything else is no answer.
fn answer(value: &Value, began: usize, came: usize) -> Option<Answer> {
    value.is_object().then(|| Answer {
        value: value.clone(),
        began,
        came,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_nobody_understands_is_skipped_and_counted() {
        let lines = [
            json!({ "type": "launched" }).to_string(),
            json!({ "type": "started", "agentId": "a1", "label": "build PA" }).to_string(),
            json!({ "type": "started", "agentId": "a2", "label": "check PA all" }).to_string(),
            json!({ "type": "result", "agentId": "a1", "result": { "done": true } }).to_string(),
            // From here on nothing counts.
            json!({ "type": "started", "agentId": "../a3", "label": "build FE" }).to_string(),
            json!({ "type": "started", "agentId": "a4", "label": "write a poem" }).to_string(),
            json!({ "type": "result", "agentId": "a9", "result": {} }).to_string(),
            json!({ "type": "paused", "agentId": "a1" }).to_string(),
            "{\"type\":\"result\",\"agentId\":\"a2\",\"res".into(),
        ];
        let works = read(&lines.join("\n"), None);
        assert_eq!(works.skipped, 5);
        let labels: Vec<&str> = works.by_label.keys().map(String::as_str).collect();
        assert_eq!(labels, ["build PA", "check PA all"]);
        let built = works.by_label["build PA"].answer.as_ref().unwrap();
        assert_eq!((built.began, built.came), (2, 4));
        assert!(
            works.by_label["check PA all"].is_open() && !works.by_label["check PA all"].is_lost()
        );
    }

    #[test]
    fn no_object_is_no_answer() {
        for answer in [Value::Null, json!("done"), json!([])] {
            let start = json!({ "type": "started", "agentId": "a1", "label": "build PA" });
            let end = json!({ "type": "result", "agentId": "a1", "result": answer });
            let work = &read(&format!("{start}\n{end}\n"), None).by_label["build PA"];
            assert!(work.answer.is_none() && work.is_lost(), "{answer}");
        }
    }

    #[test]
    fn the_run_before_it_counts_too() {
        let args = json!({ "have": { "build PA": { "n": 1 }, "check PA all": { "n": 2 } }, "lost": ["scout PA"] });
        let start = json!({ "type": "started", "agentId": "a1", "label": "build PA" });
        let end = json!({ "type": "result", "agentId": "a1", "result": { "n": 3 } });
        let works = read(&format!("{start}\n{end}\n"), Some(&args));
        let answer = |label: &str| {
            works.by_label[label]
                .answer
                .clone()
                .map(|a| (a.value, a.came))
        };
        assert_eq!(
            answer("build PA"),
            Some((json!({ "n": 3 }), 2)),
            "the newer one"
        );
        assert_eq!(answer("check PA all"), Some((json!({ "n": 2 }), 0)));
        assert_eq!(answer("scout PA"), None);
    }
}
