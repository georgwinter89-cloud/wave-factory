//! cargo's lock files that have to follow the manifests of a release: they hold the versions of the project's own packages,
//! too. A manifest that is a workspace of its own, such as a tool beside the project's, has its own.

use super::version::Version;
use super::version_file::VersionFile;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files;
use crate::git;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Those that git tracks, each once, relative to the project's root.
pub fn of(root: &Path, files: &[VersionFile], version: &Version) -> Res<Vec<String>> {
    let mut found = Vec::new();
    for file in files.iter().filter(|f| f.is_manifest() && !f.is(version)) {
        let workspace = workspace_of(root, file.shown())?;
        // The workspace can reach beyond the project; what lies there is not part of the release.
        let Ok(folder) = workspace.strip_prefix(files::real(root)) else {
            continue;
        };
        let name = folder.join("Cargo.lock").display().to_string();
        if !found.contains(&name) && git::tracks(root, &name)? {
            found.push(name);
        }
    }
    Ok(found)
}

/// The folder of the workspace the manifest belongs to. Only cargo knows its rules for members and excluded folders.
fn workspace_of(root: &Path, manifest: &str) -> Res<PathBuf> {
    let words = ["locate-project", "--workspace", "--message-format", "plain"];
    let out = cargo(root, manifest, &words)?;
    let said = String::from_utf8_lossy(&out.stdout);
    match Path::new(said.trim_end()).parent() {
        Some(folder) if out.status.success() => Ok(files::real(folder)),
        _ => Err(broken(format!(
            "cargo cannot say which workspace {manifest} belongs to, so its Cargo.lock is not known: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))),
    }
}

/// Only the project's own packages change in it; the dependencies stay as the gate has tested them.
pub fn update(root: &Path, name: &str) -> Res<()> {
    let out = cargo(root, name, &["update", "--workspace", "--offline"])?;
    if out.status.success() {
        return Ok(());
    }
    Err(refused(format!(
        "cargo cannot bring {name} to the new version (a package of the project may ask for the old one): {}",
        String::from_utf8_lossy(&out.stderr).trim()
    )))
}

/// Runs cargo in the folder where the file `beside` lies.
fn cargo(root: &Path, beside: &str, words: &[&str]) -> Res<Output> {
    Command::new("cargo")
        .args(words)
        .current_dir(root.join(beside).parent().unwrap_or(root))
        .stdin(Stdio::null())
        .output()
        .or_broken(|| "cannot run cargo".into())
}
