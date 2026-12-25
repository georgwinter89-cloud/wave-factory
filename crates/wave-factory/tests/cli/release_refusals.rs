mod keys;
mod version_files;

use crate::harness::Ran;
use crate::release::{CHANGES, RELEASE, Site, gated};

/// Refused by `dry` and by `publish` alike, with nothing changed here or at the remote.
#[track_caller]
fn refused(s: &Site, version: &str, words: &[&str]) -> Ran {
    let before = s.state();
    s.w.run(&["release", "publish", version, "--owner-said", "Yes"])
        .expect(1, words);
    let ran = s.w.run(&["release", "dry", version]).expect(1, words);
    assert_eq!(s.state(), before);
    ran
}

#[test]
fn only_the_desk_releases_a_clean_and_gated_main() {
    let s = Site::new(RELEASE);
    let dry = ["release", "dry", "0.2.0"];
    s.w.run_as_agent(&s.w.root, &dry)
        .expect(1, &["the desk's alone"]);
    s.w.run_as_agent(
        &s.w.root,
        &["release", "publish", "0.2.0", "--owner-said", "x"],
    )
    .expect(1, &["the desk's alone"]);
    s.w.write("notes.txt", "");
    refused(&s, "0.2.0", &["uncommitted changes"]);
    s.w.commit("Not gated");
    refused(&s, "0.2.0", &["gate part a never ran"]);
    s.w.git(&s.w.root, &["switch", "--quiet", "--create", "side"]);
    refused(&s, "0.2.0", &["not on main"]);
}

#[test]
fn without_a_gate_step_nothing_goes_out() {
    let s = Site::new(RELEASE);
    let config = std::fs::read_to_string(s.w.root.join("wave-factory.toml")).unwrap();
    let step = "[[gate.a]]\nname = \"tests\"\nrun = \"true\"\n";
    assert!(config.contains(step));
    s.w.write("wave-factory.toml", &config.replace(step, ""));
    s.w.commit("No gate");
    refused(&s, "0.2.0", &["no gate step"]);
}

#[test]
fn a_red_gate_after_a_green_one_counts() {
    let s = Site::with_gate(RELEASE, "test ! -e target/red");
    s.w.write("target/red", "");
    s.w.run(&["gate", "a", "--wave", "001-parser"])
        .expect(1, &[]);
    refused(&s, "0.2.0", &["is red"]);
}

#[test]
fn a_version_that_is_not_newer_is_refused() {
    let s = Site::new(RELEASE);
    s.w.git(&s.w.root, &["tag", "v0.1.9"]);
    s.w.git(&s.w.root, &["tag", "v0.1.10"]);
    s.w.git(&s.w.root, &["tag", "very-old"]);
    s.w.write(
        "CHANGELOG.md",
        &format!("{CHANGES}\n## 0.1.10\n\nAgain.\n\n## 0.1.9\n\nOld.\n"),
    );
    s.w.commit("Old sections");
    gated(&s.w);
    for version in ["0.1.9", "0.1.10", "0.1.10-rc.1"] {
        refused(&s, version, &["not newer than the last tag, v0.1.10"]);
    }
    s.w.run(&["release", "dry", "next"])
        .expect(2, &["three numbers"]);
}

#[test]
fn missing_notes_remote_and_gh_are_refused() {
    let s = Site::new(RELEASE);
    refused(
        &s,
        "0.3.0",
        &["CHANGELOG.md has no text under a line `## 0.3.0`"],
    );
    s.w.fake("gh", "exit 1");
    refused(&s, "0.2.0", &["gh is missing"]);
    s.w.git(&s.w.root, &["remote", "remove", "origin"]);
    s.w.run(&["release", "dry", "0.2.0"])
        .expect(1, &["no remote origin"]);
}

#[test]
fn the_owner_s_words_and_the_table_are_needed() {
    let s = Site::new(RELEASE);
    s.w.run(&["release", "publish", "0.2.0"])
        .expect(2, &["--owner-said"]);
    s.w.run(&["release", "publish", "0.2.0", "--owner-said", ""])
        .expect(1, &["the owner's yes"]);
    Site::new("")
        .w
        .run(&["release", "dry", "0.2.0"])
        .expect(2, &["no [release] table"]);
}

#[test]
fn a_red_build_and_missing_or_double_artifacts_are_refused() {
    let build = |build: &str, artifacts: &str| {
        Site::new(&format!(
            "[release]\nversion_file = \"Cargo.toml\"\nbuild = '''{build}'''\nartifacts = {artifacts}\n"
        ))
    };
    refused(
        &build("exit 4", "[]"),
        "0.2.0",
        &["the release build is red"],
    );
    refused(
        &build("echo 'warning: old'", "[]"),
        "0.2.0",
        &["the release build is red"],
    );
    refused(
        &build("true", "[\"target/dist/*.gz\"]"),
        "0.2.0",
        &["matches no file"],
    );
    let twice = "mkdir -p target/a target/b; touch target/a/x.gz target/b/x.gz";
    refused(
        &build(twice, "[\"target/*/x.gz\"]"),
        "0.2.0",
        &["the same file name"],
    );
}

#[test]
fn a_build_that_writes_into_the_project_is_refused() {
    let s = Site::new("[release]\nbuild = \"touch built\"\n");
    s.w.run(&["release", "dry", "0.2.0"])
        .expect(1, &["built", ".gitignore"]);
    std::fs::remove_file(s.w.root.join("built")).unwrap();
    let before = s.state();
    s.w.run(&["release", "publish", "0.2.0", "--owner-said", "Yes"])
        .expect(1, &["built", "left over: ?? built"]);
    std::fs::remove_file(s.w.root.join("built")).unwrap();
    assert_eq!(s.state(), before);
}

/// Put together here, so that this file itself is clean.
fn token() -> String {
    format!("gh{}_{}", "p", "a1B2c3D4".repeat(5))
}

#[test]
fn a_secret_in_a_tracked_file_is_named_and_never_shown() {
    let s = Site::new(RELEASE);
    s.w.write(
        "src/client.rs",
        &format!("// one\nconst KEY: &str = \"{}\";\n", token()),
    );
    s.w.commit("A client");
    gated(&s.w);
    let ran = refused(&s, "0.2.0", &["src/client.rs:2: GitHub token", "commit "]);
    assert!(
        !format!("{}{}", ran.out, ran.err).contains(&token()[4..14]),
        "{}",
        ran.out
    );
}

#[test]
fn a_secret_that_was_removed_again_is_still_in_the_history() {
    let s = Site::new(RELEASE);
    s.w.write("deploy/.env", &format!("API_{}=a1b2c3d4e5f6\n", "KEY"));
    let bad = s.w.commit("Deploy");
    s.w.git(&s.w.root, &["rm", "--quiet", "deploy/.env"]);
    s.w.git(&s.w.root, &["commit", "--quiet", "-m", "Not here"]);
    gated(&s.w);
    let place = format!(
        "commit {} deploy/.env:1: password-like assignment",
        &bad[..12]
    );
    let ran = refused(&s, "0.2.0", &[&place, "1 hit "]);
    assert!(!ran.out.contains("a1b2c3d4e5f6"));
    // Behind the last tag it is public already, and nobody asks again.
    s.w.git(&s.w.root, &["tag", "v0.1.0"]);
    s.w.run(&["release", "dry", "0.2.0"])
        .expect(0, &["nothing found"]);
}

/// A value that has no shape of its own; put together here like the token.
fn assignment(name: &str) -> String {
    format!("{name}={}", "a1B2c3D4".repeat(2))
}

#[test]
fn a_value_without_quotes_is_found_in_scripts_documents_and_messages() {
    let line = assignment(&format!("DB_{}", "PASSWORD"));
    for (path, text) in [
        ("scripts/deploy.sh", format!("export {line}\n")),
        ("README.md", format!("Start it with\n\n    {line} ./run\n")),
        ("Dockerfile", format!("ENV {}\n", line.replace('=', " "))),
    ] {
        let s = Site::new(RELEASE);
        s.w.write(path, &text);
        s.w.commit("A file");
        gated(&s.w);
        let place = format!("  {path}:{}: password-like", text.lines().count());
        let ran = refused(&s, "0.2.0", &[&place]);
        assert!(ran.last_line().starts_with("RED: "), "{}", ran.out);
    }
    let s = Site::new(RELEASE);
    let message = format!("Try it with {line}");
    s.w.git(
        &s.w.root,
        &["commit", "--quiet", "--allow-empty", "-m", &message],
    );
    gated(&s.w);
    refused(&s, "0.2.0", &["its message: password-like assignment"]);
}

#[test]
fn a_secret_in_a_file_that_is_no_text_is_found_in_the_history() {
    let s = Site::new(RELEASE);
    s.w.write("data.bin", &format!("\0\0{}\n", token()));
    s.w.commit("Data");
    s.w.git(&s.w.root, &["rm", "--quiet", "data.bin"]);
    s.w.git(&s.w.root, &["commit", "--quiet", "-m", "No data"]);
    gated(&s.w);
    refused(&s, "0.2.0", &["data.bin:1: GitHub token"]);
}

#[test]
fn a_secret_in_a_message_is_found() {
    let s = Site::new(RELEASE);
    s.w.git(
        &s.w.root,
        &[
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            &format!("Use {}", token()),
        ],
    );
    gated(&s.w);
    refused(&s, "0.2.0", &["its message: GitHub token"]);
}

#[test]
fn a_secret_that_comes_in_with_a_merge_is_found() {
    let s = Site::new(RELEASE);
    let root = s.w.root.clone();
    s.w.git(&root, &["switch", "--quiet", "--create", "side"]);
    s.w.write("src/a.rs", "");
    s.w.commit("Side");
    s.w.git(&root, &["switch", "--quiet", "main"]);
    s.w.git(
        &root,
        &["merge", "--quiet", "--no-ff", "--no-commit", "side"],
    );
    s.w.write("src/a.rs", &format!("// {}\n", token()));
    s.w.commit("Merge side");
    s.w.write("src/a.rs", "");
    s.w.commit("Take it out");
    gated(&s.w);
    refused(&s, "0.2.0", &["src/a.rs:1: GitHub token"]);
}

/// `forbid` holds for everything a release makes public, not only for lines of files.
#[test]
fn a_forbidden_word_is_found_in_names_of_files_and_in_who_committed() {
    const FORBID: &str = "[release]\nforbid = [\"staging-box\"]\n";
    let s = Site::new(FORBID);
    s.w.write("deploy/staging-box.toml", "");
    let there = s.w.commit("A place");
    gated(&s.w);
    refused(
        &s,
        "0.2.0",
        &[
            "  deploy/staging-box.toml, its name: [release] forbid",
            "1 hit ",
        ],
    );
    s.w.git(&s.w.root, &["rm", "--quiet", "deploy/staging-box.toml"]);
    s.w.git(&s.w.root, &["commit", "--quiet", "-m", "Not here"]);
    gated(&s.w);
    let gone = "the history, the file name deploy/staging-box.toml: [release] forbid";
    refused(&s, "0.2.0", &[gone, "1 hit "]);
    // Behind the last tag it is public already.
    s.w.git(&s.w.root, &["tag", "v0.1.0", &there]);
    s.w.run(&["release", "dry", "0.2.0"]).expect(0, &[]);

    for what in ["author", "committer"] {
        let s = Site::new(FORBID);
        let who = format!("{}.email", what);
        let root = s.w.root.clone();
        s.w.git(&root, &["config", &who, "alice@staging-box"]);
        // What git is set to here would go into the release's own commit.
        let now = format!("the {what} git is set to here: [release] forbid");
        refused(&s, "0.2.0", &[&now, "1 hit "]);
        s.w.write("src/a.rs", "");
        let first = s.w.commit("One");
        s.w.write("src/b.rs", "");
        s.w.commit("Two");
        s.w.git(&root, &["config", "--unset", &who]);
        gated(&s.w);
        let was = format!(", its {what}: [release] forbid");
        let ran = refused(&s, "0.2.0", &[&was, "1 hit "]);
        assert!(!ran.out.contains(&first[..12]), "the newest one names it");
    }
}

#[test]
fn the_project_adds_its_own_words_and_its_false_alarms() {
    let s = Site::new("[release]\nforbid = [\"alice@home\"]\nallow = [\"^// fixture\"]\n");
    s.w.write("src/a.rs", &format!("// fixture {}\n", token()));
    s.w.commit("A fixture");
    gated(&s.w);
    s.w.run(&["release", "dry", "0.2.0"])
        .expect(0, &["2 lines skipped because of [release] allow"]);
    s.w.write("src/b.rs", "// ask alice@home\n");
    s.w.commit("A note");
    gated(&s.w);
    refused(&s, "0.2.0", &["src/b.rs:1: [release] forbid, entry 1"]);
    Site::new("[release]\nforbid = [\"(\"]\n")
        .w
        .run(&["release", "dry", "0.2.0"])
        .expect(2, &["forbid, entry 1"]);
}
