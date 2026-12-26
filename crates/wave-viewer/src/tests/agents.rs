use super::{lines, rules, started};
use crate::agents::{agents, earlier, outcome};
use crate::model::State;
use crate::say::{Arg, Key};
use serde_json::{Value, json};

#[test]
fn the_journal_names_the_agents_and_how_they_ended() {
    let journal = [
        lines(&[
            started("a1", "build PA"),
            started("a2", "check PA safety"),
            started("a3", "check PA tests"),
            started("a4", "build IN"),
            started("a5", "branch int/002-search"),
            started("../a6", "build XX"),
            json!({ "type": "result", "agentId": "a1", "result": { "done": true } }),
            json!({ "type": "failed", "agentId": "a2", "error": "limit" }),
            json!({ "type": "new-thing", "agentId": "a3" }),
            json!({ "type": "result", "agentId": "a9", "result": 1 }),
        ]),
        "not json\n{\"type\":\"result\",\"agentId\":\"a3\"".into(),
    ]
    .concat();
    let metas = [
        (
            "a1".to_string(),
            json!({ "description": "build PA", "model": "opus" }),
        ),
        (
            "a7".to_string(),
            json!({ "description": "fix PA", "workflowPhase": "Fix" }),
        ),
        ("a8".to_string(), json!({ "description": "something else" })),
    ];
    let list = agents(&rules().red, &journal, &metas);
    let seen: Vec<_> = list
        .iter()
        .map(|a| (&*a.id, &*a.role, &*a.lane, &*a.phase, a.state))
        .collect();
    assert_eq!(
        seen,
        [
            ("a1", "build", "PA", "build", State::Done),
            ("a2", "check", "PA", "build", State::Lost),
            ("a3", "check", "PA", "build", State::Running),
            ("a4", "integrate", "IN", "build", State::Running),
            ("a5", "branch", "IN", "build", State::Running),
            ("a7", "fix", "PA", "fix", State::Running),
        ]
    );
    assert_eq!(
        (list[0].model.as_str(), list[1].outcome.key),
        ("opus", Key::CutOff)
    );
}

#[test]
fn a_phase_nobody_knows_is_told_by_the_role() {
    let phase = |label: &str| {
        let j = lines(&[
            json!({ "type": "started", "agentId": "a1", "label": label, "phase": "Lunch" }),
        ]);
        agents(&rules().red, &j, &[]).remove(0).phase
    };
    for (label, want) in [
        ("scout PA", "scout"),
        ("second PA tests", "fix"),
        ("fix PA last", "fix"),
        ("scope IN", "integrate"),
        ("check IN safety", "integrate"),
        ("check IN post wiring", "post"),
    ] {
        assert_eq!(phase(label), want, "{label}");
    }
}

/// Its role is that of every fixer, so that colours, forms and machines need nothing new. `last_fixer` tells it apart.
#[test]
fn the_last_fixer_of_a_lane_is_a_fixer_beside_the_first() {
    let journal = lines(&[started("a1", "fix PA"), started("a2", "fix PA last")]);
    let list = agents(&rules().red, &journal, &[]);
    let seen: Vec<_> = list
        .iter()
        .map(|a| (&*a.label, &*a.role, &*a.lane, a.last_fixer))
        .collect();
    assert_eq!(
        seen,
        [
            ("fix PA", "fix", "PA", false),
            ("fix PA last", "fix", "PA", true)
        ]
    );
}

#[test]
fn an_answer_is_told_in_one_phrase() {
    let table = [
        (Value::Null, Key::NoAnswer, None),
        (json!({ "findings": [] }), Key::NoFindings, None),
        (json!({ "findings": [1, 2] }), Key::Findings, Some(2)),
        (
            json!({ "done": true, "verdicts": [1] }),
            Key::Verdicts,
            Some(1),
        ),
        (
            json!({ "done": false, "verdicts": [1, 1, 1] }),
            Key::VerdictsOpen,
            Some(3),
        ),
        (json!({ "done": true }), Key::Done, None),
        (json!({ "done": false }), Key::NotDone, None),
        (
            json!({ "commit": "0123abc", "files": [], "error": "" }),
            Key::Branch,
            None,
        ),
        (
            json!({ "commit": "", "files": [], "error": "unknown revision" }),
            Key::NoBranch,
            None,
        ),
        (json!({ "map": "…" }), Key::Map, None),
        (json!({ "lanes": [] }), Key::Table, None),
        (json!("{\"findings\":[]}"), Key::NoFindings, None),
        (json!("All good."), Key::Done, None),
        (json!(7), Key::Done, None),
    ];
    for (answer, key, n) in table {
        let s = outcome(&answer);
        assert_eq!(s.key, key, "{answer}");
        assert_eq!(s.args.get("n"), n.map(Arg::Num).as_ref(), "{answer}");
    }
}

#[test]
fn the_answers_a_run_began_with_are_agents_of_an_earlier_one() {
    let rules = rules();
    let red = &rules.red;
    let args = json!({
        "have": { "build PA": { "done": true }, "check PA all retry": { "findings": [1] }, "write a poem": {}, "scout FE": { "map": "" } },
        "lost": ["scout PA", "scout PA retry"],
    });
    // The scout of FE was started once more, so it is not an earlier one.
    let list = agents(
        red,
        &lines(&[started("a1", "fix PA"), started("a2", "scout FE")]),
        &[],
    );
    let old = earlier(red, &args, &list);
    let seen: Vec<_> = old
        .iter()
        .map(|a| (&*a.label, &*a.phase, a.state, a.start, a.earlier))
        .collect();
    assert_eq!(
        seen,
        [
            ("build PA", "build", State::Done, 0, true),
            ("check PA all retry", "check", State::Done, 0, true),
            ("scout PA", "scout", State::Lost, 0, true),
        ]
    );
    let said = crate::say::Say::new(Key::Findings).with("n", 1);
    assert_eq!(
        (old[1].outcome.key, old[1].outcome.args.get("what")),
        (Key::Earlier, Some(&Arg::Say(Box::new(said))))
    );
    let ids: std::collections::HashSet<&str> = old.iter().map(|a| &*a.id).collect();
    assert!(ids.len() == 3 && ids.iter().all(|id| crate::discover::valid_agent(id)));
    assert!(earlier(red, &json!({ "wave": "002-search" }), &list).is_empty());
}
