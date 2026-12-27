//! What goes out is what was checked, and what was not this run's stays as it is.

use crate::harness::{finish, first_word, pid_in, send, until};
use crate::release::{RELEASE, Site};

pub const PUBLISH: [&str; 5] = ["release", "publish", "0.2.0", "--owner-said", "Yes"];
pub const DRY: [&str; 3] = ["release", "dry", "0.2.0"];

fn with_build(line: &str) -> Site {
    Site::new(&format!("[release]\nbuild = '''{line}'''\n"))
}

fn append(s: &Site, path: &str, text: &str) {
    let old = std::fs::read_to_string(s.w.root.join(path)).unwrap();
    s.w.write(path, &format!("{old}{text}"));
}

#[test]
fn a_commit_made_during_the_build_does_not_go_out() {
    for args in [&DRY[..], &PUBLISH] {
        let s = with_build("echo x > src/late.rs; git add src; git commit --quiet -m Late");
        let remote = s.w.git(&s.remote, &["show-ref"]);
        s.w.run(args)
            .expect(1, &["what was checked is", "start again"]);
        assert_eq!(s.w.git(&s.remote, &["show-ref"]), remote);
        assert_eq!(s.w.git(&s.w.root, &["tag"]), "");
        // The commit is somebody's work: it stays, without a trace of the release.
        let root = &s.w.root;
        assert_eq!(s.w.git(root, &["log", "-1", "--format=%s"]), "Late");
        assert_eq!(s.w.git(root, &["status", "--porcelain"]), "");
    }
}

#[test]
fn a_change_to_the_version_file_during_the_build_does_not_go_out() {
    let s = with_build("echo '# mine' >> Cargo.toml");
    let before = s.state();
    s.w.run(&PUBLISH).expect(
        1,
        &[
            "Cargo.toml was changed while the release was made",
            "Cargo.toml holds a change of somebody else",
        ],
    );
    let after = s.state();
    assert_eq!((&after[0], &after[2]), (&before[0], &before[2]));
    assert!(after[3].ends_with("# mine\n"), "the change is not lost");
}

#[test]
fn an_edit_during_a_release_that_sets_no_version_is_kept() {
    let s = with_build("echo '# mine' >> Cargo.toml; exit 1");
    s.w.run(&["release", "publish", "0.1.0", "--owner-said", "Yes"])
        .expect(1, &["the release build is red", "M Cargo.toml"]);
    assert!(s.state()[3].ends_with("# mine\n"));
}

#[test]
fn a_tracked_file_the_build_changes_does_not_go_out() {
    let s = with_build("echo '// built' >> src/lib.rs");
    let before = s.w.git(&s.remote, &["show-ref"]);
    s.w.run(&PUBLISH)
        .expect(1, &["the build changes src/lib.rs", "M src/lib.rs"]);
    assert_eq!(s.w.git(&s.remote, &["show-ref"]), before);
}

/// By its own name, not only by that of the folder it lies in, also when that name is no text.
#[test]
fn a_new_file_the_build_makes_does_not_go_out() {
    let names = [
        ("a.txt", "made/a.txt"),
        ("$(printf '\\377')", "made/\u{fffd}"),
    ];
    // The disk of a Mac takes only names that are text.
    let possible = if cfg!(target_os = "macos") { 1 } else { 2 };
    for (made, shown) in &names[..possible] {
        let s = with_build(&format!("mkdir -p made && echo x > \"made/{made}\""));
        let before = s.w.git(&s.remote, &["show-ref"]);
        let said = format!("the build changes {shown}: what it makes belongs into .gitignore");
        s.w.run(&PUBLISH).expect(1, &[&said]);
        assert_eq!(s.w.git(&s.remote, &["show-ref"]), before);
    }
}

#[test]
fn a_file_a_hook_adds_to_the_commit_does_not_go_out() {
    let s = Site::new("[release]\n");
    s.w.hook("pre-commit", "echo x > extra.txt; git add extra.txt");
    let before = s.w.git(&s.remote, &["show-ref"]);
    let main = s.w.git(&s.w.root, &["rev-parse", "main"]);
    s.w.run(&PUBLISH)
        .expect(1, &["a hook has put extra.txt", "left over: ?? extra.txt"]);
    assert_eq!(s.w.git(&s.remote, &["show-ref"]), before);
    assert_eq!(s.w.git(&s.w.root, &["rev-parse", "main"]), main);
}

#[test]
fn a_stopped_release_leaves_nothing_and_says_so() {
    for (args, signal, exit) in [
        (&DRY[..], "TERM", 143),
        (&PUBLISH, "TERM", 143),
        (&PUBLISH, "INT", 130),
    ] {
        let s = with_build("echo $$ > target/pid; sleep 60");
        std::fs::create_dir(s.w.root.join("target")).unwrap();
        let before = s.state();
        let child = s.w.start(args);
        pid_in(&s.w.root.join("target/pid"));
        send(child.id(), signal);
        let ran = finish(child).expect(exit, &["stopped by"]);
        if args[1] == "publish" {
            assert!(ran.err.contains("nothing was published"), "{}", ran.err);
        } else {
            assert!(ran.last_line().starts_with("RED: "), "{}", ran.out);
        }
        assert_eq!(s.state(), before);
    }
}

#[test]
fn one_release_at_a_time() {
    let s = with_build(&format!("echo $$ > target/pid; {}", until("target/go")));
    std::fs::create_dir(s.w.root.join("target")).unwrap();
    let first = s.w.start(&DRY);
    pid_in(&s.w.root.join("target/pid"));
    let mut second = s.w.start(&DRY);
    let said = first_word(&mut second);
    assert!(said.contains("waiting for the release"), "{said}");
    assert!(second.try_wait().unwrap().is_none(), "it waits");
    s.w.write("target/go", "");
    finish(first).expect(0, &[]);
    finish(second).expect(0, &[]);
}

#[test]
fn github_is_told_the_repository_that_was_pushed_to() {
    let s = Site::new("[release]\n");
    let root = s.w.root.clone();
    let other = "https://github.example/elsewhere/parser.git";
    s.w.git(&root, &["remote", "add", "upstream", other]);
    let mut publish = s.w.program(&root, &PUBLISH);
    publish.env("GH_REPO", "github.example/elsewhere/parser");
    finish(crate::harness::spawn(&mut publish)).expect(0, &[]);
    let repo = "--repo\ngithub.example/alice/parser\n";
    assert!(s.gh().contains(repo), "{}", s.gh());
}

#[test]
fn the_remote_of_main_and_its_push_address_are_used_and_shown() {
    let s = Site::new("[release]\n");
    let root = s.w.root.clone();
    let public = s.w.dir.path().join("remotes/alice/public.git");
    let public = public.to_str().unwrap();
    s.w.git(&root, &["init", "--quiet", "--bare", public]);
    let far = "https://github.example/alice/parser.git";
    s.w.git(&root, &["remote", "add", "public", far]);
    let push = "git@github-work:alice/public.git";
    s.w.git(&root, &["config", "remote.public.pushurl", push]);
    s.w.git(&root, &["config", "branch.main.remote", "public"]);
    let ran = s.w.run(&DRY).expect(
        0,
        &[push, "release on github.example/alice/public with 0 files"],
    );
    assert!(!ran.out.contains(far), "{}", ran.out);
    s.w.run(&PUBLISH).expect(0, &[]);
    let at = |folder: &str| s.w.git(std::path::Path::new(folder), &["tag"]);
    assert_eq!(at(public), "v0.2.0");
    assert_eq!(at(s.remote.to_str().unwrap()), "");
}

#[test]
fn a_login_in_an_address_is_never_shown() {
    let s = Site::new("[release]\n");
    let root = s.w.root.clone();
    let word = "a1B2c3D4".repeat(2);
    let address = format!("https://alice:{word}@github.example/alice/parser.git");
    s.w.git(&root, &["remote", "set-url", "origin", &address]);
    let clean = "https://github.example/alice/parser.git";
    let ran = s.w.run(&DRY).expect(0, &[clean]);
    assert!(!format!("{}{}", ran.out, ran.err).contains(&word));
    s.w.git(&root, &["config", "branch.main.remote", &address]);
    let ran = s.w.run(&DRY).expect(1, &["no remote", clean]);
    assert!(!format!("{}{}", ran.out, ran.err).contains(&word));
}

#[test]
fn an_address_that_is_no_repository_on_github_or_not_the_only_one_is_refused() {
    let s = Site::new("[release]\n");
    let root = s.w.root.clone();
    let before = s.w.git(&s.remote, &["show-ref"]);
    let second = "git@github-work:alice/mirror.git";
    let add = ["remote", "set-url", "--add", "--push", "origin"];
    s.w.git(&root, &[&add[..], &[second]].concat());
    s.w.git(
        &root,
        &[&add[..], &["git@github-work:alice/parser.git"]].concat(),
    );
    s.w.run(&PUBLISH).expect(1, &["2 addresses", second]);
    s.w.git(&root, &["config", "--unset-all", "remote.origin.pushurl"]);
    let folder = s.remote.to_str().unwrap();
    s.w.git(&root, &["remote", "set-url", "origin", folder]);
    s.w.run(&PUBLISH).expect(1, &["no address with a host"]);
    assert_eq!(s.w.git(&s.remote, &["show-ref"]), before);
}

#[test]
fn only_the_project_s_own_packages_move_in_the_lock_file() {
    let s = Site::new("[release]\n");
    let log = s.w.dir.path().join("cargo.log");
    let real = std::env::var("CARGO").unwrap();
    s.w.fake(
        "cargo",
        &format!("echo \"$@\" >> '{}'; exec '{real}' \"$@\"", log.display()),
    );
    s.w.run(&PUBLISH).expect(0, &[]);
    // Asked twice where the lock file lies: for what follows the version, and for the look at withdrawn packages.
    let asks = "locate-project --workspace --message-format plain\n";
    assert_eq!(
        std::fs::read_to_string(log).unwrap(),
        format!("{asks}{asks}update --workspace --offline\n")
    );
}

#[test]
fn a_version_file_or_notes_that_git_does_not_track_are_refused() {
    for (key, name, text) in [
        (
            "version_file",
            "Version.toml",
            "[package]\nversion = \"0.1.0\"\n",
        ),
        ("notes", "News.md", "## 0.2.0\n\nNew.\n"),
    ] {
        let s = Site::new(&format!("[release]\n{key} = \"{name}\"\n"));
        let exclude = s.w.root.join(".git/info/exclude");
        crate::harness::write(&exclude, "Version.toml\nNews.md\n");
        s.w.write(name, text);
        let before = std::fs::read(s.w.root.join(name)).unwrap();
        s.w.run(&PUBLISH)
            .expect(1, &[&format!("git does not track {name}")]);
        assert_eq!(std::fs::read(s.w.root.join(name)).unwrap(), before);
    }
}

#[test]
fn the_release_goes_on_after_edits_that_were_committed_and_gated() {
    let s = Site::new(RELEASE);
    append(&s, "src/lib.rs", "pub fn more() {}\n");
    s.w.commit("More");
    crate::release::gated(&s.w);
    s.w.run(&PUBLISH).expect(0, &["released v0.2.0"]);
}

#[test]
fn a_second_commit_of_a_hook_does_not_go_out_even_when_it_changes_nothing() {
    let s = Site::new("[release]\n");
    s.w.hook(
        "post-commit",
        "[ -e .git/again ] && exit 0\ntouch .git/again\ngit commit --quiet --allow-empty -m Again",
    );
    let before = s.w.git(&s.remote, &["show-ref"]);
    s.w.run(&PUBLISH).expect(
        2,
        &["nothing was published (main has got another commit meanwhile)"],
    );
    assert_eq!(s.w.git(&s.remote, &["show-ref"]), before);
    assert_eq!(s.w.git(&s.w.root, &["tag"]), "");
    let subject = s.w.git(&s.w.root, &["log", "-1", "--format=%s"]);
    assert_eq!(subject, "Again", "somebody else's commit stays");
}

#[test]
fn a_tag_that_somebody_sets_at_the_last_moment_stays_theirs() {
    // On the release's own commit, and on another one.
    for (words, on) in [
        ("", "main"),
        ("-a -m Mine", "main~1"),
        // With the very words of the release.
        ("-a -m 'Release v0.2.0'", "main~1"),
    ] {
        let s = Site::new("[release]\n");
        let before = s.w.git(&s.remote, &["show-ref"]);
        s.w.fake_git(&format!(
            "case \" $* \" in *' tag --annotate '*) \"$GIT\" tag {words} v0.2.0 {on} ;; esac"
        ));
        s.w.run(&PUBLISH)
            .expect(1, &["somebody has made the tag v0.2.0 meanwhile"]);
        std::fs::remove_file(s.w.dir.path().join("bin/git")).unwrap();
        assert_eq!(s.w.git(&s.w.root, &["tag"]), "v0.2.0", "it is not deleted");
        assert_eq!(s.w.git(&s.remote, &["show-ref"]), before);
    }
}
