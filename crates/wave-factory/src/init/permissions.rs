//! The settings the factory needs in Claude Code. They are only shown: widening what agents may do is the owner's.
//!
//! How Claude Code reads a rule: `Bash(x:*)` fits `x` alone or followed by a space, and `*` elsewhere fits any text, spaces
//! included; `\*` is a star. It takes a line apart at `&&`, `;` and `&` and holds every part against the rules; `ask`
//! counts before `allow`, and before the mode the owner chose: it asks even where that allows everything. What no rule
//! names is up to that mode.
//! tests/cli/permissions.rs holds the commands that agents are told against what is printed here.
//!
//! It guards against mistakes. It is no sandbox: cargo runs what the agents write.

use crate::out;
use crate::project::Project;
use crate::shell;
use serde_json::json;
use std::path::Path;

/// What every agent and the desk do all day.
const ALLOW: [&str; 22] = [
    "wave-factory doctor:*",
    "wave-factory config:*",
    "wave-factory plan:*",
    "wave-factory worktree:*",
    "wave-factory precheck:*",
    "wave-factory gate:*",
    "wave-factory reds list:*",
    "wave-factory reds check:*",
    "wave-factory reds overdue:*",
    "wave-factory notes:*",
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

/// What stays a question each time, even where everything else is allowed: what the owner decides. Such a question stops
/// a wave until somebody comes, so nothing an agent does all day may stand here.
const ASK: [&str; 5] = [
    "wave-factory merge:*",
    "wave-factory release publish:*",
    "gh:*",
    "git push:*",
    // Every process of the user: for the day `kill` is allowed.
    "kill -- -1:*",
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

/// More than the one folder of an agent, behind `<worktrees>/tmp.`: a second path, and the way out.
const REMOVAL_ASKED: [&str; 2] = ["* *", "*..*"];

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
    // Also when the word of an allowed command stands behind it, as in `push origin status`.
    add(format!("git -C {worktrees}/* "), &["push *"]);
    add(format!("{} ", in_root(p)), &["push:*"]);
    add(format!("rm -rf {worktrees}/tmp."), &REMOVAL_ASKED);
    all
}

pub fn print(p: &Project) {
    out::say(
        "for .claude/settings.local.json in this project, if you want it: with this the agents work without asking at \
         every command. It names folders of this computer, so it is not committed. Nothing is changed for you; read it \
         and add it by hand, then start a new session. Know what you allow: cargo, the precheck and the gate run code of \
         the project, which the agents write. What stands in `ask` is asked about each time, whatever permission mode you \
         choose; what stands nowhere is up to that mode",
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
        "only when your permission mode asks about every command that no rule names, and a wave shall run while nobody \
         is there to answer, add to `allow`: {}. All of them but the kill run any command, so allowing them allows everything, `git push` too",
        more.join(", ")
    ));
}
