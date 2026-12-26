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
    assert!(automatic_jobs() >= 2);
    assert_eq!(c.wave.jobs, automatic_jobs());
    let zero = Config::parse(&format!("{LEAST}[wave]\njobs = 0\n")).unwrap();
    assert_eq!(zero.wave.jobs, automatic_jobs());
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
    assert!(r.more_version_files.is_empty() && r.version_texts.is_empty());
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
        ("[[program]]\nname = \"a b\"\n", "[[program]] name"),
        ("[[program]]\nnote = \"x\"\n", "name"),
        (
            "[[program]]\nname = \"a\"\ncommand = \"\"\n",
            "is no program",
        ),
        (
            "[[program]]\nname = \"a\"\ncommand = \"/opt/..\"\n",
            "is no program",
        ),
        (
            "[[program]]\nname = \"a\"\ncommand = \"blender -b\"\n",
            "without arguments",
        ),
        (
            "[[program]]\nname = \"a\"\ncommand = \"x\"\n[[program]]\nname = \"a\"\ncommand = \"y\"\n",
            "[[program]] name \"a\" is there twice",
        ),
        (
            "[[program]]\nname = \"a\"\ncommand = \"x\"\n[[program]]\nname = \"b\"\ncommand = \"/opt/x\"\n",
            "\"a\" and \"b\" have the same command",
        ),
        (
            "[[program]]\nname = \"Blender\"\n[[program]]\nname = \"b\"\ncommand = \"blender\"\n",
            "the same command",
        ),
        (
            "[[program]]\nname = \"b\"\ncommand = \"blender\"\n[[program]]\nname = \"Blender\"\n",
            "the same command",
        ),
        (
            "[release]\nversion_file = \"../other/Cargo.toml\"\n",
            "[release] version_file: the path",
        ),
        (
            "[release]\nnotes = \"/etc/notes.md\"\n",
            "[release] notes: the path",
        ),
        (
            "[release]\nmore_version_files = [\"a.json\", \"../b.json\"]\n",
            "[release] more_version_files: the path \"../b.json\" leaves",
        ),
        (
            "[release]\nversion_file = \"VERSION\"\n",
            "[release] version_file: \"VERSION\" is neither a .toml nor a .json file",
        ),
        (
            "[release]\nmore_version_files = [\"VERSION\"]\n",
            "[release] more_version_files: \"VERSION\" is neither a .toml nor a .json file",
        ),
        (
            "[release]\nmore_version_files = [\"a/b.json\", \"./a//b.json\"]\n",
            "more_version_files: \"a/b.json\" is there twice",
        ),
        (
            "[release]\nmore_version_files = [\"./Cargo.toml\"]\n",
            "more_version_files: \"Cargo.toml\" is there twice",
        ),
        (
            "[release]\nversion_texts = [\"../README.md\"]\n",
            "[release] version_texts: the path \"../README.md\" leaves",
        ),
        (
            "[release]\nversion_texts = [\"README.md\", \"docs/a.txt\", \"./README.md\"]\n",
            "version_texts: \"README.md\" is there twice",
        ),
        (
            "[release]\nversion_texts = [\"Cargo.toml\"]\n",
            "version_texts: \"Cargo.toml\" is there twice",
        ),
        (
            "[release]\nmore_version_files = [\"a.json\"]\nversion_texts = [\"a.json\"]\n",
            "version_texts: \"a.json\" is there twice",
        ),
        (
            "[release]\nversion_texts = [\"./CHANGELOG.md\"]\n",
            "version_texts: \"CHANGELOG.md\" is the file of `notes`",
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

#[test]
fn a_program_is_known_by_the_last_part_of_what_is_called() {
    let c = Config::parse(&format!(
        "{LEAST}[[program]]\nname = \"Blender\"\nnote = \"renders\"\n[[program]]\nname = \"cad\"\n\
         command = \"/opt/cad/FreeCADCmd\"\n"
    ))
    .unwrap();
    let [blender, cad] = &c.program[..] else {
        panic!("two programs")
    };
    for word in ["blender", "Blender", "/usr/bin/blender", "./BLENDER"] {
        assert!(blender.is_called(word), "{word}");
    }
    for word in ["", "/", "..", "blender-4", "xblender", "/opt/blender/run"] {
        assert!(!blender.is_called(word), "{word}");
    }
    assert!(cad.is_called("FreeCADCmd") && cad.is_called("/usr/bin/FreeCADCmd"));
    // Whoever writes the command writes it as it is.
    assert!(!cad.is_called("freecadcmd") && !cad.is_called("cad"));
}
