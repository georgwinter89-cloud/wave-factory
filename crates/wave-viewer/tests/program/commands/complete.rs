//! Whether a command has everything that its program asks for. What is required stands outside of brackets in the line
//! `Usage:` of its help.

use regex_lite::Regex;

/// Stands for one word that a reader fills in, or that has spaces in it.
const GIVEN: &str = "<given>";

/// The words of a command as the shell takes them, with every placeholder as one word. What a usage line would have in
/// brackets is not there, nor what follows the command on the same line.
fn words(command: &str) -> Vec<String> {
    let mut text = command.to_string();
    for (pattern, with) in [
        (r"'(?:[^']|'\\'')*'", GIVEN),
        (r"\x22[^\x22]*\x22", GIVEN),
        (r"<[^<>]*>", GIVEN),
        (r"\[[^\]]*\]", ""),
        (r" (?:&&|\|\|?|;|>|2>).*$", ""),
    ] {
        let pattern = Regex::new(pattern).unwrap();
        text = pattern.replace_all(&text, with).into_owned();
    }
    text.split_whitespace().map(String::from).collect()
}

/// What the command leaves out, if anything. `path` is how many of its words name the command, `help` is that one's help.
pub fn left_out(command: &str, path: usize, help: &str) -> Option<String> {
    let usage = help.lines().find_map(|l| l.strip_prefix("Usage: "));
    let usage = usage.expect("clap writes a usage line");
    let given = words(command);
    let given = &given[path..];
    let is_there = |option: &str| {
        let is_it = |w: &String| w.split('=').next() == Some(option);
        given.iter().take_while(|w| *w != "--").any(is_it)
    };
    if is_there("--help") || is_there("--version") {
        return None;
    }
    let mut values = 0;
    let mut words = given.iter();
    while let Some(word) = words.next() {
        if word == "--" {
            continue;
        }
        if word.starts_with("--") {
            // In the list of options one that takes a value has its name behind it.
            if help.contains(&format!("{word} <")) {
                // Nothing behind it, or the next option: clap refuses both.
                if words.next().is_none_or(|w| w.starts_with("--")) {
                    return Some(format!("a value for {word}"));
                }
            }
        } else {
            values += 1;
        }
    }
    let optional = Regex::new(r"\[[^\]]*\]").unwrap();
    let usage = optional.replace_all(usage, "");
    // `<TEXT|--file <PATH>>` is one thing, too: the value of the option goes, or its space would make two of it.
    let own_value = Regex::new(r"(\|--[a-z-]+) <[^<>]*>").unwrap();
    let usage = own_value.replace_all(&usage, "$1").into_owned();
    let mut wanted = usage.split_whitespace().skip(path);
    while let Some(word) = wanted.next() {
        if word == "--" {
            continue;
        }
        // `<FOLDER|--all>`: a value, or one of the options that stand for it.
        let mut instead = word.trim_matches(['<', '>']).split('|');
        if instead.any(|w| w.starts_with("--") && word.starts_with('<') && is_there(w)) {
            continue;
        }
        if word.starts_with("--") {
            wanted.next();
            if !is_there(word) {
                return Some(word.into());
            }
        } else if values == 0 {
            return Some(word.into());
        } else {
            values -= 1;
        }
    }
    None
}

#[test]
fn placeholders_and_quoted_words_are_one_word_each() {
    for (command, want) in [
        (
            "x merge <the wave> --yes 'it is done'",
            "x merge <given> --yes <given>",
        ),
        (r"x '<the owner'\''s own words>' y", "x <given> y"),
        ("x \"two words\" [--more <n>] && y z", "x <given>"),
    ] {
        assert_eq!(words(command).join(" "), want, "{command}");
    }
}
