use crate::demo::{ctx, wave};
use crate::model::State;
use std::collections::HashSet;

#[test]
fn the_demo_is_a_whole_full_wave() {
    let ctx = ctx();
    let s = wave(ctx.computer.clone()).snapshot(&ctx.rules);
    assert_eq!(
        (s.run.size.as_str(), s.run.lanes.len(), s.skipped),
        ("full", 3, 0)
    );
    assert_eq!(s.run.lanes[1].after, "PA", "one lane starts after another");
    assert!(
        s.agents
            .iter()
            .all(|a| a.state == State::Done && a.start > 0 && a.end > a.start)
    );
    let roles: HashSet<_> = s.agents.iter().map(|a| a.role.as_str()).collect();
    assert_eq!(roles.len(), 8, "every role takes part");
    let lit: HashSet<_> = s.events.iter().map(|e| e.target.as_str()).collect();
    for part in [
        "m:compiler",
        "m:tests",
        "m:precheck",
        "m:dev-pi",
        "m:web",
        "m:files",
        "m:git",
        "g:A",
        "g:B",
        "r:main",
        "r:yes",
        "r:dry",
        "r:publish",
        "owner",
        "script",
        "b:open",
        "rail:PA",
        "join:HT>IN",
    ] {
        assert!(lit.contains(part), "nothing ever reaches {part}");
    }
    assert!(
        s.events.iter().any(|e| e.fail.is_some_and(|n| n > 0)),
        "a red test"
    );
    assert_eq!(ctx.project.devices.len(), 1);
}

#[test]
fn the_demo_is_the_same_every_time() {
    let shot = || {
        let ctx = ctx();
        serde_json::to_string(&wave(ctx.computer.clone()).snapshot(&ctx.rules)).unwrap()
    };
    assert_eq!(shot(), shot());
}
