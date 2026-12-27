//! `cfg(...)` as the name of a table in cargo's config. What holds for a target the compiler says, as it does for cargo: a
//! list of our own would be wrong for whatever it does not know.

use super::{Configs, build_program, program, split};
use crate::fail::{OrBroken, Res, broken};
use std::collections::{BTreeSet, HashSet};
use std::ffi::{OsStr, OsString};
use std::process::{Command, Stdio};
use toml::Value;

/// Deeper than anybody writes; the text comes from a file.
const DEEPEST: usize = 32;

/// Lines such as `unix` and `target_os="linux"`.
pub type Facts = HashSet<String>;

/// The compiler that cargo uses. A path in a variable begins at cargo's folder, and a test runs in another one.
pub fn compiler(configs: &Configs) -> OsString {
    let set = |key: &str| {
        let value = std::env::var_os(key).filter(|v| !v.is_empty())?;
        Some(program(&configs.folder, &value))
    };
    set("RUSTC")
        .or_else(|| build_program(&configs.given, "rustc"))
        .or_else(|| set("CARGO_BUILD_RUSTC"))
        .or_else(|| build_program(&configs.files, "rustc"))
        .unwrap_or_else(|| "rustc".into())
}

/// Asks that compiler, with the flags that cargo gives it.
pub fn of(target: &str, configs: &Configs) -> Res<Facts> {
    let compiler = compiler(configs);
    let facts_with = |flags: &[String]| -> Res<Facts> {
        let question = ["--print", "cfg", "--target", target].map(String::from);
        let said = ask(&compiler, &[&question, flags].concat())?;
        Ok(said.lines().map(String::from).collect())
    };
    let some = flags(target, configs, None);
    let facts = facts_with(&some)?;
    // A table with a condition may have flags as well. As cargo does, those that hold are added, and it is asked once more.
    let all = flags(target, configs, Some(&facts));
    if all == some {
        Ok(facts)
    } else {
        facts_with(&all)
    }
}

/// So many words of a question an error shows: they say what was asked, such as `--print cfg`. Behind them come the target and
/// the owner's flags, which can be very long.
const SHOWN: usize = 2;

/// What the compiler says to a question.
pub fn ask(compiler: &OsStr, question: &[impl AsRef<OsStr>]) -> Res<String> {
    let shown = compiler.to_string_lossy();
    let done = Command::new(compiler)
        .args(question)
        .stdin(Stdio::null())
        .output()
        .or_broken(|| format!("cannot run {shown}"))?;
    if !done.status.success() {
        let words = question.iter().take(SHOWN);
        let asked: Vec<_> = words.map(|word| word.as_ref().to_string_lossy()).collect();
        let said = String::from_utf8_lossy(&done.stderr);
        let asked = asked.join(" ");
        return Err(broken(format!("{shown} {asked}: {}", said.trim())));
    }
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

/// The compiler's flags, from the first of cargo's four places that has some. What the configs and the variable of one place
/// say is joined. Without `facts` no table with a condition counts.
fn flags(target: &str, configs: &Configs, facts: Option<&Facts>) -> Vec<String> {
    let set = |key: &str| std::env::var(key).ok();
    let words =
        |text: String| -> Vec<String> { text.split_whitespace().map(String::from).collect() };
    // Set and empty, the first two still count before the others.
    if let Some(all) = set("CARGO_ENCODED_RUSTFLAGS") {
        let all = all.split('\x1f').filter(|flag| !flag.is_empty());
        return all.map(String::from).collect();
    }
    if let Some(all) = set("RUSTFLAGS") {
        return words(all);
    }
    let targets = || {
        let tables = configs.all().filter_map(|c| c.get("target")?.as_table());
        tables.flatten()
    };
    let is_meant = |name: &str| name == target || facts.is_some_and(|facts| holds(name, facts));
    let names: BTreeSet<&String> = targets().map(|(name, _)| name).collect();
    let mut own: Vec<String> = Vec::new();
    for name in names.into_iter().filter(|name| is_meant(name)) {
        let same = targets().filter(|(other, _)| *other == name);
        own.extend(merged(same.filter_map(|(_, table)| table.get("rustflags"))));
    }
    own.extend(set(&super::target_key(target, "RUSTFLAGS")).map_or(Vec::new(), words));
    if !own.is_empty() {
        return own;
    }
    let build = configs
        .all()
        .filter_map(|c| c.get("build")?.get("rustflags"));
    let mut own = merged(build);
    own.extend(set("CARGO_BUILD_RUSTFLAGS").map_or(Vec::new(), words));
    own
}

/// What counts for cargo when several configs have the same key, the first one in front: a text stands for itself, lists are
/// joined.
fn merged<'a>(mut values: impl Iterator<Item = &'a Value>) -> Vec<String> {
    let Some(first) = values.next() else {
        return Vec::new();
    };
    let mut words = split(first);
    if first.is_array() {
        words.extend(values.flat_map(split));
    }
    words.into_iter().map(String::from).collect()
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
        let facts = of(target, &Configs::default()).unwrap();
        let (os, env) = if cfg!(target_os = "linux") {
            ("linux", "gnu")
        } else {
            ("macos", "")
        };
        let arch = format!("cfg(all(target_arch = \"{ARCH}\", target_os = \"{os}\"))");
        let env = format!("cfg(any(target_os = \"none\", target_env = \"{env}\"))");
        for (text, value) in [
            ("cfg(unix)", true),
            ("cfg(windows)", false),
            ("cfg(not(windows))", true),
            (&arch, true),
            (&env, true),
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
        let config = |text: &str| Configs {
            files: vec![("/".into(), text.parse().unwrap())],
            ..Configs::default()
        };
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
