use super::*;

const LEAST: &str = "[project]\nname = \"parser\"\n";

fn error(more: &str) -> String {
    Config::parse(&format!("{LEAST}{more}")).expect_err("a refused config")
}

#[test]
fn one_key_is_enough_and_the_rest_has_defaults() {
    let c = Config::parse(LEAST).unwrap();
    assert_eq!(
        (c.project.main.as_str(), c.project.language.as_str()),
        ("main", "en")
    );
    assert_eq!(
        (c.wave.size, c.wave.worktrees.as_str()),
        (Size::Small, "../parser-wt")
    );
    assert!(c.wave.jobs >= 2);
    assert_eq!(c.gate.min_free_gb, 10);
    assert!(c.release.is_none() && c.parts().is_empty());
    let r = Config::parse(&format!("{LEAST}[release]\n"))
        .unwrap()
        .release
        .unwrap();
    assert_eq!(
        (r.version_file.as_str(), r.notes.as_str()),
        ("Cargo.toml", "CHANGELOG.md")
    );
}

#[test]
fn an_unknown_key_is_named() {
    for (more, key) in [
        ("[wave]\nsizes = \"small\"\n", "sizes"),
        ("[gate]\nc = []\n", "`c`"),
        ("[gates]\n", "gates"),
        ("[areas.core]\npaths = [\"src/\"]\nport = 1\n", "port"),
        ("[release]\npublish = true\n", "publish"),
    ] {
        assert!(error(more).contains(key), "{}", error(more));
    }
}

#[test]
fn the_gate_table_holds_the_number_and_both_parts() {
    let c = Config::parse(&format!(
        "{LEAST}[[gate.a]]\nname = \"tests\"\nrun = \"cargo test\"\n[gate]\nmin_free_gb = 3\n"
    ))
    .unwrap();
    assert_eq!((c.gate.min_free_gb, c.parts()), (3, vec![Part::A]));
}

#[test]
fn values_that_cannot_work_are_refused() {
    let step = "[[precheck]]\nname = \"x\"\nrun = \"true\"\n";
    for (more, word) in [
        ("[areas.core]\npaths = []\n", "no paths"),
        ("[areas.core]\npaths = [\"/etc\"]\n", "leaves the project"),
        ("[areas.core]\npaths = [\"../x\"]\n", "leaves the project"),
        ("[areas.core]\npaths = [\"./\"]\n", "whole project"),
        (
            "[areas.core]\npaths = [\"a\"]\nports = [20, 10]\n",
            "lowest port",
        ),
        (
            "[areas.a]\npaths = [\"a\"]\nports = [10, 20]\n[areas.b]\npaths = [\"b\"]\nports = [20, 30]\n",
            "overlap",
        ),
        ("[[lens]]\nkey = \"safety\"\ntext = \"x\"\n", "own lenses"),
        (
            "[[lens]]\nkey = \"Wire Format\"\ntext = \"x\"\n",
            "lower-case",
        ),
        ("[[lens]]\nkey = \"grammar\"\ntext = \" \"\n", "has no text"),
        ("[[device]]\nname = \"a/b\"\n", "[[device]] name"),
        (&step.repeat(2), "twice"),
        (
            &"[[lens]]\nkey = \"grammar\"\ntext = \"x\"\n".repeat(2),
            "[[lens]] key \"grammar\" is there twice",
        ),
        (
            &"[[device]]\nname = \"pi\"\n".repeat(2),
            "[[device]] name \"pi\" is there twice",
        ),
        (
            "[release]\nversion_file = \"../other/Cargo.toml\"\n",
            "[release] version_file: the path",
        ),
        (
            "[release]\nnotes = \"/etc/notes.md\"\n",
            "[release] notes: the path",
        ),
        ("[[gate.b]]\nname = \"x\"\nrun = \" \"\n", "run line"),
    ] {
        assert!(error(more).contains(word), "{more}: {}", error(more));
    }
    assert!(error("language = \"\"\n").contains("language is empty"));
    // git would take the second one for an option.
    for main in ["", "-f"] {
        let why = error(&format!("main = \"{main}\"\n"));
        assert!(why.contains("is no branch name"), "{why}");
    }
    for own in ["upkeep", "all", "wiring", "integration", "post"] {
        let why = error(&format!("[[lens]]\nkey = \"{own}\"\ntext = \"x\"\n"));
        assert!(why.contains("own lenses"), "{why}");
    }
    assert!(Config::parse("[project]\nname = \"..\"\n").is_err());
    assert!(Config::parse("[project]\nname = \"a/b\"\n").is_err());
}
