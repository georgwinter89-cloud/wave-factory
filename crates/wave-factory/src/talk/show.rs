//! `talk show`, and how a message is written for whoever reads it.

use super::record::{ALL, DESK, Exchange, Kind, Message, Record};
use crate::clock;
use crate::fail::Res;
use crate::out;

/// `lane PA`, `the desk` or `all`.
pub fn named(id: &str) -> String {
    match id {
        DESK => "the desk".into(),
        ALL => ALL.into(),
        id => format!("lane {id}"),
    }
}

/// A sender as the record names it: an agent's label, or the desk.
fn sender(from: &str) -> &str {
    if from == DESK { "the desk" } else { from }
}

/// What it is and from whom, then the text, set in.
pub fn written(m: &Message, is_open: bool) -> String {
    let from = sender(&m.from);
    let to = named(&m.to);
    let what = match m.re {
        Some(question) => format!("answer to question {question}, from {from} to {to}"),
        None if m.kind == Kind::Ask => format!("question from {from} to {to}"),
        None => format!("information from {from} to {to}"),
    };
    let open = if is_open { ", no answer yet" } else { "" };
    let at = clock::local_time(m.at / 1000);
    let text = m.text.replace('\n', "\n    ");
    format!("{}  {what}, {at}{open}\n    {text}", m.n)
}

/// The command by which an agent answers question `n`. The desk's one names the wave, too.
pub fn answering(n: u64) -> String {
    format!(
        "The command that answers it, with your variables before it as before every one: \
         `wave-factory talk answer {n} '<text>'`"
    )
}

/// Whether it was sent to the lane or by it, or answers a question that was.
fn concerns(record: &Record, m: &Message, lane: &str) -> bool {
    let touches = |m: &Message| m.to == lane || m.is_to_all() || m.sender() == lane;
    let question = m.re.and_then(|n| record.question(n));
    touches(m) || question.is_some_and(touches)
}

pub fn show(exchange: &Exchange, wave: &str, only_open: bool, to: Option<&str>) -> Res<u8> {
    let record = exchange.read()?;
    for line in &record.broken {
        out::note(format!(
            "line {line} of {} cannot be read and is left out",
            exchange.path().display()
        ));
    }
    let wanted = record.messages.iter().filter(|m| {
        (!only_open || record.is_open(m)) && to.is_none_or(|lane| concerns(&record, m, lane))
    });
    let written: Vec<String> = wanted.map(|m| written(m, record.is_open(m))).collect();
    if !written.is_empty() {
        out::plain(written.join("\n"));
        return Ok(0);
    }
    let what = if only_open {
        "question without an answer"
    } else {
        "message"
    };
    let whose = to.map_or(String::new(), |to| format!(" that concerns {}", named(to)));
    out::say(format!("the wave {wave} has no {what}{whose}"));
    Ok(0)
}
