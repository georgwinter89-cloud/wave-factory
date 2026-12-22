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
}
