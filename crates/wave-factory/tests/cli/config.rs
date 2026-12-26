use crate::harness::{PLAIN, World, finish, spawn, write};
use serde_json::{Value, json};
use std::path::Path;

#[test]
fn an_unknown_key_is_an_error_with_its_name() {
    let w = World::new("[wave]\nsise = \"small\"\n");
    w.run(&["config", "--json"])
        .expect(2, &["wave-factory.toml", "sise"]);
}

#[test]
fn worktrees_inside_the_project_are_refused() {
    for inside in ["wt", "../parser/wt", "."] {
        let w = World::new(&format!("[wave]\nworktrees = \"{inside}\"\n"));
        w.run(&["config", "--json"])
            .expect(2, &["lies inside the project", "../parser-wt"]);
    }
    // There the permissions for the lanes' folder would hold for the main checkout too.
    let w = World::new("[wave]\nworktrees = \"..\"\n");
    w.run(&["config", "--json"])
        .expect(2, &["holds the project itself", "../parser-wt"]);
    let w = World::new("[wave]\nworktrees = \"../parser2\"\n");
    w.run(&["config", "--json"]).expect(0, &[]);
}

#[test]
fn the_config_is_printed_with_defaults_and_absolute_paths() {
    let w = World::new(&format!(
        "{PLAIN}[[program]]\nname = \"blender\"\n[release]\nartifacts = [\"dist/*.gz\"]\n\
         more_version_files = [\"plugin/plugin.json\"]\nversion_texts = [\"./README.md\"]\n"
    ));
    let ran = w.run(&["config", "--json"]).expect(0, &[]);
    let c: Value = serde_json::from_str(&ran.out).unwrap();
    let below = |path: &str| w.root.join(path).display().to_string();
    assert_eq!(c["root"], w.root.display().to_string());
    assert_eq!(c["project"]["main"], "main");
    assert_eq!(c["wave"]["size"], "small");
    assert_eq!(
        c["wave"]["worktrees"],
        w.root
            .parent()
            .unwrap()
            .join("parser-wt")
            .display()
            .to_string()
    );
    assert_eq!(c["areas"]["core"]["paths"][0], below("src/"));
    assert_eq!(
        c["program"],
        json!([{ "name": "blender", "note": "", "command": null }])
    );
    assert_eq!(c["release"]["version_file"], below("Cargo.toml"));
    let more = &c["release"]["more_version_files"];
    assert_eq!(more, &json!([below("plugin/plugin.json")]));
    let texts = &c["release"]["version_texts"];
    assert_eq!(texts, &json!([below("README.md")]));
    assert_eq!(c["release"]["artifacts"][0], below("dist/*.gz"));
}

#[test]
fn every_worktree_and_folder_has_the_same_state() {
    let w = World::new(PLAIN);
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(0, &[]);
    let state = |folder: &Path| {
        let c: Value =
            serde_json::from_str(&w.run_in(folder, &["config", "--json"]).expect(0, &[]).out)
                .unwrap();
        (c["state"].clone(), c["root"].clone())
    };
    let main = state(&w.root);
    assert_eq!(state(&w.worktree("001-parser", "PA")), main);
    assert_eq!(state(&w.root.join("src")), main);
    let folder = main
        .0
        .as_str()
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()
        .to_string();
    let hash = folder.strip_prefix("parser-").unwrap();
    assert!(
        hash.len() == 8 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "{folder}"
    );
}

/// The name of the state folder as SPEC.md 3.2 has it: the viewer finds the records by it.
fn state_name(w: &World) -> String {
    let hash = w
        .root
        .to_str()
        .unwrap()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, b| {
            (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        });
    format!("parser-{}", &format!("{hash:016x}")[..8])
}

#[test]
fn the_state_folder_is_where_the_specification_says() {
    let w = World::new(PLAIN);
    let state = |set: Option<&str>| -> String {
        let mut command = w.program(&w.root, &["config", "--json"]);
        command.env("HOME", w.dir.path());
        match set {
            Some(value) => command.env("XDG_STATE_HOME", value),
            None => command.env_remove("XDG_STATE_HOME"),
        };
        let ran = finish(spawn(&mut command)).expect(0, &[]);
        let c: Value = serde_json::from_str(&ran.out).unwrap();
        c["state"].as_str().unwrap().into()
    };
    let below = |folder: &str| {
        let base = w.dir.path().join(folder).join("wave-factory");
        base.join(state_name(&w)).display().to_string()
    };
    let elsewhere = w.dir.path().join("elsewhere");
    assert_eq!(state(elsewhere.to_str()), below("elsewhere"));
    let at_home = below(".local/state");
    assert_eq!(state(None), at_home);
    assert_eq!(state(Some("")), at_home);
    let mut command = w.program(&w.root, &["config", "--json"]);
    command.env("XDG_STATE_HOME", "state");
    finish(spawn(&mut command)).expect(2, &["XDG_STATE_HOME", "absolute"]);
}

#[test]
fn a_lane_that_renames_the_project_keeps_the_state() {
    let w = World::new(PLAIN);
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(0, &[]);
    let file = w.worktree("001-parser", "PA").join("wave-factory.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    write(
        &file,
        &text.replace("name = \"parser\"", "name = \"lexer\""),
    );
    let ran = w
        .run_in(file.parent().unwrap(), &["config", "--json"])
        .expect(0, &["\"name\": \"lexer\""]);
    let c: Value = serde_json::from_str(&ran.out).unwrap();
    assert_eq!(c["state"], w.state().display().to_string());
}

#[test]
fn a_config_that_is_not_at_the_root_is_refused() {
    let w = World::new(PLAIN);
    let text = std::fs::read_to_string(w.root.join("wave-factory.toml")).unwrap();
    w.write("tools/wave-factory.toml", &text);
    w.run_in(&w.root.join("tools"), &["config", "--json"])
        .expect(2, &["move it there"]);
}

#[test]
fn a_repository_inside_the_project_is_not_taken_for_it() {
    let w = World::new(PLAIN);
    let inner = w.root.join("vendor/lexer");
    write(&inner.join("src/lib.rs"), "");
    w.git(&inner, &["init", "--quiet"]);
    for folder in [&inner, &inner.join("src")] {
        for args in [&["config", "--json"][..], &["doctor"]] {
            let ran = w.run_in(folder, args);
            ran.expect(
                2,
                &["vendor/lexer has no wave-factory.toml", "wave-factory init"],
            );
        }
    }
    w.run_in(&inner, &["worktree", "add", "PA", "001-parser", "main"])
        .expect(2, &["is another project's"]);
    assert!(!w.worktree("001-parser", "PA").exists());
    w.run_in(&w.root.join("src"), &["config", "--json"])
        .expect(0, &[]);
}

/// git sets these for a hook, and in a linked worktree they name another folder than the current one.
#[test]
fn git_s_own_variables_do_not_lead_to_another_repository() {
    let (w, other) = (World::new(PLAIN), World::new(PLAIN));
    // Read with this index, the clean project would seem to have lost a file.
    other.write("src/other.rs", "");
    other.commit("Another file");
    let mut command = w.program(&w.root, &["config", "--json"]);
    command
        .env("GIT_DIR", other.root.join(".git"))
        .env("GIT_INDEX_FILE", other.root.join(".git/index"));
    let ran = finish(spawn(&mut command)).expect(0, &[]);
    let c: Value = serde_json::from_str(&ran.out).unwrap();
    assert_eq!(c["root"], w.root.display().to_string());

    let mut command = w.program(&w.root, &["gate", "a", "--wave", "001-parser"]);
    command
        .env("GIT_DIR", other.root.join(".git"))
        .env("GIT_INDEX_FILE", other.root.join(".git/index"));
    finish(spawn(&mut command)).expect(0, &["GREEN"]);
}

#[test]
fn a_bare_repository_is_no_main_checkout() {
    let w = World::new(PLAIN);
    let (bare, lane) = (w.dir.path().join("parser.git"), w.dir.path().join("lane"));
    let (from, to) = (w.root.to_str().unwrap(), bare.to_str().unwrap());
    w.git(&w.root, &["clone", "--quiet", "--bare", from, to]);
    let add = ["worktree", "add", "--quiet", "--detach"];
    w.git(&bare, &[&add[..], &[lane.to_str().unwrap()]].concat());
    w.run_in(&lane, &["config", "--json"])
        .expect(2, &["a bare repository or a submodule cannot be"]);
}

#[test]
fn outside_a_project_the_way_in_is_named() {
    let w = World::empty();
    w.run(&["config", "--json"])
        .expect(2, &["wave-factory init"]);
}

#[test]
fn doctor_has_one_line_for_each_thing() {
    let w = World::new(&format!("{PLAIN}[release]\n"));
    w.fake("gh", "exit 0");
    let ran = w.run(&["doctor"]).expect(
        0,
        &["git: git version", "cargo: ", "cargo clippy: ", "rustfmt: "],
    );
    for line in ran.out.lines() {
        assert!(
            ["ok ", "note "].iter().any(|word| line.starts_with(word)),
            "{line}"
        );
    }
    w.fake("gh", "exit 1");
    w.run(&["doctor"]).expect(1, &["missing gh"]);
}

#[test]
fn doctor_names_an_entry_of_another_form_and_stays_green() {
    let w = World::new(PLAIN);
    w.run(&["doctor"]).expect(0, &["ok      texts: "]);
    w.write(
        "factory/DECISIONS.md",
        "# Decisions\n\n## Storage\n- One file.\n",
    );
    w.write("factory/KNOWN-REDS.md", "# Known reds\n");
    w.run(&["doctor"]).expect(
        0,
        &[
            "note    texts: factory/DECISIONS.md:3: want `## <title> (<yyyy-mm-dd>)`",
            "note    texts: factory/KNOWN-REDS.md:1: ",
        ],
    );
    let many = "## Old\n- Entry\n".repeat(30);
    w.write("factory/DECISIONS.md", &many);
    let ran = w
        .run(&["doctor"])
        .expect(0, &["21 more entries in factory/"]);
    assert_eq!(ran.out.matches(" texts: ").count(), 11);
    std::fs::remove_dir_all(w.root.join("factory")).unwrap();
    assert!(!w.run(&["doctor"]).expect(0, &[]).out.contains("texts"));
}

/// A project from before has no specification: that is worth a word, and nothing is missing.
#[test]
fn doctor_says_that_there_is_no_specification() {
    let w = World::new(PLAIN);
    let words = "note    specification: there is no factory/SPEC.md";
    w.run(&["doctor"]).expect(0, &[words, "wave-factory:spec"]);
    // The project's own is another file.
    w.write("SPEC.md", "# How it is built\n");
    w.run(&["doctor"]).expect(0, &[words]);
    w.write("factory/SPEC.md", "# How it shall be\n");
    let ran = w.run(&["doctor"]).expect(0, &[]);
    assert!(!ran.out.contains("specification"), "{}", ran.out);
}

#[test]
fn doctor_says_what_would_turn_the_first_gate_red() {
    let w = World::new(PLAIN);
    w.run(&["doctor"]).expect(
        0,
        &[
            "note    builds: there is no Cargo.toml yet",
            "note    worktrees: ",
            "`[wave] worktrees`",
        ],
    );
    std::fs::create_dir(w.worktree("x", "PA").parent().unwrap()).unwrap();
    w.run(&["doctor"]).expect(0, &["ok      worktrees: "]);
    w.write(".gitignore", "");
    w.write("server/Cargo.toml", "[workspace]\n");
    w.run(&["doctor"]).expect(
        1,
        &[
            "missing builds: git does not ignore server/target/",
            "there is no server/Cargo.lock yet",
        ],
    );
    w.write("server/.gitignore", "/target\n");
    w.write("server/Cargo.lock", "version = 4\n");
    // A lane gets only what is committed.
    let unknown = "missing builds: git does not know server/Cargo.lock yet";
    w.run(&["doctor"]).expect(1, &[unknown]);
    w.commit("The lock file");
    w.run(&["doctor"]).expect(0, &["ok      builds: "]);
}

#[test]
fn doctor_tells_a_missing_config_from_a_broken_one() {
    let w = World::empty();
    w.run(&["doctor"])
        .expect(1, &["missing wave-factory.toml", "init"]);
    let w = World::new("[wave]\nsise = \"small\"\n");
    w.run(&["doctor"])
        .expect(2, &["missing wave-factory.toml", "sise"]);
}

#[test]
fn doctor_names_too_little_space_and_a_state_folder_it_cannot_write() {
    let w = World::new(PLAIN);
    let mut command = w.program(&w.root, &["doctor"]);
    // Below a file nothing can be made.
    command.env("XDG_STATE_HOME", w.root.join("src/lib.rs"));
    finish(spawn(&mut command)).expect(1, &["missing state folder: cannot make"]);
    let config = std::fs::read_to_string(w.root.join("wave-factory.toml")).unwrap();
    let large = config.replace("min_free_gb = 0", "min_free_gb = 9000000");
    w.write("wave-factory.toml", &large);
    w.run(&["doctor"]).expect(
        1,
        &["missing space, project: only", "missing space, state: only"],
    );
}

fn toml_blocks(text: &str) -> Vec<&str> {
    text.split("```toml\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap())
        .collect()
}

#[test]
fn the_examples_in_the_documents_are_valid() {
    let docs = toml_blocks(include_str!("../../../../docs/config.md"));
    let spec = toml_blocks(include_str!("../../../../SPEC.md"));
    assert_eq!((docs.len(), spec.len()), (3, 1));
    for example in docs.into_iter().chain(spec) {
        if let Err(e) = wave_factory::config::Config::parse(example) {
            panic!("{e}\n{example}");
        }
    }
}

#[test]
fn every_key_is_documented_with_its_table() {
    let docs = include_str!("../../../../docs/config.md");
    let spec = toml_blocks(include_str!("../../../../SPEC.md"))[0];
    let config = wave_factory::config::Config::parse(spec).unwrap();
    let Value::Object(tables) = serde_json::to_value(config).unwrap() else {
        panic!("a table")
    };
    for (table, value) in tables {
        // Named areas and lists of tables: one of them shows the keys.
        let keys = match &value {
            Value::Array(list) => &list[0],
            Value::Object(map) if table == "areas" => map.values().next().unwrap(),
            other => other,
        };
        let from = docs
            .find(&format!("### `[{table}"))
            .or(docs.find(&format!("### `[[{table}")))
            .expect(&table);
        let section = docs[from + 4..].split("\n### ").next().unwrap();
        for key in keys.as_object().unwrap().keys() {
            assert!(section.contains(&format!("| `{key}` | ")), "{table}: {key}");
        }
    }
}

/// Whoever has changed the file asks in this way whether it can stay so.
#[test]
fn without_json_the_file_is_checked_and_one_line_says_that_it_is_good() {
    let w = World::new("[release]\nforbid = ['staging']\n");
    let ran = w.run(&["config"]).expect(0, &[]);
    let file = w.root.join("wave-factory.toml");
    assert_eq!(ran.out, format!("factory: {} is good\n", file.display()));
    let w = World::new("[wave]\nsise = \"small\"\n");
    w.run(&["config"]).expect(2, &["wave-factory.toml", "sise"]);
    let w = World::new("[release]\nforbid = ['staging', '(']\n");
    w.run(&["config"]).expect(2, &["forbid, entry 2"]);
}
