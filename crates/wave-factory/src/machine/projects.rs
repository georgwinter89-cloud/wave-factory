//! Which projects are protected, and which are known without it.

mod unprotect;

use super::claude::{self, Ours, Undo};
use super::owner::Owner;
use super::settings::{Protected, Settings, changing};
use super::slice::Slice;
use crate::desk;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files;
use crate::git;
use crate::out;
use crate::processes;
use crate::project;
use std::path::{Path, PathBuf};
pub use unprotect::unprotect;

/// What eats memory while a project builds.
const BUILDERS: [&str; 4] = ["cargo", "rustc", "clippy-driver", "rustdoc"];

/// A project on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    /// The main checkout.
    pub path: PathBuf,
    pub protected: bool,
    /// Whether cargo or rustc runs for it outside the slice right now: a terminal, or a session that began before the
    /// project was protected.
    pub building_outside: bool,
}

/// The main checkouts of the protected projects and of those that the factory or the viewer has seen. Folders that are gone
/// are left out.
pub(super) fn roots(settings: &Settings) -> Res<Vec<PathBuf>> {
    let mut roots: Vec<PathBuf> = settings
        .projects
        .iter()
        .map(|p| files::real(&p.path))
        .collect();
    roots.extend(known()?);
    roots.retain(|root| root.is_dir());
    roots.sort();
    roots.dedup();
    Ok(roots)
}

/// The projects of `roots`, by name.
pub fn projects() -> Res<Vec<Listed>> {
    let settings = Settings::load()?;
    let outside = builders_outside()?;
    let mut listed: Vec<Listed> = roots(&settings)?
        .into_iter()
        .map(|root| {
            let folders = folders_of(&root);
            Listed {
                name: Owner::of(&root).name,
                protected: settings.protects(&root),
                building_outside: outside
                    .iter()
                    .any(|at| folders.iter().any(|folder| at.starts_with(folder))),
                path: root,
            }
        })
        .collect();
    listed.sort_by(|a, b| a.name.cmp(&b.name).then(a.path.cmp(&b.path)));
    Ok(listed)
}

/// Keeps the project with this main checkout in the list of those that can be offered to the owner.
pub fn remember(root: &Path) -> Res<()> {
    let root = root
        .canonicalize()
        .or_broken(|| format!("cannot open {}", root.display()))?;
    if known()?.contains(&root) {
        return Ok(());
    }
    let _lock = changing()?;
    add_known(&root)
}

/// Takes every project out. `doctor` names this in a project whose script is gone. With the state folder the list of the known
/// ones may be gone as well, and then nothing else leads to a project that is off the list of protected ones.
pub(crate) fn unprotect_all() -> Res<u8> {
    desk::not_an_agent("wave-factory machine unprotect --all")?;
    let folder = std::env::current_dir().ok();
    // Outside of a project there is none to add.
    let here = folder.and_then(|folder| project::main_checkout(&folder).ok());
    let mut is_left = false;
    if let Some(root) = here.filter(|root| claude::may_have_entry(root))
        && remember(&root).is_err()
    {
        // That list leads nowhere now, and this project needs none. If it refuses, the others are still taken out.
        match unprotect(&root) {
            Ok(said) => said.iter().for_each(out::say),
            Err(e) => {
                out::say(e.to_string());
                is_left = true;
            }
        }
    }
    let code = unprotect::unprotect_all()?;
    Ok(code.max(u8::from(is_left)))
}

/// The caller holds [`changing`]; `root` is canonical.
fn add_known(root: &Path) -> Res<()> {
    let mut list = known()?;
    if list.iter().any(|known| known == root) {
        return Ok(());
    }
    list.push(root.into());
    list.retain(|root| root.is_dir());
    list.sort();
    list.dedup();
    let text = serde_json::to_string_pretty(&list).or_broken(|| "cannot write a path".into())?;
    files::replace(&known_file()?, &format!("{text}\n"))
}

fn known_file() -> Res<PathBuf> {
    Ok(project::state_root()?.join("projects.json"))
}

fn known() -> Res<Vec<PathBuf>> {
    let file = known_file()?;
    let Some(text) = files::text(&file)? else {
        return Ok(Vec::new());
    };
    serde_json::from_str(&text)
        .or_broken(|| format!("{} is no list of folders: remove it", file.display()))
}

/// The main checkout and the worktrees, as git keeps them: asked every second, it must not start git each time.
fn folders_of(root: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(root.join(".git/worktrees"));
    let mut folders = vec![root.to_path_buf()];
    for entry in entries.into_iter().flatten().flatten() {
        // The file names the worktree's own `.git`.
        if let Ok(Some(text)) = files::text(&entry.path().join("gitdir"))
            && let Some(folder) = Path::new(text.trim_end()).parent()
        {
            folders.push(files::real(folder));
        }
    }
    folders
}

/// The folders in which cargo or rustc of this user run outside the slice.
fn builders_outside() -> Res<Vec<PathBuf>> {
    let slice = Slice::shared()?;
    let builders =
        processes::all().filter(|pid| BUILDERS.contains(&processes::name(*pid).as_str()));
    let outside = builders.filter(|pid| slice.holds(*pid) == Some(false));
    // Of other users' processes the folder cannot be read.
    Ok(outside.filter_map(processes::folder).collect())
}

/// Whether [`protect`] would take this folder; writes nothing. The answer is the main checkout without links.
pub fn may_protect(folder: &Path) -> Res<PathBuf> {
    let root = main_checkout(folder)?;
    claude::may_add(&Owner::named(&root)?)?;
    Ok(root)
}

/// Puts the project on the list and the entry into its settings for Claude Code. What it says is for the owner.
pub fn protect(folder: &Path) -> Res<Vec<String>> {
    desk::not_an_agent("wave-factory machine protect")?;
    // Everything that can be wrong is asked before anything is written.
    let root = may_protect(folder)?;
    let owner = Owner::named(&root)?;
    let _lock = changing()?;
    let mut settings = Settings::load()?;
    let tracked = git::tracks(&root, claude::SETTINGS)?;
    // It stays known when the protection ends, and can be offered again.
    add_known(&root)?;
    let listed = settings.protects(&root);
    let mut undo = Undo::default();
    let done = put(
        &owner,
        tracked,
        (!listed).then_some(&mut settings),
        &mut undo,
    );
    let added = or_back(done, undo)?;
    let mut said = vec![if added || !listed {
        format!(
            "{} is protected from the next start of its Claude Code sessions on",
            owner.name
        )
    } else {
        format!("{} was protected already", owner.name)
    }];
    if tracked {
        said.push(format!(
            "git tracks {} of this project, and the entry holds on this computer alone: do not commit it",
            claude::SETTINGS
        ));
    }
    Ok(said)
}

/// Whoever is told that it failed must not have a project that is changed in part.
fn or_back<T>(done: Res<T>, undo: Undo) -> Res<T> {
    done.map_err(|e| {
        let stays = undo.back();
        if stays.is_empty() {
            e
        } else {
            e.after(&stays.join("; "))
        }
    })
}

/// For another command that changes the project's settings for Claude Code: `new` makes the new text of the old one, and may be
/// asked again. Gives whether git tracks the file.
pub(crate) fn change_settings(
    root: &Path,
    new: impl FnMut(&str) -> Result<String, String>,
) -> Res<bool> {
    let _lock = changing()?;
    let tracked = git::tracks(root, claude::SETTINGS)?;
    let mut undo = Undo::default();
    let done = keep_out_of_git(root, tracked, &mut undo)
        .and_then(|()| claude::change(root, &mut undo, new));
    or_back(done, undo).map(|_| tracked)
}

/// Everything that [`protect`] writes into the project, and the list when `settings` is there; true when the entry is new.
fn put(
    owner: &Owner,
    tracked: bool,
    settings: Option<&mut Settings>,
    undo: &mut Undo,
) -> Res<bool> {
    let root = &owner.root;
    // It comes before the entry: alone it does no harm.
    keep_out_of_git(root, tracked, undo)?;
    claude::write_script(owner)?;
    let added = claude::add(owner, undo)?;
    if let Some(settings) = settings {
        settings.projects.push(Protected { path: root.clone() });
        settings.save()?;
    }
    Ok(added)
}

/// The gate refuses a checkout with a file that git does not know.
fn keep_out_of_git(root: &Path, tracked: bool, undo: &mut Undo) -> Res<()> {
    if tracked || git::ignores(root, claude::SETTINGS)? {
        return Ok(());
    }
    exclude(root, undo)
}

/// Keeps the settings file out of git, on this computer alone.
fn exclude(root: &Path, undo: &mut Undo) -> Res<()> {
    let line = format!("/{}", claude::SETTINGS);
    let folder = git::common_dir(root)?.join("info");
    let file = folder.join("exclude");
    let before = files::text(&file)?;
    let mut lines = before.iter().flat_map(|text| text.lines());
    if lines.any(|there| there.trim() == line) {
        // It is not ours to take out again.
        return Ok(());
    }
    let is_new = !folder.exists();
    let done = git::exclude(root, &line);
    if is_new && folder.exists() {
        undo.made(&folder);
    }
    // Also when it failed: the file may have been made by then.
    let after = files::text(&file)?;
    if let Some(after) = after.filter(|after| before.as_ref() != Some(after)) {
        // Somebody else may have written between the two looks. Then the text from before is not what was there.
        let is_ours_alone = is_ours_alone(before.as_deref().unwrap_or_default(), &after, &line);
        // The owner's file may be a link, and is there by now. The link itself stays as it is.
        let file = files::real(&file);
        undo.changed(
            &file,
            before,
            is_ours_alone.then_some(after),
            Ours::Line(line),
        );
    }
    done
}

/// Whether `after` is `before` with our line behind it, or the part of it that was written before an error, and nothing else.
fn is_ours_alone(before: &str, after: &str, line: &str) -> bool {
    let added = after.strip_prefix(before);
    added.is_some_and(|added| line.starts_with(added.trim()))
}

/// The project's root, when `folder` is that and nothing else.
fn main_checkout(folder: &Path) -> Res<PathBuf> {
    let folder = folder
        .canonicalize()
        .or_broken(|| format!("cannot open {}", folder.display()))?;
    let top = git::top(&folder)
        .map_err(|e| broken(format!("{} is no git project: {e}", folder.display())))?;
    let root = project::main_checkout(&folder)?;
    if files::real(&top) != folder || root != folder {
        return Err(refused(format!(
            "{} is not the project's main checkout: name {}",
            folder.display(),
            root.display()
        )));
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::is_ours_alone;

    /// When a protection fails, the text from before comes back only if nobody else has written meanwhile.
    #[test]
    fn a_line_of_somebody_else_is_noticed() {
        let line = "/.claude/settings.local.json";
        let alone = |before: &str, after: &str| is_ours_alone(before, after, line);
        assert!(alone("", &format!("{line}\n")));
        assert!(alone("*.log\n", &format!("*.log\n{line}\n")));
        assert!(alone("*.log", &format!("*.log\n{line}\n")));
        // The disk was full.
        assert!(alone("*.log\n", "*.log\n/.claude/set"));
        assert!(!alone("*.log\n", &format!("*.log\n*.tmp\n{line}\n")));
        assert!(!alone("*.log\n", &format!("*.log\n{line}\n*.tmp\n")));
        assert!(!alone("*.log\n", &format!("*.txt\n{line}\n")));
    }
}
