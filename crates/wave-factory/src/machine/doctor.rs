//! What `doctor` says about the shared memory and the queue.

use super::claude::{self, Entry};
use super::memory::shown;
use super::settings::{InForce, Settings};
use super::slice::{ONLY_QUEUE, Slice};
use super::state::{State, state};
use super::tmp::{self, TMP};
use crate::doctor::State as Word;
use crate::fail::Res;
use crate::project;
use std::path::Path;

pub struct Lines {
    pub lines: Vec<(&'static str, Word)>,
    /// machine.toml cannot be read.
    pub broken: bool,
}

pub fn doctor() -> Lines {
    let mut lines = Vec::new();
    let settings = Settings::in_force();
    if let Some(wrong) = &settings.wrong {
        let wrong = wrong.replace('\n', "\n        ");
        lines.push(("machine.toml", Word::Missing(wrong)));
    }
    let folder = std::env::current_dir().ok();
    let root = folder.and_then(|folder| project::main_checkout(&folder).ok());
    let state = state();
    lines.push(("shared memory", memory(&settings, &state, root.as_deref())));
    lines.push(("slots", slots(&state)));
    lines.extend(full(TMP, tmp::too_full(Path::new(TMP))));
    Lines {
        lines,
        broken: settings.wrong.is_some(),
    }
}

/// The line about a folder that takes memory, None when there is nothing to say.
fn full(folder: &'static str, found: Res<Option<String>>) -> Option<(&'static str, Word)> {
    let why = found.unwrap_or_else(|e| Some(e.to_string()))?;
    Some((folder, Word::Note(why)))
}

fn memory(settings: &InForce, state: &State, root: Option<&Path>) -> Word {
    if cfg!(target_os = "macos") {
        let ignored = match settings.settings.memory_gb {
            0 => String::new(),
            gb => format!("; memory_gb = {gb} has no effect here"),
        };
        return Word::Ok(format!("{ONLY_QUEUE}{ignored}"));
    }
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
    Word::Note(match (settings.protects(root), entry) {
        (true, Entry::Ours) => {
            let limit = settings.settings.limit().map(shown).unwrap_or_default();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_folder_in_memory_gets_a_line() {
        let line = full(TMP, Ok(Some("3.0 GB lie in it".into())));
        assert!(matches!(line, Some((TMP, Word::Note(why))) if why == "3.0 GB lie in it"));
        assert!(full(TMP, Ok(None)).is_none());
        assert!(full(TMP, Err(crate::fail::broken("no such folder"))).is_some());
    }
}
