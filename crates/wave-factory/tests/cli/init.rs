use crate::harness::{PLAIN, World, finish, spawn, write};
use serde_json::Value;

/// What `init` writes, as paths in the project.
fn files() -> Vec<String> {
    let list = include_str!("../../templates/files.txt");
    let entries = list.lines().filter_map(|l| l.split_once("->"));
    let files: Vec<String> = entries.map(|(_, to)| to.trim().to_string()).collect();
    assert!(files.contains(&"wave-factory.toml".into()));
    files
}

#[test]
fn a_repository_git_cannot_read_does_not_get_a_second_one_inside() {
    let w = World::new("");
    let inner = w.root.join("src");
    let mut command = w.program(&inner, &["init"]);
    command.env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");
    finish(spawn(&mut command)).expect(2, &["git rev-parse"]);
    write(&w.root.join(".git/config"), "[core\n");
    w.run_in(&inner, &["init"]).expect(2, &["git rev-parse"]);
    assert!(!inner.join(".git").exists());
}

#[test]
fn the_home_folder_becomes_no_project() {
    let w = World::empty();
    let mut command = w.program(&w.root, &["init"]);
    command.env("HOME", &w.root);
    finish(spawn(&mut command)).expect(2, &["is no folder for a project"]);
    assert_eq!(std::fs::read_dir(&w.root).unwrap().count(), 0);
}

/// What every package of these projects has.
pub const MEMBER: &str = "version = \"0.1.0\"\nedition = \"2024\"\n";

#[test]
fn a_new_project_gets_every_file_and_works() {
    let w = World::empty();
    w.write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n",
    );
    for name in ["core", "server"] {
        w.write(
            &format!("crates/{name}/Cargo.toml"),
            &format!("[package]\nname = \"{name}\"\n{MEMBER}"),
        );
        w.write(&format!("crates/{name}/src/lib.rs"), "");
    }
    let ran = w.run(&["init"]).expect(
        0,
        &[
            "made a git repository",
            "`wave-factory permissions --add`",
            "commit",
        ],
    );
    for file in &files() {
        let text = std::fs::read_to_string(w.root.join(file)).unwrap();
        assert!(!text.contains("{{"), "{file} has a placeholder left");
        assert!(ran.out.contains(&format!("wrote {file}")));
    }
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(2, &["no commit yet: commit first"]);
    assert!(w.root.join("factory/waves").is_dir());
    assert!(
        !w.root.join(".claude").exists(),
        "the settings are the owner's own command's"
    );
    assert!(
        !ran.out.contains("Bash("),
        "no JSON between the notes: {}",
        ran.out
    );
    assert!(
        !ran.out.contains("the main branch is set to"),
        "{}",
        ran.out
    );
    let config = w.run(&["config", "--json"]).expect(0, &[]);
    let config: Value = serde_json::from_str(&config.out).unwrap();
    assert_eq!(
        (
            config["project"]["name"].as_str(),
            config["project"]["main"].as_str()
        ),
        (Some("parser"), Some("main"))
    );
    for name in ["core", "server"] {
        let path = w.root.join(format!("crates/{name}/")).display().to_string();
        assert_eq!(config["areas"][name]["paths"], serde_json::json!([path]));
    }
    w.run(&["reds", "check"]).expect(0, &[]);
}

#[test]
fn an_existing_project_keeps_its_files() {
    let w = World::empty();
    w.git(&w.root, &["init", "--quiet", "--initial-branch=master"]);
    w.write("CLAUDE.md", "My own rules.\n");
    w.write(
        "Cargo.toml",
        &format!("[package]\nname = \"parser\"\n{MEMBER}"),
    );
    w.write("src/lib.rs", "");
    w.commit("Before");
    w.run(&["init", "--name", "listkit"]).expect(
        0,
        &["CLAUDE.md was there", "add this line by hand: @AGENTS.md"],
    );
    assert_eq!(
        std::fs::read_to_string(w.root.join("CLAUDE.md")).unwrap(),
        "My own rules.\n"
    );
    let config: Value =
        serde_json::from_str(&w.run(&["config", "--json"]).expect(0, &[]).out).unwrap();
    assert_eq!(
        (
            config["project"]["name"].as_str(),
            config["project"]["main"].as_str()
        ),
        (Some("listkit"), Some("master"))
    );
    let own = w.root.join("src/").display().to_string();
    assert_eq!(
        config["areas"]["parser"]["paths"],
        serde_json::json!([own]),
        "a package at the root owns its usual folders"
    );

    // The second time changes nothing at all.
    let read = || {
        files()
            .iter()
            .map(|f| std::fs::read(w.root.join(f)).unwrap())
            .collect::<Vec<_>>()
    };
    let before = read();
    let ran = w.run(&["init"]).expect(0, &["wave-factory.toml was there"]);
    assert!(!ran.out.contains("wrote "), "{}", ran.out);
    assert_eq!(read(), before);
    let exclude = std::fs::read_to_string(w.root.join(".git/info/exclude")).unwrap();
    assert_eq!(exclude.lines().filter(|l| *l == ".lane").count(), 1);
    w.run(&["init", "--name", "other"])
        .expect(1, &["names the project \"listkit\""]);
}

fn main_in_config(w: &World, folder: &std::path::Path) -> String {
    let config = w.run_in(folder, &["config", "--json"]).expect(0, &[]);
    let config: Value = serde_json::from_str(&config.out).unwrap();
    config["project"]["main"].as_str().unwrap().into()
}

#[test]
fn the_main_branch_is_the_one_that_origin_has() {
    let w = World::empty();
    w.git(
        &w.root,
        &["init", "--quiet", "--initial-branch=team/develop"],
    );
    w.write("notes.txt", "");
    w.commit("Before");
    w.git(&w.root, &["branch", "main"]);
    let clone = w.dir.path().canonicalize().unwrap().join("clone");
    let from = w.root.to_str().unwrap();
    w.git(
        w.dir.path(),
        &["clone", "--quiet", from, clone.to_str().unwrap()],
    );
    w.git(&clone, &["branch", "main"]);
    w.git(&clone, &["switch", "--quiet", "-c", "my-feature"]);
    let ran = w.run_in(&clone, &["init"]).expect(0, &[]);
    assert!(
        !ran.out.contains("the main branch is set to"),
        "{}",
        ran.out
    );
    assert_eq!(main_in_config(&w, &clone), "team/develop");

    // It may be there with origin alone.
    let remove = || std::fs::remove_file(clone.join("wave-factory.toml")).unwrap();
    remove();
    w.git(&clone, &["branch", "--quiet", "-D", "team/develop"]);
    w.run_in(&clone, &["init"])
        .expect(0, &["`git branch team/develop origin/team/develop`"]);
    w.git(&clone, &["branch", "team/develop", "origin/team/develop"]);
    assert_eq!(main_in_config(&w, &clone), "team/develop");

    // And the name may be old: then it says nothing.
    remove();
    w.git(
        &clone,
        &["update-ref", "-d", "refs/remotes/origin/team/develop"],
    );
    w.run_in(&clone, &["init"]).expect(0, &[]);
    assert_eq!(main_in_config(&w, &clone), "main");
}

#[test]
fn a_branch_that_is_only_checked_out_is_said_to_be_taken_as_the_main_one() {
    let said = "the main branch is set to \"my-feature\", the one checked out; change main in wave-factory.toml if that is \
                wrong";
    for (branch, is_said) in [("my-feature", true), ("master", false)] {
        let w = World::empty();
        w.git(
            &w.root,
            &["init", "--quiet", &format!("--initial-branch={branch}")],
        );
        w.write("notes.txt", "");
        w.commit("Before");
        let ran = w.run(&["init"]).expect(0, &[]);
        assert_eq!(ran.out.contains(said), is_said, "{}", ran.out);
        assert_eq!(
            ran.out.contains("main branch is set"),
            is_said,
            "{}",
            ran.out
        );
        assert_eq!(main_in_config(&w, &w.root), branch);
    }
}

#[test]
fn a_package_with_a_path_of_its_own_gets_a_config_that_works() {
    let w = World::empty();
    w.write(
        "Cargo.toml",
        &format!(
            "[package]\nname = \"parser\"\n{MEMBER}[[bin]]\nname = \"parser\"\npath = \"main.rs\"\n\
             [[bin]]\nname = \"tool\"\npath = \"app/tool.rs\"\n"
        ),
    );
    w.write("main.rs", "fn main() {}\n");
    w.write("app/tool.rs", "fn main() {}\n");
    w.run(&["init"]).expect(0, &["`wave-factory permissions`"]);
    let config = w.run(&["config", "--json"]).expect(0, &[]);
    let config: Value = serde_json::from_str(&config.out).unwrap();
    let below = |path: &str| w.root.join(path).display().to_string();
    assert_eq!(
        config["areas"]["parser"]["paths"],
        serde_json::json!([below("main.rs"), below("app/")])
    );
}

#[test]
fn a_config_the_program_would_refuse_is_not_written() {
    let w = World::empty();
    w.run(&["init", "--name", "a/b"])
        .expect(2, &["give a name with --name"]);
    assert_eq!(std::fs::read_dir(&w.root).unwrap().count(), 0);
    // A branch's name can hold what the file cannot.
    w.git(&w.root, &["init", "--quiet", "--initial-branch=a\"b"]);
    w.write("notes.txt", "");
    w.commit("Before");
    w.run(&["init"]).expect(2, &["as init would write it"]);
    assert!(!w.root.join("wave-factory.toml").exists());
}

#[test]
fn a_folder_s_name_becomes_one_a_project_can_have() {
    let w = World::empty();
    let folder = w.dir.path().canonicalize().unwrap().join("My (old) parser");
    std::fs::create_dir(&folder).unwrap();
    w.run_in(&folder, &["init"])
        .expect(0, &["called My-old-parser, after its folder", "--name"]);
    let config = w.run_in(&folder, &["config", "--json"]).expect(0, &[]);
    let config: Value = serde_json::from_str(&config.out).unwrap();
    assert_eq!(config["project"]["name"], "My-old-parser");
}

#[test]
fn what_cargo_leaves_in_a_checkout_is_said_before_the_first_gate() {
    let w = World::empty();
    w.write(
        "Cargo.toml",
        &format!("[package]\nname = \"parser\"\n{MEMBER}"),
    );
    w.write("src/lib.rs", "");
    let (ignore, lock) = ("git does not ignore target/", "there is no Cargo.lock yet");
    w.run(&["init"]).expect(0, &[ignore, lock]);
    w.write(".gitignore", "target/\n");
    w.write("Cargo.lock", "version = 4\n");
    let unknown = "git does not know Cargo.lock yet: commit it";
    let ran = w.run(&["init"]).expect(0, &[unknown]);
    assert!(
        !ran.out.contains(ignore) && !ran.out.contains(lock),
        "{}",
        ran.out
    );
    w.commit("Wave Factory");
    let ran = w.run(&["init"]).expect(0, &[]);
    assert!(!ran.out.contains(unknown), "{}", ran.out);
}

#[test]
fn init_runs_only_at_the_root_of_the_main_checkout() {
    let w = World::new("");
    w.run_in(&w.root.join("src"), &["init"])
        .expect(2, &["at the root of the checkout"]);
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(0, &[]);
    w.run_in(&w.worktree("001-parser", "PA"), &["init"])
        .expect(1, &["in the main checkout"]);
    w.run_as_agent(&w.root, &["init"])
        .expect(1, &["the desk's alone"]);
}

#[test]
fn an_agents_file_that_was_there_is_told_which_sections_it_needs() {
    let w = World::empty();
    w.write("AGENTS.md", "# Our own rules\n");
    let ran = w
        .run(&["init"])
        .expect(0, &["AGENTS.md was there and stays as it is"]);
    for text in [
        "\n## Hard rules\n",
        // Filled in, not as the template has it.
        "Nothing reaches `main`",
        "\n## Commands\n",
        "`cargo test -p <crate>`",
        "\n## Where things stand\n",
        "`factory/KNOWN-REDS.md`",
    ] {
        assert!(ran.out.contains(text), "{text}: {}", ran.out);
    }
    assert!(!ran.out.contains("## How to report"), "{}", ran.out);
    // Once it names the rules, nothing more is said.
    w.write("AGENTS.md", "Read factory/BUILD-RULES.md first.\n");
    let ran = w.run(&["init"]).expect(0, &["AGENTS.md was there"]);
    assert!(!ran.out.contains("## Hard rules"), "{}", ran.out);
}

#[test]
fn the_proposed_settings_file_stays_out_of_git() {
    let w = World::new(PLAIN);
    w.run(&["init"]).expect(
        0,
        &[
            ".claude/settings.local.json",
            "`wave-factory permissions --add`",
        ],
    );
    w.commit("Wave Factory");
    w.write(".claude/settings.local.json", "{}");
    assert_eq!(w.git(&w.root, &["status", "--porcelain"]), "");
}

/// Claude Code passes over a folder that is not there when it reads the settings.
#[test]
fn the_folder_that_the_permissions_name_is_there() {
    let w = World::new(PLAIN);
    let folder = w.root.parent().unwrap().join("parser-wt");
    assert!(!folder.exists());
    let made = format!("made the folder for worktrees: {}", folder.display());
    w.run(&["init"]).expect(0, &[&made]);
    assert!(folder.is_dir());
    let again = w.run(&["init"]).expect(0, &[]);
    assert!(!again.out.contains("made the folder"), "{}", again.out);

    // But when git knows lanes in it, it may lie on a disk that is not mounted.
    w.commit("Wave Factory");
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(0, &[]);
    let away = w.dir.path().join("away");
    std::fs::rename(&folder, &away).unwrap();
    let ran = w
        .run(&["init"])
        .expect(0, &["perhaps a disk that is not mounted"]);
    assert!(!ran.out.contains("made the folder"), "{}", ran.out);
    assert!(!folder.exists());
}

#[test]
fn a_worktrees_folder_that_cannot_be_made_comes_with_its_way_out() {
    let w = World::new(PLAIN);
    // A file in its place stops everybody, root too.
    std::fs::write(w.root.parent().unwrap().join("parser-wt"), "").unwrap();
    w.run(&["init"]).expect(
        2,
        &[
            "cannot make ",
            "set `[wave] worktrees` in wave-factory.toml",
            "run `wave-factory init` again",
        ],
    );
    let config = std::fs::read_to_string(w.root.join("wave-factory.toml")).unwrap();
    let config = format!("{config}\n[wave]\nworktrees = \"../lanes\"\n");
    w.write("wave-factory.toml", &config);
    w.run(&["init"]).expect(0, &["`wave-factory permissions`"]);
    assert!(w.root.parent().unwrap().join("lanes").is_dir());
}
