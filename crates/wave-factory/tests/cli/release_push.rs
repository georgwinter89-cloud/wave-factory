//! The moments around the push: what is not out is taken back, what may be out stays, and a tag of somebody else's is
//! never touched.

use crate::harness::{World, finish, pid_in, send, send_to_group, spawn, wait_for};
use crate::release::{RELEASE, Site};
use crate::release_safety::PUBLISH;
use std::os::unix::process::CommandExt;

/// git, but `push` reports an error after the remote has taken everything.
fn breaks_after_the_push(w: &World, then: &str) {
    w.fake_git(&format!(
        "case \" $* \" in *' push --porcelain '*) \"$GIT\" \"$@\"; exit 128;; {then} esac"
    ));
}

#[test]
fn a_push_that_went_through_and_reported_an_error_goes_on() {
    let s = Site::new("[release]\n");
    breaks_after_the_push(&s.w, "");
    s.w.run(&PUBLISH)
        .expect(0, &["the push reported an error", "released v0.2.0"]);
    assert_eq!(s.w.git(&s.remote, &["tag"]), "v0.2.0");
}

#[test]
fn a_push_nobody_knows_the_end_of_is_not_taken_back() {
    let s = Site::new("[release]\n");
    breaks_after_the_push(&s.w, "*' ls-remote '*) exit 128;;");
    let ran = s.w.run(&PUBLISH).expect(
        1,
        &[
            "it is not known whether v0.2.0 is out",
            "Do not publish again",
            "git ls-remote",
            "git push --atomic origin",
            "gh release create v0.2.0",
            "git tag --delete v0.2.0 && git reset --keep",
        ],
    );
    assert!(!ran.err.contains("nothing was published"), "{}", ran.err);
    let root = &s.w.root;
    for name in ["refs/heads/main", "refs/tags/v0.2.0"] {
        assert_eq!(
            s.w.git(root, &["rev-parse", name]),
            s.w.git(&s.remote, &["rev-parse", name]),
            "{name}"
        );
    }
    assert_eq!(s.gh(), "");
}

/// The far side has everything and still works on it when the line here is cut.
#[test]
fn a_push_that_is_stopped_while_the_remote_works_is_not_taken_back() {
    let s = Site::new("[release]\n");
    let remotes = s.w.dir.path().join("remotes");
    s.w.fake(
        "ssh",
        &format!(
            "[ \"$1\" = -G ] && echo hostname github.example && exit 0\nfor last; do :; done\n\
             cd '{}' && exec perl -MPOSIX -e 'exit 0 if fork; POSIX::setsid(); exec @ARGV' sh -c \"$last\" 2>/dev/null",
            remotes.display()
        ),
    );
    let (pid, go) = (s.w.dir.path().join("pid"), s.w.dir.path().join("go"));
    let hook = s.remote.join("hooks/pre-receive");
    s.w.script(
        &hook,
        &format!(
            "cat > /dev/null; echo $$ > '{}'; {}",
            pid.display(),
            crate::harness::until(go.to_str().unwrap())
        ),
    );
    let mut publish = s.w.program(&s.w.root, &PUBLISH);
    publish.process_group(0);
    let child = spawn(&mut publish);
    pid_in(&pid);
    send_to_group(child.id(), "INT");
    let ran = finish(child).expect(130, &["it is not known whether v0.2.0 is out"]);
    assert!(!ran.err.contains("nothing was published"), "{}", ran.err);
    let here = s.w.git(&s.w.root, &["rev-parse", "v0.2.0", "main"]);
    std::fs::write(&go, "").unwrap();
    let there = wait_for("the tag at the remote", || {
        let there = s.w.git(&s.remote, &["for-each-ref", "refs/tags"]);
        (!there.is_empty()).then(|| s.w.git(&s.remote, &["rev-parse", "v0.2.0", "main"]))
    });
    assert_eq!(here, there, "the version is out, and here is its record");
}

#[test]
fn a_remote_that_says_no_has_nothing_and_everything_is_taken_back() {
    let s = Site::new(RELEASE);
    s.w.script(
        &s.remote.join("hooks/pre-receive"),
        "echo not today; exit 1",
    );
    let before = s.state();
    s.w.run(&PUBLISH)
        .expect(1, &["not today", "nothing was published"]);
    assert_eq!(s.state(), before);
}

#[test]
fn a_release_stopped_while_it_commits_or_asks_the_push_hook_is_taken_back() {
    for (hook, then) in [("pre-commit", "sleep 1"), ("pre-push", "sleep 1; exit 1")] {
        let s = Site::new("[release]\n");
        let pid = s.w.dir.path().join("pid");
        s.w.hook(hook, &format!("echo $$ > '{}'; {then}", pid.display()));
        let before = s.state();
        let child = s.w.start(&PUBLISH);
        pid_in(&pid);
        send(child.id(), "TERM");
        finish(child).expect(143, &["nothing was published", "stopped by TERM"]);
        assert_eq!(s.state(), before, "{hook}");
    }
}

#[test]
fn a_commit_that_comes_just_before_the_push_stays_here() {
    let s = Site::new("[release]\n");
    s.w.fake_git(
        "case \" $* \" in *' push --porcelain '*) \"$GIT\" commit --quiet --allow-empty -m Late;; esac",
    );
    s.w.run(&PUBLISH).expect(0, &[]);
    let at = |name: &str| s.w.git(&s.remote, &["rev-parse", name]);
    assert_eq!(at("refs/heads/main"), at("v0.2.0^{commit}"));
    let here = s.w.git(&s.w.root, &["log", "-1", "--format=%s"]);
    assert_eq!(here, "Late");
}

#[test]
fn a_tag_of_somebody_else_s_stays() {
    let during_the_build = Site::new("[release]\nbuild = \"git tag v0.2.0\"\n");
    let just_before = Site::new("[release]\n");
    just_before
        .w
        .fake_git("case \" $* \" in *' tag --annotate '*) \"$GIT\" -C \"$2\" tag v0.2.0;; esac");
    for s in [during_the_build, just_before] {
        let root = &s.w.root;
        let main = s.w.git(root, &["rev-parse", "main"]);
        s.w.run(&PUBLISH)
            .expect(1, &["somebody has made the tag v0.2.0 meanwhile"]);
        s.w.git(root, &["rev-parse", "v0.2.0"]);
        assert_eq!(s.w.git(root, &["rev-parse", "main"]), main);
        assert_eq!(s.w.git(&s.remote, &["tag"]), "");
    }
}

#[test]
fn only_the_release_s_own_tag_goes_out() {
    let s = Site::new("[release]\n");
    let root = &s.w.root;
    s.w.git(root, &["config", "push.followTags", "true"]);
    s.w.git(root, &["tag", "--annotate", "-m", "Mine", "private-note"]);
    s.w.run(&PUBLISH).expect(0, &[]);
    assert_eq!(s.w.git(&s.remote, &["tag"]), "v0.2.0");
}

#[test]
fn a_version_that_git_does_not_commit_does_not_go_out() {
    let s = Site::new("[release]\n");
    let mark = ["update-index", "--skip-worktree", "Cargo.toml"];
    s.w.git(&s.w.root, &mark);
    let before = s.state();
    s.w.run(&PUBLISH).expect(
        1,
        &["did not take the new version", "nothing was published"],
    );
    assert_eq!(s.state(), before);
}

#[test]
fn a_version_file_behind_a_link_is_refused() {
    let s = Site::new("[release]\nversion_file = \"V.toml\"\n");
    let outside = s.w.dir.path().join("V.toml");
    let text = "[package]\nversion = \"0.1.0\"\n";
    std::fs::write(&outside, text).unwrap();
    std::os::unix::fs::symlink(&outside, s.w.root.join("V.toml")).unwrap();
    s.w.commit("A link");
    crate::release::gated(&s.w);
    s.w.run(&PUBLISH).expect(1, &["leads through the link"]);
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), text);
}

#[test]
fn a_path_that_is_not_plain_is_the_same_file() {
    let s = Site::new("[release]\nversion_file = \"./Cargo.toml\"\nnotes = \".//CHANGELOG.md\"\n");
    s.w.run(&PUBLISH).expect(0, &["released v0.2.0"]);
}

#[test]
fn the_owner_s_words_are_scanned_before_anything_is_set() {
    let s = Site::new("[release]\nforbid = [\"alice@home\"]\n");
    let token = format!("gh{}_{}", "p", "a1B2c3D4".repeat(5));
    let before = s.state();
    for (said, name) in [(&token[..], "GitHub token"), ("ask alice@home", "forbid")] {
        let ran =
            s.w.run(&["release", "publish", "0.2.0", "--owner-said", said])
                .expect(1, &["--owner-said has something", name]);
        assert!(!format!("{}{}", ran.out, ran.err).contains(said));
        assert_eq!(s.state(), before);
    }
}
