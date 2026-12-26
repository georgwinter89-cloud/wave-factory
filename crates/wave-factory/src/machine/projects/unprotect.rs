//! Taking projects off the list again, one or all of them.

use super::claude::{self, Entry};
use super::{Owner, Settings, add_known, changing, known, main_checkout};
use crate::desk;
use crate::fail::{Fail, OrBroken, Res};
use crate::files;
use crate::machine::owner::checkout_here;
use crate::machine::settings::is_same;
use crate::out;
use crate::project;
use crate::shell::quote;
use std::io::ErrorKind;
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
    let was_listed = take_off(&mut settings, &root);
    if was_listed {
        settings.save()?;
    }
    let name = Owner::of(&root).name;
    let removed = claude::remove(&root).map_err(|e| {
        let what = format!(
            "{name} is not protected any more, but its entry stays; repair what is said here, then run `wave-factory machine \
             unprotect {}` again{}",
            quote(&root.display().to_string()),
            keep_known(&root)
        );
        e.after(&what)
    })?;
    if !was_listed && !removed {
        return Ok(vec![format!("{name} was not protected")]);
    }
    Ok(vec![format!(
        "{name} is not protected any more: its commands run free from now on"
    )])
}

/// For a project whose entry stays though it is off the list: only the known projects lead `--all` back to it then, and with the
/// state folder they may be gone. Gives what to add to the message when it cannot be put there.
fn keep_known(root: &Path) -> String {
    match add_known(root) {
        Ok(()) => String::new(),
        Err(why) => format!(" (`--all` will not find it from another folder: {why})"),
    }
}

/// Takes the project off the list, which the caller saves; true when it was there.
fn take_off(settings: &mut Settings, root: &Path) -> bool {
    let before = settings.projects.len();
    settings.projects.retain(|p| !is_same(&p.path, root));
    settings.projects.len() < before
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
    // One may be off the list, and its entry still there. That this list cannot be read keeps nobody else from being free.
    let known = known();
    if let Ok(known) = &known {
        roots.extend(known.iter().filter(|root| may_be_ours(root)).cloned());
    }
    // `doctor` names this command in a project whose script is gone. With the state folder both lists may be gone, and then
    // only the folder it is typed in leads to that project. Outside of a project there is none to add.
    let here = checkout_here().map(|root| files::real(&root));
    roots.extend(here.filter(|root| may_be_ours(root)));
    roots.sort();
    roots.dedup();
    if roots.is_empty() && known.is_ok() {
        out::say("no project is protected");
        return Ok(0);
    }
    // The entries first: they are what stops a project's commands when the script is gone. Who refuses stays on the list, or
    // nothing would lead back to that project once the state folder is gone. One that is on no list becomes a known one.
    let mut was_listed = false;
    let mut done = Vec::new();
    for root in &roots {
        let how = take_out(root);
        let mut unknown = String::new();
        if !matches!(how, Out::Refused(_)) {
            was_listed |= take_off(&mut settings, root);
        } else if !settings.protects(root) {
            unknown = keep_known(root);
        }
        done.push((root, how, unknown));
    }
    let saved = if was_listed { settings.save() } else { Ok(()) };
    let left = done
        .iter()
        .filter(|(_, how, _)| matches!(how, Out::Refused(_)))
        .count();
    for (root, how, unknown) in done {
        let how = match how {
            Out::Refused(e) => format!("its entry stays: {e}{unknown}"),
            Out::Gone => format!(
                "the folder is not there. Should it come back, run `wave-factory machine unprotect {}`, or its settings go on \
                 naming the script",
                quote(&root.display().to_string())
            ),
            Out::Done if saved.is_ok() => {
                "not protected any more, its commands run free from now on".into()
            }
            Out::Done => {
                "its entry is out, so its commands run free from the next start of a session on"
                    .into()
            }
        };
        out::say(format!(
            "{}, {}: {how}",
            Owner::of(root).name,
            root.display()
        ));
    }
    if left > 0 {
        out::say(format!(
            "{} left: repair what is said there, then run `wave-factory machine unprotect --all` again. Until then keep {}: \
             it holds the script that the entry names, and without it no command of Claude Code runs there",
            out::count(left, "project"),
            project::state_root()?.display()
        ));
    }
    if let Err(e) = &known {
        out::say(format!(
            "projects that are off the list, but whose settings may still name the script, could not be looked for: {e}; then \
             run `wave-factory machine unprotect --all` again"
        ));
    }
    saved.map_err(|e| {
        e.after(
            "the list of protected projects still names those whose entry is out: repair what is said here, then run \
             `wave-factory machine unprotect --all` again",
        )
    })?;
    Ok(u8::from(left > 0 || known.is_err()))
}

/// What became of one project.
enum Out {
    Done,
    /// Its folder is not there, on a disk that is not mounted perhaps.
    Gone,
    Refused(Fail),
}

fn take_out(root: &Path) -> Out {
    // Only when that is sure: a folder that nobody may look into still has its entry.
    let is_gone = match root.metadata() {
        Ok(meta) => !meta.is_dir(),
        Err(e) => matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
    };
    if is_gone {
        return Out::Gone;
    }
    claude::remove(root).map_or_else(Out::Refused, |_| Out::Done)
}

fn may_be_ours(root: &Path) -> bool {
    match claude::entry(root) {
        Ok(entry) => entry == Entry::Ours,
        Err(_) => claude::may_have_entry(root),
    }
}
