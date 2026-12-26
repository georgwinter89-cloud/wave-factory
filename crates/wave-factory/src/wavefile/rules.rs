//! What the agents of a wave go by is what its base commit has, for every agent and until its end: the build rules, and what the
//! checker for upkeep looks for. What lies in the checkout can be another file by then, and the owner's clicks lie there
//! uncommitted.

use crate::fail::Res;
use crate::files;
use crate::git;
use crate::notes::{self, Rule};
use crate::out;
use crate::project::Project;
use crate::shapes;

/// What the base has. No agent is told of a file that is not there.
pub struct Frozen {
    pub has_build_rules: bool,
    pub has_upkeep: bool,
    /// What the desk has to know about them.
    pub notes: Vec<String>,
}

/// A file of numbered entries that is frozen with the wave.
struct File {
    path: &'static str,
    /// What one of its entries is called.
    entry: &'static str,
    /// What becomes of a wave whose base does not have it.
    without: &'static str,
}

const BUILD_RULES: File = File {
    path: shapes::BUILD_RULES,
    entry: "rule",
    without: "the agents are told of no build rules",
};

const UPKEEP: File = File {
    path: "factory/UPKEEP.md",
    entry: "point",
    without: "the checkers for upkeep are told of no points to look for",
};

pub fn at(p: &Project, base: &str) -> Res<Frozen> {
    let (has_build_rules, of_rules) = BUILD_RULES.at(p, base)?;
    let (has_upkeep, of_upkeep) = UPKEEP.at(p, base)?;
    Ok(Frozen {
        has_build_rules,
        has_upkeep,
        notes: of_rules.into_iter().chain(of_upkeep).collect(),
    })
}

impl File {
    /// Whether the base has it, and the note for the desk.
    fn at(&self, p: &Project, base: &str) -> Res<(bool, Option<String>)> {
        let old = self.committed(p, base)?;
        let new = files::text(&p.root.join(self.path))?;
        let (path, without, short) = (self.path, self.without, &base[..12]);
        let hint = "What lies here holds for this wave only when `base` is a commit that has it";
        let note = match (&old, &new) {
            (None, None) => Some(format!("the project has no {path}: {without}")),
            (None, Some(_)) => Some(format!(
                "{path} is not in the base {short}, so {without}. {hint}"
            )),
            (Some(old), new) => {
                let what = self.differences(old, new.as_deref().unwrap_or_default());
                what.map(|what| {
                    format!(
                        "{path} here is not the one of the base {short}, which holds for the whole wave: {what}. {hint}"
                    )
                })
            }
        };
        Ok((old.is_some(), note))
    }

    /// The file's text in that commit. A link counts as no file: git would print the name it leads to.
    fn committed(&self, p: &Project, commit: &str) -> Res<Option<String>> {
        let entry = git::read(&p.root, &["ls-tree", commit, "--", self.path])?;
        if !entry.starts_with("100") {
            return Ok(None);
        }
        git::read(&p.root, &["show", &format!("{commit}:{}", self.path)]).map(Some)
    }

    /// What the desk's file has that the wave does not get, and the other way round; None when both say the same.
    fn differences(&self, old: &str, new: &str) -> Option<String> {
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
        let changed =
            both.filter(|n| its(&new, *n).is_some_and(|text| Some(text) != its(&old, *n)));
        let kinds = [
            ("new", only(&new, &old)),
            ("gone", only(&old, &new)),
            ("changed", changed.collect()),
        ];
        let named = kinds.into_iter().filter(|(_, rules)| !rules.is_empty());
        let named = named.map(|(kind, rules)| {
            let many = if rules.len() == 1 { "" } else { "s" };
            let rules: Vec<String> = rules.iter().map(usize::to_string).collect();
            format!(
                "{kind}: {}{many} {}",
                self.entry,
                out::known(rules.iter().map(String::as_str))
            )
        });
        let named: Vec<String> = named.collect();
        if named.is_empty() {
            return Some(format!(
                "other words or groups around the same {}s",
                self.entry
            ));
        }
        Some(named.join("; "))
    }
}
