use super::rules;
use crate::locks::{Hold, read};
use std::fs::File;

#[test]
fn a_lock_is_held_only_while_the_kernel_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gate.lock");
    let text = "pid=4711\nwho=gate a of 002-search\nsince=1772445600\n";
    std::fs::write(&path, text).unwrap();
    std::fs::write(
        dir.path().join("device-pi.lock"),
        "pid=1\nwho=build PA\nsince=5\n",
    )
    .unwrap();
    let now = || {
        read(&rules().red, dir.path(), &["pi".into(), "tablet".into()])
            .into_iter()
            .map(|l| (l.id, l.state, l.who, l.since))
            .collect::<Vec<_>>()
    };
    let lock = |id: &str, state: Hold, who: &str, since: Option<i64>| {
        (id.to_string(), state, who.to_string(), since)
    };
    let free = [
        lock("gate", Hold::Free, "", None),
        lock("dev-pi", Hold::Free, "", None),
        lock("dev-tablet", Hold::Free, "", None),
    ];
    assert_eq!(now(), free, "a file alone is no lock");

    // Unlocked, not closed: a program another test starts at this moment inherits the open file for an instant.
    let gate = File::open(&path).unwrap();
    gate.lock().unwrap();
    let held = lock(
        "gate",
        Hold::Held,
        "gate a of 002-search",
        Some(1_772_445_600_000),
    );
    assert_eq!(now(), [held, free[1].clone(), free[2].clone()]);
    gate.unlock().unwrap();

    let device = File::open(dir.path().join("device-pi.lock")).unwrap();
    device.lock().unwrap();
    let held = lock("dev-pi", Hold::Held, "build PA", Some(5000));
    assert_eq!(now(), [free[0].clone(), held, free[2].clone()]);
    device.unlock().unwrap();
    assert_eq!(now(), free);
}

#[test]
fn a_lock_nobody_can_look_at_is_unknown_and_never_free() {
    let file = tempfile::NamedTempFile::new().unwrap();
    // Below a file no other file can be asked for.
    let locks = read(&rules().red, file.path(), &["pi".into()]);
    let states: Vec<Hold> = locks.iter().map(|l| l.state).collect();
    assert_eq!(states, [Hold::Unknown, Hold::Unknown]);
}

/// Whoever holds a lock writes the file afterwards, and an old one may say anything.
#[test]
fn a_time_that_is_none_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gate.lock");
    for text in [
        "",
        "pid=1\nwho=x\nsince=soon\n",
        "pid=1\nwho=x\nsince=18446744073709551615\n",
    ] {
        std::fs::write(&path, text).unwrap();
        let gate = File::open(&path).unwrap();
        gate.lock().unwrap();
        let lock = read(&rules().red, dir.path(), &[]).remove(0);
        assert_eq!((lock.state, lock.since), (Hold::Held, None), "{text}");
        gate.unlock().unwrap();
    }
}
