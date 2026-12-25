//! What the page and the program tell a visitor to type exists.

use regex_lite::Regex;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Every command that a text quotes: `wave-factory …`, `wave-viewer …` and the skills `/wave-factory:…`.
fn named(text: &str) -> Vec<String> {
    let quoted = Regex::new(r"[“„`'](/?wave-(?:factory|viewer)[ :][^”“`'\n]+)[”“`']").unwrap();
    quoted.captures_iter(text).map(|c| c[1].into()).collect()
}

/// What is wrong with a command, if anything. Its words are looked for among the subcommands in the program's command line.
fn wrong(command: &str, cli: &str) -> Option<String> {
    if let Some(skill) = command.strip_prefix("/wave-factory:") {
        let file = root().join("plugin/skills").join(skill).join("SKILL.md");
        return (!file.is_file()).then(|| format!("there is no skill {skill}"));
    }
    if let Some(options) = command.strip_prefix("wave-viewer ") {
        let known = |o: &&str| !o.starts_with("--") || crate::USAGE.contains(&format!("  {o} "));
        let unknown = options.split(' ').find(|o| !known(o))?;
        return Some(format!("wave-viewer has no {unknown}"));
    }
    let is_word = |w: &&str| w.chars().all(|c| c.is_ascii_lowercase());
    let words = command.split(' ').skip(1).take_while(is_word);
    let unknown = |w: &&str| {
        let name = w[..1].to_uppercase() + &w[1..];
        !Regex::new(&format!(r"(?m)^    {name}\b"))
            .unwrap()
            .is_match(cli)
    };
    let unknown = words.into_iter().find(unknown)?;
    Some(format!("wave-factory has no {unknown}"))
}

#[test]
fn every_command_the_viewer_names_exists_in_both_languages() {
    let cli = read("crates/wave-factory/src/cli.rs");
    let texts = [
        "crates/wave-viewer/web/lang/en.js",
        "crates/wave-viewer/web/lang/en-notes.js",
        "crates/wave-viewer/web/lang/de.js",
        "crates/wave-viewer/web/lang/de-notes.js",
        "crates/wave-viewer/web/live.js",
        "crates/wave-viewer/src/settings/mod.rs",
    ]
    .map(|file| named(&read(file)));
    for command in texts.iter().flatten() {
        assert_eq!(wrong(command, &cli), None, "{command}");
    }
    let all = |list: &[Vec<String>]| {
        let mut all = list.concat();
        all.sort();
        all
    };
    assert_eq!(all(&texts[..2]), all(&texts[2..4]), "the two languages");
    // A project that is not set up is sent to the setup, and one without a wave to the plan.
    let told = texts.concat();
    for command in [
        "/wave-factory:setup",
        "/wave-factory:plan",
        "wave-viewer --demo",
        "wave-factory machine",
        "wave-factory machine {word} <folder>",
    ] {
        assert!(told.iter().any(|c| c == command), "{command}: {told:?}");
    }
    for (command, why) in [
        ("/wave-factory:set-up", "no skill set-up"),
        ("wave-factory machines", "no machines"),
        ("wave-factory machine protects", "no protects"),
        ("wave-viewer --demos", "no --demos"),
    ] {
        assert!(wrong(command, &cli).unwrap().contains(why), "{command}");
    }
}
