//! What the page and the program tell a visitor to type is right, and the same in both languages.

use regex_lite::Regex;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every command that these files quote: `wave-factory …`, `wave-viewer …` and the skills `/wave-factory:…`.
fn named(files: &[&str]) -> Vec<String> {
    let quoted = Regex::new(r"[“„`'](/?wave-(?:factory|viewer)[ :][^”“`'\n]+)[”“`']").unwrap();
    let mut all: Vec<String> = Vec::new();
    for file in files {
        let path = root().join("crates/wave-viewer").join(file);
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{file}: {e}"));
        all.extend(quoted.captures_iter(&text).map(|c| c[1].into()));
    }
    all.sort();
    all
}

/// The whole list stands here, so that no command comes or changes without somebody asking the program's `--help` for it.
#[test]
fn the_viewer_names_these_commands_and_no_others_in_both_languages() {
    let words = [
        "/wave-factory:setup",
        "wave-factory machine",
        "wave-factory precheck",
        // The page fills in what an agent has called.
        "wave-factory {sub}",
    ];
    assert_eq!(named(&["web/lang/en.js", "web/lang/en-notes.js"]), words);
    assert_eq!(named(&["web/lang/de.js", "web/lang/de-notes.js"]), words);
    let empty_page = named(&["web/live.js"]);
    assert_eq!(empty_page, ["/wave-factory:plan", "wave-viewer --demo"]);
    // `protect` or `unprotect`.
    let hidden_names = named(&["src/settings/mod.rs"]);
    assert_eq!(hidden_names, ["wave-factory machine {word} <folder>"]);
    for skill in ["setup", "plan"] {
        let file = root().join("plugin/skills").join(skill).join("SKILL.md");
        assert!(file.is_file(), "there is no skill {skill}");
    }
}
