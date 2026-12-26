//! The text of a message: how it is given, and what it may hold.

use super::record::MOST_TEXT;
use crate::fail::{Res, broken, refused};
use crate::files;
use crate::project::Project;
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
#[group(required = true, multiple = false)]
pub struct Words {
    /// The text, as one word
    #[arg(allow_hyphen_values = true)]
    text: Option<String>,
    /// A file with the text, for one with quotes or several lines
    #[arg(long, value_name = "PATH")]
    file: Option<PathBuf>,
}

impl Words {
    /// The text without the space around it, when it can be sent.
    pub fn checked(self, p: &Project) -> Res<String> {
        let text = match (self.text, self.file) {
            (Some(text), _) => text,
            (None, Some(file)) => read(&file)?,
            (None, None) => String::new(),
        };
        let text = text.trim();
        check(text).map_err(broken)?;
        // A lane's worktree may carry a changed config; what must not be told is up to main's.
        let config = p.main_config.as_ref().unwrap_or(&p.config);
        if let Some(name) = config.patterns()?.in_text(text) {
            return Err(refused(format!(
                "the text holds something that must not be told ({name}): say where it is, not what it is"
            )));
        }
        Ok(text.into())
    }
}

fn read(file: &Path) -> Res<String> {
    // Enough to see that it is too long, whatever the file is.
    let most = MOST_TEXT as u64 * 4 + 1024;
    let text = files::bounded_text(file, &file.display().to_string(), most)?;
    text.ok_or_else(|| broken(too_long()))
}

fn too_long() -> String {
    format!(
        "the text has more than {MOST_TEXT} characters: say it shorter, or name the file where it stands"
    )
}

/// What is wrong with a text, also with one that stands in the record.
pub fn check(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("the text is empty".into());
    }
    if text.chars().count() > MOST_TEXT {
        return Err(too_long());
    }
    match text.chars().find(|c| c.is_control() && *c != '\n') {
        None => Ok(()),
        Some(c) => Err(format!(
            "the text holds the control character {c:?}: only line ends are allowed"
        )),
    }
}
