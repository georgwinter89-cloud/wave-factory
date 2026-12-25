//! An answer about the notes is kept only as long as a new one would say the same: each thing it comes from is changed
//! here in turn, and the stamp has to tell.

use super::super::{Disk, git};
use super::disk::{commit, here};
use super::*;
use crate::computer::Computer;
use crate::gitfiles::GitFiles;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

fn disk() -> Disk {
    let d = Disk::configured();
    for (file, text) in ALL {
        d.write(&d.root().join(file), text);
    }
    commit(&d);
    d
}

fn stamp(d: &Disk) -> String {
    here(d).stamp().expect("a usual project can be told")
}

#[test]
fn everything_the_answer_comes_from_makes_it_old() {
    let d = disk();
    let root = d.root();
    let run = |args: &[&str]| {
        git(&root, args);
    };
    let results = d.project().results();
    let steps: [(&str, &dyn Fn()); 17] = [
        ("a note", &|| {
            d.write(&root.join("factory/SPEC.md"), "# Other\n")
        }),
        ("the config", &|| {
            let file = root.join("wave-factory.toml");
            let text = fs::read_to_string(&file).unwrap();
            fs::write(file, text + "\n# more\n").unwrap();
        }),
        ("a note that `plan` looks at", &|| {
            d.write(&root.join("factory/CONTRACTS.md"), "# Contracts\n")
        }),
        ("a file of the same folder that nobody names here", &|| {
            d.write(&root.join("factory/MORE.md"), "# More\n")
        }),
        ("one that is gone", &|| {
            fs::remove_file(root.join("factory/CONTRACTS.md")).unwrap()
        }),
        ("the mode of a file", &|| {
            let mode = Permissions::from_mode(0o444);
            fs::set_permissions(root.join("factory/OPEN.md"), mode).unwrap()
        }),
        ("another wave file", &|| {
            d.write(&root.join("factory/waves/900-new.json"), "{}")
        }),
        ("the text of a wave file", &|| {
            d.write(&root.join("factory/waves/900-new.json"), "{ }")
        }),
        ("a gate's record", &|| {
            d.write(&results.join("900-new/gate-1.json"), "{}")
        }),
        ("a commit", &|| commit(&d)),
        ("a wave's branch", &|| run(&["branch", "lane/AA-900-new"])),
        ("the branches in one file", &|| run(&["pack-refs", "--all"])),
        ("a branch gone from it", &|| {
            run(&["branch", "-D", "lane/AA-900-new"])
        }),
        ("another branch of the same commit", &|| {
            run(&["checkout", "-q", "-b", "other"])
        }),
        ("a commit after the packing", &|| {
            run(&["commit", "-q", "--allow-empty", "-m", "More"])
        }),
        ("a tag", &|| run(&["tag", "start"])),
        ("a link in the place of a file", &|| {
            let file = root.join("factory/BUILD-RULES.md");
            let real = root.join("factory/real.md");
            fs::rename(&file, &real).unwrap();
            symlink(real, file).unwrap();
        }),
    ];
    let mut before = stamp(&d);
    for (what, change) in steps {
        assert_eq!(stamp(&d), before, "before {what}: nothing has changed");
        change();
        let now = stamp(&d);
        assert_ne!(now, before, "{what}");
        before = now;
    }
    // The records of test runs come every few minutes, and the answer has nothing of them.
    d.write(&results.join("900-new/tests.jsonl"), "{}\n");
    assert_eq!(stamp(&d), before);
}

/// A further worktree has a HEAD of its own, and its branches where the first one has them.
#[test]
fn a_worktree_is_told_apart_from_its_repository() {
    let d = disk();
    let side = d.root().parent().unwrap().join("side");
    let name = side.to_str().unwrap();
    git(&d.root(), &["worktree", "add", "-q", "-b", "side", name]);
    let of = |folder: &std::path::Path| GitFiles::of(folder).unwrap().stamp().unwrap();
    let (main, own) = (of(&d.root()), of(&side));
    git(&side, &["checkout", "-q", "--detach"]);
    assert_eq!(of(&d.root()), main);
    let detached = of(&side);
    assert_ne!(detached, own);
    git(&d.root(), &["branch", "-f", "side", "HEAD"]);
    assert_eq!(of(&side), detached, "the same commit as before");
    git(&d.root(), &["branch", "more"]);
    assert_ne!(of(&side), detached);
}

/// Where nobody can tell, nothing is said: the answer is made anew then.
#[test]
fn what_cannot_be_read_has_no_stamp() {
    let d = disk();
    let git_folder = d.root().join(".git");
    fs::create_dir(git_folder.join("reftable")).unwrap();
    assert_eq!(here(&d).stamp(), None);
    fs::remove_dir(git_folder.join("reftable")).unwrap();
    assert!(here(&d).stamp().is_some());
    fs::remove_file(git_folder.join("HEAD")).unwrap();
    assert_eq!(here(&d).stamp(), None);
    fs::remove_dir_all(git_folder).unwrap();
    assert_eq!(here(&d).stamp(), None);
}
