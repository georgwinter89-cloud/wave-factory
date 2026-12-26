//! cargo's lock files that have to follow the manifests of a release: they hold the versions of the project's own packages,
//! too. A manifest that is a workspace of its own, such as a tool beside the project's, has its own; and so has a workspace
//! that only depends on a raised package by its path, such as `fuzz/`.

use super::cargo;
use super::raised;
use super::version::Version;
use super::version_file::VersionFile;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files;
use crate::git;
use crate::out;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What a lock file says.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct LockFile {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    #[serde(default)]
    pub package: Vec<Locked>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Locked {
    pub name: String,
    pub version: String,
    /// None for a package that lies beside the workspace or in it: one of the project's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checksum: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    dependencies: Vec<String>,
}

/// One that has to follow, as it was when the release was checked.
pub struct Follower {
    /// Relative to the project's root.
    pub name: String,
    text: String,
}

impl Follower {
    pub fn read(root: &Path, name: String) -> Res<Follower> {
        let text = text(root, &name)?;
        Ok(Follower { name, text })
    }
}

fn text(root: &Path, name: &str) -> Res<String> {
    std::fs::read_to_string(root.join(name)).or_broken(|| format!("cannot read {name}"))
}

pub fn read(root: &Path, name: &str) -> Res<LockFile> {
    parse(name, &text(root, name)?)
}

pub fn parse(name: &str, text: &str) -> Res<LockFile> {
    toml::from_str(text).or_broken(|| name.into())
}

/// Those that git tracks, each once, relative to the project's root.
pub fn of(root: &Path, files: &[VersionFile], version: &Version) -> Res<Vec<String>> {
    let is_raised = |f: &&VersionFile| f.is_manifest() && !f.is(version);
    let manifests: Vec<&VersionFile> = files.iter().filter(is_raised).collect();
    let mut found = Vec::new();
    for file in &manifests {
        let name = of_workspace(root, file.shown())?;
        found.extend(name.filter(|name| !found.contains(name)));
    }
    let others = others(root, &manifests, version, &found)?;
    found.extend(others);
    Ok(found)
}

/// The one of the workspace that the manifest belongs to, None when git does not track it.
pub fn of_workspace(root: &Path, manifest: &str) -> Res<Option<String>> {
    let workspace = workspace_of(root, manifest)?;
    // The workspace can reach beyond the project; what lies there is not part of the release.
    let Ok(folder) = workspace.strip_prefix(files::real(root)) else {
        return Ok(None);
    };
    let name = folder.join("Cargo.lock").display().to_string();
    Ok(git::tracks(root, &name)?.then_some(name))
}

/// All that git tracks in the project.
pub fn tracked(root: &Path) -> Res<Vec<PathBuf>> {
    git::paths(root, &["ls-files", "-z", "--", ":(glob)**/Cargo.lock"])
}

/// Those of workspaces that hold a raised package without being its workspace.
fn others(
    root: &Path,
    manifests: &[&VersionFile],
    version: &Version,
    known: &[String],
) -> Res<Vec<String>> {
    if manifests.is_empty() {
        return Ok(Vec::new());
    }
    let new = version.to_string();
    let mut candidates = Vec::new();
    for path in tracked(root)? {
        let name = path.display().to_string();
        if known.contains(&name) {
            continue;
        }
        match read(root, &name) {
            Ok(lock) => {
                let own = lock.package.into_iter();
                let own = own.filter(|p| p.source.is_none() && p.version != new);
                let own: Vec<String> = own.map(|p| p.name).collect();
                if !own.is_empty() {
                    candidates.push((name, own));
                }
            }
            // Test data perhaps; whether a package of the project is in it, nobody can say.
            Err(why) => out::say(format!("note: a lock file stays as it is: {why}")),
        }
    }
    // cargo is asked for the names only when they are needed.
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let raised = raised::names(root, manifests)?;
    let mut found = Vec::new();
    for (name, own) in candidates {
        if own.iter().any(|n| raised.contains(n)) && is_used(root, &name)? {
            found.push(name);
        }
    }
    Ok(found)
}

/// Whether cargo reads this lock file at all: one in the folder of a member, or without a manifest beside it, is a
/// leftover or somebody's test data.
fn is_used(root: &Path, name: &str) -> Res<bool> {
    let manifest = Path::new(name).with_file_name("Cargo.toml");
    if !root.join(&manifest).exists() {
        return Ok(false);
    }
    let folder = files::real(&folder_of(root, name));
    Ok(workspace_of(root, &manifest.display().to_string())? == folder)
}

/// Where the file lies.
fn folder_of(root: &Path, name: &str) -> PathBuf {
    root.join(name).parent().unwrap_or(root).into()
}

/// The folder of the workspace the manifest belongs to. Only cargo knows its rules for members and excluded folders.
fn workspace_of(root: &Path, manifest: &str) -> Res<PathBuf> {
    let words = ["locate-project", "--workspace", "--message-format", "plain"];
    let out = cargo::run(&folder_of(root, manifest), &words)?;
    let said = String::from_utf8_lossy(&out.stdout);
    match Path::new(said.trim_end()).parent() {
        Some(folder) if out.status.success() => Ok(files::real(folder)),
        _ => Err(broken(format!(
            "cargo cannot say which workspace {manifest} belongs to, so its Cargo.lock is not known: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))),
    }
}

/// Only the project's own packages change in it; the dependencies stay as they were tested, or it is refused.
/// Refused, too, when somebody has changed the file since the release was checked: no gate has seen that change.
pub fn update(root: &Path, file: &Follower) -> Res<()> {
    let name = &file.name;
    if text(root, name)? != file.text {
        return Err(refused(format!("{name} was changed meanwhile")));
    }
    let before = parse(name, &file.text)?;
    let words = ["update", "--workspace", "--offline"];
    let out = cargo::run(&folder_of(root, name), &words)?;
    if !out.status.success() {
        return Err(refused(format!(
            "cargo cannot bring {name} to the new version without the network (a package of the project may ask for the old \
             one, or the file was out of date): {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let after = read(root, name)?;
    let (before, after) = (before.dependencies(), after.dependencies());
    let only_in = |these: &[Dependency], those: &[Dependency]| {
        let only = these.iter().filter(|d| !those.contains(d));
        only.map(|d| format!("{} {}", d.name, d.version))
            .collect::<Vec<_>>()
    };
    let mut changed = only_in(&before, &after);
    changed.extend(only_in(&after, &before));
    changed.sort();
    changed.dedup();
    if changed.is_empty() {
        return Ok(());
    }
    Err(refused(format!(
        "cargo would change more in {name} than the versions of the project's own packages: {}. The file was out of date: \
         run `cargo update --workspace` in its folder, test and commit that, then try again",
        changed.join(", ")
    )))
}

/// The entry of a package that is not the project's own, without what depends on the form of the file: an old one keeps
/// the checksums elsewhere, and says more of what an entry depends on.
#[derive(PartialEq)]
struct Dependency<'a> {
    name: &'a str,
    version: &'a str,
    source: &'a str,
    needs: Vec<&'a str>,
}

impl LockFile {
    fn dependencies(&self) -> Vec<Dependency<'_>> {
        let foreign = self.package.iter().filter_map(|p| {
            let needs = p.dependencies.iter();
            Some(Dependency {
                name: &p.name,
                version: &p.version,
                source: p.source.as_deref()?,
                needs: needs.filter_map(|d| d.split_whitespace().next()).collect(),
            })
        });
        foreign.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// cargo writes a lock file of an old form anew, and that alone is no other dependency.
    #[test]
    fn an_old_form_of_an_entry_says_the_same_as_the_new_one() {
        let file = |needs: &str| {
            let text = format!(
                "[[package]]\nname = \"demo\"\nversion = \"1.0.0\"\nsource = \"registry+x\"\ndependencies = [{needs}]\n"
            );
            parse("Cargo.lock", &text).unwrap()
        };
        let (old, new) = (file("\"x 1.0.0 (registry+x)\""), file("\"x\""));
        assert!(old.dependencies() == new.dependencies());
        assert!(old.dependencies() != file("").dependencies());
        assert!(old.dependencies() != file("\"y\"").dependencies());
    }
}
