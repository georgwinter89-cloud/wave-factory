//! `talk show`, and how a message is written for whoever reads it.

use super::allow::listed;
use super::record::{ALL, DESK, Exchange, Kind, Message, Record};
use super::text::set_off;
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

/// What it is and from whom, then the text, set off as an agent gets it from the hook.
pub fn written(m: &Message, is_open: bool) -> String {
    let from = sender(&m.from);
    let to = named(&m.to);
    let what = match m.re {
        Some(question) => format!("answer to question {question}, from {from} to {to}"),
        None => match m.kind {
            Kind::Ask => format!("question from {from} to {to}"),
            Kind::Allow => format!("leave from {from} to {to}"),
            Kind::Answer | Kind::Tell => format!("information from {from} to {to}"),
        },
    };
    let leave = if m.kind == Kind::Allow {
        format!("\n    {to} may edit {}", what_it_allows(m))
    } else {
        String::new()
    };
    let open = if is_open { ", no answer yet" } else { "" };
    let at = clock::local_time(m.at / 1000);
    let text = set_off(&m.text);
    format!("{}  {what}, {at}{open}{leave}{text}", m.n)
}

/// The end of the sentence that tells a leave.
pub fn what_it_allows(m: &Message) -> String {
    format!(
        "{} until the wave is over, with small local edits that its report names",
        listed(&m.files)
    )
}

/// Says which lines are left out, beside what the command prints.
pub fn name_broken(exchange: &Exchange, record: &Record) {
    for line in &record.broken {
        out::note(format!(
            "line {line} of {} cannot be read and is left out",
            exchange.path().display()
        ));
    }
}

/// Whether it was sent to the lane or by it, or answers a question that was.
fn concerns(record: &Record, m: &Message, lane: &str) -> bool {
    let touches = |m: &Message| m.to == lane || m.is_to_all() || m.sender() == lane;
    let question = m.re.and_then(|n| record.question(n));
    touches(m) || question.is_some_and(touches)
}

pub fn show(exchange: &Exchange, wave: &str, only_open: bool, to: Option<&str>) -> Res<u8> {
    let record = exchange.read()?;
    name_broken(exchange, &record);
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
