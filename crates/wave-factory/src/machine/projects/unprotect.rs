//! Taking projects off the list again, one or all of them.

use super::claude::{self, Entry};
use super::{Owner, Settings, changing, known, main_checkout};
use crate::desk;
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::machine::settings::is_same;
use crate::out;
use crate::project;
use crate::shell::quote;
use std::path::{Path, PathBuf};

/// Takes the project off the list and our entry out of its settings.
pub fn unprotect(folder: &Path) -> Res<Vec<String>> {
    desk::not_an_agent("wave-factory machine unprotect")?;
    let _lock = changing()?;
    let mut settings = Settings::load()?;
    // The folder may be gone, and the list still names it.
    let given =
        std::path::absolute(folder).or_broken(|| "cannot read the current folder".into())?;
    let given = files::real(&project::plain(&given));
    let root = if given.is_dir() && !settings.protects(&given) {
        main_checkout(&given)?
    } else {
        given
    };
    let was_listed = take_off(&mut settings, &root)?;
    let name = Owner::of(&root).name;
    let removed = claude::remove(&root).map_err(|e| {
        e.after(&format!(
            "{name} is not protected any more, but its entry stays"
        ))
    })?;
    if !was_listed && !removed {
        return Ok(vec![format!("{name} was not protected")]);
    }
    Ok(vec![format!(
        "{name} is not protected any more: its commands run free from now on"
    )])
}

/// Takes the project off the list; true when it was there.
fn take_off(settings: &mut Settings, root: &Path) -> Res<bool> {
    let before = settings.projects.len();
    settings.projects.retain(|p| !is_same(&p.path, root));
    let was_listed = settings.projects.len() < before;
    if was_listed {
        settings.save()?;
    }
    Ok(was_listed)
}

/// Takes every project out, whatever becomes of the others, and says of each how it went; 1 when one is left.
pub(crate) fn unprotect_all() -> Res<u8> {
    desk::not_an_agent("wave-factory machine unprotect --all")?;
    let _lock = changing()?;
    let mut settings = Settings::load()?;
    let mut roots: Vec<PathBuf> = settings
        .projects
        .iter()
        .map(|p| files::real(&p.path))
        .collect();
    // One that could not be changed last time is off the list, and its entry still there.
    roots.extend(known()?.into_iter().filter(|root| may_be_ours(root)));
    roots.sort();
    roots.dedup();
    if roots.is_empty() {
        out::say("no project is protected");
        return Ok(0);
    }
    let mut left = 0;
    for root in &roots {
        // The list is one for all: when it cannot be written, no other project is better off.
        take_off(&mut settings, root)?;
        let shown = format!("{}, {}", Owner::of(root).name, root.display());
        out::say(match claude::remove(root) {
            _ if !root.is_dir() => format!(
                "{shown}: off the list; the folder is not there. Should it come back, run `wave-factory machine unprotect \
                 {}`, or its settings go on naming the script",
                quote(&root.display().to_string())
            ),
            Ok(_) => format!("{shown}: not protected any more, its commands run free from now on"),
            Err(e) => {
                left += 1;
                format!("{shown}: off the list, but its entry stays: {e}")
            }
        });
    }
    if left > 0 {
        out::say(format!(
            "{} left: repair what is said there, then run `wave-factory machine unprotect --all` again. Until then keep {}: \
             it holds the script that the entry names, and without it no command of Claude Code runs there",
            out::count(left, "project"),
            project::state_root()?.display()
        ));
    }
    Ok(u8::from(left > 0))
}

fn may_be_ours(root: &Path) -> bool {
    match claude::entry(root) {
        Ok(entry) => entry == Entry::Ours,
        Err(_) => claude::may_have_entry(root),
    }
}
