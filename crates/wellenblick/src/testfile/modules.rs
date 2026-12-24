//! From a program's first file through its modules to the function that a test's name ends with.

use super::crates::joined;
use super::rust::{Item, What, items};
use super::{Place, State};

/// The most modules in a test's name. A longer one is found nowhere.
const DEEP: usize = 64;

/// A file that is a module, and where the files of the modules in it lie.
struct Module {
    path: String,
    folder: String,
}

fn parent(path: &str) -> String {
    path.rsplit_once('/').map_or("", |(f, _)| f).to_string()
}

/// Every function in the program that begins in the file `root` and has this name: `parse::tests::finds`.
pub fn find(state: &State, root: &str, name: &str) -> Vec<Place> {
    let parts: Vec<&str> = name.split("::").collect();
    let mut found = Vec::new();
    if !name.ends_with("::") && !name.is_empty() && parts.len() <= DEEP + 1 {
        let first = Module {
            path: root.into(),
            folder: parent(root),
        };
        below(state, &first, &parts, &mut found);
    }
    found
}

/// `wanted` is what is left of the test's path in this module.
fn below(state: &State, at: &Module, wanted: &[&str], found: &mut Vec<Place>) {
    let Some((text, _)) = state.text(&at.path) else {
        return;
    };
    for Item { deep, what } in items(&text, wanted) {
        match what {
            What::Function { first, last } => found.push(Place {
                path: at.path.clone(),
                lines: Some((first, Some(last))),
            }),
            What::Module { path } => {
                let (inside, name) = (&wanted[..deep], wanted[deep]);
                if let Some(child) = files(state, at, inside, name, path.as_deref()) {
                    below(state, &child, &wanted[deep + 1..], found);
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
