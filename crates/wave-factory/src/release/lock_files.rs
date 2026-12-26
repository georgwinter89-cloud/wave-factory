//! cargo's lock files that have to follow the manifests of a release: they hold the versions of the project's own packages,
//! too. A manifest that is a workspace of its own, such as a tool beside the project's, has its own; and so has a workspace
//! that only depends on a raised package by its path, such as `fuzz/`.

use super::raised;
use super::version::Version;
use super::version_file::VersionFile;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files;
use crate::git;
use crate::out;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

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

pub fn read(root: &Path, name: &str) -> Res<LockFile> {
    let text =
        std::fs::read_to_string(root.join(name)).or_broken(|| format!("cannot read {name}"))?;
    parse(name, &text)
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
    let others = others(root, &manifests, version, &found)?;
    found.extend(others);
    Ok(found)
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
    for path in git::paths(root, &["ls-files", "-z", "--", ":(glob)**/Cargo.lock"])? {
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
    let folder = root.join(name);
    let folder = files::real(folder.parent().unwrap_or(root));
    Ok(workspace_of(root, &manifest.display().to_string())? == folder)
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

/// Only the project's own packages change in it; the dependencies stay as they were tested, or it is refused.
pub fn update(root: &Path, name: &str) -> Res<()> {
    let before = read(root, name)?;
    let out = cargo(root, name, &["update", "--workspace", "--offline"])?;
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

/// Runs cargo in the folder where the file `beside` lies.
pub fn cargo(root: &Path, beside: &str, words: &[&str]) -> Res<Output> {
    Command::new("cargo")
        .args(words)
        .current_dir(root.join(beside).parent().unwrap_or(root))
        .stdin(Stdio::null())
        .output()
        .or_broken(|| "cannot run cargo".into())
}
