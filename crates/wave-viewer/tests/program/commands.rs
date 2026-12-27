//! Every command of the two programs that a text names exists, with every option it names, and one that is to be typed as it
//! stands leaves out nothing. An agent types what it reads.

mod complete;
mod viewer;

use crate::harness::{PROGRAM, wave_factory};
use regex_lite::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The markdown files and forms that name commands, the workflow's script, and the viewer's own words.
fn texts() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = |folder: &str| {
        let all = std::fs::read_dir(root.join(folder)).unwrap();
        all.map(|e| e.unwrap().path()).collect::<Vec<_>>()
    };
    let skills = files("plugin/skills")
        .into_iter()
        .map(|s| s.join("SKILL.md"));
    let folders = [
        "",
        "docs",
        "crates/wave-factory/templates",
        ".github",
        ".github/ISSUE_TEMPLATE",
    ];
    let mut found: Vec<PathBuf> = folders
        .iter()
        .flat_map(|f| files(f))
        .chain(skills)
        .collect();
    found.retain(|f| f.extension().is_some_and(|e| e == "md" || e == "yml"));
    found.push(root.join("plugin/workflows/wave.js"));
    let viewer = root.join("crates/wave-viewer");
    found.extend(files("crates/wave-viewer/web/lang"));
    found.extend(["web/live.js", "src/settings/mod.rs"].map(|f| viewer.join(f)));
    found
}

struct Named {
    command: String,
    meant: Meant,
}

#[derive(Clone, Copy, PartialEq)]
enum Meant {
    /// Typed as it stands: it stands in a block of its own, or behind "run".
    Typed,
    /// Typed as it stands when something follows the command's name, else that name.
    Either,
    /// Only a name.
    Name,
}

impl Named {
    fn new(command: &str, meant: Meant) -> Named {
        let words: Vec<&str> = command.split_whitespace().collect();
        Named {
            command: words.join(" "),
            meant,
        }
    }
}

/// The commands of a text: in markdown what stands as code, in the script what follows the program's name.
fn commands(file: &Path) -> Vec<Named> {
    let text = std::fs::read_to_string(file).unwrap();
    let text = text.replace("\"$WAVE_FACTORY_AGENT\"", "<who>");
    if file.ends_with("wave.js") {
        in_script(&text)
    } else if file.extension().is_some_and(|e| e == "js" || e == "rs") {
        viewer::commands(&text)
    } else {
        in_markdown(&text)
    }
}

/// What agents are to type stands between backticks in their texts, which `cmd()` puts there. The rest are names.
fn in_script(text: &str) -> Vec<Named> {
    let filled = Regex::new(r"\$\{[A-Za-z][^{}()]*\}").unwrap();
    let text = filled.replace_all(text, "<given>");
    let joined = Regex::new(r#"" \+ [a-z]+ \+ ""#).unwrap();
    let text = joined.replace_all(&text, "<given>");
    let typed = Regex::new(r"(?:cmd\((?:begin \+ )?['`]|`)(wave-factory [a-z][^`'\n]*)").unwrap();
    // One that has a text in single quotes stands in double ones.
    let quoted = Regex::new(r#"cmd\((?:begin \+ )?"(wave-factory [a-z][^"\n]*)""#).unwrap();
    let name = Regex::new(r"\b(wave-factory [a-z][^.,;:()`'\x22\n]*)").unwrap();
    let mut found: Vec<Named> = typed
        .captures_iter(&text)
        .chain(quoted.captures_iter(&text))
        .map(|c| Named::new(&c[1], Meant::Typed))
        .collect();
    let names = name.captures_iter(&text);
    found.extend(names.map(|c| Named::new(&c[1], Meant::Name)));
    found
}

fn in_markdown(text: &str) -> Vec<Named> {
    let block = Regex::new(r"(?s)```.*?```").unwrap();
    // The lines of a fenced or an indented block, without a comment behind the command. `! ` sends one from the chat.
    let line = Regex::new(
        r"(?m)^(?:    |[a-z]+ = \x22)?(?:! )?((?:wave-factory|wave-viewer)(?: (?:[^#\x22\n]|\x22[^\x22\n]*\x22)*)?)(?:[#\x22][^\n]*)?$",
    )
    .unwrap();
    let mut found: Vec<Named> = line
        .captures_iter(text)
        .map(|c| Named::new(&c[1], Meant::Typed))
        .collect();
    let prose = block.replace_all(text, "");
    let code = Regex::new(r"`((?:wave-factory|wave-viewer)(?: [^`]*)?)`").unwrap();
    for c in code.captures_iter(&prose) {
        let (all, command) = (c.get(0).unwrap(), &c[1]);
        let before = prose[..all.start()].split_whitespace().next_back();
        let behind = prose[all.end()..].split_whitespace().next();
        let runs = before.is_some_and(|w| ["Run", "run", "type"].contains(&w));
        // "Run it again" or "once more" means the command as it was typed before, and only names it.
        let again = behind.is_some_and(|w| w.starts_with("again") || w == "once");
        let meant = if runs && !again {
            Meant::Typed
        } else {
            Meant::Either
        };
        found.push(Named::new(command, meant));
    }
    found
}

struct Helps(HashMap<String, String>);

impl Helps {
    fn of(&mut self, words: &[&str]) -> &str {
        self.0.entry(words.join(" ")).or_insert_with(|| {
            let program = match words[0] {
                "wave-viewer" => Path::new(PROGRAM),
                _ => wave_factory(),
            };
            let mut c = Command::new(program);
            let out = c.args(&words[1..]).arg("--help").output().unwrap();
            assert!(out.status.success(), "{words:?} has no help");
            String::from_utf8(out.stdout).unwrap()
        })
    }

    /// What is wrong with a command, if anything.
    fn wrong(&mut self, Named { command, meant }: &Named) -> Option<String> {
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
        if let Some(option) = option {
            return Some(format!("{path:?} has no {option}"));
        }
        let is_name = match meant {
            Meant::Typed => false,
            Meant::Either => words.len() == path.len(),
            Meant::Name => true,
        };
        // The viewer's help is written by hand in a form of its own, and nothing in it is required.
        if is_name || words[0] == "wave-viewer" {
            return None;
        }
        let missing = complete::left_out(command, path.len(), help);
        missing.map(|m| format!("{path:?} needs {m}"))
    }
}

#[test]
fn every_command_a_text_names_exists() {
    let mut helps = Helps(HashMap::new());
    let mut seen = 0;
    let mut wrong = Vec::new();
    for file in texts() {
        for command in commands(&file) {
            let is_only_on_macos = ["detach", "await"]
                .map(|name| format!("wave-factory {name}"))
                .iter()
                .any(|name| command.command.starts_with(name));
            if is_only_on_macos && !cfg!(target_os = "macos") {
                continue;
            }
            seen += 1;
            let why = helps.wrong(&command);
            let command = &command.command;
            wrong.extend(why.map(|w| format!("{}: {command}: {w}", file.display())));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(seen > 80, "only {seen} commands were found");
}

/// The bug this file has missed once: a skill said to run a command that always ended with "--json is required".
#[test]
fn a_command_that_cannot_run_is_found() {
    let mut helps = Helps(HashMap::new());
    let mut wrong = |text: &str| -> Vec<String> {
        let named = in_markdown(text);
        assert_eq!(named.len(), 1, "{text}");
        named.iter().filter_map(|n| helps.wrong(n)).collect()
    };
    for (text, why) in [
        ("`wave-factory gates a`", "no gates"),
        ("`wave-factory reds lists`", "no lists"),
        ("`wave-factory gate a --waves x`", "no --waves"),
        ("`wave-viewer --projekt x`", "no --projekt"),
        ("`wave-factory gate a`", "needs --wave"),
        ("Then run `wave-factory merge`.", "needs --owner-said"),
        ("Run `wave-factory plan`, then", "needs <FILE>"),
        ("```sh\nwave-factory worktree\n```", "needs <COMMAND>"),
        ("    wave-factory release dry  # first", "needs <VERSION>"),
        ("`wave-factory merge 001-x`", "needs --owner-said"),
        ("`wave-factory gate a --wave`", "needs a value for --wave"),
        (
            "`wave-factory merge <wave> --owner-said`",
            "needs a value for --owner-said",
        ),
        (
            "`wave-factory device hold pi --who --minutes 5 -- x`",
            "needs a value for --who",
        ),
        (
            "`wave-factory merge --owner-said 'yes, merge 001-x'`",
            "needs <WAVE>",
        ),
        ("`wave-factory gate --wave <wave>`", "needs <PART>"),
        ("    ! wave-factory permission --add", "no permission"),
        ("run = \"wave-factory gate a\"", "needs --wave"),
        ("    wave-factory machine unprotect", "needs <FOLDER|--all>"),
        ("`wave-factory worktree add PA <wave>`", "needs <FROM>"),
        (
            "`wave-factory device hold <name> --who me --minutes 5`",
            "needs <COMMAND>...",
        ),
        ("    wave-factory talk answer 3", "needs <TEXT|--file>"),
        (
            "    wave-factory talk answer '<text>'",
            "needs <TEXT|--file>",
        ),
        ("    wave-factory talk ask --to PA", "needs <TEXT|--file>"),
        ("    wave-factory talk tell '<text>'", "needs --to"),
    ] {
        let found = wrong(text);
        assert!(found.iter().any(|w| w.contains(why)), "{text}: {found:?}");
    }
    for text in [
        "`wave-factory merge` waits for a release",
        "run `wave-factory plan` again",
        "Run `wave-factory doctor`.",
        "Run `wave-factory --version`.",
        "! wave-factory permissions --add",
        "    wave-factory doctor --plugin \"${CLAUDE_PLUGIN_ROOT}\"  # both",
        "    wave-factory machine unprotect --all",
        "    wave-factory machine unprotect <folder>",
        "```sh\nwave-viewer\n```",
        "    wave-factory gate <a|b|all> --wave=<wave>",
        "    wave-factory device hold pi --who <who> --minutes <n> -- ssh pi timeout 5m ./run",
        r"    wave-factory merge <wave> --owner-said '<the owner'\''s own words>'",
        "    wave-factory talk answer <n> '<text>'",
        "    wave-factory talk ask --to <lane> --file <folder>/text",
    ] {
        assert_eq!(wrong(text), [""; 0], "{text}");
    }
}
