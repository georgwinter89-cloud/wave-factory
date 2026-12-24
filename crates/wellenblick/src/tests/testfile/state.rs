//! Which state of a file counts, and what is never shown.

use super::super::CONFIG;
use super::*;
use wave_factory::config::FILE;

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
    let address = |name: &str| address(RUN, "store-kit", "links", name);
    let shown = |p: &Project| {
        let v = p.serve().json(&address("follows"));
        // Of the whole program the newest run counts as well.
        let whole = p.serve().json(&address(""));
        assert_eq!(whole["files"][0]["path"], v["files"][0]["path"]);
        assert_eq!(
            (&whole["exact"], &whole["commit"]),
            (&v["exact"], &v["commit"])
        );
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
        p.serve().get(&address("follows")).0,
        404,
        "that commit has no such crate"
    );
}

#[test]
fn for_a_commit_that_is_gone_the_main_branch_answers() {
    main_answers("main");
    main_answers("trunk");
}

/// `main` is the name that the project gives its main branch.
fn main_answers(main: &str) {
    let mut p = Project::new();
    if main != "main" {
        git(&p.m.d.root(), &["branch", "-m", "main", main]);
        let config = CONFIG.replace("[wave]", &format!("main = \"{main}\"\n[wave]"));
        p.m.d.write(&p.m.d.root().join(FILE), &config);
    }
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
