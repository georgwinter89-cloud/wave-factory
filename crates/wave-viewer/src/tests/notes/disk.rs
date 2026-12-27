//! The notes as files of a real project: links, modes, the last commit, and how far a wave has come.

use super::super::{Disk, git};
use super::*;
use crate::computer::Computer;
use crate::computer::Here;
use crate::notes::{Places, Stage, Unwritten};
use crate::settings::file::put_over;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use wave_factory::config::Size;
use wave_factory::files::Beside;
use wave_factory::wavefile::WaveFile;

pub fn here(d: &Disk) -> Here {
    Here {
        places: Places::of(&d.project()),
    }
}

/// A project with all the notes, committed.
pub fn disk() -> Disk {
    let d = Disk::configured();
    for (file, text) in ALL {
        d.write(&d.root().join(file), text);
    }
    commit(&d);
    d
}

pub fn commit(d: &Disk) {
    git(&d.root(), &["add", "."]);
    git(&d.root(), &["commit", "-q", "-m", "Work"]);
}

fn spec(d: &Disk) -> PathBuf {
    d.root().join("factory/SPEC.md")
}

#[test]
fn a_note_is_replaced_behind_its_link_with_its_mode() {
    let d = disk();
    let real = d.root().join("docs/spec.md");
    fs::create_dir(d.root().join("docs")).unwrap();
    fs::rename(spec(&d), &real).unwrap();
    symlink("../docs/spec.md", spec(&d)).unwrap();
    fs::set_permissions(&real, Permissions::from_mode(0o664)).unwrap();
    let here = here(&d);
    assert!(here.can_write_note(&Note::Spec));
    assert_eq!(
        here.write_note(&Note::Spec, "what the page read", "new"),
        Err(Unwritten::Changed)
    );
    assert_eq!(fs::read_to_string(&real).unwrap(), SPEC);
    here.write_note(&Note::Spec, SPEC, "new").unwrap();
    assert!(spec(&d).is_symlink());
    assert_eq!(fs::read_to_string(&real).unwrap(), "new");
    let mode = fs::metadata(&real).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o664);
    assert_eq!(fs::read_dir(d.root().join("docs")).unwrap().count(), 1);

    fs::set_permissions(&real, Permissions::from_mode(0o444)).unwrap();
    assert!(!here.can_write_note(&Note::Spec));
}

/// Git has of a link only where it leads. What is switched behind one is told all the same, and has its way back.
#[test]
fn the_last_commit_is_read_behind_a_link() {
    let d = disk();
    let docs = d.root().join("docs");
    fs::rename(d.root().join("factory"), &docs).unwrap();
    let linked = |link: &str, target: &str| {
        symlink(target, d.root().join(link)).unwrap();
        commit(&d);
        assert_eq!(here(&d).committed(&Note::Spec).as_deref(), Some(SPEC));
        let new = SPEC.replace("S2 [open]", "S2 [fixed]");
        here(&d).write_note(&Note::Spec, SPEC, &new).unwrap();
        let changes = &state(&d)["changes"];
        let undo = &changes[0]["undo"];
        assert_eq!(
            (&undo["do"], &undo["fixed"]),
            (&json!("spec"), &json!(false))
        );
        assert_eq!(changes.as_array().unwrap().len(), 1);
        here(&d).write_note(&Note::Spec, &new, SPEC).unwrap();
        assert_eq!(state(&d)["changes"], json!([]));
    };
    linked("factory", "docs");
    fs::remove_file(d.root().join("factory")).unwrap();
    fs::create_dir(d.root().join("factory")).unwrap();
    linked("factory/SPEC.md", "../docs/SPEC.md");
}

/// Writing the new text to the disk can take seconds. Who saves the file in that time loses nothing.
#[test]
fn a_file_that_changes_while_the_new_text_is_written_stays() {
    let d = disk();
    let folder = || fs::read_dir(d.root().join("factory")).unwrap().count();
    let before = folder();
    let ready = Beside::write(&spec(&d), "new", 0o644).unwrap();
    assert_eq!(folder(), before + 1);
    d.write(&spec(&d), "of the desk");
    assert_eq!(put_over(ready, &spec(&d), SPEC), Ok(false));
    assert_eq!(fs::read_to_string(spec(&d)).unwrap(), "of the desk");
    assert_eq!(folder(), before, "nothing is left beside it");
    let ready = Beside::write(&spec(&d), "new", 0o644).unwrap();
    assert_eq!(put_over(ready, &spec(&d), "of the desk"), Ok(true));
    assert_eq!(fs::read_to_string(spec(&d)).unwrap(), "new");
    assert_eq!(folder(), before);
}

#[test]
fn a_note_is_a_text_inside_the_project_and_nothing_else() {
    let d = disk();
    let here = here(&d);
    let outside = d.base().join("outside.md");
    d.write(&outside, SPEC);
    d.write(&d.root().join(".env"), "A=b");
    for target in [
        outside.clone(),
        d.root().join(".env"),
        d.root().join("factory"),
    ] {
        fs::remove_file(spec(&d)).unwrap();
        symlink(&target, spec(&d)).unwrap();
        assert!(here.note(&Note::Spec).is_err(), "{target:?}");
        assert!(!here.can_write_note(&Note::Spec));
        let refused = here.write_note(&Note::Spec, SPEC, "new");
        assert!(matches!(refused, Err(Unwritten::Failed(_))), "{target:?}");
    }
    assert_eq!(fs::read_to_string(&outside).unwrap(), SPEC);
    fs::remove_file(spec(&d)).unwrap();
    assert_eq!(here.note(&Note::Spec), Ok(None));
    // A file that is gone is not made again.
    assert_eq!(
        here.write_note(&Note::Spec, SPEC, "new"),
        Err(Unwritten::Changed)
    );
    assert!(!spec(&d).exists());
    // What cannot be read is told, and the other files still work.
    fs::write(spec(&d), b"\xff\xfe").unwrap();
    let v = state(&d);
    let wrong = v["wrong"][0].as_str().unwrap();
    assert!(wrong.starts_with("factory/SPEC.md: "), "{wrong}");
    assert_eq!((&v["spec"], v["open"].is_null()), (&json!(null), false));
}

pub fn state(d: &Disk) -> Value {
    let (here, rules) = (here(d), rules());
    let desk = Desk {
        computer: &here,
        red: &rules.red,
    };
    serde_json::to_value(desk.answer()).unwrap()
}

#[test]
fn the_last_commit_is_the_one_of_the_main_checkout() {
    // Without git, without a commit, and without the file in it.
    let d = Disk::without_git();
    d.write(&spec(&d), SPEC);
    assert_eq!(here(&d).committed(&Note::Spec), None);
    assert_eq!(state(&d)["changes"], json!([]));
    let d = Disk::configured();
    d.write(&spec(&d), SPEC);
    assert_eq!(here(&d).committed(&Note::Spec), None);
    git(&d.root(), &["add", "wave-factory.toml"]);
    git(&d.root(), &["commit", "-q", "-m", "Work"]);
    assert_eq!(state(&d)["changes"], json!([]));

    let d = disk();
    d.write(&spec(&d), &SPEC.replace("S2 [open]", "S2 [fixed]"));
    assert_eq!(here(&d).committed(&Note::Spec).as_deref(), Some(SPEC));
    let changes = &state(&d)["changes"];
    assert_eq!(
        (&changes[0]["text"], &changes[1]),
        (&json!("It has a search."), &json!(null))
    );
    commit(&d);
    assert_eq!(state(&d)["changes"], json!([]));
}

/// The project can be a folder inside the checkout.
#[test]
fn a_project_inside_the_checkout_has_its_own_notes() {
    let d = Disk::new();
    let inner = d.root().join("tools/inner");
    d.write(&inner.join("wave-factory.toml"), CONFIG);
    d.write(&inner.join("factory/SPEC.md"), SPEC);
    d.write(&spec(&d), "# Another\n");
    commit(&d);
    let p = crate::project::Project::find(&inner, &d.base().join("state"));
    let here = Here {
        places: Places::of(&p.unwrap().0),
    };
    assert_eq!(here.committed(&Note::Spec).as_deref(), Some(SPEC));
    here.write_note(&Note::Spec, SPEC, "new").unwrap();
    assert_eq!(fs::read_to_string(spec(&d)).unwrap(), "# Another\n");
}

pub fn named(d: &Disk, name: &str) {
    let text = WAVE.replace("002-looks", name);
    d.write(&d.root().join(format!("factory/waves/{name}.json")), &text);
}

#[test]
fn a_wave_has_started_once_it_has_a_branch_or_a_gate_or_is_merged() {
    let d = disk();
    for name in ["003-merged", "9-gate", "010-runs", "011-next", "004-old"] {
        named(&d, name);
    }
    d.write(&d.root().join("factory/waves/notes.md"), "no wave");
    d.write(&d.root().join("factory/waves/.new.json"), "{}");
    // Its file has another name than the wave in it.
    let other = WAVE.replace("002-looks", "005-other");
    d.write(&d.root().join("factory/waves/005-file.json"), &other);
    let merge = "Merge\n\nWave: 003-merged\nWave: 005-other";
    git(&d.root(), &["add", "."]);
    git(&d.root(), &["commit", "-q", "-m", merge]);
    git(&d.root(), &["branch", "lane/CO-010-runs"]);
    let gate = d.project().state.join("results/9-gate/gate-a");
    fs::create_dir_all(gate).unwrap();
    let waves = here(&d).waves().unwrap();
    let want = [
        ("011-next", Stage::New),
        ("010-runs", Stage::Begun),
        ("9-gate", Stage::Begun),
        ("005-file", Stage::Merged),
        ("004-old", Stage::New),
        ("003-merged", Stage::Merged),
        ("002-looks", Stage::New),
    ];
    assert_eq!(waves, want.map(|(name, stage)| (name.to_string(), stage)));
    let v = state(&d);
    assert_eq!(v["wave"]["name"], "011-next");
    assert_eq!(
        v["building"],
        json!({ "wave": "010-runs", "file": "factory/waves/010-runs.json", "goal": "It looks good.", "size": "small",
            "points": ["S3", "S1"], "lanes": [
                { "id": "CO", "title": "Colors", "after": null, "in": true, "spec": ["S3", "S1"], "text": "x" },
                { "id": "DA", "title": "Dark", "after": "CO", "in": true, "spec": [], "text": "x" },
                { "id": "FO", "title": "Fonts", "after": null, "in": false, "spec": ["S2"], "text": "x" },
            ] })
    );
    // Whoever cannot ask git does not know that a wave has not started: its file is not changed.
    fs::remove_dir_all(d.root().join(".git")).unwrap();
    d.write(&d.root().join(".git"), "gitdir: /nowhere\n");
    let v = state(&d);
    assert_eq!((&v["wave"], &v["building"]), (&json!(null), &json!(null)));
    let wrong = v["wrong"][0].as_str().unwrap();
    assert!(wrong.starts_with("factory/waves/: "), "{wrong}");
}

/// Another name of the project has another folder of records: the computer has to look for the gates there from then on.
#[test]
fn a_project_with_a_new_name_has_the_gates_of_that_name() {
    let d = disk();
    named(&d, "9-gate");
    let ctx = d.ctx_on(std::sync::Arc::new(here(&d)));
    let config = CONFIG.replace("\"notes\"", "\"papers\"");
    let (now, _) = ctx.again(ctx.project.again(&config).unwrap());
    let results = now.project.results();
    assert_ne!(results, ctx.project.results());
    fs::create_dir_all(results.join("9-gate/gate-a")).unwrap();
    let stage = |c: &dyn Computer| {
        let waves = c.waves().unwrap();
        waves
            .into_iter()
            .find(|(name, _)| name == "9-gate")
            .unwrap()
            .1
    };
    assert_eq!(stage(&*ctx.computer), Stage::New);
    assert_eq!(stage(&*now.computer), Stage::Begun);
}

#[test]
fn a_wave_is_looked_at_as_plan_does() {
    let d = disk();
    let wave = WaveFile::parse(WAVE).unwrap();
    let look = here(&d).look(&wave);
    assert_eq!(look.blocked_by, ["S3"]);
    let has = |part: &str| look.problems.iter().any(|p| p.contains(part));
    assert!(has("size small has exactly one lane"), "{look:?}");
    assert!(has("area \"a\""), "{look:?}");
    fs::remove_file(d.root().join("wave-factory.toml")).unwrap();
    let look = here(&d).look(&wave);
    assert_eq!(look.problems, ["there is no wave-factory.toml"]);
}

/// A click on the size of a wave whose file names none is told against the project's own size, and taken back to none.
#[test]
fn a_wave_without_a_size_has_the_project_s_own() {
    let d = disk();
    let config = CONFIG.replace("[wave]\n", "[wave]\nsize = \"lean\"\n");
    d.write(&d.root().join("wave-factory.toml"), &config);
    commit(&d);
    let v = state(&d);
    assert_eq!(
        (&v["wave"]["size"], &v["changes"]),
        (&json!("lean"), &json!([]))
    );
    let small = wave_factory::wavefile::switch_size(WAVE, Some(Size::Small)).unwrap();
    here(&d).write_note(&wave(), WAVE, &small).unwrap();
    let changes = state(&d)["changes"].clone();
    let [change] = &changes.as_array().unwrap()[..] else {
        panic!("{changes}");
    };
    assert_eq!(
        (&change["from"], &change["to"]),
        (&json!({ "size": "lean" }), &json!({ "size": "small" }))
    );
    assert_eq!(
        (&change["undo"]["do"], &change["undo"]["size"]),
        (&json!("size"), &json!(null))
    );
}
