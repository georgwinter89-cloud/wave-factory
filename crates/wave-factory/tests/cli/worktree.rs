use crate::harness::{PLAIN, World, finish, write};
use std::path::PathBuf;

mod half_made;

const WAVE: &str = "001-parser";

#[test]
fn a_lane_gets_a_folder_a_branch_and_its_mark() {
    let w = World::new(PLAIN);
    let start = w.git(&w.root, &["rev-parse", "HEAD"]);
    w.run_as_agent(&w.root, &["worktree", "add", "PA", WAVE, &start])
        .expect(0, &["lane/PA-001-parser"]);
    let lane = w.worktree(WAVE, "PA");
    assert_eq!(
        w.git(&lane, &["branch", "--show-current"]),
        "lane/PA-001-parser"
    );
    assert_eq!(
        std::fs::read_to_string(lane.join(".lane")).unwrap(),
        "wave=001-parser\nid=PA\n"
    );
    assert_eq!(
        w.git(&lane, &["status", "--porcelain"]),
        "",
        "git does not see the mark"
    );

    w.run(&["worktree", "add", "IN", WAVE, "main", "--integrator"])
        .expect(0, &["int/001-parser"]);
    w.run_in(&lane, &["worktree", "add", "PB", WAVE, "main"])
        .expect(0, &[]);
    assert!(
        w.worktree(WAVE, "PB").is_dir(),
        "beside the others, also when made from inside one"
    );
}

#[test]
fn adding_again_says_so_and_changes_nothing() {
    let w = World::new(PLAIN);
    let add = ["worktree", "add", "PA", WAVE, "main"];
    w.run(&add).expect(0, &[]);
    let lane = w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "");
    let head = w.commit_in(&lane, "Work");
    w.run(&add).expect(0, &["there already"]);
    assert_eq!(w.git(&lane, &["rev-parse", "HEAD"]), head);
}

#[test]
fn a_folder_in_the_way_is_refused() {
    let w = World::new(PLAIN);
    let lane = w.worktree(WAVE, "PA");
    std::fs::create_dir_all(&lane).unwrap();
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(1, &["no worktree of this project"]);
    std::fs::remove_dir(&lane).unwrap();
    w.git(
        &w.root,
        &[
            "worktree",
            "add",
            "--quiet",
            lane.to_str().unwrap(),
            "-b",
            "other",
        ],
    );
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(1, &["the branch other, not on lane/PA-001-parser"]);
}

#[test]
fn a_branch_that_is_there_goes_on_only_from_the_same_start() {
    let w = World::new(PLAIN);
    w.git(&w.root, &["branch", "lane/PA-001-parser"]);
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &["checked out again"]);
    // The folder is gone, the branch has work of its own: that work goes on.
    let lane = w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "");
    let work = w.commit_in(&lane, "Work");
    let folder = lane.to_str().unwrap();
    w.git(&w.root, &["worktree", "remove", "--force", folder]);
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &["checked out again"]);
    assert_eq!(w.git(&lane, &["rev-parse", "HEAD"]), work);

    w.git(&w.root, &["branch", "lane/PB-001-parser"]);
    w.write("src/more.rs", "");
    w.commit("Main moves on");
    w.run(&["worktree", "add", "PB", WAVE, "main"])
        .expect(1, &["does not come from main"]);
}

#[test]
fn a_worktree_whose_folder_was_deleted_is_named_set_up_again_or_cleared() {
    let w = World::new(PLAIN);
    let add = ["worktree", "add", "PA", WAVE, "main"];
    w.run(&add).expect(0, &[]);
    let lane = w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "");
    let work = w.commit_in(&lane, "Work");
    std::fs::remove_dir_all(&lane).unwrap();
    w.run(&["worktree", "list"])
        .expect(0, &["001-parser PA", "its folder was deleted"]);
    w.run(&add).expect(0, &["checked out again"]);
    assert_eq!(w.git(&lane, &["rev-parse", "HEAD"]), work);
    assert!(lane.join(".lane").exists());

    std::fs::remove_dir_all(&lane).unwrap();
    w.run(&["worktree", "remove", WAVE])
        .expect(0, &["cleared git's entry", "lane/PA-001-parser stays"]);
    let known = w.git(&w.root, &["worktree", "list"]);
    assert_eq!(known.lines().count(), 1, "{known}");
    assert_eq!(w.git(&w.root, &["rev-parse", "lane/PA-001-parser"]), work);
    w.run(&["worktree", "list"])
        .expect(0, &["no lane has a worktree"]);
}

#[test]
fn a_folder_that_came_back_without_its_checkout_is_no_worktree() {
    let w = World::new(PLAIN);
    let add = ["worktree", "add", "PA", WAVE, "main"];
    w.run(&add).expect(0, &[]);
    let lane = w.worktree(WAVE, "PA");
    std::fs::remove_dir_all(&lane).unwrap();
    // A build that still ran writes once more.
    write(&lane.join("target/late"), "");
    let words = ["no checkout any more", "move the folder away"];
    w.run(&add).expect(1, &words);
    assert!(!lane.join(".lane").exists());
    w.run(&["worktree", "list"]).expect(0, &words);
    w.run(&["worktree", "remove", WAVE]).expect(1, &words);
    std::fs::remove_dir_all(&lane).unwrap();
    w.run(&add).expect(0, &["checked out again"]);
}

#[test]
fn worktrees_on_a_disk_that_is_away_are_not_forgotten() {
    let w = World::new(PLAIN);
    let add = ["worktree", "add", "PA", WAVE, "main"];
    w.run(&add).expect(0, &[]);
    let lane = w.worktree(WAVE, "PA");
    write(&lane.join("src/new.rs"), "");
    w.git(&lane, &["add", "src/new.rs"]);
    let all = lane.parent().unwrap();
    let away = w.dir.path().join("away");
    std::fs::rename(all, &away).unwrap();
    w.run(&add)
        .expect(1, &["parser-wt is missing", "not mounted"]);
    w.run(&["worktree", "remove", WAVE])
        .expect(1, &["parser-wt is missing"]);
    std::fs::rename(&away, all).unwrap();
    assert_eq!(w.git(&lane, &["status", "--porcelain"]), "A  src/new.rs");
}

#[test]
fn a_lane_no_plan_names_is_said_to_be_one() {
    let w = World::new(PLAIN);
    w.plan(WAVE, "small", &[("PA", "src/")]).expect(0, &[]);
    let add = |id: &str, wave: &str| w.run(&["worktree", "add", id, wave, "main"]).expect(0, &[]);
    assert!(!add("PA", WAVE).out.contains("note:"));
    for (id, wave) in [("PB", WAVE), ("PA", "001-parsr")] {
        let said = add(id, wave).out;
        let note = format!("no plan of a wave {wave} has {id}");
        assert!(said.contains(&note), "{said}");
    }
}

#[test]
fn wrong_names_are_wrong_use() {
    let w = World::new(PLAIN);
    w.run(&["worktree", "add", "pa", WAVE, "main"])
        .expect(2, &["lane id"]);
    w.run(&["worktree", "add", "PA", "../x", "main"])
        .expect(2, &["wave name"]);
    w.run(&["worktree", "add", "PA", WAVE, "nowhere"])
        .expect(2, &["no commit"]);
    w.run(&["worktree", "add", "PA", WAVE, "main", "--integrator"])
        .expect(2, &["belong together"]);
    w.run(&["worktree", "add", "IN", WAVE, "main"])
        .expect(2, &["belong together"]);
}

#[test]
fn only_merged_and_clean_worktrees_are_removed() {
    let w = World::new(PLAIN);
    for id in ["PA", "PB", "PC", "PD"] {
        w.run(&["worktree", "add", id, WAVE, "main"]).expect(0, &[]);
    }
    w.run(&["worktree", "add", "PA", "002-other", "main"])
        .expect(0, &[]);
    for id in ["PA", "PB", "PC"] {
        let lane = w.worktree(WAVE, id);
        write(&lane.join(format!("src/{id}.rs")), "");
        w.commit_in(&lane, "Work");
    }
    for id in ["PA", "PB"] {
        w.git(
            &w.root,
            &[
                "merge",
                "--quiet",
                "--no-ff",
                "--no-edit",
                &format!("lane/{id}-001-parser"),
            ],
        );
    }
    write(&w.worktree(WAVE, "PB").join("src/PB.rs"), "changed");
    write(
        &w.worktree(WAVE, "PA").join("target/built"),
        "ignored files are not in the way",
    );

    let list = w.run(&["worktree", "list"]).expect(0, &["002-other PA"]);
    assert_eq!(
        list.out.matches("can be removed").count(),
        1,
        "{}",
        list.out
    );
    let ran = w.run(&["worktree", "remove", WAVE]).expect(1, &[]);
    let said = |id: &str| {
        ran.out
            .lines()
            .find(|l| l.contains(&format!("{WAVE}-{id}")))
            .unwrap()
            .to_string()
    };
    assert!(said("PA").contains("removed"));
    assert!(said("PB").contains("uncommitted changes"));
    assert!(said("PC").contains("commits that are not in main"));
    // Fresh: part of main, but only because its agent has not committed yet.
    assert!(said("PD").contains("no commit of its own yet"));
    let there = |wave: &str, id: &str| w.worktree(wave, id).exists();
    assert!(!there(WAVE, "PA") && there(WAVE, "PB") && there(WAVE, "PC") && there(WAVE, "PD"));
    assert!(there("002-other", "PA"));
    w.run(&["worktree", "remove", "009-none"])
        .expect(1, &["has no worktree"]);
}

#[test]
fn lanes_that_start_at_the_same_moment_all_get_their_worktree() {
    let w = World::new(PLAIN);
    let ids: Vec<String> = (0..8).map(|n| format!("P{n}")).collect();
    let started: Vec<_> = ids
        .iter()
        .map(|id| w.start(&["worktree", "add", id, WAVE, "main"]))
        .collect();
    for child in started {
        finish(child).expect(0, &[]);
    }
    for id in &ids {
        assert_eq!(
            w.git(&w.worktree(WAVE, id), &["status", "--porcelain"]),
            "",
            "{id}"
        );
    }
}

/// A lane whose wave is merged, with nothing left to commit.
fn merged_lane(w: &World) -> PathBuf {
    let lane = w.finished_wave(WAVE, "src/new.rs");
    w.run(&["merge", WAVE, "--owner-said", "yes"])
        .expect(0, &[]);
    lane
}

#[test]
fn a_worktree_with_ignored_files_of_its_own_stays() {
    let w = World::new(PLAIN);
    w.write(".gitignore", "target/\n*.db\n.env\nCargo.lock\n/data/\n");
    w.write("tools/Cargo.toml", "[package]\n");
    w.write("notes/a.md", "");
    w.commit("Ignore more");
    let lane = merged_lane(&w);
    // What cargo makes again is not in the way, and what looks like it is.
    for file in ["target/a", "tools/target/a", "tools/Cargo.lock"] {
        write(&lane.join(file), "");
    }
    for file in ["test.db", "data/answers.json", "notes/target/a"] {
        write(&lane.join(file), "");
        w.run(&["worktree", "remove", WAVE]).expect(
            1,
            &[
                "files that git ignores",
                file.split_once('/').map_or(file, |(f, _)| f),
            ],
        );
        assert!(lane.join(file).exists());
        std::fs::remove_file(lane.join(file)).unwrap();
        let folder = lane.join(file);
        if file.contains('/') {
            std::fs::remove_dir(folder.parent().unwrap()).unwrap();
        }
    }
    w.run(&["worktree", "remove", WAVE]).expect(0, &["removed"]);
    assert!(!lane.exists());
}

#[test]
fn an_agent_s_own_folder_beside_the_worktrees_is_no_lane_s() {
    let w = World::new(PLAIN);
    let lane = merged_lane(&w);
    // As the workflow tells a checker to: a folder of its own, and a copy of the commit in it.
    let own = lane.parent().unwrap().join("tmp.Ab12Cd");
    write(&own.join("x.log"), "");
    let copy = own.join("copy");
    let add = ["worktree", "add", "--quiet", "--detach"];
    w.git(&lane, &[&add[..], &[copy.to_str().unwrap()]].concat());
    let list = w.run(&["worktree", "list"]).expect(0, &[]);
    assert!(!list.out.contains("tmp."), "{}", list.out);
    w.run(&["worktree", "remove", WAVE]).expect(0, &["removed"]);
    assert!(own.join("x.log").exists() && copy.join("src").exists());
}

/// `init` ran on another computer, and the project's own .gitignore does not name the folder the agents build in.
#[test]
fn builds_at_the_root_of_a_lane_stay_out_of_git_in_a_clone_too() {
    let w = World::new("");
    w.write(".gitignore", "");
    w.commit("Ignore nothing");
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(0, &[]);
    let lane = w.worktree("001-parser", "PA");
    write(&lane.join("target/debug/parser"), "large");
    assert_eq!(w.git(&lane, &["status", "--porcelain"]), "");
}
