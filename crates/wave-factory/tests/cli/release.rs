mod other_locks;
mod version_files;
mod version_texts;
mod withdrawn;

use crate::harness::World;
use std::path::PathBuf;

pub const CHANGES: &str =
    "# Changes\n\n## 0.2.0\n\nReads nested lists.\n\n## 0.1.0\n\nThe first one.\n";

/// Where a lock file says that a package of crates.io comes from.
pub const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// Builds one file that carries the version of the moment.
pub const RELEASE: &str = "[release]\n\
    build = \"mkdir -p target/dist && grep ^version Cargo.toml > target/dist/parser.txt\"\n\
    artifacts = [\"target/dist/*.txt\"]\n";

const ADDRESS: &str = "git@github-work:alice/parser.git";

/// A gated project with a bare remote and a gh that writes down what it is told.
pub struct Site {
    pub w: World,
    pub remote: PathBuf,
}

pub fn gated(w: &World) {
    w.run(&["gate", "a", "--wave", "001-parser"]).expect(0, &[]);
}

impl Site {
    pub fn new(release: &str) -> Site {
        Site::with_gate(release, "true")
    }

    pub fn with_gate(release: &str, gate: &str) -> Site {
        let w = World::new(&format!(
            "[[gate.a]]\nname = \"tests\"\nrun = \"{gate}\"\n{release}"
        ));
        w.write(
            "Cargo.toml",
            "[package]\nname = \"parser\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        );
        w.write(
            "Cargo.lock",
            "version = 4\n\n[[package]]\nname = \"parser\"\nversion = \"0.1.0\"\n",
        );
        w.write("CHANGELOG.md", CHANGES);
        w.commit("A changelog");
        // An address as people have it, behind an ssh that runs the far side here.
        let remotes = w.dir.path().join("remotes");
        let remote = remotes.join("alice/parser.git");
        w.fake(
            "ssh",
            &format!(
                "[ \"$1\" = -G ] && echo hostname github.example && exit 0\nfor last; do :; done\n\
                 cd '{}' && exec sh -c \"$last\"",
                remotes.display()
            ),
        );
        w.git(
            &w.root,
            &["init", "--quiet", "--bare", remote.to_str().unwrap()],
        );
        w.git(&w.root, &["remote", "add", "origin", ADDRESS]);
        w.git(&w.root, &["push", "--quiet", "origin", "main"]);
        let log = w.dir.path().join("gh.log");
        w.fake(
            "gh",
            &format!(
                "[ \"$1\" = --version ] && exit 0\nprintf '%s\\n' \"$@\" >> '{}'",
                log.display()
            ),
        );
        gated(&w);
        Site { w, remote }
    }

    /// Everything a refusal must leave alone, here and at the remote.
    pub fn state(&self) -> [String; 5] {
        let root = &self.w.root;
        [
            self.w.git(root, &["show-ref"]),
            self.w.git(root, &["status", "--porcelain"]),
            self.w.git(&self.remote, &["show-ref"]),
            std::fs::read_to_string(root.join("Cargo.toml")).unwrap(),
            self.gh(),
        ]
    }

    /// What gh was told, one argument per line.
    pub fn gh(&self) -> String {
        std::fs::read_to_string(self.w.dir.path().join("gh.log")).unwrap_or_default()
    }

    fn publish(&self, version: &str) -> crate::harness::Ran {
        self.w.run(&[
            "release",
            "publish",
            version,
            "--owner-said",
            "Yes, let it out",
        ])
    }
}

#[test]
fn dry_shows_everything_and_changes_nothing() {
    let s = Site::new(RELEASE);
    let before = s.state();
    let words = [
        "set the version in Cargo.toml",
        "tag v0.2.0",
        "parser.txt",
        "Reads nested lists.",
        "GREEN",
    ];
    let ran = s.w.run(&["release", "dry", "0.2.0"]).expect(0, &words);
    assert!(!ran.out.contains("The first one."));
    assert_eq!(s.state(), before);
}

/// A release builds like every other command: within the shared limit and queue when the project is protected.
#[test]
fn both_build_through_the_queue_of_a_protected_project() {
    // It is asked only when the build runs, in the environment that the build gets.
    let build = "[release]\n\
        build = \"mkdir -p target/dist && echo wrapper=$RUSTC_WRAPPER > target/dist/parser.txt\"\n\
        artifacts = [\"target/dist/*.txt\"]\n";
    let s = Site::new(build);
    let seen = || std::fs::read_to_string(s.w.root.join("target/dist/parser.txt")).unwrap();
    let dry = || s.w.run(&["release", "dry", "0.2.0"]).expect(0, &["GREEN"]);
    dry();
    assert_eq!(seen(), "wrapper=\n", "a project that is not protected");
    crate::machine::list(&s.w, "");
    dry();
    assert!(seen().ends_with("/rustc-slot\n"), "{}", seen());
    s.w.git(&s.w.root, &["clean", "-q", "-d", "-f", "-x", "target"]);
    s.publish("0.2.0").expect(0, &["released v0.2.0"]);
    assert!(seen().ends_with("/rustc-slot\n"), "{}", seen());
}

#[test]
fn publish_sets_tags_pushes_and_releases() {
    let s = Site::new(RELEASE);
    let before = s.w.git(&s.w.root, &["rev-parse", "main"]);
    s.publish("0.2.0").expect(0, &["released v0.2.0"]);
    let root = &s.w.root;
    assert_eq!(
        s.w.git(root, &["rev-parse", "main^"]),
        before,
        "exactly one commit"
    );
    assert_eq!(
        s.w.git(root, &["diff", "--name-only", "main^", "main"]),
        "Cargo.lock\nCargo.toml"
    );
    for file in ["Cargo.toml", "Cargo.lock"] {
        assert!(
            std::fs::read_to_string(root.join(file))
                .unwrap()
                .contains("version = \"0.2.0\""),
            "{file}"
        );
    }
    let message = s.w.git(root, &["log", "-1", "--format=%B"]);
    assert!(
        message.starts_with("Release v0.2.0\n") && message.contains("Yes, let it out"),
        "{message}"
    );
    for name in ["refs/heads/main", "refs/tags/v0.2.0^{commit}"] {
        assert_eq!(
            s.w.git(&s.remote, &["rev-parse", name]),
            s.w.git(root, &["rev-parse", "HEAD"]),
            "{name}"
        );
    }
    let built = std::fs::read_to_string(root.join("target/dist/parser.txt")).unwrap();
    assert!(
        built.contains("0.2.0"),
        "the files carry the new version: {built}"
    );
    let gh = s.gh();
    let gh: Vec<&str> = gh.lines().collect();
    assert_eq!(gh[..3], ["release", "create", "v0.2.0"]);
    assert_eq!(
        gh[3..6],
        ["--repo", "github.example/alice/parser", "--verify-tag"]
    );
    assert!(
        gh.last().unwrap().ends_with("target/dist/parser.txt") && !gh.contains(&"--prerelease"),
        "{gh:?}"
    );
    let notes = gh
        .iter()
        .skip_while(|a| **a != "--notes-file")
        .nth(1)
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(notes).unwrap(),
        "Reads nested lists.\n"
    );
    s.publish("0.2.0").expect(1, &["gate part a never ran"]);
}

#[test]
fn a_version_that_is_set_already_needs_no_commit() {
    let s = Site::new("[release]\n");
    let head = s.w.git(&s.w.root, &["rev-parse", "main"]);
    s.publish("0.1.0").expect(0, &["released v0.1.0"]);
    assert_eq!(s.w.git(&s.w.root, &["rev-parse", "main"]), head);
    assert_eq!(s.w.git(&s.remote, &["rev-parse", "v0.1.0^{commit}"]), head);
}

#[test]
fn a_merged_wave_with_the_same_files_needs_no_second_gate() {
    let s = Site::new("[release]\n");
    s.w.finished_wave("002-lists", "src/lists.rs");
    s.w.run(&["merge", "002-lists", "--owner-said", "Yes"])
        .expect(0, &[]);
    s.w.run(&["release", "dry", "0.2.0"]).expect(0, &["GREEN"]);
}

#[test]
fn a_failed_push_is_taken_back() {
    let s = Site::new(RELEASE);
    // Somebody else has pushed: main is refused, and the tag alone must not go out.
    let other = s.w.dir.path().join("other");
    s.w.git(
        s.w.dir.path(),
        &[
            "clone",
            "--quiet",
            s.remote.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    s.w.git(
        &other,
        &["commit", "--quiet", "--allow-empty", "-m", "Elsewhere"],
    );
    s.w.git(&other, &["push", "--quiet", "origin", "main"]);
    let before = s.state();
    s.publish("0.2.0")
        .expect(1, &["nothing was published, and the checkout is as it was"]);
    assert_eq!(s.state(), before);
}

#[test]
fn a_red_build_after_the_version_was_set_is_taken_back() {
    let s = Site::new("[release]\nbuild = \"grep -q 0.1.0 Cargo.toml\"\n");
    let before = s.state();
    s.w.run(&["release", "dry", "0.2.0"]).expect(0, &[]);
    s.publish("0.2.0")
        .expect(1, &["the release build is red", "nothing was published"]);
    assert_eq!(s.state(), before);
}

#[test]
fn a_lock_file_that_cannot_follow_is_taken_back() {
    let s = Site::new("[release]\n");
    s.w.cargo_that_cannot_update("no matching package");
    let before = s.state();
    s.publish("0.2.0")
        .expect(1, &["no matching package", "nothing was published"]);
    assert_eq!(s.state(), before);
}

#[test]
fn when_only_github_fails_the_command_to_repeat_is_shown() {
    let s = Site::new("[release]\n");
    s.w.fake(
        "gh",
        "[ \"$1\" = --version ] && exit 0\necho 'not logged in' >&2\nexit 1",
    );
    s.publish("0.2.0")
        .expect(1, &["not logged in", "gh release create v0.2.0 --repo "]);
    assert_eq!(
        s.w.git(&s.remote, &["tag"]),
        "v0.2.0",
        "the version is out and stays out"
    );
}

#[test]
fn a_pre_release_is_marked_as_one() {
    let s = Site::new("[release]\n");
    s.w.write("CHANGELOG.md", "## 0.2.0-beta.1 (a try)\n\nNew.\n");
    s.w.commit("Beta notes");
    gated(&s.w);
    s.publish("0.2.0-beta.1").expect(0, &[]);
    assert!(s.gh().contains("--prerelease\n"));
}

#[test]
fn a_commit_of_somebody_else_does_not_vanish_with_a_failed_release() {
    let s = Site::new("[release]\n");
    // The remote refuses, and just before it answers somebody commits here.
    let commit = "git commit --quiet --allow-empty -m 'Meanwhile'";
    s.w.hook("pre-push", &format!("{commit}\nexit 1"));
    s.publish("0.2.0")
        .expect(2, &["nothing was published", "another commit meanwhile"]);
    assert_eq!(
        s.w.git(&s.w.root, &["log", "-1", "--format=%s"]),
        "Meanwhile"
    );
    assert_eq!(s.w.git(&s.remote, &["tag"]), "");
}
