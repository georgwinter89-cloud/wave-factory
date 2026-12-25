//! Two merges at the same time: the second waits for the first and then merges into what that one has made, or is refused.

use crate::harness::{PLAIN, Ran, World, finish, until, wait_for, write};
use std::fs::File;
use std::process::Child;

const WAVES: [&str; 2] = ["001-parser", "002-printer"];

fn start(w: &World, wave: &str) -> Child {
    let args = ["merge", wave, "--owner-said", "Yes, merge it"];
    let mut command = w.program(&w.root, &args);
    let words = File::create(w.dir.path().join(wave)).unwrap();
    command.stderr(words).stdout(std::process::Stdio::piped());
    command.spawn().unwrap()
}

/// What the merge of this wave has said on standard error so far.
fn said(w: &World, wave: &str) -> String {
    std::fs::read_to_string(w.dir.path().join(wave)).unwrap()
}

/// Starts the second merge while git is at work for the first one, and lets that go on only when the second has said for
/// whom it waits.
fn both(w: &World) -> [Ran; 2] {
    let at_work = w.dir.path().join("at-work");
    let go = w.dir.path().join("go");
    w.fake_git(&format!(
        "case \" $* \" in *' merge --no-ff '*) touch '{}'; {};; esac",
        at_work.display(),
        until(go.to_str().unwrap())
    ));
    let first = start(w, WAVES[0]);
    wait_for("the first merge", || at_work.exists().then_some(()));
    let second = start(w, WAVES[1]);
    let words = wait_for("the word of the second merge", || {
        Some(said(w, WAVES[1])).filter(|words| words.ends_with('\n'))
    });
    let holder = format!(
        "waiting for the release or merge that runs: the merge of {} (pid {}",
        WAVES[0],
        first.id()
    );
    assert!(words.contains(&holder), "{words}");
    write(&go, "");
    [finish(first), finish(second)]
}

/// The commits that were merged into main, the newest first, each with its wave.
fn merges(w: &World) -> String {
    let format = "--format=%s|%(trailers:key=Wave,valueonly,separator=)";
    w.git(&w.root, &["log", "--first-parent", "--merges", format])
}

fn is_clean(w: &World) {
    assert_eq!(w.git(&w.root, &["status", "--porcelain"]), "");
    assert!(!w.root.join(".git/MERGE_HEAD").exists());
}

#[test]
fn the_second_merge_waits_and_both_are_in_main() {
    let w = World::new(PLAIN);
    w.finished_wave(WAVES[0], "src/parse.rs");
    w.finished_wave(WAVES[1], "src/print.rs");
    for ran in both(&w) {
        assert_eq!(ran.code, 0, "{}", ran.out);
    }
    assert_eq!(
        merges(&w),
        "Merge wave 002-printer|002-printer\nMerge wave 001-parser|001-parser"
    );
    for file in ["src/parse.rs", "src/print.rs"] {
        assert!(w.root.join(file).exists(), "{file}");
    }
    is_clean(&w);
}

#[test]
fn a_second_merge_that_does_not_fit_the_first_is_refused() {
    let w = World::new(PLAIN);
    for wave in WAVES {
        let lane = w.finished_wave(wave, "src/new.rs");
        write(
            &lane.join("src/new.rs"),
            &format!("pub fn of() -> &'static str {{ \"{wave}\" }}\n"),
        );
        w.commit_in(&lane, "PA: the wave's name");
        w.run_in(&lane, &["gate", "all", "--wave", wave])
            .expect(0, &["GREEN"]);
    }
    let [first, second] = both(&w);
    assert_eq!((first.code, second.code), (0, 1), "{}", second.out);
    let words = said(&w, WAVES[1]);
    assert!(words.contains("conflicts in src/new.rs"), "{words}");
    assert!(words.contains("the checkout is as it was"), "{words}");
    assert_eq!(merges(&w), "Merge wave 001-parser|001-parser");
    let merged = w.git(&w.root, &["rev-parse", "main"]);
    assert!(first.out.contains(&merged[..12]), "main is the first merge");
    let text = std::fs::read_to_string(w.root.join("src/new.rs")).unwrap();
    assert!(text.contains(WAVES[0]), "{text}");
    is_clean(&w);
}
