//! The settings the factory needs in Claude Code. They are only shown: widening what agents may do is the owner's.
//!
//! How Claude Code reads a rule: `Bash(x:*)` fits `x` alone or followed by a space, and `*` elsewhere fits any text, spaces
//! included; `\*` is a star. It takes a line apart at `&&`, `;` and `&` and holds every part against the rules; `ask`
//! counts before `allow`. So what else fits an allowed rule than the commands it is for is asked about by a rule of its own.
//! tests/cli/permissions.rs holds the commands that agents are told against what is printed here.
//!
//! It guards against mistakes. It is no sandbox: cargo runs what the agents write.

use crate::out;
use crate::project::Project;
use crate::shell;
use serde_json::json;
use std::path::Path;

/// What every agent and the desk do all day.
const ALLOW: [&str; 21] = [
    "wave-factory doctor:*",
    "wave-factory config:*",
    "wave-factory plan:*",
    "wave-factory worktree:*",
    "wave-factory precheck:*",
    "wave-factory gate:*",
    "wave-factory reds list:*",
    "wave-factory reds check:*",
    "wave-factory reds overdue:*",
    "wave-factory device status:*",
    // Without a star: `set`, `protect` and `unprotect` stay a question.
    "wave-factory machine",
    "cd:*",
    "export WAVE_FACTORY_AGENT=*",
    // Without a folder git only reads: what an agent commits where it stands could be main.
    "git diff:*",
    "git log:*",
    "git status:*",
    "git show:*",
    "mkdir -p:*",
    "mktemp -d:*",
    "echo:*",
    "cat:*",
];

/// What an agent does with git in its worktree, which it names with `-C`: these alone.
const GIT_ALONE: [&str; 5] = ["status", "diff", "log", "show", "ls-files"];
/// And with words behind them. The space keeps out what only begins alike, such as `difftool`.
const GIT_IN_WORKTREES: [&str; 14] = [
    "status",
    "add",
    "commit",
    "diff",
    "log",
    "show",
    "merge",
    "merge-base",
    "rev-parse",
    "ls-files",
    "grep",
    "mv",
    "rm",
    // One side of a conflict, as the integrator is told. `checkout` can also throw work away.
    "checkout-index --force --stage=2",
];

/// What else fits those rules, because one of their words can stand further back, as in `push origin status`: what
/// sends or throws away work, what reaches every worktree, and what leads out of this one.
const GIT_ASKED: [&str; 27] = [
    "push *",
    "reset -*",
    "clean -*",
    "checkout *",
    "switch -*",
    "restore *",
    "stash *",
    "rebase *",
    "branch -*",
    "tag -*",
    "update-ref *",
    "filter-branch *",
    "worktree *",
    // The settings are the owner's too. With the words behind them, or a search for `config` would be asked about.
    "remote * *",
    "config *.* *",
    // `rm` alone refuses to delete what no commit holds.
    "rm -f*",
    "rm -rf*",
    "rm * -f*",
    "rm * -rf*",
    "rm *--force*",
    // A second folder, but not the lines around a hit, as in `grep -C 3`.
    "-C /*",
    "-C .*",
    "-C ~*",
    "-C '*",
    "-C \"*",
    "--git-dir*",
    "--work-tree*",
];

/// What it reads in the desk's checkout.
const GIT_IN_ROOT: [&str; 7] = [
    "status",
    "diff",
    "log",
    "show",
    "rev-parse",
    "ls-files",
    "grep",
];

/// What stays a question each time, even where more is allowed: what the owner decides, and what runs any command.
const ASK: [&str; 13] = [
    "wave-factory merge:*",
    "wave-factory release publish:*",
    "wave-factory device hold:*",
    "wave-factory reds rerun:*",
    "setsid:*",
    "gh:*",
    "git push:*",
    // Reading that writes over a file, or starts a program.
    "git *diff *--output*",
    "git *log *--output*",
    "git *show *--output*",
    "git *grep * -O*",
    // Every process of the user, and a second group: for the day `kill` is allowed.
    "kill -- -1:*",
    "kill -- -* *",
];

/// How cargo is started, and what of it reaches the public, also behind an option or a toolchain.
const CARGO: [&str; 2] = ["cargo", "nice -n 19 cargo"];
const CARGO_ASKED: [&str; 6] = [
    "publish:*",
    "-* publish*",
    "+* publish*",
    "yank:*",
    "owner:*",
    "release:*",
];

/// More than the one folder of an agent, behind `<worktrees>/tmp.`: a second path, the way out, a pattern.
const REMOVAL_ASKED: [&str; 6] = ["* *", "*..*", "*\\**", "*?*", "*[*", "*{*"];

/// What an agent also needs now and then: a job longer than ten minutes, its end, a red looked at alone.
const UNATTENDED: [&str; 3] = ["setsid:*", "kill -- -*", "wave-factory reds rerun:*"];
/// The same for a project that has test devices.
const DEVICES: &str = "wave-factory device hold:*";

fn rule(command: impl AsRef<str>) -> String {
    format!("Bash({})", command.as_ref())
}

/// A folder as the workflow writes it in a command: a plain one bare, any other in single quotes, which stay open here.
fn begun(folder: &Path) -> String {
    let text = shell::quote(&folder.display().to_string());
    text.strip_suffix('\'').map_or(text.clone(), str::to_string)
}

/// git in the desk's checkout.
fn in_root(p: &Project) -> String {
    format!("git -C {}", shell::quote(&p.root.display().to_string()))
}

fn allow(p: &Project) -> Vec<String> {
    let worktrees = begun(&p.worktrees());
    let in_root = in_root(p);
    let mut all: Vec<String> = ALLOW.iter().map(rule).collect();
    all.extend(CARGO.map(|cargo| rule(format!("{cargo}:*"))));
    // The second one is how the workflow's helpers ask, so that git names every file as it is.
    for git in [&in_root, &format!("{in_root} -c core.quotePath=false")] {
        all.extend(GIT_IN_ROOT.iter().map(|sub| rule(format!("{git} {sub}:*"))));
    }
    // A checker's throwaway copy. Made from here, because this folder can be named without a star.
    for copy in ["add --detach", "remove --force"] {
        all.push(rule(format!("{in_root} worktree {copy} {worktrees}/tmp.*")));
    }
    let git = |words: String| rule(format!("git -C {worktrees}/* {words}"));
    all.extend(GIT_ALONE.iter().map(|sub| git(sub.to_string())));
    all.extend(GIT_IN_WORKTREES.iter().map(|sub| git(format!("{sub} *"))));
    // The folders that `mktemp -d -p <worktrees>` makes.
    all.push(rule(format!("rm -rf {worktrees}/tmp.*")));
    all.push(rule("tail:*"));
    all.push(rule("timeout 540 tail:*"));
    all
}

fn ask(p: &Project) -> Vec<String> {
    let worktrees = begun(&p.worktrees());
    let mut all: Vec<String> = ASK.iter().map(rule).collect();
    let mut add = |begin: String, ends: &[&str]| {
        all.extend(ends.iter().map(|end| rule(format!("{begin}{end}"))));
    };
    for cargo in CARGO {
        add(format!("{cargo} "), &CARGO_ASKED);
    }
    add(format!("git -C {worktrees}"), &["*/..*"]);
    add(format!("git -C {worktrees}/* "), &GIT_ASKED);
    for removal in [
        "rm -rf".into(),
        format!("{} worktree remove --force", in_root(p)),
    ] {
        add(format!("{removal} {worktrees}/tmp."), &REMOVAL_ASKED);
    }
    all
}

pub fn print(p: &Project) {
    out::say(
        "for .claude/settings.local.json in this project, if you want it: with this the agents work without asking at \
         every command. It names folders of this computer, so it is not committed. Nothing is changed for you; read it \
         and add it by hand, then start a new session. Know what you allow: cargo, the precheck and the gate run code of \
         the project, which the agents write. What stands in `ask` is asked about each time. A `*` there fits any text, \
         so now and then it asks about something harmless, such as a commit whose message has the word push",
    );
    let proposal = json!({
        "permissions": {
            "allow": allow(p),
            "ask": ask(p),
            "additionalDirectories": [p.worktrees()],
        }
    });
    out::plain(serde_json::to_string_pretty(&proposal).expect("plain data"));
    let mut more = UNATTENDED.map(rule).to_vec();
    if !p.config.device.is_empty() {
        more.push(rule(DEVICES));
    }
    out::say(format!(
        "only when a wave shall run while nobody is there to answer, add to `allow`, and take out of `ask` where it \
         stands: {}. All of them but the kill run any command, so allowing them allows everything, `git push` too",
        more.join(", ")
    ));
}
