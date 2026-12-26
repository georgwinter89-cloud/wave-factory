//! The project that a command belongs to, as the slice and the queue know it.

use crate::config::FILE;
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::git;
use crate::names;
use crate::project;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The main checkout of the project a command belongs to. The script that Claude Code calls sets it, because the command
/// itself may run in a worktree elsewhere.
pub const PROJECT: &str = "WAVE_FACTORY_PROJECT";

/// The longest name that still fits into a unit's, with every letter of it escaped.
const LONGEST: usize = 40;

/// A project on this computer that a command, a slot or memory belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub name: String,
    /// The main checkout, canonical.
    pub root: PathBuf,
}

#[derive(Deserialize)]
struct Named {
    project: Name,
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

impl Owner {
    /// The project with this main checkout, to run its commands: a mistake in wave-factory.toml must not stop them, so it
    /// is then called like its folder.
    pub(super) fn of(root: &Path) -> Owner {
        Owner::named(root).unwrap_or_else(|_| Owner::like_its_folder(root))
    }

    /// The same, to write into its state folder: the name decides which one that is, so it has to be a good one. A project
    /// without the file is called like its folder, because a protected project need not use the factory.
    pub(super) fn named(root: &Path) -> Res<Owner> {
        let file = root.join(FILE);
        let Some(text) = files::text(&file)? else {
            return Ok(Owner::like_its_folder(root));
        };
        let doing = || file.display().to_string();
        let name = toml::from_str::<Named>(&text)
            .or_broken(doing)?
            .project
            .name;
        names::file_name("[project] name", &name).or_broken(doing)?;
        Ok(Owner {
            name,
            root: root.into(),
        })
    }

    fn like_its_folder(root: &Path) -> Owner {
        let folder = root.file_name().unwrap_or_default().to_string_lossy();
        let name = Some(names::plain_name(&folder)).filter(|name| !name.is_empty());
        Owner {
            name: name.unwrap_or_else(|| "project".into()),
            root: root.into(),
        }
    }

    /// The project of the current command.
    pub(super) fn here() -> Option<Owner> {
        Some(Owner::of(&root_here()?))
    }

    /// The name and what tells it apart from another project of the same name.
    pub fn id(&self) -> String {
        let name: String = self.name.chars().take(LONGEST).collect();
        let folder = project::state_dir(Path::new(""), &name, &self.root);
        let id = folder.file_name().unwrap_or_default();
        id.to_string_lossy().into_owned()
    }

    /// Its state folder, which `init` and the script for Claude Code share.
    pub(super) fn state(&self) -> Res<PathBuf> {
        let home = project::state_home()?;
        Ok(project::state_dir(&home, &self.name, &self.root))
    }
}

fn root_here() -> Option<PathBuf> {
    if let Some(root) = std::env::var_os(PROJECT).filter(|root| !root.is_empty()) {
        return Some(root.into());
    }
    checkout_here()
}

/// The main checkout around the current folder, whatever project the session was started in; None outside of every project.
pub(super) fn checkout_here() -> Option<PathBuf> {
    let folder = std::env::current_dir().ok()?;
    project::main_checkout(&folder).ok()
}

/// The state folder of the project that a program in this folder, the current one, works for, to write into it; None outside of
/// every project. The folder comes before the variable, which names the project that the session was started in: its agents may
/// work in another one.
pub(crate) fn state_folder(folder: &Path) -> Res<Option<PathBuf>> {
    let around = match around(folder)? {
        Some(owner) => Some(owner),
        None => root_here().map(|root| Owner::named(&root)).transpose()?,
    };
    around.map(|owner| owner.state()).transpose()
}

/// The project whose checkout the folder lies in, called as [`project::Project::find`] calls it, so that both name one state
/// folder. None where there is none: outside of git, or in a repository without a wave-factory.toml. That git cannot tell is an
/// error, because whoever asks would else take another project for this one.
fn around(folder: &Path) -> Res<Option<Owner>> {
    let mut folder = folder.to_path_buf();
    while folder.ancestors().any(|f| f.join(".git").exists()) {
        let here = git::top(&folder)?;
        if let Some(owner) = with_checkout(&here)? {
            return Ok(Some(owner));
        }
        // A submodule is a part of the project that holds it.
        let outer = git::read(&here, &["rev-parse", "--show-superproject-working-tree"])?;
        if outer.is_empty() {
            break;
        }
        folder = outer.into();
    }
    Ok(None)
}

/// The project that has this checkout, None when the repository is no project.
fn with_checkout(here: &Path) -> Res<Option<Owner>> {
    let Ok(root) = project::look_for_main_checkout(here)? else {
        return Ok(None);
    };
    // Until it is merged, the file may be in the worktree alone.
    let checkouts = [root.as_path(), here];
    let Some(checkout) = checkouts.into_iter().find(|c| c.join(FILE).is_file()) else {
        return Ok(None);
    };
    let name = Owner::named(checkout)?.name;
    Ok(Some(Owner { name, root }))
}
