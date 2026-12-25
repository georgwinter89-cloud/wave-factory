//! How the slice is set up: the part of each project in it, and what systemd is asked for.

use super::super::{PROGRAM, list, ran, settings_file, waits};
use super::sliced;
use crate::harness::{finish, pid_in, spawn, write};
use std::path::PathBuf;

/// Two of one name have a number each, and the folder says whose it is.
#[test]
fn two_projects_of_one_name_have_a_share_each() {
    let Some(s) = sliced("reserve_gb = 0") else {
        return;
    };
    let other = s.w.root.with_file_name("other");
    let clone = ["clone", "--quiet", ".", other.to_str().unwrap()];
    s.w.git(&s.w.root, &clone);
    let settings = std::fs::read_to_string(settings_file(&s.w)).unwrap();
    let both = format!("{settings}[[project]]\npath = \"{}\"\n", other.display());
    std::fs::write(settings_file(&s.w), both).unwrap();
    let go = s.w.dir.path().join("go");
    let start = |(n, root): (usize, &PathBuf)| {
        let pid = s.w.dir.path().join(format!("pid{n}"));
        let line = waits(&pid, &go);
        let child = spawn(&mut s.with(s.w.program(root, &["shell", "--", &line])));
        pid_in(&pid);
        child
    };
    let roots = [&s.w.root, &other];
    let held: Vec<_> = roots.into_iter().enumerate().map(start).collect();
    let listed = s.run(&["machine"]).expect(0, &[]).out;
    for root in roots {
        let line = format!("used by parser, {}: ", root.display());
        assert!(listed.contains(&line), "{line}\n{listed}");
    }
    // Off the list, it still uses memory.
    std::fs::write(settings_file(&s.w), settings).unwrap();
    let words = "used by parser, in a folder that is not known (parser-";
    s.run(&["machine"]).expect(0, &[words]);
    // Nor does a list that nobody can read take the numbers away.
    let known = s.w.dir.path().join("state/wave-factory/projects.json");
    write(&known, "no list");
    let listed = s.run(&["machine"]).expect(2, &["is no list of folders"]);
    assert_eq!(listed.out.matches(words).count(), 2, "{}", listed.out);
    std::fs::write(&go, "").unwrap();
    for child in held {
        finish(child).expect(0, &[]);
    }
}

#[test]
fn the_first_command_sets_the_limit_and_the_next_ones_ask_nobody() {
    let Some(s) = sliced("memory_gb = 3\nreserve_gb = 1") else {
        return;
    };
    let (go, pid) = (s.w.dir.path().join("go"), s.w.dir.path().join("pid"));
    let holds = spawn(&mut s.shell(&waits(&pid, &go)));
    pid_in(&pid);
    let folder = s.folder();
    let limit = |name: &str| {
        std::fs::read_to_string(folder.join(name))
            .unwrap()
            .trim()
            .to_string()
    };
    assert_eq!(limit("memory.max"), (3u64 << 30).to_string());
    assert_eq!(limit("memory.swap.max"), "0");
    // One that is written by hand holds from the next command on.
    list(&s.w, "memory_gb = 4\nreserve_gb = 1");
    ran(&mut s.shell("true")).expect(0, &[]);
    assert_eq!(limit("memory.max"), (4u64 << 30).to_string());
    s.run(&["machine", "set", "--memory-gb", "2"])
        .expect(0, &["the limit is 2.0 GB now"]);
    assert_eq!(limit("memory.max"), (2u64 << 30).to_string());
    // A slip of the finger does not lift it for everything that runs.
    let good = std::fs::read_to_string(settings_file(&s.w)).unwrap();
    std::fs::write(settings_file(&s.w), format!("slot = 3\n{good}")).unwrap();
    ran(&mut s.shell("true")).expect(0, &["until that is repaired the defaults hold"]);
    assert_eq!(limit("memory.max"), (2u64 << 30).to_string());
    std::fs::write(settings_file(&s.w), good).unwrap();

    // With the limit there, a command asks systemd once, to be moved. One inside a command asks nothing.
    let calls = s.w.dir.path().join("calls");
    let script = format!(
        "echo \"$*\" >> '{}'; PATH=${{PATH#*:}} exec busctl \"$@\"",
        calls.display()
    );
    s.w.fake("busctl", &script);
    let line = format!("cat /proc/self/cgroup; '{PROGRAM}' shell 'echo inner'; '{PROGRAM}' doctor");
    let said = "ok      shared memory: this shell is in the shared slice: a limit of 2.0 GB";
    let ran = ran(&mut s.shell(&line)).expect(0, &["inner\n", said]);
    let calls = std::fs::read_to_string(calls).unwrap();
    assert_eq!(calls.lines().count(), 1, "{calls}");
    assert!(calls.contains("StartTransientUnit"), "{calls}");
    // The project has a slice of its own below.
    let stem = s.slice.trim_end_matches(".slice");
    let own = ran.out.lines().next().unwrap();
    assert!(
        own.contains(&format!("/{stem}-parser\\x2d")) && own.ends_with(".scope"),
        "{own}"
    );
    assert!(!ran.err.contains("does not hold"), "{}", ran.err);
    std::fs::write(go, "").unwrap();
    finish(holds).expect(0, &[]);
}

/// systemd before version 253 knows no OOMPolicy for a scope and refuses the whole call. And after a time without the limit
/// the next one is said again.
#[test]
fn an_older_systemd_is_asked_without_what_it_does_not_know() {
    let Some(s) = sliced("reserve_gb = 0") else {
        return;
    };
    let note = "the shared memory limit does not hold here";
    let said = || ran(&mut s.shell("cat /proc/self/cgroup"));
    s.w.fake("busctl", "echo 'not now' >&2; exit 1");
    assert!(said().err.contains(note));
    assert_eq!(said().err, "");
    let old = "case \"$*\" in *OOMPolicy*) echo 'Cannot set property OOMPolicy, or unknown property.' >&2; exit 1;; esac\n\
               PATH=${PATH#*:} exec busctl \"$@\"";
    s.w.fake("busctl", old);
    let joined = said();
    assert!(joined.out.contains(&s.slice), "{}", joined.out);
    assert_eq!(joined.err, "");
    s.w.fake("busctl", "echo 'not now' >&2; exit 1");
    let again = said();
    assert!(again.err.contains(note), "{}", again.err);
}
