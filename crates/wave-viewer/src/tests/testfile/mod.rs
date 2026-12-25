//! The file a test stands in: found from what the records say, at the commit of the run, whatever is there now.

mod found;
mod state;

use super::changes::{Made, commit, worker};
use super::server::{Server, of_ctx};
use super::testlog::record;
use super::{RUN, git};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

/// One test program that ran.
struct Ran<'a> {
    krate: &'a str,
    target: &'a str,
    names: &'a [&'a str],
}

struct Project {
    m: Made,
    /// The worktree of the lane PA.
    pa: PathBuf,
    records: i64,
}

const PARSE: &str = "\
//! fn finds() in a comment is none.
pub mod lists {
    /* mod tests { /* fn finds() {} */ fn finds() {} } */
    pub fn finds() -> &'static str { \"fn finds() { }\" }
    #[cfg(test)]
    mod tests {
        const ODD: (char, char, &str) = ('{', '\\'', r#\"} \" fn finds() {\"#);

        /// Its own words.
        #[test]
        // Between.
        #[should_panic(expected = \"]\")]
        fn finds() {
            let deep = |x: [u8; 2]| { x };
            assert!(deep([1, 2]).is_empty());
        }
    }
}

#[cfg(test)]
mod tests;
";

const TESTS: &str = "\
use super::*;

macro_rules! each {
    ($($name:ident)*) => { $(#[test] fn $name() {})* };
}
each!(made_here);

#[tokio::test]
async fn finds() {
    async {}.await
}
";

impl Project {
    /// A workspace with the crate `store` in a folder of another name.
    fn new() -> Project {
        let m = Made::new();
        let pa = m.worktree("lane/PA-002-search", "main");
        let p = Project { m, pa, records: 0 };
        for (file, text) in [
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            (
                "crates/s/Cargo.toml",
                "[package]\nname = \"store-kit\"\n[[test]]\nname = \"far\"\npath = \"checks/far.rs\"\n",
            ),
            (
                "crates/s/src/lib.rs",
                "//! ```\n//! assert!(true);\n//! ```\nmod parse;\n#[path = \"odd/place.rs\"]\nmod moved;\n",
            ),
            (
                "crates/s/src/main.rs",
                "fn main() {}\n#[test]\nfn only_here() {}\n",
            ),
            ("crates/s/src/parse.rs", PARSE),
            ("crates/s/src/parse/tests.rs", TESTS),
            ("crates/s/src/odd/place.rs", "mod inner;\n"),
            ("crates/s/src/odd/inner.rs", "#[test]\nfn r#try() {}\n"),
            (
                "crates/s/tests/cli/main.rs",
                "mod write;\n#[test] fn starts() {}\n",
            ),
            (
                "crates/s/tests/cli/write.rs",
                "\n#[test]\nfn keeps_order() {\n}\n",
            ),
            ("crates/s/tests/links.rs", "#[test]\nfn follows() {}\n"),
            ("crates/s/checks/far.rs", "#[test]\nfn reaches() {}\n"),
            ("crates/other/Cargo.toml", "[package]\nname = \"other\"\n"),
            ("crates/other/tests/links.rs", "#[test]\nfn follows() {}\n"),
        ] {
            p.write(file, text);
        }
        p
    }

    fn write(&self, file: &str, text: &str) {
        self.m.write(&self.pa, file, text);
    }

    fn commit(&self, t: i64) -> String {
        commit(&self.pa, t, "Work", "build PA");
        git(&self.pa, &["rev-parse", "HEAD"])
    }

    /// Writes the record of a run.
    fn ran(&mut self, t: i64, commit: &str, dirty: bool, ran: &Ran) {
        self.records += 1;
        let tests: Vec<_> = ran.names.iter().map(|name| (*name, "ok", "")).collect();
        let mut r = record(t, "build PA", &tests);
        r["crate"] = json!(ran.krate);
        r["target"] = json!(ran.target);
        r["commit"] = json!(commit);
        r["dirty"] = json!(dirty);
        let folder = self.m.d.project().results().join("002-search/tests");
        let file = folder.join(format!("{}.json", self.records));
        self.m.d.write(&file, &r.to_string());
    }

    fn serve(&self) -> Server {
        of_ctx(
            &self.m.d,
            self.m.wave(&[worker(1, "build PA", 0, 900)], false),
        )
    }
}

fn address(run: &str, krate: &str, target: &str, name: &str) -> String {
    let safe = |s: &str| -> String { s.bytes().map(|b| format!("%{b:02X}")).collect() };
    format!(
        "/api/testfile?run={run}&crate={}&target={}&name={}",
        safe(krate),
        safe(target),
        safe(name)
    )
}

/// The places of a test as (path, line, end).
fn places(v: &Value) -> Vec<(String, Option<u64>, Option<u64>)> {
    let files = v["files"].as_array().unwrap().iter();
    files
        .map(|f| {
            let path = f["path"].as_str().unwrap().to_string();
            (path, f["line"].as_u64(), f["end"].as_u64())
        })
        .collect()
}

fn place(path: &str, line: u64, end: u64) -> (String, Option<u64>, Option<u64>) {
    (format!("crates/s/{path}"), Some(line), Some(end))
}

fn whole(path: &str) -> (String, Option<u64>, Option<u64>) {
    (format!("crates/s/{path}"), None, None)
}
