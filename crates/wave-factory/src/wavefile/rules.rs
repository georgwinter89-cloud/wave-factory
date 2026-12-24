//! The build rules of a wave are those of its base commit, for every agent and until its end. What lies in the checkout can be
//! another file by then, and the owner's clicks lie there uncommitted.

use crate::fail::Res;
use crate::files;
use crate::git;
use crate::notes::{self, Rule};
use crate::out;
use crate::project::Project;
use crate::shapes::BUILD_RULES;

pub struct Frozen {
    /// Whether the base has the file. Else no agent is told of it.
    pub is_there: bool,
    /// What the desk has to know about it.
    pub note: Option<String>,
}

pub fn at(p: &Project, base: &str) -> Res<Frozen> {
    let old = committed(p, base)?;
    let new = files::text(&p.root.join(BUILD_RULES))?;
    let short = &base[..12];
    let note = match (&old, &new) {
        (None, None) => Some(format!(
            "the project has no {BUILD_RULES}: the agents are told of no build rules"
        )),
        (None, Some(_)) => Some(format!(
            "{BUILD_RULES} is not in the base {short}, so the agents are told of no build rules: they hold for this wave only when \
             `base` is a commit that has them"
        )),
        (Some(old), new) => differences(old, new.as_deref().unwrap_or_default()).map(|what| {
            format!(
                "{BUILD_RULES} here is not the one of the base {short}, which holds for the whole wave: {what}. What lies here holds \
                 for this wave only when `base` is a commit that has it"
            )
        }),
    };
    Ok(Frozen {
        is_there: old.is_some(),
        note,
    })
}

/// The file's text in that commit. A link counts as no file: git would print the name it leads to.
fn committed(p: &Project, commit: &str) -> Res<Option<String>> {
    let entry = git::read(&p.root, &["ls-tree", commit, "--", BUILD_RULES])?;
    if !entry.starts_with("100") {
        return Ok(None);
    }
    git::read(&p.root, &["show", &format!("{commit}:{BUILD_RULES}")]).map(Some)
}

/// What the desk's file has that the wave does not get, and the other way round; None when both say the same.
fn differences(old: &str, new: &str) -> Option<String> {
    let lines = |text: &str| -> Vec<String> { text.trim().lines().map(Into::into).collect() };
    if lines(old) == lines(new) {
        return None;
    }
    let (old, new) = (notes::rules(old).rules, notes::rules(new).rules);
    let its = |all: &[Rule], number: usize| {
        let mut all = all.iter();
        all.find(|rule| rule.number == number)
            .map(|rule| rule.text.clone())
    };
    let only = |from: &[Rule], other: &[Rule]| -> Vec<usize> {
        let numbers = from.iter().map(|rule| rule.number);
        numbers.filter(|n| its(other, *n).is_none()).collect()
    };
    let both = old.iter().map(|rule| rule.number);
    let changed = both.filter(|n| its(&new, *n).is_some_and(|text| Some(text) != its(&old, *n)));
    let kinds = [
        ("new", only(&new, &old)),
        ("gone", only(&old, &new)),
        ("changed", changed.collect()),
    ];
    let named = kinds.into_iter().filter(|(_, rules)| !rules.is_empty());
    let named = named.map(|(kind, rules)| {
        let word = if rules.len() == 1 { "rule" } else { "rules" };
        let rules: Vec<String> = rules.iter().map(usize::to_string).collect();
        format!(
            "{kind}: {word} {}",
            out::known(rules.iter().map(String::as_str))
        )
    });
    let named: Vec<String> = named.collect();
    if named.is_empty() {
        return Some("other words or groups around the same rules".into());
    }
    Some(named.join("; "))
}
