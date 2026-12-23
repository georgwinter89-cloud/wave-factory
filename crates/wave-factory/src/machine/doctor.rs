//! What `doctor` says about the shared memory and the queue.

use super::claude::{self, Entry};
use super::memory::shown;
use super::settings::Settings;
use super::slice::Slice;
use super::state::{State, state};
use super::tmp::{self, TMP};
use crate::doctor::State as Word;
use crate::project;
use std::path::Path;

pub struct Lines {
    pub lines: Vec<(&'static str, Word)>,
    /// machine.toml cannot be read.
    pub broken: bool,
}

pub fn doctor() -> Lines {
    let mut lines = Vec::new();
    let settings = Settings::load();
    let broken = settings.is_err();
    if let Err(e) = &settings {
        lines.push((
            "machine.toml",
            Word::Missing(format!(
                "{e}\n        until that is repaired the defaults hold"
            )),
        ));
    }
    let folder = std::env::current_dir().ok();
    let root = folder.and_then(|folder| project::main_checkout(&folder).ok());
    let settings = settings.unwrap_or_default();
    let state = state();
    lines.push((
        "shared memory",
        memory(&settings, &state, root.as_deref(), broken),
    ));
    lines.push(("slots", slots(&state)));
    match tmp::too_full(Path::new(TMP)) {
        Ok(None) => {}
        Ok(Some(why)) => lines.push((TMP, Word::Note(why))),
        Err(e) => lines.push((TMP, Word::Note(e.to_string()))),
    }
    Lines { lines, broken }
}

fn memory(settings: &Settings, state: &State, root: Option<&Path>, broken: bool) -> Word {
    let slice = match Slice::shared() {
        Ok(slice) => slice,
        Err(e) => return Word::Note(e.to_string()),
    };
    if slice.holds_me() {
        let limit = state
            .limit
            .map_or("no limit".into(), |l| format!("a limit of {}", shown(l)));
        let used = state.used.map_or("nobody knows how much".into(), shown);
        return Word::Ok(format!(
            "this shell is in the shared slice: {limit} for all protected projects together, {used} used"
        ));
    }
    let Some(root) = root else {
        return Word::Note(
            "this folder belongs to no git project, so nothing protects its commands".into(),
        );
    };
    let protect = format!(
        "`wave-factory machine protect {}`",
        crate::shell::quote(&root.display().to_string())
    );
    let entry = match claude::entry(root) {
        Ok(entry) => entry,
        Err(e) => return Word::Note(e.to_string()),
    };
    Word::Note(match (settings.protects(root) || broken, entry) {
        (true, Entry::Ours) => {
            let limit = settings.limit().map(shown).unwrap_or_default();
            format!(
                "this shell is not in the shared slice. The project is protected, so the commands of a Claude Code session \
                 run there, with a limit of {limit} for all projects together. If this is such a command, start a new \
                 session; if that does not help, systemd did not take it: `systemctl --user status` says more"
            )
        }
        (true, Entry::None | Entry::Other) => format!(
            "the project is on the list of protected ones, but {} has no entry for it: {protect} writes it",
            claude::SETTINGS
        ),
        (false, Entry::Ours) => format!(
            "{} has the entry, but the project is not on the list of protected ones, so its commands run free: {protect} \
             puts it there",
            claude::SETTINGS
        ),
        (false, Entry::None | Entry::Other) => format!(
            "this project is not protected: when its builds need more memory than there is, the computer may end Claude Code \
             with all sessions. After the owner's yes: {protect}"
        ),
    })
}

fn slots(state: &State) -> Word {
    match state.slots {
        Some(n) => Word::Ok(format!(
            "{n} compilers and test programs at once for all protected projects together, {} at work, {} waiting",
            state.holding.len(),
            state.waiting.len()
        )),
        None => Word::Note(
            "there is no folder that a login keeps its running things in (XDG_RUNTIME_DIR), so nothing waits for a slot"
                .into(),
        ),
    }
}
