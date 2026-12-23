//! `cfg(...)` as the name of a table in cargo's config, for programs of this computer.

use std::env::consts::{ARCH, FAMILY, OS};

/// Deeper than anybody writes; the text comes from a file.
const DEEPEST: usize = 32;

/// Whether the name is a `cfg(...)` that is true for `target`, which is this computer's own. What it asks that is not
/// known here counts as false.
pub fn holds(name: &str, target: &str) -> bool {
    let mut words = words(name).into_iter().peekable();
    let all = [words.next(), words.next()];
    if all != [Some("cfg".into()), Some("(".into())] {
        return false;
    }
    let value = expression(&mut words, target, 0);
    value == Some(true) && words.next().as_deref() == Some(")") && words.next().is_none()
}

type Words = std::iter::Peekable<std::vec::IntoIter<String>>;

/// Names, texts with their first quote, and signs.
fn words(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let is_name = |c: char| c.is_alphanumeric() || c == '_';
        let end = if first == '"' {
            rest[1..].find('"').map_or(rest.len(), |at| at + 1)
        } else if is_name(first) {
            rest.find(|c| !is_name(c)).unwrap_or(rest.len())
        } else {
            first.len_utf8()
        };
        all.push(rest[..end].to_string());
        let closing = usize::from(first == '"' && end < rest.len());
        rest = rest[end + closing..].trim_start();
    }
    all
}

/// None when the text has another form.
fn expression(words: &mut Words, target: &str, depth: usize) -> Option<bool> {
    let name = words.next()?;
    match words.peek().map(String::as_str) {
        Some("(") if depth < DEEPEST => {
            words.next();
            let mut values = Vec::new();
            while words.peek()? != ")" {
                values.push(expression(words, target, depth + 1)?);
                if words.peek()? == "," {
                    words.next();
                }
            }
            words.next();
            match (name.as_str(), &values[..]) {
                ("all", all) => Some(all.iter().all(|v| *v)),
                ("any", any) => Some(any.iter().any(|v| *v)),
                ("not", [one]) => Some(!one),
                _ => None,
            }
        }
        Some("=") => {
            words.next();
            let value = words.next()?;
            let value = value.strip_prefix('"')?;
            Some(match name.as_str() {
                "target_os" => value == OS,
                "target_family" => value == FAMILY,
                "target_arch" => value == ARCH,
                "target_env" => target.ends_with(value) && !value.is_empty(),
                "target_vendor" => value == "unknown",
                "target_pointer_width" => value == usize::BITS.to_string(),
                "target_endian" => (value == "little") == cfg!(target_endian = "little"),
                _ => false,
            })
        }
        _ => Some(name == "unix" || name == "true"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_condition_is_worked_out_for_this_computer() {
        let arch = format!("cfg(all(target_arch = \"{ARCH}\", target_os = \"linux\"))");
        for (text, value) in [
            ("cfg(unix)", true),
            ("cfg(windows)", false),
            ("cfg(not(windows))", true),
            (&arch, true),
            ("cfg(any(target_os = \"none\", target_env = \"gnu\"))", true),
            (
                "cfg(all(target_arch = \"arm\", target_os = \"none\"))",
                false,
            ),
            ("cfg(all())", true),
            ("cfg(not(windows)", false),
            ("cfg(unix) x", false),
            ("cfg(target_os = \"linux)", false),
            ("unix", false),
            ("x86_64-unknown-linux-gnu", false),
        ] {
            assert_eq!(holds(text, "x86_64-unknown-linux-gnu"), value, "{text}");
        }
        assert!(!holds(&"cfg(not(".repeat(100_000), "x"));
    }
}
