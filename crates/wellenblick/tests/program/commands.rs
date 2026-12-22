//! Every command of the two programs that a text names exists, with every option it names. An agent types what it reads.

use crate::harness::{PROGRAM, wave_factory};
use regex_lite::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The markdown files that name commands, and the workflow's script.
fn texts() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = |folder: &str| {
        let all = std::fs::read_dir(root.join(folder)).unwrap();
        all.map(|e| e.unwrap().path()).collect::<Vec<_>>()
    };
    let skills = files("plugin/skills")
        .into_iter()
        .map(|s| s.join("SKILL.md"));
    let folders = ["", "docs", "crates/wave-factory/templates"];
    let mut found: Vec<PathBuf> = folders
        .iter()
        .flat_map(|f| files(f))
        .chain(skills)
        .collect();
    found.retain(|f| f.extension().is_some_and(|e| e == "md"));
    found.push(root.join("plugin/workflows/wave.js"));
    found
}

/// The commands of a text: in markdown what stands as code, in the script what follows the program's name.
fn commands(file: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(file).unwrap();
    let text = text.replace("\"$WAVE_FACTORY_AGENT\"", "<who>");
    let find = |pattern: &str, text: &str| -> Vec<String> {
        let regex = Regex::new(pattern).unwrap();
        let all = regex.captures_iter(text);
        all.map(|c| c[1].split_whitespace().collect::<Vec<_>>().join(" "))
            .collect()
    };
    if file.ends_with("wave.js") {
        return find(r"\b(wave-factory [a-z][^.,;:()`'\x22\n]*)", &text);
    }
    let block = Regex::new(r"(?s)```.*?```").unwrap();
    // The lines of a fenced or an indented block, without a comment behind the command.
    let mut found = find(
        r"(?m)^(?:    |[a-z]+ = \x22)?((?:wave-factory|wellenblick)(?: [^#\x22\n]*)?)[^\n]*$",
        &text,
    );
    let prose = block.replace_all(&text, "");
    found.extend(find(r"`((?:wave-factory|wellenblick)(?: [^`]*)?)`", &prose));
    found
}

struct Helps(HashMap<String, String>);

impl Helps {
    fn of(&mut self, words: &[&str]) -> &str {
        self.0.entry(words.join(" ")).or_insert_with(|| {
            let program = match words[0] {
                "wellenblick" => Path::new(PROGRAM),
                _ => wave_factory(),
            };
            let mut c = Command::new(program);
            let out = c.args(&words[1..]).arg("--help").output().unwrap();
            assert!(out.status.success(), "{words:?} has no help");
            String::from_utf8(out.stdout).unwrap()
        })
    }

    /// What is wrong with a command, if anything.
    fn wrong(&mut self, command: &str) -> Option<String> {
        let words: Vec<&str> = command.split(' ').take_while(|w| *w != "--").collect();
        let is_word = |w: &&&str| w.chars().all(|c| c.is_ascii_lowercase());
        let mut path = vec![words[0]];
        for word in words[1..].iter().take_while(is_word) {
            let help = self.of(&path);
            let Some((_, list)) = help.split_once("\nCommands:\n") else {
                break;
            };
            let list = list.split("\n\n").next().unwrap();
            if !list
                .lines()
                .any(|l| l.split_whitespace().next() == Some(word))
            {
                return Some(format!("{path:?} has no {word}"));
            }
            path.push(word);
        }
        let help = self.of(&path);
        let named = |option: &str| {
            let ends = |c: char| !c.is_ascii_lowercase() && c != '-';
            help.split(ends).any(|w| w == option)
        };
        let mut options = words.iter().filter(|w| w.starts_with("--"));
        // A usage line has its optional parts in brackets.
        let option = options.find(|w| !named(w.split(['=', ']']).next().unwrap()));
        option.map(|o| format!("{path:?} has no {o}"))
    }
}

#[test]
fn every_command_a_text_names_exists() {
    let mut helps = Helps(HashMap::new());
    let mut seen = 0;
    let mut wrong = Vec::new();
    for file in texts() {
        for command in commands(&file) {
            seen += 1;
            let why = helps.wrong(&command);
            wrong.extend(why.map(|w| format!("{}: {command}: {w}", file.display())));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(seen > 80, "only {seen} commands were found");
    for (command, why) in [
        ("wave-factory gates a", "no gates"),
        ("wave-factory reds lists", "no lists"),
        ("wave-factory gate a --waves x", "no --waves"),
        ("wellenblick --projekt x", "no --projekt"),
    ] {
        assert!(helps.wrong(command).unwrap().contains(why), "{command}");
    }
}
