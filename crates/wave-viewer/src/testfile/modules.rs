//! From a program's first file through its modules to the function that a test's name ends with.

use super::crates::joined;
use super::rust::{Item, What, items};
use super::{PLACES, Place, State};
use std::collections::BTreeSet;

/// The most modules in a test's name. A longer one is found nowhere.
const DEEP: usize = 64;

/// A file that is a module, and where the files of the modules in it lie.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Module {
    path: String,
    folder: String,
}

fn parent(path: &str) -> String {
    path.rsplit_once('/').map_or("", |(f, _)| f).to_string()
}

/// The functions in the program that begins in the file `root` and have this name: `parse::tests::finds`. There can be
/// several, of which only some are compiled; more than `PLACES` are never looked for.
pub fn find(state: &State, root: &str, name: &str) -> Vec<Place> {
    let parts: Vec<&str> = name.split("::").collect();
    let mut search = Search {
        state,
        found: Vec::new(),
        seen: BTreeSet::new(),
    };
    if !name.ends_with("::") && !name.is_empty() && parts.len() <= DEEP + 1 {
        let first = Module {
            path: root.into(),
            folder: parent(root),
        };
        search.below(first, &parts);
    }
    search.found
}

struct Search<'a> {
    state: &'a State<'a>,
    found: Vec<Place>,
    /// Which files were read already, each with how much of the name was left: a file can name one module any number of times.
    seen: BTreeSet<(Module, usize)>,
}

impl Search<'_> {
    /// `wanted` is what is left of the test's path in this module.
    fn below(&mut self, at: Module, wanted: &[&str]) {
        if self.found.len() >= PLACES || !self.seen.insert((at.clone(), wanted.len())) {
            return;
        }
        let Some((text, _)) = self.state.text(&at.path) else {
            return;
        };
        for Item { deep, what } in items(&text, wanted) {
            if self.found.len() >= PLACES {
                return;
            }
            match what {
                What::Function { first, last } => self.found.push(Place {
                    path: at.path.clone(),
                    lines: Some((first, Some(last))),
                }),
                What::Module { path } => {
                    let (inside, name) = (&wanted[..deep], wanted[deep]);
                    if let Some(child) = files(self.state, &at, inside, name, path.as_deref()) {
                        self.below(child, &wanted[deep + 1..]);
                    }
                }
            }
        }
    }
}

/// The file of `mod name;` that stands in the modules `inside` of a file.
fn files(
    state: &State,
    at: &Module,
    inside: &[&str],
    name: &str,
    path: Option<&str>,
) -> Option<Module> {
    let folder = joined(&at.folder, &inside.join("/"))?;
    if let Some(path) = path {
        // Beside the file itself, or below the folder of the modules around it.
        let from = if inside.is_empty() {
            parent(&at.path)
        } else {
            folder
        };
        let path = joined(&from, path).filter(|p| state.has(p))?;
        return Some(Module {
            folder: parent(&path),
            path,
        });
    }
    let own = joined(&folder, name)?;
    let there = [format!("{own}.rs"), format!("{own}/mod.rs")];
    let path = there.into_iter().find(|p| state.has(p))?;
    Some(Module { path, folder: own })
}
