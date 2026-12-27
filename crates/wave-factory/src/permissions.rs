//! The settings the factory needs in Claude Code: the proposal. Widening what agents may do is the owner's: they are changed
//! by the owner's own command, `wave-factory permissions --add`, and by nothing else.
//!
//! How Claude Code reads a rule: `Bash(x:*)` fits `x` alone or followed by a space, and `*` elsewhere fits any text, spaces
//! included; `\*` is a star. It takes a line apart at `&&`, `;` and `&` and holds every part against the rules; `ask`
//! counts before `allow`, and before the mode the owner chose: it asks even where that allows everything. What no rule
//! names is up to that mode.
//! tests/cli/permissions.rs holds the commands that agents are told against what is printed here.
//!
//! It guards against mistakes. It is no sandbox: cargo runs what the agents write.

mod missing;

use crate::project::Project;
use crate::shell;
pub use missing::{command, note};
use std::path::Path;

/// What every agent and the desk do all day.
const ALLOW: [&str; 25] = [
    "wave-factory doctor:*",
    // It takes no options. The desk's alone: an agent is refused.
    "wave-factory check-update",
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
    // It writes into the state folder alone, and an agent that waits for a yes answers nobody. `allow`, which opens files to
    // a lane, refuses every agent.
    "wave-factory talk:*",
    // Without a star: `set`, `protect` and `unprotect` stay a question.
    "wave-factory machine",
    // It only shows; what adds is in `ASK`.
    "wave-factory permissions",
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
const ASK: [&str; 7] = [
    "wave-factory merge:*",
    "wave-factory release publish:*",
    "wave-factory permissions --add:*",
    "wave-factory permissions --unattended --add:*",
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

/// What an agent also needs now and then: a job longer than ten minutes, its end, a red looked at alone. All but the end run
/// any command, so they are in the proposal only when the owner asks for them.
#[cfg(target_os = "linux")]
const UNATTENDED: [&str; 3] = ["setsid:*", "kill -- -*", "wave-factory reds rerun:*"];
#[cfg(target_os = "macos")]
const UNATTENDED: [&str; 3] = [
    "wave-factory detach:*",
    "kill -- -*",
    "wave-factory reds rerun:*",
];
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

/// What shall stand in the lists of `permissions`.
struct Proposal {
    allow: Vec<String>,
    ask: Vec<String>,
    /// Where agents may write beside the project.
    folder: String,
}

impl Proposal {
    /// With `unattended` a wave asks nothing, also when the owner's permission mode asks about each command without a rule.
    fn of(p: &Project, unattended: bool) -> Proposal {
        let mut allow = allow(p);
        if unattended {
            allow.extend(UNATTENDED.map(rule));
            if !p.config.device.is_empty() {
                allow.push(rule(DEVICES));
            }
        }
        Proposal {
            allow,
            ask: ask(p),
            folder: p.worktrees().display().to_string(),
        }
    }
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
    #[cfg(target_os = "linux")]
    all.push(rule("timeout 540 tail:*"));
    #[cfg(target_os = "macos")]
    all.push(rule("wave-factory await:*"));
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
