//! What cargo is asked about the project.

use crate::fail::{OrBroken, Res, broken};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
pub struct Package {
    pub name: String,
    pub manifest_path: PathBuf,
    pub targets: Vec<Target>,
}

#[derive(Deserialize)]
pub struct Target {
    pub src_path: PathBuf,
}

/// Runs cargo in this folder.
pub fn run(folder: &Path, words: &[&str]) -> Res<Output> {
    Command::new("cargo")
        .args(words)
        .current_dir(folder)
        .stdin(Stdio::null())
        .output()
        .or_broken(|| "cannot run cargo".into())
}

/// The packages of the workspace that the manifest in this folder belongs to.
pub fn packages(folder: &Path) -> Res<Vec<Package>> {
    let words = [
        "metadata",
        "--no-deps",
        "--offline",
        "--format-version",
        "1",
    ];
    let out = run(folder, &words)?;
    if !out.status.success() {
        return Err(broken(format!(
            "cargo cannot read the project in {}: {}",
            folder.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let data: Metadata =
        serde_json::from_slice(&out.stdout).or_broken(|| "cargo metadata".into())?;
    Ok(data.packages)
}
