//! Runs of one agent that go on side by side.

use super::{bash, record, result, script, told, told_by};
use serde_json::Value;

const FAULTS: &str = "setsid nohup bash /tmp/faults.sh > f.log 2>&1 & echo $!";
const TESTS: &str = "setsid nohup cargo test > t.log 2>&1 & echo $!";

/// A script that plants faults and a run that counts, both in the background: whose the later record is, the waits tell.
#[test]
fn a_wait_ends_the_run_that_it_names() {
    let planted = |waits: &[(i64, i64, &str)]| {
        let mut lines: Vec<Value> = vec![
            told(0, "none", "ITEM PA: Lists"),
            script(1),
            result(2, "c1", "ok", false),
            bash(10, "r1", TESTS),
            result(11, "r1", "4711", false),
            bash(20, "r2", FAULTS),
            result(21, "r2", "4712", false),
        ];
        for (n, (from, to, pid)) in waits.iter().enumerate() {
            let id = format!("w{n}");
            lines.push(bash(*from, &id, &format!("tail --pid={pid} -f /dev/null")));
            lines.push(result(*to, &id, "", false));
        }
        let red = record(60, "build PA", &[("keeps", "failed", "left: 1")]);
        told_by(lines, &[red]).iter().any(|(t, ..)| *t == 60)
    };
    assert!(!planted(&[]), "the script is the newest run");
    assert!(!planted(&[(30, 50, "4711")]), "it goes on");
    assert!(planted(&[(30, 50, "4712")]), "only the tests go on");
    assert!(planted(&[(30, 50, "$P")]), "nobody says it: the newest one");
    // The second wait is for the tests, which are over by then: what comes later is of no known run, and counts.
    assert!(planted(&[(30, 40, "$P"), (41, 50, "$P")]));
}
