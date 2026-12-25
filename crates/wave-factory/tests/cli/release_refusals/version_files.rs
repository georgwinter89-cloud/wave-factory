//! A version that stands in several files: all of them are raised by one commit, or none is.

use super::{Site, gated, refused};
use crate::harness::Ran;
use crate::release_safety::PUBLISH;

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
    no_lock_file
        .w
        .fake("cargo", "echo 'error: no such package' >&2; exit 101");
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
