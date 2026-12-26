//! What explains two files in `factory/` to whoever writes them: the head of OPEN.md, and all of README.md in `waves/`. A
//! project keeps the words of the version it was set up with, because nothing changes a file that is there. So `doctor` names
//! those that are not this version's, and `init` prints these.

use super::templates::{TEMPLATES, filled};
use crate::config::Config;
use crate::fail::{Fail, OrBroken, Res, broken};
use std::io::ErrorKind;
use std::path::Path;

const OPEN: &str = "factory/OPEN.md";
const WAVES: &str = "factory/waves/README.md";

/// What is found out about those of the two files that are there.
#[derive(Default)]
pub struct Outdated {
    /// Their explanations are not those of this version.
    pub files: Vec<&'static str>,
    /// Why nobody can tell it of the others.
    pub unread: Vec<Fail>,
}

/// None when neither file is in this checkout.
pub fn outdated(here: &Path, config: &Config) -> Option<Outdated> {
    let mut found = None;
    for (path, template) in TEMPLATES {
        if part(path, template).is_none() {
            continue;
        }
        let text = std::fs::read_to_string(here.join(path));
        if matches!(&text, Err(e) if e.kind() == ErrorKind::NotFound) {
            continue;
        }
        let found = found.get_or_insert_with(Outdated::default);
        let text = text.or_broken(|| format!("cannot read {path}"));
        match text.and_then(|text| is_other(path, &text, template, config)) {
            Ok(true) => found.files.push(path),
            Ok(false) => {}
            // It hides nothing of the other file.
            Err(e) => found.unread.push(e),
        }
    }
    found
}

/// Whether the text explains the file in other words than the template does with the project's values.
fn is_other(path: &str, text: &str, template: &str, config: &Config) -> Res<bool> {
    let value = |word: &str| match word {
        "name" => Some(config.project.name.as_str()),
        "main" => Some(config.project.main.as_str()),
        "worktrees" => Some(config.wave.worktrees.as_str()),
        // The others come from the project's crates and stand in no explanation.
        _ => None,
    };
    let template =
        filled(template, value).map_err(|e| broken(format!("the template of {path}: {e}")))?;
    Ok(renewed(path, text, &template).is_some())
}

/// The explanations of this version for a file that has others; None when they are the same, or when this file has none. `template`
/// is filled in.
pub fn renewed<'a>(path: &str, text: &str, template: &'a str) -> Option<&'a str> {
    let new = part(path, template)?;
    let old = part(path, text)?;
    // Whoever keeps the file may wrap its lines in another way.
    let is_same = old.split_whitespace().eq(new.split_whitespace());
    (!is_same).then_some(new)
}

/// The part of a file that explains it. What stands below the first group of OPEN.md is the project's own.
fn part<'a>(path: &str, text: &'a str) -> Option<&'a str> {
    // The mark that some editors put before the first line is none of its words.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    match path {
        OPEN => {
            let mut lines = text.split_inclusive('\n');
            let head = lines.by_ref().take_while(|line| !line.starts_with("## "));
            Some(&text[..head.map(str::len).sum()])
        }
        WAVES => Some(text),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_files_are_among_the_templates() {
        let with_a_part = TEMPLATES
            .iter()
            .filter(|(path, _)| part(path, "").is_some());
        assert_eq!(with_a_part.count(), 2);
    }

    #[test]
    fn only_the_words_above_the_first_group_count() {
        let new = "# Open\n\nWords of\nnow. `## <group>`\n\n## Later\n";
        for same in [
            new,
            "# Open\r\nWords of now.\r\n`## <group>`\r\n## Later\r\n- A point.\r\n",
            "\u{feff}# Open Words of now. `## <group>`",
        ] {
            assert_eq!(renewed(OPEN, same, new), None, "{same}");
        }
        let head = "# Open\n\nWords of\nnow. `## <group>`\n\n";
        for old in ["", "## Later\n", "# Open\nWords of then.\n## Later\n"] {
            assert_eq!(renewed(OPEN, old, new), Some(head), "{old}");
            assert_eq!(renewed(WAVES, old, new), Some(new), "{old}");
            assert_eq!(renewed("AGENTS.md", old, new), None, "{old}");
        }
    }
}
