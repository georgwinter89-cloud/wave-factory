//! `talk ask`, `answer` and `tell`.

use super::record::{ALL, DESK, Draft, Exchange, Kind};
use super::{Sender, show, wait};
use crate::fail::{Res, broken, refused};
use crate::out;
use std::time::Duration;

fn not_to_itself(from: &Sender, to: &str) -> Res<()> {
    if from.lane != to {
        return Ok(());
    }
    let who = show::named(to);
    Err(broken(format!(
        "--to {to}: you are {who} yourself, and nobody else would get it"
    )))
}

/// Prints the question's number, and with `patience` the answer.
pub fn ask(
    exchange: &Exchange,
    from: &Sender,
    to: &str,
    text: &str,
    patience: Option<Duration>,
) -> Res<u8> {
    not_to_itself(from, to)?;
    let n = exchange.append(&Draft {
        kind: Kind::Ask,
        from: &from.label,
        to,
        re: None,
        text,
    })?;
    out::say(format!("question {n} to {}", show::named(to)));
    match patience {
        Some(patience) => wait::for_answer(exchange, &from.label, n, patience),
        None => Ok(0),
    }
}

pub fn answer(exchange: &Exchange, from: &Sender, number: u64, text: &str) -> Res<u8> {
    let record = exchange.read()?;
    let Some(question) = record.question(number) else {
        let is_there = record.messages.iter().any(|m| m.n == number);
        let why = if is_there {
            "is no question"
        } else {
            "is not there"
        };
        return Err(broken(format!(
            "message {number} {why}: `wave-factory talk show --open` has the questions without an answer"
        )));
    };
    if from.lane != DESK && from.lane != question.to {
        return Err(refused(format!(
            "question {number} is for {}: only it or the desk answers",
            show::named(&question.to)
        )));
    }
    let to = question.sender();
    let n = exchange.append(&Draft {
        kind: Kind::Answer,
        from: &from.label,
        to: &to,
        re: Some(number),
        text,
    })?;
    out::say(format!(
        "message {n}: the answer to question {number}, to {}",
        show::named(&to)
    ));
    Ok(0)
}

pub fn tell(exchange: &Exchange, from: &Sender, to: &str, text: &str) -> Res<u8> {
    not_to_itself(from, to)?;
    let n = exchange.append(&Draft {
        kind: Kind::Tell,
        from: &from.label,
        to,
        re: None,
        text,
    })?;
    let whom = if to == ALL {
        "all".into()
    } else {
        show::named(to)
    };
    out::say(format!("message {n} to {whom}"));
    Ok(0)
}
