//! What the lanes and the desk of the invented wave write to each other.

use super::actor::at;
use super::pictures;
use serde_json::{Value, json};

/// A message with its time in minutes of the demo's day.
pub struct Sent {
    minutes: f64,
    line: Value,
}

/// The messages in their order. `pa`, `cl` and `ht` are the minutes at which the lanes' builders ended.
pub fn talk(pa: f64, cl: f64, ht: f64) -> Vec<Sent> {
    let sent = |minutes, kind: &str, from: &str, to: &str, re: Option<u64>, text: &str| Sent {
        minutes,
        line: json!({ "kind": kind, "from": from, "to": to, "re": re, "text": text }),
    };
    let mut leave = sent(
        ht - 2.1,
        "allow",
        "desk",
        "HT",
        Some(7),
        "No other lane has touched it, and the page about lists shows it.",
    );
    leave.line["files"] = json!([pictures::FILE]);
    vec![
        sent(
            cl - 8.4,
            "ask",
            "build CL",
            "PA",
            None,
            "Does `parse` keep anything from one call to the next? With `--watch` one process calls it again and again.",
        ),
        sent(
            cl - 7.1,
            "answer",
            "build PA",
            "CL",
            Some(1),
            "No. Every call begins with an empty tree.",
        ),
        sent(
            pa - 6.5,
            "tell",
            "build PA",
            "all",
            None,
            "`ListItem` has a new field `children`. Whoever makes an item calls `ListItem::new`, which leaves it empty.",
        ),
        sent(
            cl - 4.6,
            "ask",
            "build CL",
            "desk",
            None,
            "Shall `--watch` build again when only a picture has changed? The specification speaks of files.",
        ),
        sent(
            cl - 3.8,
            "answer",
            "desk",
            "CL",
            Some(4),
            "Nobody has decided it, so look at `.md` files alone. I put it into `factory/OPEN.md` for the owner.",
        ),
        sent(
            pa + 5.9,
            "tell",
            "fix PA",
            "HT",
            None,
            "An empty item stays open now:\n`children` can hold a list although `text` is empty.",
        ),
        // It waits for a while, so that the replay shows a question that nobody has answered.
        sent(
            ht - 5.3,
            "ask",
            "build HT",
            "desk",
            None,
            "`docs/list.svg` still shows a flat list, and it belongs to no lane. May I draw it anew?",
        ),
        leave,
        sent(
            ht - 1.4,
            "tell",
            "build HT",
            "IN",
            None,
            "The program needs the feature `nested` of inkwell-html, or the lists stay flat. `crates/inkwell/Cargo.toml` is CL's.",
        ),
    ]
}

/// The record as `wave-factory talk` would have written it.
pub fn lines(all: &[Sent]) -> String {
    let line = |(i, m): (usize, &Sent)| {
        let mut line = m.line.clone();
        line["n"] = json!(i + 1);
        line["at"] = json!(at(m.minutes));
        format!("{line}\n")
    };
    all.iter().enumerate().map(line).collect()
}
