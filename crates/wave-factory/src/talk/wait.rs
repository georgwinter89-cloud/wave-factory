//! Waiting for an answer, and the desk's wait for whatever is for it.

use super::record::{DESK, Exchange, Kind, Message, Record};
use super::{Sender, show};
use crate::clock;
use crate::fail::{Res, broken, refused};
use crate::out;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// How often the record is looked at: too short for anybody to notice, and no work while nothing has changed.
const TICK: Duration = Duration::from_millis(200);

/// A command of an agent may last ten minutes.
pub const MOST_MINUTES: f64 = 9.0;
/// The desk waits for hours, but no wave does so for an answer.
const MOST_AFTER: f64 = 24.0 * 60.0;

/// The time that this option of `ask` or `await` names.
pub fn for_an_answer(option: &str, minutes: f64) -> Res<Duration> {
    if minutes > 0.0 && minutes <= MOST_MINUTES {
        return Ok(Duration::from_secs_f64(minutes * 60.0));
    }
    Err(broken(format!(
        "{option} {minutes}: want more than 0 and at most {MOST_MINUTES} minutes, because an agent's command may last ten"
    )))
}

/// The record as it is now, read again only when it has grown.
struct Watch<'a> {
    exchange: &'a Exchange,
    size: u64,
    record: Record,
}

impl<'a> Watch<'a> {
    fn new(exchange: &'a Exchange) -> Watch<'a> {
        Watch {
            exchange,
            size: 0,
            record: Record::default(),
        }
    }

    fn now(&mut self) -> Res<&Record> {
        let size = self.exchange.size()?;
        if size != self.size {
            self.record = self.exchange.read()?;
            self.size = size;
        }
        Ok(&self.record)
    }
}

/// `talk await`: waits for the answer to a question that an agent of the lane has asked before.
pub fn for_an_earlier(exchange: &Exchange, by: &Sender, n: u64, patience: Duration) -> Res<u8> {
    let record = exchange.read()?;
    let asker = record.asked(n)?.sender();
    if asker != by.lane {
        return Err(refused(format!(
            "question {n} is from {}: whoever asked waits for the answer, and you are {}",
            show::named(&asker),
            show::named(&by.lane)
        )));
    }
    for_answer(exchange, by, n, patience)
}

/// Waits until question `n`, which the lane of `by` has asked, has an answer, and prints it. An agent waits no longer while
/// its lane is asked something: the hook could bring that question only after this command, and two lanes that ask each
/// other would both wait for all of their time.
pub fn for_answer(exchange: &Exchange, by: &Sender, n: u64, patience: Duration) -> Res<u8> {
    let start = Instant::now();
    let mut watch = Watch::new(exchange);
    loop {
        // Before the look, so that what comes in the last moment is still seen.
        let is_over = start.elapsed() >= patience;
        let record = watch.now()?;
        let answers: Vec<&Message> = record.answers(n).collect();
        if !answers.is_empty() {
            for m in &answers {
                out::plain(show::written(m, false));
            }
            // The hook would else bring it once more, right behind this command.
            exchange.mark(&by.label, answers.iter().map(|m| m.n))?;
            return Ok(0);
        }
        let asked = asked_itself(record, &by.lane);
        if !asked.is_empty() {
            for m in &asked {
                out::plain(show::written(m, true));
                out::plain(format!("    {}", show::answering(m.n)));
            }
            exchange.mark(&by.label, asked.iter().map(|m| m.n))?;
            return Err(refused(format!(
                "this waited no longer for the answer to question {n}, because {} is asked something itself: answer \
                 that, then `wave-factory talk await {n}` goes on waiting",
                show::named(&by.lane)
            )));
        }
        if is_over {
            return Err(refused(format!(
                "no answer yet to question {n}: go on the most careful way, and write into the report what you assumed"
            )));
        }
        std::thread::sleep(TICK);
    }
}

/// The open questions to an agent's lane. None for the desk, whose own `talk wait` brings them.
fn asked_itself<'r>(record: &'r Record, lane: &str) -> Vec<&'r Message> {
    let is_due = |m: &&Message| lane != DESK && m.is_for(lane) && record.is_open(m);
    record.messages.iter().filter(is_due).collect()
}

/// `talk wait`: ends as soon as something is for the desk, which wakes it.
pub fn for_the_desk(exchange: &Exchange, wave: &str, after: f64) -> Res<u8> {
    if !(0.0..=MOST_AFTER).contains(&after) {
        return Err(broken(format!(
            "--after {after}: want minutes from 0 to {MOST_AFTER}"
        )));
    }
    let after = (after * 60_000.0) as u64;
    let mut watch = Watch::new(exchange);
    loop {
        let record = watch.now()?;
        let now = clock::now_ms();
        let is_due = |m: &&Message| is_for_the_desk(record, m, now, after);
        if record.messages.iter().any(|m| is_due(&m)) {
            let seen: BTreeSet<u64> = exchange.marked(DESK, 0)?;
            let due = record.messages.iter().filter(is_due);
            let due: Vec<&Message> = due.filter(|m| !seen.contains(&m.n)).collect();
            if !due.is_empty() {
                for m in &due {
                    print(record, m, wave);
                }
                exchange.mark(DESK, due.iter().map(|m| m.n))?;
                return Ok(0);
            }
        }
        std::thread::sleep(TICK);
    }
}

/// At once what was sent to the desk; what one lane asks another when it has waited too long.
fn is_for_the_desk(record: &Record, m: &Message, now: u64, after: u64) -> bool {
    match m.kind {
        Kind::Ask => {
            let is_late = || now.saturating_sub(m.at) >= after;
            record.is_open(m) && (m.is_for(DESK) || is_late())
        }
        Kind::Answer | Kind::Tell => m.is_for(DESK),
    }
}

fn print(record: &Record, m: &Message, wave: &str) {
    out::plain(show::written(m, record.is_open(m)));
    if m.kind == Kind::Ask {
        out::plain(format!(
            "    answer it: wave-factory talk answer {} --wave {wave} '<text>'",
            m.n
        ));
    }
}
