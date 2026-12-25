//! A version that stands in several files: all of them are raised by one commit, or none is.

use super::{Site, gated};
use crate::harness::Ran;
use crate::release_refusals::refused;
use crate::release_safety::PUBLISH;
use std::os::unix::fs::PermissionsExt;

const PLUGIN: &str = "plugin/.claude-plugin/plugin.json";
const TOOL: &str = "tool/Cargo.toml";

/// With versions of dependencies in each file, which must stay.
fn plugin(version: &str) -> String {
    format!(
        "{{\n  \"needs\": {{ \"version\": \"0.1.0\" }},\n  \"name\": \"parser\",\n  \"version\": \"{version}\"\n}}\n"
    )
}

fn tool(version: &str) -> String {
    format!(
        "[package]\nname = \"tool\"\nversion = \"{version}\"\n\n[dependencies]\nlexer = {{ version = \"0.1.0\" }}\n"
    )
}

/// A project whose two further files hold these versions; `more` goes into `[release]`.
fn site(more: &str, in_plugin: &str, in_tool: &str) -> Site {
    let s = Site::new(&format!(
        "[release]\nmore_version_files = [\"{PLUGIN}\", \"./{TOOL}\"]\n{more}"
    ));
    s.w.write(PLUGIN, &plugin(in_plugin));
    s.w.write(TOOL, &tool(in_tool));
    s.w.write("tool/src/lib.rs", "");
    s.w.commit("A plugin and a tool");
    gated(&s.w);
    s
}

fn text(s: &Site, path: &str) -> String {
    std::fs::read_to_string(s.w.root.join(path)).unwrap()
}

/// The lines of `dry` about versions and the commit.
fn steps(ran: &Ran) -> Vec<&str> {
    let lines = ran.out.lines().map(str::trim);
    lines
        .skip_while(|l| !l.contains("would be published like this"))
        .skip(1)
        .take_while(|l| !l.starts_with("tag "))
        .collect()
}

#[test]
fn dry_names_each_file_and_publish_raises_all_by_one_commit() {
    let s = site("", "0.1.0", "0.1.0");
    let before = s.state();
    let ran = s.w.run(&["release", "dry", "0.2.0"]).expect(0, &["GREEN"]);
    assert_eq!(
        steps(&ran),
        [
            "set the version in Cargo.toml",
            &format!("set the version in {PLUGIN}"),
            &format!("set the version in {TOOL}"),
            "set the version in Cargo.lock",
            "commit that",
        ]
    );
    assert_eq!(s.state(), before);
    let root = &s.w.root;
    let main = s.w.git(root, &["rev-parse", "main"]);
    s.w.run(&PUBLISH).expect(0, &["released v0.2.0"]);
    assert_eq!(s.w.git(root, &["rev-parse", "main^"]), main);
    assert_eq!(
        s.w.git(root, &["diff", "--name-only", "main^", "main"]),
        format!("Cargo.lock\nCargo.toml\n{PLUGIN}\n{TOOL}")
    );
    assert_eq!(text(&s, PLUGIN), plugin("0.2.0"));
    assert_eq!(text(&s, TOOL), tool("0.2.0"));
    assert_eq!(s.w.git(root, &["status", "--porcelain"]), "");
}

#[test]
fn files_with_different_versions_are_refused_by_name() {
    let s = site("", "0.1.0", "0.1.5");
    let words = format!("Cargo.toml has the version \"0.1.0\" and {TOOL} has \"0.1.5\"");
    refused(&s, "0.2.0", &[&words]);
}

/// Somebody has raised some of them by hand: the rest follows, and cargo's lock file only a manifest.
#[test]
fn a_file_that_holds_the_new_version_already_is_left_alone() {
    let s = site("", "0.2.0", "0.1.0");
    let ran = s.w.run(&["release", "dry", "0.2.0"]).expect(0, &[]);
    assert!(steps(&ran).contains(&&format!("{PLUGIN} has this version already")[..]));
    s.w.run(&PUBLISH).expect(0, &["released v0.2.0"]);
    let changed = ["diff", "--name-only", "main^", "main"];
    let changed = s.w.git(&s.w.root, &changed);
    assert_eq!(changed, format!("Cargo.lock\nCargo.toml\n{TOOL}"));

    let s = site("", "0.0.9", "0.1.0");
    let ran = s.w.run(&["release", "dry", "0.1.0"]).expect(0, &[]);
    assert_eq!(
        steps(&ran),
        [
            "Cargo.toml has this version already",
            &format!("set the version in {PLUGIN}"),
            &format!("{TOOL} has this version already"),
            "commit that",
        ]
    );
    s.w.run(&["release", "publish", "0.1.0", "--owner-said", "Yes"])
        .expect(0, &["released v0.1.0"]);
    let changed = ["diff", "--name-only", "main^", "main"];
    assert_eq!(s.w.git(&s.w.root, &changed), PLUGIN);
}

#[test]
fn what_fails_after_the_versions_were_set_takes_all_of_them_back() {
    let build = format!("build = \"! grep -q 0.2.0 {PLUGIN}\"\n");
    let red = site(&build, "0.1.0", "0.1.0");
    let refused = site("", "0.1.0", "0.1.0");
    let hook = refused.remote.join("hooks/pre-receive");
    refused.w.script(&hook, "echo not today; exit 1");
    let marked = site("", "0.1.0", "0.1.0");
    let mark = ["update-index", "--skip-worktree", PLUGIN];
    marked.w.git(&marked.w.root, &mark);
    let no_lock_file = site("", "0.1.0", "0.1.0");
    no_lock_file.w.cargo_that_cannot_update("no such package");
    for (s, why) in [
        (red, "the release build is red"),
        (refused, "not today"),
        (
            marked,
            "git did not take the new version in plugin/.claude-plugin/plugin.json",
        ),
        (no_lock_file, "no such package"),
    ] {
        let before = s.state();
        s.w.run(&PUBLISH).expect(
            1,
            &[why, "nothing was published, and the checkout is as it was"],
        );
        assert_eq!(s.state(), before, "{why}");
        assert_eq!(text(&s, PLUGIN), plugin("0.1.0"), "{why}");
        assert_eq!(text(&s, TOOL), tool("0.1.0"), "{why}");
    }
}

/// What stops one file from being put back stops none of the others.
#[test]
fn a_file_the_build_removes_or_blocks_does_not_keep_the_others_from_going_back() {
    let back = "nothing was published, and the checkout is as it was";
    let build = |line: &str| site(&format!("build = \"{line}\"\n"), "0.1.0", "0.1.0");
    for (line, why) in [
        ("rm Cargo.toml; false", "the release build is red"),
        ("rm -r plugin; false", "the release build is red"),
        (
            &format!("rm {PLUGIN}"),
            &format!("{PLUGIN} was removed while the release was made")[..],
        ),
    ] {
        let s = build(line);
        let before = s.state();
        s.w.run(&PUBLISH).expect(1, &[back, why]);
        assert_eq!(s.state(), before, "{line}");
    }
    let s = build("rm Cargo.toml; mkdir Cargo.toml; false");
    let ran = s.w.run(&PUBLISH).expect(
        2,
        &[
            "the release build is red",
            "cannot read Cargo.toml",
            "git restore -- Cargo.toml",
        ],
    );
    assert!(!ran.err.contains(PLUGIN), "{}", ran.err);
    s.w.git(&s.w.root, &["restore", "--", "Cargo.toml"]);
    assert_eq!(s.w.git(&s.w.root, &["status", "--porcelain"]), "");
}

/// Nothing is written through a link that the build has put in a file's place: it can lead out of the project.
#[test]
fn a_link_the_build_puts_there_is_named_and_not_followed() {
    for (line, link) in [
        (
            format!("rm {PLUGIN}; ln -s ../../../out.json {PLUGIN}"),
            PLUGIN,
        ),
        (
            "rm -r plugin; mkdir ../out; ln -s ../out plugin".into(),
            "plugin",
        ),
    ] {
        let s = site(&format!("build = \"{line}; false\"\n"), "0.1.0", "0.1.0");
        let words = [
            &format!("{link} is a link now, so {PLUGIN} cannot be put back")[..],
            &format!("git restore -- {PLUGIN}"),
        ];
        let ran = s.w.run(&PUBLISH).expect(2, &words);
        assert!(
            !ran.err.contains("the checkout is as it was"),
            "{}",
            ran.err
        );
        let out = s.w.root.join("..");
        assert!(!out.join("out.json").exists(), "{line}");
        assert!(!out.join("out/.claude-plugin").exists(), "{line}");
        s.w.git(&s.w.root, &["restore", "--", PLUGIN]);
        assert_eq!(s.w.git(&s.w.root, &["status", "--porcelain"]), "", "{line}");
    }
}

/// The text is back, but git still sees a change, and the next release would be refused for it.
#[test]
fn a_removed_file_that_comes_back_with_another_mode_is_named() {
    let s = site(&format!("build = \"rm {TOOL}; false\"\n"), "0.1.0", "0.1.0");
    let path = s.w.root.join(TOOL);
    std::fs::set_permissions(&path, PermissionsExt::from_mode(0o755)).unwrap();
    s.w.commit("It can be run");
    gated(&s.w);
    let left = format!("left over: M {TOOL}");
    let ran = s.w.run(&PUBLISH).expect(1, &[&left]);
    assert!(
        !ran.err.contains("the checkout is as it was"),
        "{}",
        ran.err
    );
    assert_eq!(text(&s, TOOL), tool("0.1.0"));
}

#[test]
fn a_file_that_nobody_may_write_was_not_changed_and_is_no_trouble_to_put_back() {
    let s = site("", "0.1.0", "0.1.0");
    let path = s.w.root.join(PLUGIN);
    std::fs::set_permissions(&path, PermissionsExt::from_mode(0o444)).unwrap();
    let before = s.state();
    s.w.run(&PUBLISH).expect(
        2,
        &[
            "nothing was published, and the checkout is as it was",
            "cannot write",
            PLUGIN,
        ],
    );
    assert_eq!(s.state(), before);
}

/// A tool beside the project's workspace has a lock file of its own; a member has the one of its workspace.
#[test]
fn the_lock_file_of_each_workspace_follows() {
    let s =
        Site::new("[release]\nmore_version_files = [\"core/Cargo.toml\", \"tool/Cargo.toml\"]\n");
    let package = |name: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
    };
    let locked = |name: &str| format!("\n[[package]]\nname = \"{name}\"\nversion = \"0.1.0\"\n");
    let workspace = "\n[workspace]\nmembers = [\"core\"]\nexclude = [\"tool\"]\n";
    s.w.write("Cargo.toml", &(package("parser") + workspace));
    let both = format!("version = 4\n{}{}", locked("core"), locked("parser"));
    s.w.write("Cargo.lock", &both);
    s.w.write("core/Cargo.toml", &package("core"));
    s.w.write("core/src/lib.rs", "");
    s.w.write("tool/Cargo.toml", &(package("tool") + "\n[workspace]\n"));
    s.w.write(
        "tool/Cargo.lock",
        &format!("version = 4\n{}", locked("tool")),
    );
    s.w.write("tool/src/lib.rs", "");
    s.w.commit("A member and a tool");
    gated(&s.w);
    let ran = s.w.run(&["release", "dry", "0.2.0"]).expect(0, &[]);
    assert_eq!(
        steps(&ran)[3..],
        [
            "set the version in Cargo.lock",
            "set the version in tool/Cargo.lock",
            "commit that",
        ]
    );
    let before = s.state();
    s.w.hook("pre-push", "exit 1");
    s.w.run(&PUBLISH)
        .expect(1, &["the push failed", "the checkout is as it was"]);
    assert_eq!(s.state(), before);
    std::fs::remove_file(s.w.root.join(".git/hooks/pre-push")).unwrap();
    s.w.run(&PUBLISH).expect(0, &["released v0.2.0"]);
    for manifest in ["Cargo.toml", "tool/Cargo.toml"] {
        let mut cargo = std::process::Command::new(std::env::var("CARGO").unwrap());
        cargo.args(["metadata", "--locked", "--offline", "--format-version=1"]);
        cargo
            .args(["--manifest-path", manifest])
            .current_dir(&s.w.root);
        let out = cargo.output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{manifest}: {said}");
    }
}

/// Usual for a library: the release commits no lock file, so it speaks of none.
#[test]
fn a_lock_file_that_git_ignores_is_left_out() {
    let s = site("", "0.1.0", "0.1.0");
    s.w.git(&s.w.root, &["rm", "--quiet", "--cached", "Cargo.lock"]);
    s.w.write(".gitignore", "target/\nCargo.lock\n");
    s.w.commit("No lock file");
    gated(&s.w);
    let ran = s.w.run(&["release", "dry", "0.2.0"]).expect(0, &["GREEN"]);
    let steps = steps(&ran);
    assert!(!steps.iter().any(|l| l.contains("Cargo.lock")), "{steps:?}");
}

/// cargo would write through the link, and git would show no change of it.
#[test]
fn a_lock_file_that_is_a_link_is_refused_and_what_lies_behind_it_stays() {
    let s = site("", "0.1.0", "0.1.0");
    let (lock, shared) = (s.w.root.join("Cargo.lock"), s.w.root.join("../shared.lock"));
    std::fs::rename(&lock, &shared).unwrap();
    std::os::unix::fs::symlink("../shared.lock", &lock).unwrap();
    s.w.commit("A link");
    gated(&s.w);
    let before = (s.state(), std::fs::read(&shared).unwrap());
    let words = ["Cargo.lock leads through the link", "put the file itself"];
    s.w.run(&["release", "dry", "0.2.0"]).expect(1, &words);
    s.w.run(&PUBLISH).expect(1, &words);
    assert_eq!((s.state(), std::fs::read(&shared).unwrap()), before);
}

#[test]
fn a_manifest_that_no_workspace_takes_is_refused_before_anything_changes() {
    let s = site("", "0.1.0", "0.1.0");
    let root = text(&s, "Cargo.toml") + "\n[workspace]\n";
    s.w.write("Cargo.toml", &root);
    s.w.commit("A workspace without the tool");
    gated(&s.w);
    let before = s.state();
    let words = format!("cargo cannot say which workspace {TOOL} belongs to");
    s.w.run(&["release", "dry", "0.2.0"]).expect(2, &[&words]);
    s.w.run(&PUBLISH).expect(2, &[&words]);
    assert_eq!(s.state(), before);
}

#[test]
fn a_file_that_is_missing_untracked_a_link_or_without_a_version_is_refused() {
    let s = site("", "0.1.0", "0.1.0");
    let git = |args: &[&str]| s.w.git(&s.w.root, args);
    let dry = |code: i32, words: &[&str]| {
        s.w.run(&["release", "dry", "0.2.0"]).expect(code, words);
        s.w.run(&PUBLISH).expect(code, words);
    };
    s.w.write(PLUGIN, "{ \"needs\": { \"version\": \"0.1.0\" } }\n");
    s.w.commit("No version");
    gated(&s.w);
    dry(2, &[PLUGIN, "at the top level"]);
    git(&["mv", PLUGIN, "real.json"]);
    s.w.commit("Moved");
    gated(&s.w);
    dry(2, &["cannot read", PLUGIN]);
    let link = s.w.root.join(PLUGIN);
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(s.w.root.join("real.json"), &link).unwrap();
    s.w.commit("A link");
    gated(&s.w);
    dry(1, &["leads through the link"]);
    std::fs::remove_file(&link).unwrap();
    s.w.write(".gitignore", "target/\nplugin/\n");
    s.w.commit("Ignored");
    gated(&s.w);
    s.w.write(PLUGIN, &plugin("0.1.0"));
    dry(1, &[&format!("git does not track {PLUGIN}")]);
}

/// The first release of all: no tag yet, and the files hold its version already.
#[test]
fn the_first_version_goes_out_without_a_commit() {
    let s = site("", "0.1.0", "0.1.0");
    let before = s.state();
    let words = [
        "no version was tagged before",
        "tag v0.1.0",
        "The first one.",
        "GREEN: release 0.1.0 can be published; nothing was changed",
    ];
    let ran = s.w.run(&["release", "dry", "0.1.0"]).expect(0, &words);
    assert_eq!(
        steps(&ran),
        [
            "Cargo.toml has this version already",
            &format!("{PLUGIN} has this version already"),
            &format!("{TOOL} has this version already"),
            "no commit, because there is nothing to set",
        ]
    );
    assert_eq!(s.state(), before);
    let head = s.w.git(&s.w.root, &["rev-parse", "main"]);
    s.w.run(&["release", "publish", "0.1.0", "--owner-said", "Yes"])
        .expect(0, &["released v0.1.0"]);
    for name in ["refs/heads/main", "refs/tags/v0.1.0^{commit}"] {
        for at in [&s.w.root, &s.remote] {
            assert_eq!(s.w.git(at, &["rev-parse", name]), head, "{name}");
        }
    }
    let gh = s.gh();
    assert!(gh.starts_with("release\ncreate\nv0.1.0\n"), "{gh}");
    assert!(!gh.contains("--prerelease"), "{gh}");
}
