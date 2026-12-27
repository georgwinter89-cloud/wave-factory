//! The table `[release]`.

use crate::names::inside;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ReleaseKeys {
    pub version_file: String,
    pub more_version_files: Vec<String>,
    pub version_texts: Vec<String>,
    pub notes: String,
    pub artifacts: Vec<String>,
    pub build: String,
    pub forbid: Vec<String>,
    pub allow: Vec<String>,
}

impl Default for ReleaseKeys {
    fn default() -> ReleaseKeys {
        ReleaseKeys {
            version_file: "Cargo.toml".into(),
            more_version_files: Vec::new(),
            version_texts: Vec::new(),
            notes: "CHANGELOG.md".into(),
            artifacts: Vec::new(),
            build: String::new(),
            forbid: Vec::new(),
            allow: Vec::new(),
        }
    }
}

impl ReleaseKeys {
    /// Every file that holds the version, `version_file` first.
    pub fn version_files(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.version_file).chain(&self.more_version_files)
    }

    /// `release` writes the version files and the texts, and publishes the notes: all have to be the project's own. Kept in the form in
    /// which git names them, because they are compared with git's names.
    pub(super) fn make_plain(&mut self) -> Result<(), String> {
        plain("version_file", &mut self.version_file)?;
        plain("notes", &mut self.notes)?;
        for path in &mut self.more_version_files {
            plain("more_version_files", path)?;
        }
        for path in &mut self.version_texts {
            plain("version_texts", path)?;
        }
        can_be_read("version_file", &self.version_file)?;
        for (at, path) in self.more_version_files.iter().enumerate() {
            can_be_read("more_version_files", path)?;
            if self.version_files().take(at + 1).any(|p| p == path) {
                return Err(format!(
                    "[release] more_version_files: {path:?} is there twice, counting version_file: name each file once"
                ));
            }
        }
        for (at, path) in self.version_texts.iter().enumerate() {
            if *path == self.notes {
                return Err(format!(
                    "[release] version_texts: {path:?} is the file of `notes`, whose older sections name older versions \
                     rightly: take it out"
                ));
            }
            let mut before = self.version_files().chain(&self.version_texts[..at]);
            if before.any(|p| p == path) {
                return Err(format!(
                    "[release] version_texts: {path:?} is there twice, counting version_file and more_version_files: name \
                     each file once"
                ));
            }
        }
        Ok(())
    }
}

fn can_be_read(key: &str, path: &str) -> Result<(), String> {
    let ending = Path::new(path).extension().and_then(|e| e.to_str());
    if matches!(ending, Some("toml" | "json")) {
        return Ok(());
    }
    Err(format!(
        "[release] {key}: {path:?} is neither a .toml nor a .json file: no other form can be read"
    ))
}

fn plain(key: &str, path: &mut String) -> Result<(), String> {
    let inside = inside(path).map_err(|e| format!("[release] {key}: {e}"))?;
    *path = inside.display().to_string();
    Ok(())
}
