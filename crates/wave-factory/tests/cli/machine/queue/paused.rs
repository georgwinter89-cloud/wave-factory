//! One that is paused while it has the queue's own lock holds nobody up, takes nothing that is not its own when it goes on,
//! and has its place again.

use super::{computes, holds, protected, runtime, started, waiting};
use crate::harness::{World, finish, pid_in, runs, send, spawn, wait_for, write};
use std::fs::File;
#[cfg(target_os = "linux")]
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::Duration;

/// Lets paused ones go on also when the test fails: nobody else would, and they would stay.
struct Paused(Vec<u32>);

impl Paused {
    fn new(children: &[&Child]) -> Paused {
        let pids: Vec<u32> = children.iter().map(|child| child.id()).collect();
        for pid in &pids {
            send(*pid, "STOP");
        }
        Paused(pids)
    }

    fn go_on(&mut self) {
        for pid in self.0.drain(..).filter(|pid| runs(*pid)) {
            send(pid, "CONT");
        }
    }
}

impl Drop for Paused {
    fn drop(&mut self) {
        self.go_on();
    }
}

/// Waits until so many have a place in the queue: whoever comes now is behind them. Cheaper than to ask the program, which
/// takes a second for thirty of them, and far more on a busy computer.
#[track_caller]
fn have_a_place(w: &World, n: usize) {
    wait_for(&format!("place {n}"), || {
        let files = std::fs::read_dir(runtime(w)).ok()?.flatten();
        let places = files.filter(|f| f.file_name().to_string_lossy().starts_with("wait-"));
        // One that has not signed yet is only on its way.
        let texts = places.filter_map(|f| std::fs::read_to_string(f.path()).ok());
        (texts.filter(|text| text.contains("\nwhat=")).count() >= n).then_some(())
    });
}

/// The number of the queue's own file.
fn file_of_queue(w: &World) -> Option<u64> {
    let meta = runtime(w).join("queue.lock").metadata().ok()?;
    Some(meta.ino())
}

fn begins(w: &World, name: &str) {
    pid_in(&w.dir.path().join(format!("{name}.pid")));
}

fn ends(child: Child, go: &Path) {
    std::fs::write(go, "").unwrap();
    finish(child).expect(0, &[]);
}

/// Longer than the others need to notice a pause, and to do something wrong.
fn a_while() {
    std::thread::sleep(Duration::from_millis(1500));
}

#[test]
fn the_others_go_on_without_the_first_and_it_has_its_place_again() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (holder, holder_go) = holds(&w, "holder");
    begins(&w, "holder");
    let mut line: Vec<(Child, PathBuf)> = Vec::new();
    for name in ["one", "two", "three", "four", "five"] {
        line.push(holds(&w, name));
        waiting(&w, line.len());
    }
    let mut line = line.into_iter();
    let (one, one_go) = line.next().unwrap();
    let (two, two_go) = line.next().unwrap();
    let (three, three_go) = line.next().unwrap();
    let (four, four_go) = line.next().unwrap();
    let (five, five_go) = line.next().unwrap();
    // A whole cargo at once, with the one that would be next.
    let mut paused = Paused::new(&[&one, &two]);
    a_while();
    ends(holder, &holder_go);
    begins(&w, "three");
    assert!(!started(&w, "four"));
    // Its slot is taken by now, and it may not have a second one.
    paused.go_on();
    a_while();
    for name in ["one", "two", "four", "five"] {
        assert!(!started(&w, name), "{name}");
    }
    ends(three, &three_go);
    begins(&w, "one");
    a_while();
    assert!(!started(&w, "two") && !started(&w, "four"));
    // One that is killed while it is paused leaves nothing in the way.
    let _paused = Paused::new(&[&two]);
    a_while();
    send(two.id(), "KILL");
    let mut two = two;
    two.wait().unwrap();
    ends(one, &one_go);
    begins(&w, "four");
    assert!(!started(&w, "five"));
    ends(four, &four_go);
    begins(&w, "five");
    ends(five, &five_go);
    drop(two_go);
    let left = std::fs::read_dir(runtime(&w)).unwrap();
    let mut left = left.map(|f| f.unwrap().file_name().into_string().unwrap());
    assert!(!left.any(|name| name.starts_with("wait-")));
}

#[test]
fn thirty_are_served_in_the_order_they_came_but_for_the_paused_ones() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (holder, holder_go) = holds(&w, "holder");
    begins(&w, "holder");
    let log = w.dir.path().join("log");
    let children: Vec<Child> = (1..=30)
        .map(|n| {
            let script = format!("echo {n} >> '{}'", log.display());
            let child = spawn(&mut w.program(&w.root, &["slot", "sh", "-c", &script]));
            have_a_place(&w, n);
            child
        })
        .collect();
    waiting(&w, 30);
    let mut paused = Paused::new(&[&children[0], &children[6]]);
    ends(holder, &holder_go);
    let served = || -> Vec<usize> {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        text.lines().map(|n| n.parse().unwrap()).collect()
    };
    wait_for("the end of the others", || {
        (served().len() >= 28).then_some(())
    });
    paused.go_on();
    for child in children {
        finish(child).expect(0, &[]);
    }
    let mut order: Vec<usize> = (1..=30).filter(|n| ![1, 7].contains(n)).collect();
    // The two wake at the same moment, and there is a free slot for whichever lines up first.
    let served = served();
    assert_eq!(served[..28], order);
    order.extend([1, 7]);
    let (mut all, mut seen) = (order, served);
    all.sort_unstable();
    seen.sort_unstable();
    assert_eq!(seen, all);
}

/// Wherever the pause comes: with the queue's lock, also when that costs the paused one its turn, or behind the others. That
/// it takes no slot then is proven by `whoever_has_lost_the_turn_takes_no_slot` in src/machine/queue.rs: here the kernel's locks
/// alone would keep the number down.
#[test]
fn after_pauses_at_any_moment_everybody_is_served() {
    let w = protected("slots = 2\nreserve_gb = 0");
    let (log, go) = (w.dir.path().join("log"), w.dir.path().join("go"));
    let script = format!(
        "echo start >> '{0}'; {1}; sleep 0.03; echo end >> '{0}'",
        log.display(),
        computes(&w, &go)
    );
    write(&log, "");
    let mut children: Vec<Child> = (0..40)
        .map(|_| spawn(&mut w.program(&w.root, &["slot", "sh", "-c", &script])))
        .collect();
    // Two have a slot, and one of the others looks for one. It is paused until they have a new file: so at least once
    // somebody goes on whose turn is over.
    have_a_place(&w, 38);
    waiting(&w, 38);
    let pid_in = |name: &str| {
        let text = std::fs::read_to_string(runtime(&w).join(name)).ok()?;
        let pid = text.lines().find_map(|l| l.strip_prefix("pid="))?;
        pid.parse::<u32>().ok()
    };
    let first = wait_for("the one that came first, with the turn", || {
        let files = std::fs::read_dir(runtime(&w)).ok()?.flatten();
        let names = files.map(|f| f.file_name().into_string().unwrap());
        let first = pid_in(&names.filter(|name| name.starts_with("wait-")).min()?)?;
        (pid_in("queue.lock")? == first).then_some(first)
    });
    let first = children.iter().find(|child| child.id() == first).unwrap();
    let before = file_of_queue(&w).unwrap();
    let mut paused = Paused::new(&[first]);
    wait_for("another file for the queue", || {
        file_of_queue(&w).filter(|now| *now != before)
    });
    std::fs::write(go, "").unwrap();
    paused.go_on();
    for round in 0..60 {
        let still: Vec<&Child> = {
            let ended = |child: &mut Child| child.try_wait().unwrap().is_some();
            let open: Vec<bool> = children.iter_mut().map(|child| !ended(child)).collect();
            let all = children.iter().zip(open);
            all.filter_map(|(child, open)| open.then_some(child))
                .collect()
        };
        let chosen: Vec<&Child> = still.into_iter().skip(round % 3).step_by(2).collect();
        let _paused = Paused::new(&chosen);
        std::thread::sleep(Duration::from_millis(5 + 37 * (round as u64 % 5)));
    }
    for child in children {
        finish(child).expect(0, &[]);
    }
    let (most, all) = super::most(&log);
    assert_eq!(all, 40);
    assert!(most <= 2, "{most} at once");
}

/// The queue's own file, locked by this test.
fn queue_lock(w: &World) -> File {
    let mut open = File::options();
    let open = open.read(true).write(true).create(true).truncate(false);
    open.open(runtime(w).join("queue.lock")).unwrap()
}

/// A copy of the program from before leaves the name of whoever had the lock last. That one may be paused elsewhere.
#[test]
fn one_that_does_not_sign_counts_as_not_paused() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (last, last_go) = holds(&w, "last");
    begins(&w, "last");
    let old = queue_lock(&w);
    old.lock().unwrap();
    let text = std::fs::read_to_string(runtime(&w).join("queue.lock")).unwrap();
    assert!(
        text.contains(&format!("pid={}\nwho=last\n", last.id())),
        "{text}"
    );
    let mut paused = Paused::new(&[&last]);
    let (next, next_go) = holds(&w, "next");
    super::shows(&w, &[", 1 waiting"]);
    a_while();
    assert_eq!(
        file_of_queue(&w),
        Some(old.metadata().unwrap().ino()),
        "its file is still there"
    );
    drop(old);
    paused.go_on();
    ends(last, &last_go);
    begins(&w, "next");
    ends(next, &next_go);
}

/// A copy from before hangs on the file of the paused one until that goes on. It came first, but it cannot come now.
#[test]
fn one_from_before_that_hangs_behind_a_paused_one_does_not_stop_the_others() {
    let w = protected("slots = 1\nreserve_gb = 0");
    let (holder, holder_go) = holds(&w, "holder");
    begins(&w, "holder");
    let (one, one_go) = holds(&w, "one");
    waiting(&w, 1);
    // Its place in the queue, and the open file it blocks on.
    let hangs = queue_lock(&w);
    let place = runtime(&w).join("wait-1.lock");
    let text = format!(
        "pid={}\nwho=old\nsince=1\nproject=parser\nroot=/\nwhat=x\n",
        std::process::id()
    );
    let mut lock = File::create(&place).unwrap();
    lock.lock().unwrap();
    std::io::Write::write_all(&mut lock, text.as_bytes()).unwrap();
    let (two, two_go) = holds(&w, "two");
    super::shows(&w, &[", 3 waiting"]);
    let mut paused = Paused::new(&[&one]);
    ends(holder, &holder_go);
    begins(&w, "two");
    #[cfg(target_os = "linux")]
    {
        let target = std::fs::read_link(format!("/proc/self/fd/{}", hangs.as_raw_fd())).unwrap();
        assert!(target.ends_with("queue.lock (deleted)"), "{target:?}");
    }
    #[cfg(target_os = "macos")]
    assert_eq!(
        std::os::unix::fs::MetadataExt::nlink(&hangs.metadata().unwrap()),
        0
    );
    drop((hangs, lock));
    paused.go_on();
    ends(two, &two_go);
    begins(&w, "one");
    ends(one, &one_go);
}
