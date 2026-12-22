//! What a merge must not do: take a commit no gate has seen, lose a file, or call something a merge that is none.

use crate::harness::{PLAIN, World, finish, finish_within, first_word, pid_in, send, until, write};
use crate::merge::{merge, refused, state};

const WAVE: &str = "001-parser";
const BRANCH: &str = "lane/PA-001-parser";

/// Main is a merge of these two, and names the wave.
#[track_caller]
fn is_merged(w: &World, main: &str, head: &str) {
    assert_eq!(
        w.git(&w.root, &["log", "-1", "--format=%P"]),
        format!("{main} {head}")
    );
    let named = w.git(
        &w.root,
        &["log", "-1", "--format=%(trailers:key=Wave,valueonly)"],
    );
    assert_eq!(named, WAVE);
    assert_eq!(w.git(&w.root, &["status", "--porcelain"]), "");
}

fn heads(w: &World) -> (String, String) {
    let of = |name: &str| w.git(&w.root, &["rev-parse", &format!("refs/heads/{name}")]);
    (of("main"), of(BRANCH))
}

#[test]
fn a_commit_that_comes_after_the_check_is_not_merged() {
    let w = World::new(PLAIN);
    let lane = w.finished_wave(WAVE, "src/new.rs");
    let (main, head) = heads(&w);
    // Somebody commits on the branch at the very moment git is asked to merge.
    w.fake_git(&format!(
        "case \" $* \" in *' merge --no-ff '*) \"$GIT\" -C '{}' commit --quiet --allow-empty -m 'Never gated';; esac",
        lane.display()
    ));
    merge(&w).expect(0, &[&head[..12]]);
    is_merged(&w, &main, &head);
    assert_ne!(
        heads(&w).1,
        head,
        "the late commit is there, and only there"
    );
}

#[test]
fn a_tag_with_the_branch_s_name_is_not_taken_for_it() {
    let w = World::new(PLAIN);
    w.finished_wave(WAVE, "src/new.rs");
    let (main, head) = heads(&w);
    w.git(&w.root, &["tag", BRANCH, "main"]);
    merge(&w).expect(0, &[]);
    is_merged(&w, &main, &head);
}

#[test]
fn the_user_s_settings_for_merges_change_nothing() {
    for (key, value) in [
        ("merge.log", "true"),
        ("branch.main.mergeOptions", "--no-commit"),
        ("branch.main.mergeOptions", "--squash"),
        ("branch.main.mergeOptions", "--strategy=ours"),
        ("merge.ff", "only"),
        ("pull.twohead", "ours"),
        ("diff.algorithm", "patience"),
    ] {
        let w = World::new(PLAIN);
        w.finished_wave(WAVE, "src/new.rs");
        let (main, head) = heads(&w);
        w.git(&w.root, &["config", key, value]);
        merge(&w).expect(0, &[]);
        is_merged(&w, &main, &head);
        assert!(w.root.join("src/new.rs").exists(), "{key} = {value}");
    }
}

#[test]
fn a_merge_commit_without_its_wave_is_taken_back() {
    let w = World::new(PLAIN);
    w.finished_wave(WAVE, "src/new.rs");
    w.hook("commit-msg", "echo 'Short and sweet' > \"$1\"");
    refused(&w, &["took the line `Wave: 001-parser`", "as it was"]);
}

#[test]
fn an_ignored_file_in_the_way_is_named_and_kept() {
    for (there, added) in [
        ("local.toml", "local.toml"),
        // A file where the wave has a folder, and a folder where the wave has a file.
        ("cache", "cache/first.txt"),
        ("cache/mine.txt", "cache"),
    ] {
        let w = World::new(PLAIN);
        w.write(".gitignore", "target/\nlocal.toml\ncache\n");
        w.commit("Ignore some");
        w.write(there, "the owner's own\n");
        let lane = w.finished_wave(WAVE, "src/new.rs");
        write(&lane.join(added), "the wave's\n");
        w.git(&lane, &["add", "--force", added]);
        w.git(&lane, &["commit", "--quiet", "-m", "A file"]);
        w.run_in(&lane, &["gate", "a", "--wave", WAVE])
            .expect(0, &[]);
        refused(&w, &["would overwrite", there.split('/').next().unwrap()]);
        let kept = std::fs::read_to_string(w.root.join(there)).unwrap();
        assert_eq!(kept, "the owner's own\n");
        // Out of the way it is no reason any more.
        std::fs::remove_file(w.root.join(there)).unwrap();
        merge(&w).expect(0, &[]);
    }
}

#[test]
fn a_file_main_no_longer_tracks_is_in_the_way_too() {
    let w = World::new(PLAIN);
    w.write("local.toml", "shared\n");
    w.commit("Settings");
    let lane = w.finished_wave(WAVE, "src/new.rs");
    write(&lane.join("local.toml"), "the wave's\n");
    w.commit_in(&lane, "Other settings");
    w.run_in(&lane, &["gate", "a", "--wave", WAVE])
        .expect(0, &[]);
    w.git(&w.root, &["rm", "--quiet", "--cached", "local.toml"]);
    w.write(".gitignore", "target/\nlocal.toml\n");
    w.commit("Settings are everybody's own");
    refused(&w, &["conflicts in local.toml", "as it was"]);
    let kept = std::fs::read_to_string(w.root.join("local.toml")).unwrap();
    assert_eq!(kept, "shared\n");
}

#[test]
fn a_file_that_moves_along_with_a_renamed_folder_does_not_overwrite() {
    // git's default asks (a conflict); with `true` it moves the wave's file without a word.
    for (moves, words) in [
        (
            "conflict",
            ["conflicts in settings/local.toml", "as it was"],
        ),
        ("true", ["would overwrite", "settings/local.toml"]),
    ] {
        let w = World::new(PLAIN);
        w.write("conf/a.toml", "a = 1\n");
        w.write("conf/b.toml", "b = 2\n");
        w.commit("Settings");
        let lane = w.finished_wave(WAVE, "src/new.rs");
        write(&lane.join("conf/local.toml"), "the wave's\n");
        w.commit_in(&lane, "More settings");
        w.run_in(&lane, &["gate", "a", "--wave", WAVE])
            .expect(0, &[]);
        w.git(&w.root, &["mv", "conf", "settings"]);
        w.write(".gitignore", "target/\nsettings/local.toml\n");
        w.commit("Another folder");
        w.write("settings/local.toml", "the owner's own\n");
        w.git(&w.root, &["config", "merge.directoryRenames", moves]);
        refused(&w, &words);
        let kept = std::fs::read_to_string(w.root.join("settings/local.toml")).unwrap();
        assert_eq!(kept, "the owner's own\n", "{moves}");
    }
}

#[test]
fn every_file_of_the_desk_s_that_the_wave_changes_is_named() {
    let w = World::new(PLAIN);
    let lane = w.finished_wave(WAVE, "src/new.rs");
    let steering = [".cargo/config.toml", "dö/AGENTS.md", "factory/OPEN.md"];
    for file in steering {
        write(&lane.join(file), "# x\n");
    }
    w.commit_in(&lane, "Settings");
    w.run_in(&lane, &["gate", "a", "--wave", WAVE])
        .expect(0, &[]);
    let list = format!("the wave changes {}: ", steering.join(", "));
    merge(&w).expect(0, &[&list]);
}

fn change_gate(w: &World, folder: &std::path::Path, from: &str, to: &str) {
    let file = folder.join("wave-factory.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(from));
    write(&file, &text.replace(from, to));
    w.commit_in(folder, "Another gate");
}

#[test]
fn a_wave_that_changes_a_step_still_has_to_pass_main_s() {
    let w = World::new("[[gate.a]]\nname = \"tests\"\nrun = \"test ! -e src/new.rs\"\n");
    w.plan(WAVE, "small", &[("PA", "src/")]).expect(0, &[]);
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
    let lane = w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "");
    change_gate(&w, &lane, "test ! -e src/new.rs", "true");
    let ran = w
        .run_in(&lane, &["gate", "a", "--wave", WAVE])
        .expect(1, &[]);
    for word in [
        "RED: ",
        "steps that this branch does not have",
        "tests (as on main)",
    ] {
        assert!(ran.last_line().contains(word), "{}", ran.last_line());
    }
    refused(&w, &["is red"]);
}

#[test]
fn a_changed_step_that_passes_both_ways_is_named_and_merged() {
    let w = World::new(PLAIN);
    w.finished_wave(WAVE, "src/new.rs");
    let lane = w.worktree(WAVE, "PA");
    change_gate(&w, &lane, "echo tested", "echo tested anew");
    let ran = w
        .run_in(&lane, &["gate", "a", "--wave", WAVE])
        .expect(0, &["tested anew"]);
    assert!(
        ran.last_line().contains("tests (as on main)"),
        "{}",
        ran.last_line()
    );
    merge(&w).expect(0, &["the wave changes wave-factory.toml"]);
}

#[test]
fn a_step_main_got_after_the_gate_ran_is_wanted() {
    let w = World::new(PLAIN);
    let lane = w.finished_wave(WAVE, "src/new.rs");
    let more = "[[gate.a]]\nname = \"lint\"\nrun = \"echo linted\"\n";
    let config = std::fs::read_to_string(w.root.join("wave-factory.toml")).unwrap();
    w.write("wave-factory.toml", &format!("{config}{more}"));
    w.commit("A stricter gate");
    refused(&w, &["did not run main's step \"lint\""]);
    w.run_in(&lane, &["gate", "a", "--wave", WAVE]).expect(
        0,
        &[
            "linted",
            "main's gate has steps that this branch does not have",
        ],
    );
    let ran = merge(&w).expect(0, &[]);
    assert!(
        !ran.out.contains("the wave changes"),
        "main has changed the file, not the wave: {}",
        ran.out
    );
}

#[test]
fn a_part_the_wave_drops_runs_as_on_main() {
    let slow = "[[gate.b]]\nname = \"slow\"\nrun = \"echo slow one\"\n";
    let w = World::new(&format!("{PLAIN}{slow}"));
    w.finished_wave(WAVE, "src/new.rs");
    let lane = w.worktree(WAVE, "PA");
    change_gate(&w, &lane, slow, "");
    w.run_in(&lane, &["gate", "all", "--wave", WAVE])
        .expect(0, &["slow one", "slow (as on main)"]);
    merge(&w).expect(0, &[]);
}

#[test]
fn a_stopped_merge_is_taken_back() {
    for (signal, exit) in [("INT", 130), ("TERM", 143)] {
        let w = World::new(PLAIN);
        w.finished_wave(WAVE, "src/new.rs");
        let pid = w.dir.path().join("pid");
        w.hook(
            "pre-merge-commit",
            &format!("echo $$ > '{}'; {}", pid.display(), until("never")),
        );
        let before = state(&w);
        let child = w.start(&["merge", WAVE, "--owner-said", "Yes"]);
        pid_in(&pid);
        send(child.id(), signal);
        // The hook would go on for 20 s: the signal has to reach git.
        finish_within(child, 15).expect(exit, &["is not merged", "as it was", "stopped by"]);
        w.write("never", "");
        std::fs::remove_file(w.root.join("never")).unwrap();
        assert_eq!(state(&w), before);
        assert!(!w.root.join("src/new.rs").exists());
    }
}

#[test]
fn a_merge_stopped_after_its_commit_is_taken_back() {
    let w = World::new(PLAIN);
    w.finished_wave(WAVE, "src/new.rs");
    let pid = w.dir.path().join("pid");
    w.hook(
        "post-merge",
        &format!("echo $$ > '{}'; {}", pid.display(), until("never")),
    );
    let before = state(&w);
    let child = w.start(&["merge", WAVE, "--owner-said", "Yes"]);
    pid_in(&pid);
    send(child.id(), "TERM");
    finish_within(child, 15).expect(143, &["is not merged", "as it was", "stopped by"]);
    assert_eq!(state(&w), before);
    assert!(!w.root.join("src/new.rs").exists());
}

#[test]
fn what_a_hook_does_to_the_merge_is_noticed() {
    let w = World::new(PLAIN);
    w.finished_wave(WAVE, "src/new.rs");
    w.hook(
        "post-merge",
        "git merge --quit; echo '// more' >> src/lib.rs; git commit --quiet --all --amend --no-edit",
    );
    refused(&w, &["changed the files while git merged"]);
    let main = heads(&w).0;
    w.hook(
        "post-merge",
        "git commit --quiet --allow-empty -m 'By a hook' -m 'Wave: 001-parser'",
    );
    // The hook's commit is somebody's work and stays; the message says how to take all of it back.
    merge(&w).expect(
        2,
        &[
            "git made no merge commit of the two",
            &format!("git reset --keep {main}"),
        ],
    );
}

#[test]
fn the_owner_s_words_bring_no_secret_into_the_history() {
    let w = World::new(&format!("{PLAIN}[release]\nforbid = [\"alice@home\"]\n"));
    w.finished_wave(WAVE, "src/new.rs");
    let token = format!("gh{}_{}", "p", "a1B2c3D4".repeat(5));
    for (said, name) in [(&token[..], "GitHub token"), ("ask alice@home", "forbid")] {
        let before = state(&w);
        let ran = w
            .run(&["merge", WAVE, "--owner-said", said])
            .expect(1, &["--owner-said has something", name]);
        assert!(!ran.err.contains(said), "{}", ran.err);
        assert_eq!(state(&w), before);
    }
}

#[test]
fn a_merge_waits_for_a_release_that_runs() {
    let release = format!(
        "[release]\nbuild = '''echo $$ > target/pid; {}'''\n",
        until("target/go")
    );
    let s = crate::release::Site::new(&release);
    std::fs::create_dir(s.w.root.join("target")).unwrap();
    s.w.finished_wave("002-lists", "src/lists.rs");
    let dry = s.w.start(&["release", "dry", "0.2.0"]);
    pid_in(&s.w.root.join("target/pid"));
    let mut merge = s.w.start(&["merge", "002-lists", "--owner-said", "Yes"]);
    let said = first_word(&mut merge);
    assert!(said.contains("waiting for the release"), "{said}");
    assert!(merge.try_wait().unwrap().is_none(), "it waits");
    s.w.write("target/go", "");
    finish(dry).expect(0, &["GREEN"]);
    finish(merge).expect(0, &["merged lane/PA-002-lists"]);
}
