//! `cfg(...)` as the name of a table in cargo's config. What holds for a target the compiler says, as it does for cargo: a
//! list of our own would be wrong for whatever it does not know.

use super::Config;
use crate::fail::{OrBroken, Res, broken};
use std::collections::HashSet;
use std::process::{Command, Stdio};
use toml::Value;

/// Deeper than anybody writes; the text comes from a file.
const DEEPEST: usize = 32;

/// Lines such as `unix` and `target_os="linux"`.
pub type Facts = HashSet<String>;

/// Asks the compiler that cargo uses, with the flags that cargo gives it.
pub fn of(target: &str, configs: &[Config]) -> Res<Facts> {
    let set = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
    let build = |key: &str| configs.iter().find_map(|(_, c)| c.get("build")?.get(key));
    let compiler = set("RUSTC").or_else(|| set("CARGO_BUILD_RUSTC"));
    let compiler = compiler.or_else(|| {
        configs.iter().find_map(|(folder, config)| {
            let value = config.get("build")?.get("rustc")?.as_str()?;
            super::program(folder, value).into_string().ok()
        })
    });
    let own = || {
        let table = |(_, c): &'_ Config| c.get("target")?.get(target)?.get("rustflags").cloned();
        configs
            .iter()
            .find_map(table)
            .or_else(|| build("rustflags").cloned())
    };
    let flags: Vec<String> = if let Some(set) = set("CARGO_ENCODED_RUSTFLAGS") {
        set.split('\x1f').map(String::from).collect()
    } else if let Some(set) = set("RUSTFLAGS").or_else(|| set("CARGO_BUILD_RUSTFLAGS")) {
        set.split_whitespace().map(String::from).collect()
    } else {
        match own() {
            Some(Value::String(text)) => text.split_whitespace().map(String::from).collect(),
            Some(Value::Array(list)) => {
                let words = list.iter().filter_map(Value::as_str);
                words.map(String::from).collect()
            }
            _ => Vec::new(),
        }
    };
    let compiler = compiler.unwrap_or_else(|| "rustc".into());
    let done = Command::new(&compiler)
        .args(["--print", "cfg", "--target", target])
        .args(flags)
        .stdin(Stdio::null())
        .output()
        .or_broken(|| format!("cannot run {compiler}"))?;
    if !done.status.success() {
        let said = String::from_utf8_lossy(&done.stderr);
        return Err(broken(format!("{compiler} --print cfg: {}", said.trim())));
    }
    let text = String::from_utf8_lossy(&done.stdout);
    Ok(text.lines().map(String::from).collect())
}

/// Whether the name is a condition and no target.
pub fn is_condition(name: &str) -> bool {
    name.starts_with("cfg(")
}

/// Whether the name is a `cfg(...)` that is true with these facts.
pub fn holds(name: &str, facts: &Facts) -> bool {
    let mut words = words(name).into_iter().peekable();
    let all = [words.next(), words.next()];
    if all != [Some("cfg".into()), Some("(".into())] {
        return false;
    }
    let value = expression(&mut words, facts, 0);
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
fn expression(words: &mut Words, facts: &Facts, depth: usize) -> Option<bool> {
    let name = words.next()?;
    match words.peek().map(String::as_str) {
        Some("(") if depth < DEEPEST => {
            words.next();
            let mut values = Vec::new();
            while words.peek()? != ")" {
                values.push(expression(words, facts, depth + 1)?);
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
            Some(facts.contains(&format!("{name}=\"{value}\"")))
        }
        _ => Some(name == "true" || facts.contains(&name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env::consts::ARCH;

    #[test]
    fn a_condition_is_worked_out_for_this_computer() {
        let target = &super::super::host_targets()[0];
        let facts = of(target, &[]).unwrap();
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
            ("cfg(panic = \"unwind\")", true),
            ("cfg(target_has_atomic = \"8\")", true),
            ("cfg(invented)", false),
            ("cfg(invented = \"x\")", false),
            ("cfg(all())", true),
            ("cfg(not(windows)", false),
            ("cfg(unix) x", false),
            ("cfg(target_os = \"linux)", false),
            ("unix", false),
            ("x86_64-unknown-linux-gnu", false),
        ] {
            assert_eq!(holds(text, &facts), value, "{text}");
        }
        assert!(!holds(&"cfg(not(".repeat(100_000), &facts));
    }

    #[test]
    fn a_flag_of_the_project_and_a_compiler_that_is_not_there_count() {
        let target = &super::super::host_targets()[0];
        let config = |text: &str| [("/".into(), text.parse().unwrap())];
        let flags = "[build]\nrustflags = [\"--cfg\", \"mine\"]\n";
        assert!(holds("cfg(mine)", &of(target, &config(flags)).unwrap()));
        let gone = config("[build]\nrustc = \"/nowhere/rustc\"\n");
        assert!(
            of(target, &gone)
                .unwrap_err()
                .to_string()
                .contains("/nowhere/rustc")
        );
    }
}
