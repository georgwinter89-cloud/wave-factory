//! The first areas of a project: one per package of the Cargo workspace.

use crate::fail::{OrBroken, Res, broken};
use crate::out;
use crate::shell;
use crate::workspaces;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What belongs to a package that sits at the project's root, beside other packages in their own folders.
const ROOT_PARTS: [(&str, &str); 5] = [
    ("src", "src/"),
    ("tests", "tests/"),
    ("benches", "benches/"),
    ("examples", "examples/"),
    ("build.rs", "build.rs"),
];

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    src_path: PathBuf,
}

/// The project as cargo sees it.
pub struct Cargo {
    /// The `[areas.<name>]` tables for wave-factory.toml.
    pub areas: String,
    /// `cargo` for a shell at the root, after the way into that folder: there cargo finds its own settings too.
    pub command: String,
}

impl Cargo {
    fn none() -> Cargo {
        Cargo {
            areas: table("core", &["src/".into()]),
            command: "cargo".into(),
        }
    }
}

pub fn find(root: &Path, is_new: bool) -> Res<Cargo> {
    if root.join("Cargo.toml").exists() {
        return Ok(Cargo {
            areas: areas(root, root)?,
            command: "cargo".into(),
        });
    }
    let below = if is_new {
        Vec::new()
    } else {
        workspaces::below(root)?
    };
    match &below[..] {
        [] => {
            out::say(
                "there is no Cargo.toml yet: one area `core` with src/ to begin with, change it in wave-factory.toml",
            );
            Ok(Cargo::none())
        }
        [folder] => {
            let shown = folder.display().to_string();
            out::say(format!(
                "there is no Cargo.toml at the root, but {shown}/Cargo.toml: the areas and the steps are made for that one"
            ));
            Ok(Cargo {
                areas: areas(root, &root.join(folder))?,
                command: format!("cd {} && cargo", shell::quote(&shown)),
            })
        }
        many => {
            let names: Vec<String> = many.iter().map(|f| format!("{}/", f.display())).collect();
            out::say(format!(
                "there is no Cargo.toml at the root, but several below it, in {}: change the areas and the steps in \
                 wave-factory.toml, a step can begin with `cd <folder> && `. For each that a step builds, git must \
                 ignore target/, and its Cargo.lock belongs into a commit",
                names.join(", ")
            ));
            Ok(Cargo::none())
        }
    }
}

/// The areas of the packages of the workspace in `folder`.
fn areas(root: &Path, folder: &Path) -> Res<String> {
    let done = Command::new("cargo")
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--offline",
        ])
        .current_dir(folder)
        .stdin(Stdio::null())
        .output()
        .or_broken(|| "cannot run cargo".into())?;
    if !done.status.success() {
        let words = String::from_utf8_lossy(&done.stderr).trim().to_string();
        return Err(broken(format!("cargo cannot read the project: {words}")));
    }
    let data: Metadata =
        serde_json::from_slice(&done.stdout).or_broken(|| "cargo metadata".into())?;
    let mut tables = Vec::new();
    for package in data.packages {
        let folder = package.manifest_path.parent().unwrap_or(root).to_path_buf();
        // cargo gives the path it was started with, or the real one.
        let below = folder.strip_prefix(root).map(Path::to_path_buf).ok();
        let paths = match below {
            Some(p) if p.as_os_str().is_empty() => root_paths(root, &package.targets),
            Some(p) => vec![format!("{}/", p.display())],
            None => {
                out::say(format!(
                    "the package {} lies outside the project and gets no area",
                    package.name
                ));
                continue;
            }
        };
        tables.push(table(&package.name, &paths));
    }
    if tables.is_empty() {
        out::say("the Cargo workspace has no package yet: one area `core` with src/ to begin with");
        tables.push(table("core", &["src/".into()]));
    }
    Ok(tables.join("\n"))
}

/// The usual folders that are there, and what a target with a path of its own adds: its folder, or the file when that
/// lies at the root itself.
fn root_paths(root: &Path, targets: &[Target]) -> Vec<String> {
    let there = ROOT_PARTS
        .iter()
        .filter(|(file, _)| root.join(file).exists());
    let mut paths: Vec<String> = there.map(|(_, path)| path.to_string()).collect();
    for target in targets {
        let Ok(file) = target.src_path.strip_prefix(root) else {
            continue;
        };
        if !paths.iter().any(|p| file.starts_with(p)) {
            paths.push(match file.parent() {
                Some(folder) if !folder.as_os_str().is_empty() => format!("{}/", folder.display()),
                _ => file.display().to_string(),
            });
        }
    }
    paths
}

fn table(name: &str, paths: &[String]) -> String {
    let list: Vec<String> = paths.iter().map(|p| quoted(p)).collect();
    format!("[areas.{name}]\npaths = [{}]\n", list.join(", "))
}

/// The text as it stands between double quotes in a TOML file.
pub fn between_quotes(text: &str) -> String {
    let letter = |c: char| match c {
        '"' | '\\' => format!("\\{c}"),
        c if c.is_control() => format!("\\u{:04x}", u32::from(c)),
        c => c.into(),
    };
    text.chars().map(letter).collect()
}

/// The text as a TOML string.
pub fn quoted(text: &str) -> String {
    toml::Value::String(text.into()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_between_quotes_reads_back() {
        for text in ["back end", r#"it's "o\dd""#, "a\tb\n\u{1}\u{7f}", "Grüße"] {
            let file = format!("run = \"{}\"", between_quotes(text));
            let file: toml::Table = toml::from_str(&file).unwrap();
            assert_eq!(file["run"].as_str(), Some(text));
        }
    }
}
