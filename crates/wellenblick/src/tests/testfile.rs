//! The file a test stands in: found from what the records say, at the commit of the run, whatever is there now.

use super::changes::{Made, commit, worker};
use super::server::{Server, of_ctx, of_demo};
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

#[test]
fn every_kind_of_test_is_found_in_its_file() {
    let mut p = Project::new();
    let hash = p.commit(100);
    let table = [
        // The same name in two modules, one in the file and one in a file of its own.
        (
            "store_kit",
            "parse::lists::tests::finds",
            vec![place("src/parse.rs", 10, 16)],
        ),
        (
            "store_kit",
            "parse::tests::finds",
            vec![place("src/parse/tests.rs", 8, 11)],
        ),
        // The library and the program have one name, and only one of them has the test.
        ("store_kit", "only_here", vec![place("src/main.rs", 2, 3)]),
        (
            "store_kit",
            "moved::inner::try",
            vec![place("src/odd/inner.rs", 1, 2)],
        ),
        // A macro made it: the program's own file, of which there are two here.
        (
            "store_kit",
            "parse::tests::made_here",
            vec![whole("src/lib.rs"), whole("src/main.rs")],
        ),
        (
            "cli",
            "write::keeps_order",
            vec![place("tests/cli/write.rs", 2, 4)],
        ),
        ("cli", "starts", vec![place("tests/cli/main.rs", 2, 2)]),
        ("cli", "case::made", vec![whole("tests/cli/main.rs")]),
        ("links", "follows", vec![place("tests/links.rs", 1, 2)]),
        ("far", "reaches", vec![place("checks/far.rs", 1, 2)]),
        (
            "documentation",
            "crates/s/src/lib.rs - (line 1)",
            vec![place("src/lib.rs", 1, 3)],
        ),
        (
            "documentation",
            "src/lib.rs - deep::S (line 1)",
            vec![place("src/lib.rs", 1, 3)],
        ),
        // The text of a file that this one brings in: the line is not one of this file.
        (
            "documentation",
            "crates/s/src/lib.rs - (line 4)",
            vec![whole("src/lib.rs")],
        ),
        ("cli", "", vec![whole("tests/cli/main.rs")]),
    ];
    for (i, (target, name, _)) in table.iter().enumerate() {
        let (krate, names) = ("store-kit", &[*name][..]);
        let names = if name.is_empty() { &[] } else { names };
        p.ran(
            200 + i as i64,
            &hash,
            false,
            &Ran {
                krate,
                target,
                names,
            },
        );
    }
    let s = p.serve();
    for (target, name, want) in table {
        let v = s.json(&address(RUN, "store-kit", target, name));
        assert_eq!(places(&v), want, "{target} {name}");
        assert_eq!(
            (&v["exact"], &v["commit"]),
            (&json!(true), &json!(hash[..7]))
        );
        assert_eq!(v["files"][0]["cut"], false);
    }
    let v = s.json(&address(RUN, "store-kit", "cli", "write::keeps_order"));
    assert_eq!(v["files"][0]["text"], "\n#[test]\nfn keeps_order() {\n}\n");
}

#[test]
fn a_program_without_a_crate_can_be_of_several() {
    let mut p = Project::new();
    let hash = p.commit(100);
    let names = &["follows"];
    p.ran(
        200,
        &hash,
        false,
        &Ran {
            krate: "",
            target: "links",
            names,
        },
    );
    let v = p.serve().json(&address(RUN, "", "links", "follows"));
    let paths: Vec<String> = places(&v).into_iter().map(|(p, ..)| p).collect();
    assert_eq!(
        paths,
        ["crates/other/tests/links.rs", "crates/s/tests/links.rs"]
    );
}

/// The newest run counts, and the file is the one of its commit: the folder of the crate has another name since then.
#[test]
fn the_state_is_that_of_the_newest_run() {
    let mut p = Project::new();
    let ran = Ran {
        krate: "store-kit",
        target: "links",
        names: &["follows"],
    };
    let old = p.commit(100);
    fs::rename(p.pa.join("crates/s"), p.pa.join("crates/store")).unwrap();
    p.write(
        "crates/store/tests/links.rs",
        "// Moved.\n#[test]\nfn follows() {}\n",
    );
    let new = p.commit(300);
    fs::remove_dir_all(p.pa.join("crates/store")).unwrap();
    let gone = p.commit(500);
    let address = address(RUN, "store-kit", "links", "follows");
    let shown = |p: &Project| {
        let v = p.serve().json(&address);
        (
            places(&v).remove(0),
            v["exact"].clone(),
            v["commit"].clone(),
        )
    };
    p.ran(400, &new, false, &ran);
    // Written later, but the run is the older one.
    p.ran(200, &old, false, &ran);
    let place = ("crates/store/tests/links.rs".to_string(), Some(2), Some(3));
    assert_eq!(shown(&p), (place.clone(), json!(true), json!(new[..7])));
    p.ran(410, &new, true, &ran);
    assert_eq!(
        shown(&p),
        (place, json!(false), json!(new[..7])),
        "more was changed"
    );
    p.ran(600, &gone, false, &ran);
    assert_eq!(
        p.serve().get(&address).0,
        404,
        "that commit has no such crate"
    );
}

#[test]
fn for_a_commit_that_is_gone_the_main_branch_answers() {
    let mut p = Project::new();
    let hash = p.commit(100);
    git(
        &p.m.d.root(),
        &["merge", "-q", "--ff-only", "lane/PA-002-search"],
    );
    // A branch whose name looks like a hash is no commit of a record.
    git(&p.m.d.root(), &["branch", "abcdefabcdef", "HEAD~1"]);
    let gone = "1234567890".repeat(4);
    for (i, commit) in [&*gone, "", "HEAD~1", "main~1", "--all", "abcdefabcdef"]
        .iter()
        .enumerate()
    {
        let ran = Ran {
            krate: "store-kit",
            target: "links",
            names: &["follows"],
        };
        p.ran(200 + i as i64, commit, false, &ran);
        let v = p
            .serve()
            .json(&address(RUN, "store-kit", "links", "follows"));
        assert_eq!(places(&v), [place("tests/links.rs", 1, 2)], "{commit}");
        assert_eq!(
            (&v["exact"], &v["commit"]),
            (&json!(false), &json!(hash[..7])),
            "{commit}"
        );
    }
}

#[test]
fn no_name_breaks_out() {
    let mut p = Project::new();
    p.m.write(&p.m.d.base(), "outside.rs", "fn follows() {}");
    p.write("Cargo.toml", "[workspace]\n");
    p.write(
        "crates/evil/Cargo.toml",
        "[package]\nname = \"evil\"\n[lib]\npath = \"../../../../outside.rs\"\n[[test]]\nname = \"out\"\npath = \"/etc/passwd\"\n",
    );
    p.write(
        "crates/evil/tests/loop.rs",
        "#[path = \"loop.rs\"]\nmod a;\n#[path = \"../../../../../outside.rs\"]\nmod b;\n",
    );
    let hash = p.commit(100);
    let long = "a::".repeat(5000);
    let odd = [
        ("store-kit", "../../../outside", "follows"),
        ("store-kit", "/etc/passwd", "x"),
        ("../s", "links", "follows"),
        ("--output=x", "links", "follows"),
        ("evil", "out", "x"),
        ("evil", "evil", "follows"),
        (
            "store-kit",
            "documentation",
            "../../../outside.rs - x (line 1)",
        ),
        ("store-kit", "documentation", "/etc/passwd - x (line 1)"),
        ("store-kit", "documentation", "none"),
    ];
    // These name a program that is there, and nothing in it.
    let within = [
        ("evil", "loop", "b::follows"),
        ("evil", "loop", &long),
        ("evil", "loop", "::::"),
        ("evil", "loop", "../../outside.rs"),
        ("evil", "loop", "a::a::a::a::a::b::x"),
    ];
    for (i, (krate, target, name)) in odd.iter().chain(&within).enumerate() {
        let names = &[*name][..];
        p.ran(
            200 + i as i64,
            &hash,
            false,
            &Ran {
                krate,
                target,
                names,
            },
        );
    }
    let s = p.serve();
    for (krate, target, name) in odd {
        assert_eq!(
            s.get(&address(RUN, krate, target, name)).0,
            404,
            "{krate} {target} {name}"
        );
    }
    for (krate, target, name) in within {
        // A long name is known to the page as it is shown, cut.
        let name: String = if name.len() > 300 {
            name[..299].to_string() + "…"
        } else {
            name.into()
        };
        let v = s.json(&address(RUN, krate, target, &name));
        let own = ("crates/evil/tests/loop.rs".to_string(), None, None);
        assert_eq!(places(&v), [own], "{name}");
    }
    // What no record names is not looked for at all.
    for (krate, target, name) in [
        ("store-kit", "links", "follows"),
        ("store-kit", "cli", ""),
        ("..", "..", ".."),
        ("", "", ""),
    ] {
        assert_eq!(
            s.get(&address(RUN, krate, target, name)).0,
            404,
            "{krate} {target} {name}"
        );
    }
    assert_eq!(s.get("/api/testfile").0, 400);
    assert_eq!(s.get(&address("wf_99", "evil", "loop", "::::")).0, 404);
}

#[test]
fn a_test_file_is_redacted_and_cut() {
    let mut p = Project::new();
    let filler = "// Nothing much.\n".repeat(70_000);
    p.write(
        "crates/s/tests/long.rs",
        &format!("fn a() {{}}\n{filler}#[test]\nfn late() {{}}\n"),
    );
    p.write(
        "crates/s/tests/plain.rs",
        "// For internal-4711.\n#[test]\nfn named() {}\n",
    );
    p.write("crates/s/tests/secrets.rs", "#[test]\nfn named() {}\n");
    let hash = p.commit(100);
    for (i, (target, name)) in [("long", "late"), ("plain", "named"), ("secrets", "named")]
        .iter()
        .enumerate()
    {
        let (krate, names) = ("store-kit", &[*name][..]);
        p.ran(
            200 + i as i64,
            &hash,
            false,
            &Ran {
                krate,
                target,
                names,
            },
        );
    }
    let s = p.serve();
    let v = s.json(&address(RUN, "store-kit", "long", "late"));
    assert_eq!(
        places(&v),
        [whole("tests/long.rs")],
        "it stands behind the cut"
    );
    assert_eq!(v["files"][0]["cut"], true);
    let v = s.json(&address(RUN, "store-kit", "plain", "named"));
    assert_eq!(places(&v), [place("tests/plain.rs", 2, 3)]);
    assert_eq!(
        v["files"][0]["text"],
        "// For •••.\n#[test]\nfn named() {}\n"
    );
    // As everywhere, nothing is told of a file whose name says that it holds secrets.
    assert_eq!(s.get(&address(RUN, "store-kit", "secrets", "named")).0, 404);
}

#[test]
fn every_test_of_the_demo_has_a_file() {
    let s = of_demo();
    let run = s.json("/api/runs")[0]["id"].as_str().unwrap().to_string();
    let tests = s.json(&format!("/api/tests?run={run}"));
    let word = |t: &Value, key: &str| t[key].as_str().unwrap().to_string();
    for t in tests["tests"].as_array().unwrap() {
        let name = word(t, "name");
        let v = s.json(&address(&run, &word(t, "crate"), &word(t, "target"), &name));
        assert_eq!(v["exact"], true, "{v}");
        let f = &v["files"][0];
        let line = f["line"].as_u64().unwrap() as usize;
        let text: Vec<&str> = f["text"].as_str().unwrap().lines().collect();
        assert_eq!(
            (text[line - 1], text[line]),
            ("#[test]", &*format!("fn {name}() {{"))
        );
    }
}
