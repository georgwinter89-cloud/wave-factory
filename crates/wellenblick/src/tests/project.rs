use super::{CONFIG, Disk, git};
use crate::project::{Project, plain_name};
use crate::say::{Key, Say};
use std::fs;
use std::path::Path;

fn keys(notes: &[Say]) -> Vec<Key> {
    notes.iter().map(|n| n.key).collect()
}

fn find(d: &Disk, from: &Path) -> Project {
    Project::find(from, &d.base().join("state")).unwrap()
}

#[test]
fn the_config_is_read_from_any_folder_below_it() {
    let d = Disk::configured();
    let deep = d.root().join("src/pages");
    fs::create_dir_all(&deep).unwrap();
    let p = find(&d, &deep);
    assert_eq!((&p.root, &*p.name), (&d.root(), "notes"));
    assert_eq!(
        p.worktrees.as_deref(),
        Some(&*d.base().join("alice/notes-wt"))
    );
    assert_eq!(
        (p.prechecks.len(), p.gate_a.len(), p.gate_b.len(), p.release),
        (1, 1, 1, true)
    );
    assert_eq!(
        (&*p.devices[0].name, p.forbid[0].as_deref()),
        ("pi", Some("internal-[0-9]+"))
    );
    assert!(p.notes.is_empty());
    let state = wave_factory::project::state_dir(&d.base().join("state"), "notes", &d.root());
    assert_eq!(p.state, state);
}

#[test]
fn a_worktree_belongs_to_the_main_checkouts_project() {
    let d = Disk::configured();
    let (root, wt) = (d.root(), d.base().join("alice/notes-wt/002-search-PA"));
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "start"]);
    git(&root, &["worktree", "add", "-q", wt.to_str().unwrap()]);
    d.write(
        &wt.join("wave-factory.toml"),
        "[project]\nname = \"renamed\"\n",
    );
    assert_eq!(find(&d, &wt), find(&d, &root));
}

#[test]
fn without_a_config_the_defaults_hold_and_the_page_says_so() {
    let d = Disk::new();
    let p = find(&d, &d.root());
    assert_eq!((&p.root, &*p.name, p.release), (&d.root(), "notes", false));
    assert_eq!(keys(&p.notes), [Key::NoConfig]);
    assert!(Project::find(&d.root().join(".git/HEAD"), &d.base()).is_err());
}

#[test]
fn a_folder_without_git_is_shown_and_the_page_says_so() {
    let d = Disk::without_git();
    let p = find(&d, &d.root());
    assert_eq!((&p.root, &p.checkout), (&d.root(), &d.root()));
    assert_eq!(keys(&p.notes), [Key::NoGit, Key::NoConfig]);
    let (_, notes) = crate::setup(&p, &d.base());
    let said = serde_json::to_string(&notes).unwrap();
    assert!(said.contains("valid repository"), "{said}");
}

#[test]
fn a_broken_config_is_said_and_never_fatal() {
    let d = Disk::new();
    let file = d.root().join("wave-factory.toml");
    d.write(&file, "[project\nname = ");
    let p = find(&d, &d.root());
    assert_eq!(keys(&p.notes), [Key::BadConfig, Key::NoForbid]);
    d.write(
        &file,
        "project = 7\ndevice = [3, { name = \"../x\" }, { name = \"pi\" }]\nprecheck = \"x\"\n",
    );
    let p = find(&d, &d.root());
    assert_eq!(
        (&*p.name, p.devices.len(), p.prechecks.len()),
        ("notes", 1, 0)
    );
    assert!(Project::find(&d.root().join("nowhere"), &d.base()).is_err());
}

#[test]
fn a_bad_pattern_is_named_by_its_place_and_never_shown() {
    let d = Disk::new();
    let notes = |forbid: &str| {
        let config = CONFIG.replace("[\"internal-[0-9]+\"]", forbid);
        d.write(&d.root().join("wave-factory.toml"), &config);
        crate::setup(&d.project(), &d.base()).1
    };
    let bad = notes("[\"fine\", \"Contoso Ltd(\", 7]");
    assert_eq!(keys(&bad), [Key::BadPattern, Key::BadPattern]);
    let said = serde_json::to_string(&bad).unwrap();
    assert!(
        said.contains("\"n\":2") && said.contains("\"n\":3"),
        "{said}"
    );
    assert!(!said.contains("Contoso"), "{said}");
    assert_eq!(keys(&notes("\"Contoso\"")), [Key::NoForbid], "no list");
    for release in ["[[release]]\nforbid = [\"Contoso\"]", "[gate]\nrelease = 1"] {
        let config = format!("[project]\nname = \"notes\"\n{release}\n");
        d.write(&d.root().join("wave-factory.toml"), &config);
        let noted = keys(&crate::setup(&d.project(), &d.base()).1);
        assert_eq!(noted.contains(&Key::NoForbid), release.starts_with("[["));
    }
}

#[test]
fn only_plain_names_become_part_of_a_path() {
    for good in ["001-parser", "pi", "my_app.v2"] {
        assert!(plain_name(good), "{good}");
    }
    for bad in [
        "",
        ".",
        "..",
        "a/b",
        "a..b",
        "-x",
        "a b",
        "ä",
        &"a".repeat(81),
    ] {
        assert!(!plain_name(bad), "{bad}");
    }
}
