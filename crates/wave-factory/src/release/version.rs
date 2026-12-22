//! Versions, and the file that holds the project's.

use crate::fail::{OrBroken, Res, broken, refused};
use serde::Deserialize;
use std::cmp::Ordering;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use toml::Spanned;

/// `major.minor.patch`, perhaps with `-pre.1`, ordered as semantic versions are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    numbers: [u64; 3],
    pre: Vec<String>,
}

impl Version {
    pub fn is_pre(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl FromStr for Version {
    type Err = String;

    fn from_str(text: &str) -> Result<Version, String> {
        let wrong =
            || format!("the version {text:?}: want three numbers like 1.2.3, or 1.2.3-beta.1");
        let (core, pre) = text
            .split_once('-')
            .map_or((text, None), |(core, pre)| (core, Some(pre)));
        let number = |t: &str| {
            let plain = !t.is_empty()
                && t.bytes().all(|b| b.is_ascii_digit())
                && (t == "0" || !t.starts_with('0'));
            plain.then(|| t.parse::<u64>().ok()).flatten()
        };
        let numbers: Vec<u64> = core
            .split('.')
            .map(number)
            .collect::<Option<_>>()
            .ok_or_else(wrong)?;
        let numbers = numbers.try_into().map_err(|_| wrong())?;
        let pre: Vec<String> =
            pre.map_or(Vec::new(), |p| p.split('.').map(str::to_string).collect());
        let word = |w: &String| {
            let digits = w.bytes().all(|b| b.is_ascii_digit());
            !w.is_empty()
                && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && (!digits || number(w).is_some())
        };
        if pre.iter().all(word) {
            Ok(Version { numbers, pre })
        } else {
            Err(wrong())
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.numbers;
        write!(f, "{major}.{minor}.{patch}")?;
        if self.is_pre() {
            write!(f, "-{}", self.pre.join("."))
        } else {
            Ok(())
        }
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Version) -> Ordering {
        // A pre-release comes before its release, and numbers in it before words.
        let word = |a: &String, b: &String| match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => a.cmp(b),
        };
        self.numbers
            .cmp(&other.numbers)
            .then_with(|| match (self.is_pre(), other.is_pre()) {
                (false, false) => Ordering::Equal,
                (false, true) => Ordering::Greater,
                (true, false) => Ordering::Less,
                (true, true) => {
                    let first = self
                        .pre
                        .iter()
                        .zip(&other.pre)
                        .map(|(a, b)| word(a, b))
                        .find(|o| o.is_ne());
                    first.unwrap_or_else(|| self.pre.len().cmp(&other.pre.len()))
                }
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Version) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A manifest with the version of the project.
pub struct VersionFile {
    path: PathBuf,
    /// Relative to the project's root.
    name: String,
    text: String,
    value: Value,
    at: std::ops::Range<usize>,
}

#[derive(Deserialize)]
struct Manifest {
    package: Option<Package>,
    workspace: Option<Workspace>,
}

#[derive(Deserialize)]
struct Workspace {
    package: Option<Package>,
}

#[derive(Deserialize)]
struct Package {
    version: Option<Spanned<toml::Value>>,
}

impl VersionFile {
    pub fn read(root: &Path, name: &str) -> Res<VersionFile> {
        let path = root.join(name);
        let text = std::fs::read_to_string(&path)
            .or_broken(|| format!("cannot read {}", path.display()))?;
        let (value, at) = find_in(name, &text)?;
        Ok(VersionFile {
            path,
            name: name.into(),
            text,
            value,
            at,
        })
    }

    pub fn shown(&self) -> &str {
        &self.name
    }

    pub fn is(&self, version: &Version) -> bool {
        self.value.is(version)
    }

    /// Writes the version in its place and leaves every other byte alone. Refuses when somebody has changed the file
    /// since it was read.
    pub fn set(&self, version: &Version) -> Res<()> {
        let now = std::fs::read_to_string(&self.path)
            .or_broken(|| format!("cannot read {}", self.path.display()))?;
        if now != self.text {
            return Err(refused(format!("{} was changed meanwhile", self.name)));
        }
        let text = format!(
            "{}\"{version}\"{}",
            &self.text[..self.at.start],
            &self.text[self.at.end..]
        );
        std::fs::write(&self.path, text)
            .or_broken(|| format!("cannot write {}", self.path.display()))
    }
}

/// A version as a manifest writes it.
#[derive(Debug, PartialEq, Eq)]
pub struct Value(String);

impl Value {
    pub fn is(&self, version: &Version) -> bool {
        self.0 == version.to_string()
    }
}

/// The version in the text of the manifest `name`.
pub fn of(name: &str, text: &str) -> Res<Value> {
    find_in(name, text).map(|(value, _)| value)
}

fn find_in(name: &str, text: &str) -> Res<(Value, std::ops::Range<usize>)> {
    find(text)
        .map(|(value, at)| (Value(value), at))
        .map_err(|e| broken(format!("{name}: {e}")))
}

/// The version's text and where it stands, quotes included: in `[workspace.package]`, else in `[package]`.
fn find(text: &str) -> Result<(String, std::ops::Range<usize>), String> {
    let manifest: Manifest = toml::from_str(text).map_err(|e| e.to_string())?;
    let packages = [manifest.workspace.and_then(|w| w.package), manifest.package];
    for version in packages.into_iter().flatten().filter_map(|p| p.version) {
        let at = version.span();
        // `version.workspace = true` in [package] is a table: the value stands elsewhere.
        if let toml::Value::String(value) = version.into_inner() {
            return Ok((value, at));
        }
    }
    Err("no version = \"...\" in [workspace.package] or [package]".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        text.parse().unwrap()
    }

    #[test]
    fn versions_are_ordered_as_semantic_ones() {
        let sorted = [
            "0.9.10",
            "1.0.0-1",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0",
            "1.0.1",
            "1.10.0",
            "2.0.0",
        ];
        for pair in sorted.windows(2) {
            assert!(v(pair[0]) < v(pair[1]), "{pair:?}");
        }
        assert_eq!(v("1.2.3-rc.1").to_string(), "1.2.3-rc.1");
        for bad in [
            "1.2",
            "v1.2.3",
            "1.2.3.4",
            "01.2.3",
            "1.2.3-",
            "1.2.3-a..b",
            "1.2.3+x",
            "1.2.x",
            "",
        ] {
            assert!(bad.parse::<Version>().is_err(), "{bad}");
        }
    }

    #[test]
    fn only_the_version_changes_in_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let text = "[package]\nname = \"parser\"\nversion.workspace = true\n\n[workspace.package]\n\
                    version = \"0.1.0\" # one for all\n\n[dependencies]\nlexer = { version = \"0.1.0\" }\n";
        std::fs::write(dir.path().join("Cargo.toml"), text).unwrap();
        let file = VersionFile::read(dir.path(), "Cargo.toml").unwrap();
        assert!(file.is(&v("0.1.0")));
        file.set(&v("0.2.0")).unwrap();
        let after = std::fs::read_to_string(dir.path().join("Cargo.toml")).unwrap();
        assert_eq!(after, text.replacen("\"0.1.0\" #", "\"0.2.0\" #", 1));
        assert!(
            file.set(&v("0.3.0")).is_err(),
            "it is not the file any more that was read"
        );
    }

    #[test]
    fn a_manifest_without_a_version_is_named() {
        assert!(
            find("[package]\nname = \"x\"\n")
                .unwrap_err()
                .contains("no version")
        );
        assert_eq!(find("[package]\nversion = \"1.0.0\"\n").unwrap().0, "1.0.0");
    }
}
