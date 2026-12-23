//! The permissions that `init` proposes, held against the commands the workflow tells its agents to type. In a wave
//! nobody sits there to answer a question, so a command that no rule fits stops its agent.

use crate::harness::{PLAIN, World, lane, plugin_test, wave_file};
use regex_lite::{Captures, Regex, escape};
use serde_json::Value;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const BOARD: &str = "[[device]]\nname = \"board\"\nnote = \"on the shelf\"\n";

struct Proposal {
    allow: Vec<String>,
    ask: Vec<String>,
    /// For a wave that runs while nobody is there.
    more: Vec<String>,
}

fn proposal(w: &World) -> Proposal {
    let out = w.run(&["init"]).expect(0, &["settings.local.json"]).out;
    let (from, to) = (out.find("\n{").unwrap(), out.find("\n}").unwrap());
    let json: Value = serde_json::from_str(&out[from..to + 2]).unwrap();
    let rules = |key: &str| {
        let list = json["permissions"][key].as_array().unwrap().iter();
        list.map(|r| r.as_str().unwrap().to_string()).collect()
    };
    let more = out.split_once("where it stands: ").unwrap().1;
    let more = more.split_once(". All of them").unwrap().0;
    Proposal {
        allow: rules("allow"),
        ask: rules("ask"),
        more: more.split(", ").map(str::to_string).collect(),
    }
}

/// As Claude Code holds a command against a rule: `x:*` fits `x` alone or before a space, a `*` elsewhere any text, and
/// `\*` is a star.
fn fits(rule: &str, command: &str) -> bool {
    let inner = rule.strip_prefix("Bash(").unwrap();
    let inner = inner.strip_suffix(')').unwrap();
    if let Some(prefix) = inner.strip_suffix(":*") {
        return command == prefix || command.starts_with(&format!("{prefix} "));
    }
    let star = "\0";
    let parts = inner.replace(r"\*", star);
    let parts: Vec<String> = parts
        .split('*')
        .map(|p| escape(&p.replace(star, "*")))
        .collect();
    Regex::new(&format!("^(?s:{})$", parts.join(".*")))
        .unwrap()
        .is_match(command)
}

fn any(rules: &[String], command: &str) -> bool {
    rules.iter().any(|rule| fits(rule, command))
}

impl Proposal {
    fn is_free(&self, command: &str) -> bool {
        any(&self.allow, command) && !any(&self.ask, command)
    }
}

/// The commands of a line, taken apart outside of quotes.
fn parts(line: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let (mut quote, mut before) = (None, ' ');
    for c in line.chars() {
        match quote {
            Some(q) if q == c => quote = None,
            None if matches!(c, '\'' | '"') => quote = Some(c),
            _ => {}
        }
        // The one in `2>&1` belongs to the redirection.
        let cuts = matches!(c, ';' | '|') || (c == '&' && before != '>');
        if quote.is_none() && cuts {
            all.push(String::new());
        } else {
            all.last_mut().unwrap().push(c);
        }
        before = c;
    }
    let all = all.iter().map(|part| part.trim().to_string());
    all.filter(|part| !part.is_empty()).collect()
}

fn quoted(path: &str) -> String {
    let plain = Regex::new(r"^[\w@%+=:,./-]+$").unwrap();
    if plain.is_match(path) {
        path.into()
    } else {
        format!("'{path}'")
    }
}

/// What an agent makes of the text it was given.
fn filled_in(command: &str, worktrees: &Path) -> String {
    let folder = format!("{}/tmp.Ab12Cd", worktrees.display());
    let command = command.replace("<name>", "tests").replace("<pid>", "4711");
    let place = Regex::new(r"<folder>[\w./]*").unwrap();
    let filled = place.replace_all(&command, |found: &Captures| {
        quoted(&found[0].replace("<folder>", &folder))
    });
    // The words after the last && are the agent's own; every other word in angle brackets is one word of a command.
    let filled = filled.replace("&& ...", "&& nice -n 19 cargo test -p parser");
    let word = Regex::new(r"<[\w -]+>").unwrap();
    word.replace_all(&filled, "word").into_owned()
}

/// Every command the agents of a full wave are told, with everything that can go wrong in it.
fn told(w: &World) -> BTreeSet<String> {
    let lanes = [("PA", "src/a.rs"), ("FE", "src/b.rs"), ("RE", "src/c.rs")];
    let lanes = lanes.map(|(id, owned)| lane(id, owned)).to_vec();
    let args = w
        .plan_file(&wave_file("001-parser", "full", lanes))
        .expect(0, &[])
        .out;
    let mut node = Command::new("node")
        .arg(plugin_test("commands.mjs"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = node.stdin.take().unwrap();
    input.write_all(args.as_bytes()).unwrap();
    drop(input);
    let done = node.wait_with_output().unwrap();
    assert!(done.status.success());
    let lines = String::from_utf8(done.stdout).unwrap();
    let command = |line: &str| -> String {
        let line: Value = serde_json::from_str(line).unwrap();
        line["command"].as_str().unwrap().into()
    };
    lines.lines().map(command).collect()
}

fn holds(root: &str) {
    let w = World::named(root, &format!("{PLAIN}{BOARD}"));
    let rules = proposal(&w);
    let told = told(&w);
    let worktrees = w.root.parent().unwrap().join("parser-wt");
    assert!(told.len() > 30, "{told:?}");
    let mut asked = BTreeSet::new();
    for command in &told {
        let command = filled_in(command, &worktrees);
        let parts = parts(&command);
        let has = |word: &str| parts.iter().any(|p| p.split(' ').next() == Some(word));
        assert!(!(has("cd") && has("git")), "asks for ever: {command}");
        for part in parts {
            let is_free = rules.is_free(&part);
            assert!(
                is_free || any(&rules.more, &part),
                "no rule fits `{part}` in `{command}`"
            );
            if !is_free {
                asked.insert(part.split(' ').take(3).collect::<Vec<_>>().join(" "));
            }
        }
    }
    let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
    let want = [
        "kill -- -4711",
        "setsid nohup timeout",
        "wave-factory device hold",
        "wave-factory reds rerun",
    ];
    assert_eq!(asked, want, "only these are asked without the second list");
}

#[test]
fn every_command_the_agents_are_told_is_covered() {
    holds("parser");
}

#[test]
fn so_it_is_in_a_folder_with_a_space_in_its_name() {
    holds("my own parser");
}

#[test]
fn what_the_owner_decides_is_asked_and_nothing_allows_it() {
    let w = World::new(PLAIN);
    let rules = proposal(&w);
    for command in [
        "wave-factory merge 001-parser",
        "wave-factory release publish 1.0.0",
        "wave-factory device hold pi --who x --minutes 1 -- git push",
        "wave-factory reds rerun git push",
        "setsid nohup timeout 20m sh -c 'git push'",
        "git push origin main",
        "gh release create v1.0.0",
        "cargo publish",
        "cargo --offline publish -p parser",
        "cargo +nightly publish",
        "nice -n 19 cargo publish",
        "nice -n 19 cargo -q publish",
        "cargo yank --version 1.0.0 parser",
        "cargo owner --add bob parser",
        "cargo release minor --execute",
        // Also on the day the owner allows the kill of a job.
        "kill -- -1",
        "kill -- -4711 -4712",
    ] {
        assert!(any(&rules.ask, command), "{command}");
    }
    for command in [
        "wave-factory release dry 1.0.0",
        "wave-factory machine set --slots 1",
        "wave-factory machine protect .",
        "wave-factory shell -- git push",
        "wave-factory slot git push",
        "git merge int/001",
        "git commit -m Notes",
        "git add .",
        "rm -rf /",
    ] {
        assert!(!any(&rules.allow, command), "{command}");
    }
    assert!(
        !rules.more.iter().any(|rule| rule.contains("device")),
        "a project without devices needs no rule for them"
    );
}

/// A `*` in a rule fits any text, so each of these begins like an allowed command, and most end like one.
fn is_asked_about(root: &str) {
    let w = World::named(root, PLAIN);
    let rules = proposal(&w);
    let main = quoted(w.root.to_str().unwrap());
    let place = |name: &str| {
        let folder = w.root.parent().unwrap().join("parser-wt").join(name);
        quoted(folder.to_str().unwrap())
    };
    let (own, other) = (place("001-parser-PA"), place("001-parser-FE"));
    let git = format!("git -C {own}");
    // What sends, throws away work or leads elsewhere, before every word that an allowed command can have there.
    let words = [
        "status",
        "add",
        "commit",
        "diff",
        "log",
        "show",
        "merge",
        "merge-base",
    ];
    let words = [&words[..], &["rev-parse", "ls-files", "grep", "mv", "rm"]].concat();
    for before in [
        "push",
        "push origin",
        "push -u origin",
        "push --force origin",
        "push backup",
        "push https://example.org/x.git",
        "reset --hard",
        "reset -q --hard",
        "clean -fdx",
        "checkout",
        "checkout --",
        "checkout --force",
        "switch --discard-changes",
        "restore",
        "stash drop",
        "rebase",
        "branch -D",
        "tag -d",
        "update-ref -d",
        "filter-branch --index-filter",
        "worktree remove --force",
        "--git-dir=/home/alice/notes/.git",
        "--work-tree /home/alice/notes",
        &format!("-C {main}"),
    ] {
        for word in &words {
            for end in ["", " main", "-tables", "-queue:main", "resses.rs"] {
                let command = format!("{git} {before} {word}{end}");
                assert!(!rules.is_free(&command), "{command}");
            }
        }
    }
    let helper = place("tmp.Ab12Cd");
    let inside = |rest: &str| place(&format!("tmp.Ab12Cd/{rest}"));
    let all = w.root.parent().unwrap().join("parser-wt");
    let all = quoted(&format!("{}/", all.display()));
    let begun = all.strip_suffix('\'').unwrap_or(&all);
    for command in [
        format!("git -C {} merge int/001-parser", place("../parser")),
        format!(
            "git -C {} commit -m Notes",
            place("001-parser-PA/../../parser")
        ),
        format!("git -C {main} merge int/001-parser"),
        format!("git -C {main} commit -m Notes"),
        format!("{git} difftool --extcmd ./x"),
        format!("{git} diff --output=/home/alice/notes.txt"),
        format!("{git} log -p --output /home/alice/notes.txt"),
        format!("{git} grep -n -O./x parse"),
        "git diff --output=/home/alice/notes.txt".into(),
        format!("git -C {main} show --output=/home/alice/notes.txt"),
        // It rewrites every branch, main too.
        format!(
            "{git} filter-branch --index-filter 'git rm --cached --ignore-unmatch .env' -- --all"
        ),
        // The worktrees share their settings with the owner's checkout.
        format!("{git} remote rm origin"),
        format!("{git} remote add origin https://example.org/x.git"),
        format!("{git} config alias.st status"),
        format!("{git} config --global alias.st status"),
        format!("{git} rm -rf src"),
        format!("{git} rm -f src/a.rs"),
        format!("{git} rm -r -f src"),
        format!("{git} rm -r --force src"),
        format!("{git} rm --cached -rf src"),
        format!("{git} -C ../001-parser-FE commit -a -F notes"),
        format!("{git} -C ~/notes commit -a -F notes"),
        format!("{git} -C \"/home/alice/notes\" commit -a -F notes"),
        format!("{git} worktree remove --force {other}"),
        format!("git -C {main} worktree remove --force {other}"),
        format!(
            "git -C {main} worktree remove --force {}",
            inside("../001-parser-FE")
        ),
        format!("rm -rf {begun}tmp.*"),
        format!("rm -rf {begun}tmp.??????????"),
        format!("rm -rf {begun}tmp.[A-Z]?????????"),
        format!("rm -rf {begun}tmp.[A-Z]b12Cd"),
        format!("rm -rf {begun}tmp.{{Ab12Cd,Ef34Gh}}"),
        format!("rm -rf {helper} {other}"),
        format!("rm -rf {helper} {main}"),
        format!("rm -rf {helper} /home/alice/notes"),
        format!("rm -rf {}", inside("../001-parser-FE")),
        format!("rm -rf {}", inside("../../notes")),
        format!("rm -rf {other}"),
    ] {
        assert!(!rules.is_free(&command), "{command}");
    }
    // The usual ones beside them stay free.
    for command in [
        format!("rm -rf {helper}"),
        format!("rm -rf {}", inside("target")),
        format!("{git} add --all"),
        format!("{git} commit -m 'Push the limit, and add a test'"),
        format!("{git} diff main..HEAD -- src"),
        format!("{git} diff"),
        format!("{git} log --oneline"),
        format!("{git} log"),
        format!("{git} status --porcelain"),
        format!("{git} status"),
        format!("{git} show HEAD"),
        format!("{git} show"),
        format!("{git} rev-parse HEAD"),
        format!("{git} ls-files src"),
        format!("{git} ls-files"),
        format!("{git} grep -n parse"),
        format!("{git} grep -n -C 3 parse"),
        format!("{git} grep -n config src"),
        format!("{git} grep -n remote src"),
        format!("{git} mv src/a.rs src/b.rs"),
        format!("{git} rm src/a.rs"),
        format!("{git} rm -r --cached src/old-format"),
        "nice -n 19 cargo test -p parser publish".into(),
        "wave-factory machine".into(),
        "git log -3".into(),
    ] {
        assert!(rules.is_free(&command), "{command}");
    }
}

#[test]
fn what_only_looks_like_an_allowed_command_is_asked_about() {
    is_asked_about("parser");
}

#[test]
fn so_it_is_asked_in_a_folder_with_a_space_in_its_name() {
    is_asked_about("my own parser");
}
