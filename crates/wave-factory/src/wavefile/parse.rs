//! The wave file as the desk writes it: the starred fields of SPEC.md 4.1.

use crate::config::Size;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaveFile {
    pub wave: String,
    /// Missing means the project's own size.
    pub size: Option<Size>,
    pub goal: String,
    /// Any name git knows for a commit.
    pub base: String,
    pub lanes: Vec<LaneEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaneEntry {
    pub id: String,
    pub title: String,
    pub areas: Vec<String>,
    pub owned: Vec<String>,
    pub text: String,
    pub after: Option<String>,
    #[serde(default)]
    pub shared: Vec<String>,
    /// The points of factory/SPEC.md that it builds, `S7`.
    #[serde(default)]
    pub spec: Vec<String>,
    /// The owner took it out of the wave; its text stays in the file.
    #[serde(default)]
    pub off: bool,
}

impl WaveFile {
    pub fn parse(text: &str) -> Result<WaveFile, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    /// The lanes that are in.
    pub fn going(&self) -> impl Iterator<Item = &LaneEntry> {
        self.lanes.iter().filter(|lane| !lane.off)
    }
}
