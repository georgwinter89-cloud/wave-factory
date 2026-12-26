//! The names of the packages that get the new version.

use super::version_file::{self, VersionFile};
use crate::cargo;
use crate::fail::Res;
use crate::files;
use std::collections::BTreeSet;
use std::path::Path;

/// Those whose version stands in one of these manifests: the manifest's own package, or, when the version is the one of
/// a workspace, the members that take it from there.
pub fn names(root: &Path, manifests: &[&VersionFile]) -> Res<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for file in manifests {
        let own = files::real(&root.join(file.shown()));
        let folder = own.parent().unwrap_or(root);
        let for_members = file.is_for_members()?;
        for package in cargo::packages(folder)? {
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
