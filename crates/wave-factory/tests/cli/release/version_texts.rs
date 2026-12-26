//! Texts that name the tag to install by, such as a README: a release raises it in the same commit as the version files.

use super::version_files::{site, steps, text};
use super::{Site, gated};
use crate::harness::{finish, pid_in, send};
use crate::release_safety::PUBLISH;

const DRY: [&str; 3] = ["release", "dry", "0.2.0"];
const GUIDE: &str = "docs/install.txt";

/// Every form that a release knows, and beside it what it must leave alone, with both kinds of line ends.
fn readme(tag: &str) -> String {
    format!(
        "# Parser 0.1.0\r\n\r\n    cargo install --git https://github.example/alice/parser --tag {tag} parser\r\n\n\
         Or with `--tag={tag}`, and without a word more: --tag {tag}.\n\n```toml\n\
         parser = {{ git = \"https://github.example/alice/parser\", tag = \"{tag}\" }}\n\
         dependencies.parser.tag\t=  '{tag}'\n```\n\n\
         Not these: v0.1.0, parser = \"0.1.0\", image_tag = \"v0.1.0\", my-tag = \"v0.1.0\", tag = \"nightly\", \
         tag = \"v0.1.0 or later\", --tag v<version>, --tag parser-v0.1.0, --stage v0.1.0 \u{e4}\u{f6}"
    )
}

fn guide(tag: &str) -> String {
    format!("cargo install --tag {tag} --git https://github.example/alice/parser")
}

/// A project with a README and a guide in `version_texts`; `more` goes into `[release]`.
fn with_texts(more: &str, readme: &str, guide: &str) -> Site {
    let texts = format!("version_texts = [\"README.md\", \"./{GUIDE}\"]\n{more}");
    let s = site(&texts, "0.1.0", "0.1.0");
    s.w.write("README.md", readme);
    s.w.write(GUIDE, guide);
    s.w.commit("How to install it");
    gated(&s.w);
    s
}

fn old(more: &str) -> Site {
    with_texts(more, &readme("v0.1.0"), &guide("v0.1.0"))
}

#[test]
fn dry_counts_the_places_and_publish_raises_them_in_the_same_commit() {
    let s = old("");
    let before = s.state();
    let ran = s.w.run(&DRY).expect(0, &["GREEN"]);
    let shown = steps(&ran);
    assert_eq!(
        shown[3..],
        [
            "set the version in README.md, in 5 places",
            &format!("set the version in {GUIDE}, in 1 place"),
            "set the version in Cargo.lock",
            "commit that",
        ]
    );
    assert_eq!(s.state(), before);
    assert_eq!(text(&s, "README.md"), readme("v0.1.0"));
    s.w.run(&PUBLISH).expect(0, &["released v0.2.0"]);
    assert_eq!(text(&s, "README.md"), readme("v0.2.0"));
    assert_eq!(text(&s, GUIDE), guide("v0.2.0"));
    let root = &s.w.root;
    let names = s.w.git(root, &["diff", "--name-only", "main^", "main"]);
    assert_eq!(
        names,
        format!(
            "Cargo.lock\nCargo.toml\nREADME.md\n{GUIDE}\nplugin/.claude-plugin/plugin.json\ntool/Cargo.toml"
        )
    );
    assert_eq!(s.w.git(root, &["status", "--porcelain"]), "");
}

/// Somebody has raised a text by hand, all of it or a part.
#[test]
fn what_has_the_new_version_already_is_left_alone() {
    let half = guide("v0.2.0") + "\n" + &guide("v0.1.0");
    let s = with_texts("", &readme("v0.2.0"), &half);
    let ran = s.w.run(&DRY).expect(0, &["GREEN"]);
    let shown = steps(&ran);
    assert_eq!(
        shown[3..5],
        [
            "README.md has this version already",
            &format!("set the version in {GUIDE}, in 1 place"),
        ]
    );
    s.w.run(&PUBLISH).expect(0, &["released v0.2.0"]);
    assert_eq!(text(&s, "README.md"), readme("v0.2.0"));
    let both = guide("v0.2.0") + "\n" + &guide("v0.2.0");
    assert_eq!(text(&s, GUIDE), both);
}

/// All of it was raised by hand: there is nothing to commit.
#[test]
fn texts_and_version_files_that_are_all_new_need_no_commit() {
    let s = old("");
    let ran = s.w.run(&["release", "dry", "0.1.0"]).expect(0, &["GREEN"]);
    let shown = steps(&ran);
    assert_eq!(
        shown[3..],
        [
            "README.md has this version already",
            &format!("{GUIDE} has this version already"),
            "no commit, because there is nothing to set",
        ]
    );
}

#[test]
fn what_fails_after_the_texts_were_set_takes_them_back() {
    let red = old("build = \"! grep -q v0.2.0 README.md\"\n");
    let refused = old("");
    let hook = refused.remote.join("hooks/pre-receive");
    refused.w.script(&hook, "echo not today; exit 1");
    let marked = old("");
    let mark = ["update-index", "--skip-worktree", GUIDE];
    marked.w.git(&marked.w.root, &mark);
    let marked_lock = old("");
    let mark = ["update-index", "--skip-worktree", "Cargo.lock"];
    marked_lock.w.git(&marked_lock.w.root, &mark);
    let no_lock_file = old("");
    no_lock_file.w.cargo_that_cannot_update("no such package");
    for (s, why) in [
        (red, "the release build is red"),
        (refused, "not today"),
        (marked, "git did not take the new version in docs/install"),
        (
            marked_lock,
            "git did not take the new version in Cargo.lock",
        ),
        (no_lock_file, "no such package"),
    ] {
        let before = s.state();
        let words = [why, "nothing was published, and the checkout is as it was"];
        s.w.run(&PUBLISH).expect(1, &words);
        assert_eq!(s.state(), before, "{why}");
        assert_eq!(text(&s, "README.md"), readme("v0.1.0"), "{why}");
        assert_eq!(text(&s, GUIDE), guide("v0.1.0"), "{why}");
        assert!(text(&s, "Cargo.lock").contains("0.1.0"), "{why}");
    }
}

#[test]
fn a_stop_in_the_build_takes_the_texts_back() {
    let s = old("build = \"grep -q v0.2.0 README.md && echo $$ > target/pid; sleep 60\"\n");
    std::fs::create_dir(s.w.root.join("target")).unwrap();
    let before = s.state();
    let child = s.w.start(&PUBLISH);
    pid_in(&s.w.root.join("target/pid"));
    send(child.id(), "TERM");
    finish(child).expect(143, &["stopped by TERM", "the checkout is as it was"]);
    assert_eq!(s.state(), before);
    assert_eq!(text(&s, "README.md"), readme("v0.1.0"));
}

#[test]
fn a_change_to_a_text_during_the_build_does_not_go_out_and_stays() {
    let s = old("build = \"echo mine >> README.md\"\n");
    let before = s.w.git(&s.remote, &["show-ref"]);
    s.w.run(&PUBLISH).expect(
        1,
        &[
            "README.md was changed while the release was made",
            "README.md holds a change of somebody else",
        ],
    );
    assert_eq!(s.w.git(&s.remote, &["show-ref"]), before);
    assert!(text(&s, "README.md").ends_with("mine\n"));
    assert_eq!(text(&s, GUIDE), guide("v0.1.0"));
}
