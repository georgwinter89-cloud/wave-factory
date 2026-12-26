use super::*;

#[test]
fn the_holder_reads_back_on_one_line_each() {
    let h = Holder {
        pid: 7,
        who: "gate a\nof 001".into(),
        since: 99,
        task: None,
    };
    assert_eq!(h.render(), "pid=7\nwho=gate a of 001\nsince=99\n");
    assert_eq!(Holder::parse(&h.render()).unwrap().who, "gate a of 001");
    assert_eq!(Holder::parse(""), None);
    let task = Task {
        project: "parser".into(),
        root: "/home/alice/My  Project".into(),
        what: "test lexer".into(),
    };
    let h = Holder {
        who: String::new(),
        task: Some(task),
        ..h
    };
    assert_eq!(Holder::parse(&h.render()), Some(h));
}

/// While locks come and go, a line is missing in some of the kernel's answers.
#[test]
fn a_held_lock_is_seen_while_others_come_and_go() {
    let dir = std::env::temp_dir().join(format!("wave-factory-locks-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("others")).unwrap();
    // The kernel lists the locks by the processor they were taken on, and only what stands behind others can be missed:
    // so there are several, from several threads.
    let hold = |n: usize| {
        let mut lock = Lock::wait(&dir.join(format!("held-{n}.lock"))).unwrap();
        lock.sign(&Holder::now("build PA", None)).unwrap();
        lock
    };
    let held: Vec<Lock> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..8).map(|n| scope.spawn(move || hold(n))).collect();
        all.into_iter().map(|one| one.join().unwrap()).collect()
    });
    let over = std::sync::atomic::AtomicBool::new(false);
    let over = &over;
    let missed = std::thread::scope(|scope| {
        for n in 0..16 {
            let other = dir.join(format!("others/{n}"));
            scope.spawn(move || {
                while !over.load(std::sync::atomic::Ordering::Relaxed) {
                    drop(Lock::wait(&other).unwrap());
                }
            });
        }
        let missed = (0..500).filter(|_| {
            held_in(&dir).unwrap().len() != 8 || !is_held(&dir.join("held-7.lock")).unwrap()
        });
        let missed = missed.count();
        over.store(true, std::sync::atomic::Ordering::Relaxed);
        missed
    });
    drop(held);
    assert_eq!(held_in(&dir).unwrap(), []);
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(missed, 0);
}

/// Whoever looks for a free slot has the file's lock for a moment, and the last holder's name still stands in it.
#[test]
fn a_lock_that_its_signer_has_no_more_is_not_listed() {
    let dir = std::env::temp_dir().join(format!("wave-factory-signed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("slot-1.lock");
    let mut last = std::process::Command::new("true").spawn().unwrap();
    let gone = Holder {
        pid: last.id(),
        ..Holder::now("build PA", None)
    };
    last.wait().unwrap();
    let mut lock = Lock::wait(&path).unwrap();
    lock.sign(&gone).unwrap();
    // The kernel is asked for the lock itself: its list can miss one while other tests take and free theirs.
    assert!(Lock::try_take(&path).unwrap().is_none());
    assert_eq!(held_in(&dir).unwrap(), []);
    let own = Holder::now("fix PA", None);
    lock.sign(&own).unwrap();
    assert_eq!(held_in(&dir).unwrap(), [("slot-1.lock".to_string(), own)]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[cfg(target_os = "linux")]
fn the_deepest_and_latest_mount_gives_the_device() {
    let mounts = "20 1 8:1 / / rw - ext4 /dev/sda1 rw\n\
                  21 20 0:30 /@home /home rw shared:1 - btrfs /dev/sdb rw\n\
                  22 21 0:44 / /home/alice/my\\040disk rw - tmpfs tmpfs rw\n\
                  23 21 0:45 / /home/alice/my\\040disk rw - tmpfs tmpfs rw\n";
    let of = |p: &str| device_of(mounts, Path::new(p));
    assert_eq!(of("/etc/x"), Some((8, 1)));
    assert_eq!(of("/home/alice/x"), Some((0, 30)));
    assert_eq!(of("/home/alice/my disk/x"), Some((0, 45)));
    assert_eq!(of("/homes/x"), Some((8, 1)));
}

#[test]
#[cfg(target_os = "linux")]
fn a_lock_is_found_by_device_and_inode() {
    let locks = "1: FLOCK  ADVISORY  WRITE 812 103:0a:77 0 EOF\n2: POSIX  ADVISORY  WRITE 9 00:1e:78 0 EOF\n";
    assert!(names(locks, (0x103, 10), 77));
    assert!(
        !names(locks, (0x103, 11), 77)
            && !names(locks, (0x103, 10), 7)
            && !names(locks, (0, 30), 78)
    );
}
