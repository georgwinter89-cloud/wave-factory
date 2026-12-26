//! The names of the packages that get the new version.

use super::lock_files::cargo;
use super::version_file::{self, VersionFile};
use crate::fail::{OrBroken, Res, broken};
use crate::files;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
}

/// Those whose version stands in one of these manifests: the manifest's own package, or, when the version is the one of
/// a workspace, the members that take it from there.
pub fn names(root: &Path, manifests: &[&VersionFile]) -> Res<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for file in manifests {
        let own = files::real(&root.join(file.shown()));
        let for_members = file.is_for_members()?;
        for package in packages(root, file.shown())? {
            let is_raised = if for_members {
                version_file::inherits(&package.manifest_path)?
            } else {
                files::real(&package.manifest_path) == own
            };
            if is_raised {
                names.insert(package.name);
            }
        }
    }
    Ok(names)
}

/// The packages of the workspace that the manifest belongs to.
fn packages(root: &Path, manifest: &str) -> Res<Vec<Package>> {
    let words = [
        "metadata",
        "--no-deps",
        "--offline",
        "--format-version",
        "1",
    ];
    let out = cargo(root, manifest, &words)?;
    if !out.status.success() {
        return Err(broken(format!(
            "cargo cannot say which packages take their version from {manifest}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let data: Metadata =
        serde_json::from_slice(&out.stdout).or_broken(|| "cargo metadata".into())?;
    Ok(data.packages)
}
