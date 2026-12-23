//! The project that a command belongs to, as the slice and the queue know it.

use crate::config::FILE;
use crate::fail::Res;
use crate::init;
use crate::project;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The main checkout of the project a command belongs to. The script that Claude Code calls sets it, because the command
/// itself may run in a worktree elsewhere.
pub const PROJECT: &str = "WAVE_FACTORY_PROJECT";

/// The longest name that still fits into a unit's, with every letter of it escaped.
const LONGEST: usize = 40;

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
    /// The project with this main checkout. One without a readable wave-factory.toml is called like its folder: a
    /// protected project need not use the factory, and a mistake in that file must not stop its commands.
    pub fn of(root: &Path) -> Owner {
        let text = std::fs::read_to_string(root.join(FILE)).ok();
        let named = text.and_then(|text| toml::from_str::<Named>(&text).ok());
        let name = named.map(|n| n.project.name).filter(|n| !n.is_empty());
        let name = name.unwrap_or_else(|| {
            let folder = root.file_name().unwrap_or_default().to_string_lossy();
            Some(init::plain_name(&folder))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "project".into())
        });
        Owner {
            name,
            root: root.into(),
        }
    }

    /// The project of the current command.
    pub fn here() -> Option<Owner> {
        if let Some(root) = std::env::var_os(PROJECT).filter(|root| !root.is_empty()) {
            return Some(Owner::of(Path::new(&root)));
        }
        let folder = std::env::current_dir().ok()?;
        Some(Owner::of(&project::main_checkout(&folder).ok()?))
    }

    /// The name and what tells it apart from another project of the same name.
    pub fn id(&self) -> String {
        let name: String = self.name.chars().take(LONGEST).collect();
        let folder = project::state_dir(Path::new(""), &name, &self.root);
        let id = folder.file_name().unwrap_or_default();
        id.to_string_lossy().into_owned()
    }

    /// Its state folder, which `init` and the script for Claude Code share.
    pub fn state(&self) -> Res<PathBuf> {
        let home = project::state_home()?;
        Ok(project::state_dir(&home, &self.name, &self.root))
    }
}
