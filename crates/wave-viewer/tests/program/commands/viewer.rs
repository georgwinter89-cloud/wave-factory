//! What the viewer's page and program tell a visitor to type: the skills exist, and both languages name the same. That the
//! commands of the two programs exist, the test of all texts asks their `--help`.

use super::{Meant, Named};
use regex_lite::Regex;
use std::path::{Path, PathBuf};

/// `wave-factory …`, `wave-viewer …` and the skills `/wave-factory:…`, in the quotes of both languages.
fn quoted(text: &str) -> Vec<String> {
    let quoted = Regex::new(r"[“„`'](/?wave-(?:factory|viewer)[ :][^”“`'\n]*)[”“`']").unwrap();
    let found = quoted.captures_iter(text);
    found.map(|c| c[1].to_string()).collect()
}

/// The commands among them, without the skills.
pub fn commands(text: &str) -> Vec<Named> {
    let mut found = quoted(text);
    found.retain(|c| !c.starts_with('/'));
    // What they fill in: the name of a subcommand, and `protect` or `unprotect`.
    let filled = |c: &String| c.replace("{sub}", "").replace("{word}", "protect");
    let all = found.iter().map(filled);
    all.map(|c| Named::new(&c, Meant::Either)).collect()
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn named(files: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for file in files {
        let path = root().join("crates/wave-viewer").join(file);
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{file}: {e}"));
        all.extend(quoted(&text));
    }
    all.sort();
    all
}

/// The lists say what a visitor is told at all: one that a text loses in both languages is missed nowhere else.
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
    let all = words.into_iter().chain(empty_page.iter().map(|c| &**c));
    let skills: Vec<&str> = all
        .filter_map(|c| c.strip_prefix("/wave-factory:"))
        .collect();
    assert_eq!(skills.len(), 2, "{skills:?}");
    for skill in skills {
        let file = root().join("plugin/skills").join(skill).join("SKILL.md");
        assert!(file.is_file(), "there is no skill {skill}");
    }
}

/// The page's words stand in the quotes of their language, with parts that it fills in.
#[test]
fn the_viewers_own_words_are_read() {
    let named = commands(
        "a: 'run „wave-factory machine {word} <folder>“', b: '“wave-factory {sub}”', c: '/wave-factory:plan'",
    );
    let commands: Vec<&str> = named.iter().map(|n| &*n.command).collect();
    assert_eq!(
        commands,
        ["wave-factory machine protect <folder>", "wave-factory"]
    );
}
