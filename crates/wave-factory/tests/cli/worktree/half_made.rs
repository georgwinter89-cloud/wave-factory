//! `worktree` beside a git that is making another worktree, or that was killed while it did.

use super::WAVE;
use crate::harness::{PLAIN, World, finish, first_word, send, until, write};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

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

/// Puts a git in front of the real one that begins a worktree right before the first call with these words, and writes its line
/// when `ready` is there.
fn another_git_begins_before(w: &World, call: &str) -> PathBuf {
    let entry = w.dir.path().join("half").display().to_string();
    let ready = w.dir.path().join("ready").display().to_string();
    let into = w.root.join(".git/worktrees");
    w.fake_git(&format!(
        "case \"$*\" in *'{call}'*) if mkdir '{entry}' 2>/dev/null; then\n\
           echo initializing > '{entry}/locked'; echo /nowhere/.git > '{entry}/gitdir'\n\
           mkdir -p '{into}' && mv '{entry}' '{into}/half' && mkdir '{entry}'\n\
           ( exec 3> '{into}/half/commondir'; {}; echo ../.. >&3 ) > /dev/null 2>&1 &\n\
           while [ ! -e '{into}/half/commondir' ]; do sleep 0.01; done\n\
         fi;; esac",
        until(&ready),
        into = into.display(),
    ));
    ready.into()
}

/// `git worktree add` itself meets it, when it had already made the branch for `-b`.
#[test]
fn a_worktree_that_begins_while_git_adds_one_is_waited_for() {
    let w = World::new(PLAIN);
    let ready = another_git_begins_before(&w, "worktree add");
    let mut child = w.start(&["worktree", "add", "PA", WAVE, "main"]);
    let said = first_word(&mut child);
    assert!(said.contains("waiting for git"), "{said}");
    write(&ready, "");
    let ran = finish(child).expect(0, &["lane/PA-001-parser, from"]);
    assert!(!ran.out.contains("there already"), "{}", ran.out);
    assert!(w.worktree(WAVE, "PA").join("src/lib.rs").exists());
}

#[test]
fn a_worktree_that_begins_while_git_removes_one_is_waited_for() {
    let w = World::new(PLAIN);
    let lane = super::merged_lane(&w);
    let ready = another_git_begins_before(&w, "worktree remove");
    let mut child = w.start(&["worktree", "remove", WAVE]);
    let said = first_word(&mut child);
    assert!(said.contains("waiting for git"), "{said}");
    write(&ready, "");
    finish(child).expect(0, &["removed"]);
    assert!(!lane.exists());
}

/// Whoever waits for a git that stands still has to know it, and how to let it go on.
#[test]
fn a_git_that_is_paused_is_named_as_such() {
    let w = World::new(PLAIN);
    let file = half_made(&w).join("commondir");
    let line = format!(
        "exec 3> '{}'; echo open; read go; echo ../.. >&3",
        file.display()
    );
    let mut making = Command::new("sh")
        .args(["-c", &line])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut open = String::new();
    let mut said = BufReader::new(making.stdout.take().unwrap());
    said.read_line(&mut open).unwrap();
    send(making.id(), "STOP");
    let said = std::panic::catch_unwind(|| {
        let mut child = w.start(&["worktree", "list"]);
        (first_word(&mut child), child)
    });
    // Also when the test fails: nobody else would, and it would stay.
    send(making.id(), "CONT");
    let (waits, child) = said.unwrap();
    let let_go = format!("`kill -CONT {}`", making.id());
    assert!(
        waits.contains("paused") && waits.contains(&let_go),
        "{waits}"
    );
    making.stdin.take().unwrap().write_all(b"go\n").unwrap();
    assert!(making.wait().unwrap().success());
    finish(child).expect(0, &[]);
}

/// The worktree is made before git runs the hook, so a second call would only say that the folder exists.
#[test]
fn a_hook_that_met_a_worktree_in_the_making_fails_with_its_own_words() {
    let w = World::new(PLAIN);
    let calls = w.dir.path().join("calls");
    w.fake_git(&format!(
        "case \"$*\" in *'worktree add'*) echo x >> '{}';; esac",
        calls.display()
    ));
    let words = "fatal: failed to read .git/worktrees/x/commondir: Success";
    let hook = w.root.join(".git/hooks/post-checkout");
    w.script(&hook, &format!("echo '{words}' >&2; exit 1"));
    let ran = w
        .run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(2, &[words]);
    assert!(!ran.err.contains("already exists"), "{}", ran.err);
    assert_eq!(std::fs::read_to_string(calls).unwrap().lines().count(), 1);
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
        // With a limit: what is guarded here is that nobody waits for ever.
        finish(w.start(args)).expect(2, &words);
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
