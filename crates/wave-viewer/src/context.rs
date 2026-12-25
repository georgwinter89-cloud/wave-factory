//! How full an agent's context is. That is another number than the tokens of a wave: the latest answer names everything
//! the model saw for it, also what it had read before.

use crate::json::{number, text};
use crate::lines::parse_time;
use serde_json::Value;

/// The most points an agent's curve has on the page.
const POINTS: usize = 200;
/// The most times of a summing up that are kept: the lines come from a file, and nobody promises what is in it.
const TIMES: usize = 200;

/// An agent's context over the time.
#[derive(Default)]
pub struct Context {
    /// Every answer's time and tokens.
    at: Vec<(i64, u64)>,
    /// The answer of the last point.
    answer: Option<String>,
    /// When Claude Code summed the context up.
    compacted: Vec<i64>,
    /// How many tokens it held each time.
    full: Vec<u64>,
}

impl Context {
    /// What one line of an answer says. An answer comes as several lines, and the last one counts.
    pub fn note(&mut self, t: i64, answer: Option<&str>, tokens: u64) {
        // An answer that Claude Code wrote itself, such as an error, names no tokens.
        if tokens == 0 {
            return;
        }
        let same = answer.is_some() && self.answer.as_deref() == answer;
        match self.at.last_mut().filter(|_| same) {
            Some(last) => *last = (t, tokens),
            None => self.at.push((t, tokens)),
        }
        self.answer = answer.map(String::from);
    }

    /// Reads the record of a summing up. Any other line is passed over.
    pub fn sum_up(&mut self, raw: &str) {
        if !raw.contains("\"compact_boundary\"") {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(raw) else {
            return;
        };
        let is_one = text(&v, "type") == "system" && text(&v, "subtype") == "compact_boundary";
        let Some(t) =
            parse_time(text(&v, "timestamp")).filter(|_| is_one && self.compacted.len() < TIMES)
        else {
            return;
        };
        self.compacted.push(t);
        let held = v
            .get("compactMetadata")
            .and_then(|m| number(m, "preTokens"));
        let held = held.and_then(|n| u64::try_from(n).ok());
        self.full.extend(held.filter(|n| *n > 0));
    }

    /// The tokens of the latest answer.
    pub fn now(&self) -> Option<u64> {
        self.at.last().map(|(_, tokens)| *tokens)
    }

    pub fn compacted(&self) -> &[i64] {
        &self.compacted
    }

    pub fn full(&self) -> &[u64] {
        &self.full
    }

    /// The curve with at most [`POINTS`] points: the first and the last, those around each summing up, and of the others
    /// every so many.
    pub fn curve(&self) -> Vec<(i64, u64)> {
        let n = self.at.len();
        if n <= POINTS {
            return self.at.clone();
        }
        let mut keep = vec![false; n];
        keep[0] = true;
        keep[n - 1] = true;
        for t in self.compacted.iter().take(POINTS / 4) {
            let after = self.at.partition_point(|(at, _)| at <= t);
            keep[after.min(n - 1)] = true;
            keep[after.saturating_sub(1)] = true;
        }
        let room = POINTS - keep.iter().filter(|k| **k).count();
        let step = n.div_ceil(room.max(1));
        keep.iter_mut().step_by(step).for_each(|k| *k = true);
        self.at
            .iter()
            .zip(keep)
            .filter_map(|(at, keep)| keep.then_some(*at))
            .collect()
    }
}

/// The number in the middle, of an even count the mean of the two there.
pub fn median(mut all: Vec<u64>) -> Option<u64> {
    all.sort_unstable();
    let high = *all.get(all.len() / 2)?;
    let low = if all.len().is_multiple_of(2) {
        all[all.len() / 2 - 1]
    } else {
        high
    };
    Some(low.midpoint(high))
}
