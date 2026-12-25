use crate::waits::{Wait, over, seconds, wait_of};

#[test]
fn a_duration_has_the_units_timeout_knows() {
    let table = [
        ("540", 540.0),
        ("1.5m", 90.0),
        ("2h", 7200.0),
        ("1d", 86_400.0),
        (".5s", 0.5),
    ];
    for (text, want) in table {
        assert_eq!(seconds(text), Some(want), "{text}");
    }
    for bad in ["", "h", "inf", "nan", "cargo", "5x", "-3"] {
        assert_eq!(seconds(bad), None, "{bad}");
    }
}

#[test]
fn a_wait_lasts_as_long_as_its_timeout_says() {
    let table = [
        ("cargo test", Wait::No),
        ("tail --pid=7 -f /dev/null", Wait::Open),
        (
            "timeout 540 tail --pid=7 -f /dev/null",
            Wait::Until(540_000),
        ),
        ("timeout -k 5 1h tail --pid=7", Wait::Until(3_600_000)),
        ("timeout 0 tail --pid=7", Wait::Open),
    ];
    for (cmd, want) in table {
        assert_eq!(wait_of(cmd), want, "{cmd}");
    }
}

#[test]
fn a_huge_number_is_only_a_long_wait() {
    let wait = wait_of("timeout 9223372036854775807h tail --pid=1 -f /dev/null");
    assert_eq!(wait, Wait::Until(i64::MAX));
    assert!(over(wait, 1000, false));
    assert!(!over(Wait::Until(i64::MIN), 1000, false));
}
