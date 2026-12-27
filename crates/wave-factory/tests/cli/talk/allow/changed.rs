//! A file that another lane has changed is not allowed, whether that lane has committed it or not.

use super::{WAVE, allow, refused, world};
use crate::harness::{World, write};
use std::path::PathBuf;

fn start(w: &World, id: &str, from: &str) -> PathBuf {
    w.run(&["worktree", "add", id, WAVE, from]).expect(0, &[]);
    w.worktree(WAVE, id)
}

#[test]
fn what_another_lane_has_changed_is_refused() {
    let w = world();
    w.write(
        "src/moved.rs",
        "pub fn moved() {\n    // enough lines\n    // to be known again\n}\n",
    );
    w.write("src/taken.rs", "pub fn taken() {}\n");
    w.commit("More files");
    // The wave begins at the commit that it was planned from, so it is planned after them.
    super::plan(&w);
    let pb = start(&w, "PB", "main");
    let git = |args: &[&str]| w.git(&pb, args);
    write(&pb.join("src/committed.rs"), "pub fn new() {}\n");
    git(&["mv", "src/moved.rs", "src/there.rs"]);
    w.commit_in(&pb, "PB: a file");
    write(&pb.join("src/lib.rs"), "pub fn edited() {}\n");
    write(&pb.join("src/staged.rs"), "pub fn staged() {}\n");
    git(&["add", "src/staged.rs"]);
    write(&pb.join("new folder/in/größe.rs"), "pub fn new() {}\n");
    git(&["rm", "--quiet", "src/taken.rs"]);
    // One that it only shares, and one that nobody has in the plan.
    write(&pb.join("src/both.rs"), "pub fn both() {}\n");
    for file in [
        "src/committed.rs",
        "src/moved.rs",
        "src/there.rs",
        "src/lib.rs",
        "src/staged.rs",
        "new folder/in/größe.rs",
        "src/taken.rs",
        "src/both.rs",
    ] {
        let words = format!("`{file}`: lane PB has changed it");
        refused(&w, "PA", file, 1, &[&words, "Nothing was allowed"]);
    }
    // A folder there, a file here.
    let words = "lane PB has changed `new folder/in/größe.rs`";
    refused(&w, "PA", "new folder/in", 1, &[words]);
    // A repository of its own in the worktree, of which git names the folder alone.
    let own = pb.join("vendor/x");
    write(&own.join("a.rs"), "pub fn a() {}\n");
    w.git(&own, &["init", "--quiet"]);
    w.commit_in(&own, "A file");
    let words = "`vendor/x/a.rs`: lane PB has changed `vendor/x";
    refused(&w, "PA", "vendor/x/a.rs", 1, &[words]);
    allow(&w, "PA", &["src/free.rs"]).expect(0, &[]);
}

/// What the lane before it did is not its own work, and what the lane itself did is no hindrance.
#[test]
fn a_lane_that_comes_after_another_has_changed_only_its_own() {
    let w = world();
    let pa = start(&w, "PA", "main");
    write(&pa.join("docs/of-pa.md"), "x\n");
    let head = w.commit_in(&pa, "PA: a page");
    let re = start(&w, "RE", &head);
    allow(&w, "PA", &["docs/of-pa.md"]).expect(0, &[]);
    write(&re.join("docs/of-re.md"), "x\n");
    w.commit_in(&re, "RE: a page");
    refused(&w, "PA", "docs/of-re.md", 1, &["lane RE has changed it"]);
    write(&pa.join("docs/more.md"), "x\n");
    refused(&w, "RE", "docs/more.md", 1, &["lane PA has changed it"]);
}

/// "Nobody knows" is no "nobody has".
#[test]
fn where_git_cannot_tell_nothing_is_allowed() {
    let w = world();
    let pb = start(&w, "PB", "main");
    let cannot = "nothing was allowed, because nobody can say what lane PB has changed";
    w.git(&pb, &["switch", "--quiet", "--detach"]);
    refused(
        &w,
        "PA",
        "docs/a.md",
        1,
        &[cannot, "is on no branch, not on lane/PB-001-parser"],
    );
    w.git(&pb, &["switch", "--quiet", "lane/PB-001-parser"]);
    allow(&w, "PA", &["docs/first.md"]).expect(0, &[]);

    for asked in ["status", "diff"] {
        w.fake_git(&format!(
            "for a in \"$@\"; do [ \"$a\" = {asked} ] && echo 'fatal: a broken object' >&2 && exit 128; done"
        ));
        refused(&w, "PA", "docs/a.md", 2, &[cannot, "a broken object"]);
    }
    w.fake_git("");
    let gone = pb.with_extension("gone");
    std::fs::rename(&pb, &gone).unwrap();
    refused(&w, "PA", "docs/a.md", 1, &[cannot, "but not its worktree"]);
    std::fs::rename(&gone, &pb).unwrap();
    allow(&w, "PA", &["docs/a.md"]).expect(0, &[]);
}
