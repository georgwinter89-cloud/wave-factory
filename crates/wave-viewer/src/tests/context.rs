//! How full an agent's context is, and when Claude Code summed it up.

use super::{Agent, Disk, RUN, T0, agent, args, iso, rules, told};
use crate::context::median;
use crate::runs::snapshot;
use crate::source::Files;
use crate::transcript::Parser;
use serde_json::{Value, json};

/// One line of an answer, as Claude Code writes it.
pub fn answer(t: i64, id: &str, read: u64, output: u64) -> Value {
    json!({ "type": "assistant", "timestamp": iso(t), "message": { "id": id, "role": "assistant", "content": [],
            "usage": { "input_tokens": 10, "cache_read_input_tokens": read, "cache_creation_input_tokens": 200,
                       "output_tokens": output } } })
}

pub fn summed_up(t: i64, tokens: u64) -> Value {
    json!({ "type": "system", "subtype": "compact_boundary", "timestamp": iso(t), "content": "Conversation compacted",
            "compactMetadata": { "trigger": "auto", "preTokens": tokens } })
}

fn feed(desk: bool, all: &[Value]) -> Parser {
    let mut p = Parser::new("a1", desk, rules());
    for l in all {
        p.feed(&l.to_string(), &mut Vec::new());
    }
    p
}

#[test]
fn the_context_is_what_the_latest_answer_saw_and_wrote() {
    let p = feed(
        false,
        &[
            told(0, "none", "ITEM PA: x"),
            answer(1, "m1", 1000, 5),
            answer(2, "m1", 1000, 40),
            answer(3, "m2", 5000, 7),
        ],
    );
    assert_eq!(p.context.now(), Some(5217));
    assert_eq!(
        p.context.curve(),
        [(T0 + 2000, 1250), (T0 + 3000, 5217)],
        "one point for each answer, from its last line"
    );
    assert_eq!(
        p.tokens,
        250 + 217,
        "what the cache holds is not counted again"
    );
}

#[test]
fn a_summing_up_is_noted_with_what_it_held() {
    let all = [
        answer(1, "m1", 150_000, 5),
        summed_up(2, 155_000),
        answer(3, "m2", 9000, 5),
    ];
    let p = feed(false, &all);
    assert_eq!(p.context.compacted(), [T0 + 2000]);
    assert_eq!(p.context.full(), [155_000]);
    assert_eq!(p.context.now(), Some(9215));
    assert_eq!(p.skipped, 0);
    let desk = feed(true, &all);
    assert_eq!(
        (desk.context.now(), desk.context.compacted().len()),
        (None, 0)
    );
}

#[test]
fn an_odd_record_is_no_summing_up() {
    let p = feed(
        false,
        &[
            json!({ "type": "system", "subtype": "compact_boundary" }),
            json!({ "type": "user", "timestamp": iso(1), "message": { "content": "\"compact_boundary\"" } }),
            json!({ "type": "system", "subtype": "other", "timestamp": iso(1), "text": "compact_boundary" }),
            answer(2, "m1", 0, 0),
        ],
    );
    assert_eq!(p.context.compacted().len(), 0);
    // Without its size the time still counts.
    let p = feed(
        false,
        &[
            json!({ "type": "system", "subtype": "compact_boundary", "timestamp": iso(1), "compactMetadata": 7 }),
        ],
    );
    assert_eq!(
        (p.context.compacted().len(), p.context.full().len()),
        (1, 0)
    );
}

#[test]
fn a_long_curve_keeps_its_ends_and_every_summing_up() {
    let mut all: Vec<Value> = (0..3000)
        .map(|n| answer(n, &format!("m{n}"), n as u64, 1))
        .collect();
    all.insert(1701, summed_up(1700, 9));
    let curve = feed(false, &all).context.curve();
    assert!(curve.len() <= 200 && curve.len() > 150, "{}", curve.len());
    let has = |s: i64| curve.iter().any(|(t, _)| *t == T0 + s * 1000);
    assert!(has(0) && has(2999) && has(1700) && has(1701));
    assert!(curve.is_sorted());
}

#[test]
fn the_middle_of_several_sizes() {
    assert_eq!(median(vec![]), None);
    assert_eq!(median(vec![7]), Some(7));
    assert_eq!(median(vec![9, 1, 5]), Some(5));
    assert_eq!(median(vec![1, 9, 5, 7]), Some(6));
}

#[test]
fn a_run_tells_where_its_agents_were_summed_up() {
    let d = Disk::configured();
    let work = |n, label: &str, sizes: &[u64]| {
        let mut a: Agent = agent(n, label, "Build", 0, 60);
        a.lines.extend(sizes.iter().map(|s| summed_up(50, *s)));
        a
    };
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    d.run(
        &d.root(),
        RUN,
        &[
            work(1, "build PA", &[100, 300]),
            work(2, "check PA all", &[900]),
        ],
    );
    d.finished(&d.root(), RUN, 5);
    let ctx = d.ctx();
    let rd = ctx.runs().remove(0);
    let src = Files { ctx: &ctx, rd: &rd };
    let s = snapshot(&ctx.rules, &src, 0, T0 + 3_600_000);
    assert_eq!(s.run.context_full, Some(300));
    let page = serde_json::to_value(&s.agents[0]).unwrap();
    assert_eq!(page["context"], 15);
    assert_eq!(page["context_at"], json!([[T0 + 1000, 15]]));
    assert_eq!(page["compacted"].as_array().unwrap().len(), 2);
}
