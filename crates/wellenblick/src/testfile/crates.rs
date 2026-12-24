//! The crates of a state and the first file of each of their test programs, found as cargo finds them.

use super::State;
use toml::{Table, Value};

/// The most manifests that are looked at.
const MANIFESTS: usize = 300;

pub struct Crate {
    /// Its folder from the checkout on, empty for the checkout itself.
    pub folder: String,
    manifest: Table,
}

/// Those of this name. A program that cargo did not start has no crate, so it can be of any.
pub fn named(state: &State, name: &str) -> Vec<Crate> {
    let is_manifest = |p: &&str| *p == "Cargo.toml" || p.ends_with("/Cargo.toml");
    let all = state.files().filter(is_manifest).take(MANIFESTS);
    all.filter_map(|path| {
        let manifest: Table = state.text(path)?.0.parse().ok()?;
        let its = manifest.get("package")?.get("name")?.as_str()?;
        let folder = path.strip_suffix("Cargo.toml")?.trim_end_matches('/');
        (name.is_empty() || its == name).then(|| Crate {
            folder: folder.into(),
            manifest,
        })
    })
    .collect()
}

/// `folder/path` without `.` and `..`; None when it leads out of the checkout.
pub fn joined(folder: &str, path: &str) -> Option<String> {
    if path.starts_with('/') {
        return None;
    }
    let mut parts = Vec::new();
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// Cargo and the compiler write a program's name in different ways.
fn plain(name: &str) -> String {
    name.replace('-', "_")
}

/// The kinds of programs that can hold tests: the manifest's word, and the folder in which cargo looks by itself.
const KINDS: [(&str, &str); 4] = [
    ("bin", "src/bin"),
    ("test", "tests"),
    ("example", "examples"),
    ("bench", "benches"),
];

impl Crate {
    fn name(&self) -> &str {
        let package = self.manifest.get("package");
        let name = package.and_then(|p| p.get("name")).and_then(Value::as_str);
        name.unwrap_or("")
    }

    /// The first file of every program with this name. The library and a program can have the same one, and nothing in a
    /// record tells them apart.
    pub fn roots(&self, state: &State, target: &str) -> Vec<String> {
        let target = plain(target);
        let is_it = |name: &str| plain(name) == target;
        let word = |t: &Value, key: &str| t.get(key).and_then(Value::as_str).map(String::from);
        let mut found: Vec<String> = Vec::new();
        let mut add = |paths: &[String]| {
            let in_crate = |p: &String| joined(&self.folder, p).filter(|p| state.has(p));
            // Of several places cargo takes the first one that is there.
            let path = paths.iter().find_map(in_crate);
            found.extend(path.filter(|p| !found.contains(p)));
        };
        let lib = self.manifest.get("lib");
        let lib_name = lib.and_then(|l| word(l, "name"));
        if is_it(lib_name.as_deref().unwrap_or(self.name())) {
            let path = lib.and_then(|l| word(l, "path"));
            add(&[path.unwrap_or_else(|| "src/lib.rs".into())]);
        }
        for (kind, folder) in KINDS {
            let usual = |name: &str| {
                let own = [
                    format!("{folder}/{name}.rs"),
                    format!("{folder}/{name}/main.rs"),
                ];
                let main = (kind == "bin" && name == self.name()).then(|| "src/main.rs".into());
                main.into_iter().chain(own).collect::<Vec<String>>()
            };
            let listed = self.manifest.get(kind).and_then(Value::as_array);
            let listed = listed.map_or(&[][..], Vec::as_slice);
            for entry in listed {
                if let Some(name) = word(entry, "name").filter(|name| is_it(name)) {
                    add(&word(entry, "path").map_or_else(|| usual(&name), |path| vec![path]));
                }
            }
            let names_path = |path: &String| {
                let its = listed.iter().filter_map(|e| word(e, "path"));
                its.filter_map(|p| joined("", &p)).any(|p| p == *path)
            };
            // Those that the manifest does not list. A file that it gives another name is no program of its own.
            for name in self.found_in(state, folder).filter(|name| is_it(name)) {
                let own: Vec<String> = usual(&name);
                let own: Vec<String> = own.into_iter().filter(|p| !names_path(p)).collect();
                add(&own);
            }
            if kind == "bin" && is_it(self.name()) && !names_path(&"src/main.rs".into()) {
                add(&["src/main.rs".into()]);
            }
        }
        found
    }

    /// The names of the programs that lie in this folder of the crate.
    fn found_in(&self, state: &State, folder: &str) -> impl Iterator<Item = String> {
        let start = joined(&self.folder, folder).map(|f| f + "/");
        let start = start.unwrap_or_default();
        let inside: Vec<String> = state
            .files()
            .filter_map(|path| {
                let rest = path.strip_prefix(&start)?;
                let name = rest.strip_suffix("/main.rs").or(rest.strip_suffix(".rs"))?;
                (!name.contains('/')).then(|| name.to_string())
            })
            .collect();
        inside.into_iter()
    }
}
