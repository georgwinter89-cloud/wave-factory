//! The files that hold the project's version: a manifest in TOML, or a JSON file such as a plugin's.

use super::version::Version;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::json_text;
use serde::Deserialize;
use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};
use toml::Spanned;

/// One of them, as it was read.
pub struct VersionFile {
    path: PathBuf,
    /// Relative to the project's root.
    name: String,
    text: String,
    value: Value,
    at: Range<usize>,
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

    /// Whether cargo reads it: then a new version there asks for one in a Cargo.lock.
    pub fn is_manifest(&self) -> bool {
        self.path.file_name().is_some_and(|n| n == "Cargo.toml")
    }

    /// Writes the version in its place and leaves every other byte alone. Refuses when somebody has changed the file
    /// since it was read.
    pub fn set(&self, version: &Version) -> Res<()> {
        let text = format!(
            "{}\"{version}\"{}",
            &self.text[..self.at.start],
            &self.text[self.at.end..]
        );
        replace(&self.path, &self.name, &self.text, &text)
    }

    /// Whether the version is the one of `[workspace.package]`, which the members may take.
    pub fn is_for_members(&self) -> Res<bool> {
        let manifest: Manifest = toml::from_str(&self.text).or_broken(|| self.name.clone())?;
        let shared = manifest.workspace.and_then(|w| w.package?.version);
        Ok(shared.is_some_and(|v| v.get_ref().is_str()))
    }
}

/// Whether the package of this manifest takes its version from its workspace.
pub fn inherits(manifest: &Path) -> Res<bool> {
    let doing = || format!("cannot read {}", manifest.display());
    let text = std::fs::read_to_string(manifest).or_broken(doing)?;
    let manifest: Manifest = toml::from_str(&text).or_broken(doing)?;
    let own = manifest.package.and_then(|p| p.version);
    Ok(own.is_some_and(|v| v.get_ref().is_table()))
}

/// Writes the file `name`, but only while it still says what it said when it was read.
pub fn replace(path: &Path, name: &str, was: &str, text: &str) -> Res<()> {
    let now =
        std::fs::read_to_string(path).or_broken(|| format!("cannot read {}", path.display()))?;
    if now != was {
        return Err(refused(format!("{name} was changed meanwhile")));
    }
    std::fs::write(path, text).or_broken(|| format!("cannot write {}", path.display()))
}

/// Refuses when the files that would be set hold different versions: nobody could say which one is meant. One that holds the
/// new version already is ahead and needs nothing. Gives the version that is raised, None when all have the new one.
pub fn agree<'a>(files: &'a [VersionFile], version: &Version) -> Res<Option<&'a str>> {
    let mut old = files.iter().filter(|f| !f.is(version));
    let Some(first) = old.next() else {
        return Ok(None);
    };
    let Some(other) = old.find(|f| f.value != first.value) else {
        return Ok(Some(&first.value.0));
    };
    Err(refused(format!(
        "{} has the version {} and {} has {}: a release raises files of the same version. Write the right one into both, \
         commit it and run the gate, then try again",
        first.name, first.value, other.name, other.value
    )))
}

/// A version as a file writes it.
#[derive(Debug, PartialEq, Eq)]
pub struct Value(String);

impl Value {
    pub fn is(&self, version: &Version) -> bool {
        self.0 == version.to_string()
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

fn is_json(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e == "json")
}

/// The version in the text of the file `name`.
pub fn of(name: &str, text: &str) -> Res<Value> {
    find_in(name, text).map(|(value, _)| value)
}

fn find_in(name: &str, text: &str) -> Res<(Value, Range<usize>)> {
    let find = if is_json(name) {
        find_in_json
    } else {
        find_in_toml
    };
    find(text)
        .map(|(value, at)| (Value(value), at))
        .map_err(|e| broken(format!("{name}: {e}")))
}

/// The version's text and where it stands, quotes included: in `[workspace.package]`, else in `[package]`.
fn find_in_toml(text: &str) -> Result<(String, Range<usize>), String> {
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

/// The same in a JSON file: the `version` of the whole, never one of an object inside.
fn find_in_json(text: &str) -> Result<(String, Range<usize>), String> {
    let json: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let none = || "no \"version\": \"...\" at the top level".to_string();
    if !json.is_object() {
        return Err(none());
    }
    let at = json_text::find(text, &json_text::root(text)?, "version")?.ok_or_else(none)?;
    let value = serde_json::from_str(&text[at.clone()]).map_err(|_| none())?;
    Ok((value, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        text.parse().unwrap()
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
            find_in_toml("[package]\nname = \"x\"\n")
                .unwrap_err()
                .contains("no version")
        );
        let text = "[package]\nversion = \"1.0.0\"\n";
        assert_eq!(find_in_toml(text).unwrap().0, "1.0.0");
    }

    #[test]
    fn in_json_only_the_version_of_the_whole_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plugin.json");
        for text in [
            // One in an object before it, one in a text, one behind it.
            r#"{ "needs": { "version": "0.1.0" }, "note": "\"version\": \"0.1.0\"",
  "version" : "0.1.0" , "more": [{ "version": "0.1.0" }],"last":1 }"#,
            // The same key and the same value, written in another way.
            r#"{"a":"\\","\u0076ersion":"0.\u0031.0","b":{"version":"0.1.0"}}"#,
            "\n{\r\n\t\"n\u{e4}me\": \"\u{e4}\",\r\n\t\"version\": \"0.1.0\"\r\n}",
        ] {
            std::fs::write(&path, text).unwrap();
            let file = VersionFile::read(dir.path(), "plugin.json").unwrap();
            assert!(file.is(&v("0.1.0")) && !file.is_manifest(), "{text}");
            file.set(&v("0.2.0-rc.1")).unwrap();
            let after = std::fs::read_to_string(&path).unwrap();
            let read = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
            let mut want = read(text);
            want["version"] = "0.2.0-rc.1".into();
            assert_eq!(read(&after), want);
            // All other bytes are the same.
            let (before, behind) = after.split_once("\"0.2.0-rc.1\"").unwrap();
            assert!(
                text.starts_with(before) && text.ends_with(behind),
                "{after}"
            );
        }
    }

    #[test]
    fn json_without_one_plain_version_is_named() {
        for (text, why) in [
            (r#"{"a": {"version": "1.0.0"}}"#, "no \"version\""),
            (r#"{"version": 1}"#, "no \"version\""),
            (r#"{"version": {"version": "1.0.0"}}"#, "no \"version\""),
            (r#"["version", "1.0.0"]"#, "no \"version\""),
            (r#"{"version": "1.0.0", "version": "1.0.1"}"#, "twice"),
            (r#"{"version": "1.0.0",}"#, "trailing comma"),
            ("", "EOF"),
        ] {
            let said = of("a/plugin.json", text).unwrap_err().to_string();
            assert!(
                said.starts_with("a/plugin.json: ") && said.contains(why),
                "{said}"
            );
        }
    }
}
