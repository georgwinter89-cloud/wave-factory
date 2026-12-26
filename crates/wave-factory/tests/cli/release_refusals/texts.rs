//! What a release refuses in the files of `version_texts`: each is named, with what to do.

use super::refused;
use crate::harness::Ran;
use crate::release::{Site, gated};

const LIST: &str = "[release]\nversion_texts = [\"docs/install.md\"]\n";
const TEXT: &str = "docs/install.md";

fn site(text: &[u8]) -> Site {
    let s = Site::new(LIST);
    s.w.write(TEXT, "");
    std::fs::write(s.w.root.join(TEXT), text).unwrap();
    s.w.commit("How to install it");
    gated(&s.w);
    s
}

/// Refused with the exit code 2, by both, with nothing changed.
#[track_caller]
fn broken(s: &Site, words: &[&str]) -> Ran {
    let before = s.state();
    s.w.run(&["release", "publish", "0.2.0", "--owner-said", "Yes"])
        .expect(2, words);
    let ran = s.w.run(&["release", "dry", "0.2.0"]).expect(2, words);
    assert_eq!(s.state(), before);
    ran
}

#[test]
fn a_text_without_a_tag_in_a_known_form_is_there_in_vain() {
    for text in [
        "Install it.\n",
        "cargo install --tag v<version>\n",
        "parser = \"0.1.0\", v0.1.0, image_tag = \"v0.1.0\"\n",
        "tag = \"v0.1.0'\n",
    ] {
        let s = site(text.as_bytes());
        refused(
            &s,
            "0.2.0",
            &[TEXT, "no tag of a version", "`--tag v<version>`"],
        );
    }
}

/// A version that only begins alike is another one, too.
#[test]
fn a_tag_of_a_third_version_is_named_with_its_line() {
    for tag in [
        "0.0.9",
        "0.1.0-rc.1",
        "0.1.01",
        "0.1.0+x",
        "0.1",
        "0.2.0-rc.1",
    ] {
        for form in [format!("--tag v{tag}"), format!("tag = 'v{tag}'")] {
            let s = site(format!("--tag v0.1.0\n\n{form}\n").as_bytes());
            let place = format!("{TEXT}:3 has the tag v{tag},");
            refused(&s, "0.2.0", &[&place, "write v0.1.0 there"]);
        }
    }
}

#[test]
fn an_old_tag_beside_version_files_that_are_new_is_named_with_its_line() {
    let s = site(b"--tag v0.1.0\n--tag v0.0.9\n");
    let place = format!("{TEXT}:2 has the tag v0.0.9, and the version files have 0.1.0 already");
    refused(&s, "0.1.0", &[&place, "write v0.1.0 there"]);
}

#[test]
fn a_text_that_is_no_text_too_large_or_missing_is_an_error_with_its_name() {
    broken(
        &site(b"--tag v0.1.0 \xff\n"),
        &["cannot read docs/install.md"],
    );
    let mut long = b"--tag v0.1.0\n".to_vec();
    long.resize((4 << 20) + 1, b'x');
    broken(&site(&long), &["docs/install.md is larger than 4 MB"]);
    broken(&Site::new(LIST), &["cannot read docs/install.md"]);
    long.pop();
    site(&long)
        .w
        .run(&["release", "dry", "0.2.0"])
        .expect(0, &["set the version in docs/install.md, in 1 place"]);
}

#[test]
fn a_text_behind_a_link_or_unknown_to_git_is_refused() {
    let s = site(b"--tag v0.1.0\n");
    s.w.git(&s.w.root, &["mv", TEXT, "docs/real.md"]);
    let link = s.w.root.join(TEXT);
    std::os::unix::fs::symlink("real.md", &link).unwrap();
    s.w.commit("A link");
    gated(&s.w);
    refused(&s, "0.2.0", &["docs/install.md leads through the link"]);
    std::fs::remove_file(&link).unwrap();
    s.w.write(".gitignore", "target/\ndocs/install.md\n");
    s.w.commit("Ignored");
    gated(&s.w);
    s.w.write(TEXT, "--tag v0.1.0\n");
    refused(&s, "0.2.0", &["git does not track docs/install.md"]);
}
