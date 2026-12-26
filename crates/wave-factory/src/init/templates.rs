//! The files `init` writes, embedded by build.rs, and their placeholders.

/// Path in the project and the text with its placeholders.
pub const TEMPLATES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/templates.rs"));

#[derive(Clone)]
pub struct Values {
    pub name: String,
    pub main: String,
    /// The `[areas.<name>]` tables of wave-factory.toml.
    pub areas: String,
    pub worktrees: String,
    /// How a line for sh at the project's root begins: `cargo`, after a `cd` when the workspace lies below the root.
    pub cargo: String,
}

/// Fills in `{{name}}`, `{{main}}`, `{{areas}}`, `{{worktrees}}` and `{{cargo}}`; any other `{{word}}` is an error.
pub fn render(text: &str, values: &Values) -> Result<String, String> {
    filled(text, |word| match word {
        "name" => Some(&values.name),
        "main" => Some(&values.main),
        "areas" => Some(values.areas.trim_end()),
        "worktrees" => Some(&values.worktrees),
        "cargo" => Some(&values.cargo),
        _ => None,
    })
}

/// The text with a value for each `{{word}}`; one that has none is an error.
pub fn filled<'a>(text: &str, value: impl Fn(&str) -> Option<&'a str>) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{{") {
        let (word, tail) = after.split_once("}}").ok_or("a {{ without its }}")?;
        out.push_str(before);
        let word = word.trim();
        let unknown = || format!("the placeholder {{{{{word}}}}} is not known");
        out.push_str(value(word).ok_or_else(unknown)?);
        rest = tail;
    }
    out.push_str(rest);
    Ok(out)
}

/// The sections of a Markdown text with these headings.
pub fn sections(text: &str, headings: &[&str]) -> String {
    let parts = text.split("\n## ").skip(1);
    let wanted = parts.filter(|part| part.lines().next().is_some_and(|h| headings.contains(&h)));
    let wanted: Vec<String> = wanted
        .map(|part| format!("\n## {}\n", part.trim_end()))
        .collect();
    wanted.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values() -> Values {
        Values {
            name: "parser".into(),
            main: "main".into(),
            areas: "[areas.core]\npaths = [\"src/\"]\n".into(),
            // A value that looks like a placeholder is not filled in again.
            worktrees: "../{{name}}".into(),
            cargo: "cargo".into(),
        }
    }

    #[test]
    fn placeholders_are_filled_in_once() {
        let text = "# {{name}} on {{ main }}\n{{areas}}\n{{worktrees}}\n";
        let want = "# parser on main\n[areas.core]\npaths = [\"src/\"]\n../{{name}}\n";
        assert_eq!(render(text, &values()).unwrap(), want);
    }

    #[test]
    fn an_unknown_placeholder_is_an_error() {
        assert!(
            render("{{owner}}", &values())
                .unwrap_err()
                .contains("{{owner}}")
        );
        assert!(render("{{name", &values()).is_err());
    }

    #[test]
    fn every_embedded_template_can_be_filled_in() {
        // The list that build.rs reads, so that a build without its templates cannot pass.
        let list = include_str!("../../templates/files.txt");
        let entries = list.lines().filter(|l| l.contains("->"));
        assert_eq!(TEMPLATES.len(), entries.count());
        assert!(TEMPLATES.iter().any(|(path, _)| *path == "AGENTS.md"));
        for (path, text) in TEMPLATES {
            render(text, &values()).unwrap_or_else(|e| panic!("{path}: {e}"));
        }
    }
}
