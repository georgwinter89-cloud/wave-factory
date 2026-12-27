//! What of the proposal is missing in the project's settings, shown or added.

use super::Proposal;
use crate::desk;
use crate::fail::Res;
use crate::files;
use crate::machine::{self, SETTINGS, edit};
use crate::out;
use crate::project::{Project, plain};
use serde_json::{Map, Value};
use std::path::Path;

const OUTER: &str = "permissions";
const FOLDERS: &str = "additionalDirectories";

struct Missing {
    allow: Vec<String>,
    ask: Vec<String>,
    folders: Vec<String>,
    /// Rules about which the owner has decided otherwise: they are not missing, but a wave may notice it.
    decided: Vec<String>,
}

impl Missing {
    fn of(text: &str, root: &Path, wanted: &Proposal) -> Result<Missing, String> {
        let list = |key: &str| edit::texts(text, OUTER, key);
        let (allow, ask, deny) = (list("allow")?, list("ask")?, list("deny")?);
        // The owner may have written it from the project's folder on, or through a link.
        let real = |folder: &str| files::real(&plain(&root.join(folder)));
        let folder = real(&wanted.folder);
        let is_there = list(FOLDERS)?.iter().any(|there| real(there) == folder);
        let mut missing = Missing {
            allow: Vec::new(),
            ask: Vec::new(),
            folders: Vec::new(),
            decided: Vec::new(),
        };
        if !is_there {
            missing.folders.push(wanted.folder.clone());
        }
        for rule in &wanted.allow {
            if deny.contains(rule) {
                missing.decided(rule, "deny", "so an agent that needs it is refused");
            } else if ask.contains(rule) {
                missing.decided(rule, "ask", "so a wave stops there until somebody answers");
            } else if !allow.contains(rule) {
                missing.allow.push(rule.clone());
            }
        }
        for rule in &wanted.ask {
            if deny.contains(rule) {
                missing.decided(rule, "deny", "so it is refused and not asked about");
            } else if allow.contains(rule) && !ask.contains(rule) {
                missing.decided(rule, "allow", "so you are not asked about it");
            } else if !ask.contains(rule) {
                missing.ask.push(rule.clone());
            }
        }
        Ok(missing)
    }

    fn decided(&mut self, rule: &str, list: &str, so: &str) {
        self.decided.push(format!(
            "{rule} stands in your `{list}`, {so}. That stays as it is; change it by hand if you did not mean it"
        ));
    }

    fn lists(&self) -> [(&'static str, &[String]); 3] {
        [
            ("allow", &self.allow),
            ("ask", &self.ask),
            (FOLDERS, &self.folders),
        ]
    }

    fn count(&self) -> usize {
        self.lists().iter().map(|(_, list)| list.len()).sum()
    }

    /// As it stands in the settings; an empty object when nothing is missing.
    fn json(&self) -> Value {
        let lists = self.lists().into_iter().filter(|(_, l)| !l.is_empty());
        let lists: Map<String, Value> = lists.map(|(key, l)| (key.into(), l.into())).collect();
        let mut whole = Map::new();
        if !lists.is_empty() {
            whole.insert(OUTER.into(), lists.into());
        }
        whole.into()
    }
}

/// `wave-factory permissions`: without `add` standard output holds the JSON and nothing else.
pub fn command(p: &Project, add: bool, unattended: bool) -> Res<u8> {
    let wanted = Proposal::of(p, unattended);
    if add {
        return add_to_settings(p, &wanted);
    }
    let missing = machine::read_settings(&p.root, |text| Missing::of(text, &p.root, &wanted))?;
    out::plain(serde_json::to_string_pretty(&missing.json()).expect("plain data"));
    missing.decided.iter().for_each(out::note);
    let file = p.root.join(SETTINGS);
    let file = file.display();
    if missing.count() == 0 {
        out::note(format!("nothing is missing in {file}"));
        return Ok(0);
    }
    let how = if unattended {
        "`wave-factory permissions --unattended --add`"
    } else {
        "`wave-factory permissions --add`"
    };
    out::note(format!(
        "this is missing in {file}; {how} adds it. Know what you allow: cargo, the precheck and the gate run code of the \
         project, which the agents write. What stands in `ask` is asked about each time, whatever permission mode you \
         choose; what stands nowhere is up to that mode"
    ));
    if unattended {
        let detached = if cfg!(target_os = "macos") {
            "detach"
        } else {
            "setsid"
        };
        out::note(format!(
            "with `{detached}`, `reds rerun` and `device hold` allowed, an agent can run any command without a question, \
             `git push` too"
        ));
    } else {
        out::note(
            "only when your permission mode asks about every command that no rule names, and a wave shall run while nobody \
             is there to answer: look at `wave-factory permissions --help` for `--unattended`",
        );
    }
    Ok(0)
}

fn add_to_settings(p: &Project, wanted: &Proposal) -> Res<u8> {
    let what = "wave-factory permissions --add";
    desk::not_an_agent(what)?;
    desk::in_main_checkout(p, what)?;
    let look = |text: &str| Missing::of(text, &p.root, wanted);
    // Before anything is written: a file that cannot be changed is refused here.
    let mut missing = machine::read_settings(&p.root, look)?;
    missing.decided.iter().for_each(out::note);
    let file = p.root.join(SETTINGS);
    let file = file.display();
    if missing.count() == 0 {
        out::say(format!("nothing is missing in {file}: nothing was changed"));
        return Ok(0);
    }
    let tracked = machine::change_settings(&p.root, |text| {
        missing = look(text)?;
        edit::extend(text, OUTER, &missing.lists())
    })?;
    let numbers = missing
        .lists()
        .map(|(key, l)| format!("{} to `{key}`", l.len()));
    out::say(format!("added to {file}: {}", numbers.join(", ")));
    if tracked {
        out::say(format!(
            "git tracks {SETTINGS} of this project, and what was added names folders of this computer: do not commit it"
        ));
    }
    out::say("start a new Claude Code session: one that runs does not know them yet");
    Ok(0)
}

/// What is missing or decided otherwise, in one line for `doctor`; None when there is neither.
pub fn note(p: &Project) -> Res<Option<String>> {
    let wanted = Proposal::of(p, false);
    let missing = machine::read_settings(&p.root, |text| Missing::of(text, &p.root, &wanted))?;
    let mut said = Vec::new();
    let are = |n| if n == 1 { "is" } else { "are" };
    let n = missing.count();
    if n > 0 {
        said.push(format!(
            "{} that the agents of a wave need {} not in {SETTINGS}, so a wave may stop at a question that nobody answers: \
             `wave-factory permissions` shows what is missing, `wave-factory permissions --add` adds it",
            out::count(n, "permission"),
            are(n)
        ));
    }
    let n = missing.decided.len();
    if n > 0 {
        said.push(format!(
            "{} of the proposal {} decided otherwise in {SETTINGS}, so a wave may stop or be refused there, or do something \
             without asking you: `wave-factory permissions` names each",
            out::count(n, "rule"),
            are(n)
        ));
    }
    Ok((!said.is_empty()).then(|| said.join("; ")))
}
