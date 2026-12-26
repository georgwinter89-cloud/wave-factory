//! `worktree` beside a git that is making another worktree, or that was killed while it did.

use super::WAVE;
use crate::harness::{PLAIN, World, finish, first_word, until, write};
use std::io::Write;
use std::path::PathBuf;

/// An entry as `git worktree add` has it for a moment: `commondir` is there and its line is not. Gives its folder.
fn half_made(w: &World) -> PathBuf {
    let entry = w.root.join(".git/worktrees/half");
    let checkout = w.worktree(WAVE, "XX").join(".git");
    write(&entry.join("locked"), "initializing\n");
    write(&entry.join("gitdir"), &format!("{}\n", checkout.display()));
    write(&entry.join("commondir"), "");
    entry
}

/// What `lanes_that_start_at_the_same_moment_all_get_their_worktree` met by chance: git fails at every worktree while one is being made.
#[test]
fn a_lane_waits_for_a_worktree_that_another_git_is_making() {
    let w = World::new(PLAIN);
    w.run(&["worktree", "add", "PB", WAVE, "main"])
        .expect(0, &[]);
    for args in [
        &["worktree", "add", "PA", WAVE, "main"][..],
        &["worktree", "list"],
    ] {
        let entry = half_made(&w);
        // Open as git has it, by this process.
        let file = entry.join("commondir");
        let mut making = std::fs::File::create(&file).unwrap();
        let mut child = w.start(args);
        let said = first_word(&mut child);
        for word in [
            "waiting for git, which is making another worktree",
            &format!("pid {}", std::process::id()),
            &file.display().to_string(),
        ] {
            assert!(said.contains(word), "{word}: {said}");
        }
        making.write_all(b"../..\n").unwrap();
        drop(making);
        finish(child).expect(0, &["001-parser-P"]);
        std::fs::remove_dir_all(entry).unwrap();
    }
}

/// `git worktree add` itself meets it, when it had already made the branch for `-b`.
#[test]
fn a_worktree_that_begins_while_git_adds_one_is_waited_for() {
    let w = World::new(PLAIN);
    let entry = w.dir.path().join("half").display().to_string();
    let ready = w.dir.path().join("ready").display().to_string();
    let into = w.root.join(".git/worktrees");
    // The other git: it is there before the real one begins, and writes the line when the test says so.
    w.fake_git(&format!(
        "case \"$*\" in *'worktree add'*) if mkdir '{entry}' 2>/dev/null; then\n\
           echo initializing > '{entry}/locked'; echo /nowhere/.git > '{entry}/gitdir'\n\
           mkdir -p '{into}' && mv '{entry}' '{into}/half' && mkdir '{entry}'\n\
           ( exec 3> '{into}/half/commondir'; {}; echo ../.. >&3 ) > /dev/null 2>&1 &\n\
           while [ ! -e '{into}/half/commondir' ]; do sleep 0.01; done\n\
         fi;; esac",
        until(&ready),
        into = into.display(),
    ));
    let mut child = w.start(&["worktree", "add", "PA", WAVE, "main"]);
    let said = first_word(&mut child);
    assert!(said.contains("waiting for git"), "{said}");
    write(ready.as_ref(), "");
    let ran = finish(child).expect(0, &["lane/PA-001-parser, from"]);
    assert!(!ran.out.contains("there already"), "{}", ran.out);
    assert!(w.worktree(WAVE, "PA").join("src/lib.rs").exists());
}

/// git was killed at that point. Nothing repairs the entry by itself, and only what reads the entries needs it.
#[test]
fn an_entry_that_stays_half_made_is_named() {
    let w = World::new(PLAIN);
    let entry = half_made(&w);
    let words = [
        &entry.display().to_string(),
        "half made",
        "Delete this folder",
    ];
    for args in [
        &["worktree", "list"][..],
        &["worktree", "add", "PA", WAVE, "main"],
    ] {
        w.run(args).expect(2, &words);
    }
    w.run(&["config", "--json"]).expect(0, &["\"root\""]);
    std::fs::remove_dir_all(entry).unwrap();
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
}

/// git says once more what it had said, and is asked again only where another git may have been in the way.
#[test]
fn any_other_failure_of_git_comes_through() {
    let w = World::new(PLAIN);
    let calls = w.dir.path().join("calls");
    let fails = |message: &str, times: usize| {
        write(&calls, "");
        w.fake_git(&format!(
            "case \"$*\" in *'worktree list'*) echo x >> '{0}'\n\
             if [ $(wc -l < '{0}') -le {times} ]; then echo \"{message}\" >&2; exit 128; fi;; esac",
            calls.display()
        ));
        let ran = w.run(&["worktree", "list"]);
        (
            ran,
            std::fs::read_to_string(&calls).unwrap().lines().count(),
        )
    };
    let (ran, count) = fails("fatal: the disk is on fire", 9);
    ran.expect(2, &["the disk is on fire"]);
    assert_eq!(count, 1);
    // The file is not there, so git may try once more; it is no endless try.
    let denied = "fatal: failed to read .git/worktrees/x/commondir: Permission denied";
    let (ran, count) = fails(denied, 9);
    ran.expect(2, &["Permission denied"]);
    assert_eq!(count, 2);
    // git takes this file away when the worktree is made, also between a look and a read of another git.
    let gone = "fatal: failed to read '.git/worktrees/x/locked': No such file or directory";
    let (ran, count) = fails(gone, 1);
    ran.expect(0, &["no lane has a worktree"]);
    assert_eq!(count, 2);
}
