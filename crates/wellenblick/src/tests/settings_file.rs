//! Changing wave-factory.toml: the value alone changes, every other byte stays.

use super::{CONFIG, Disk, rules};
use crate::computer::{Computer, Here};
use crate::notes::Places;
use crate::settings::config::{Key, Setting, shown};
use crate::settings::edit::edit;
use crate::settings::file::{can_write, text};
use serde_json::{Value, json};
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

const FULL: &str = r#"# The notes server.
[project]
name = "notes"          # as in the address

[wave]
size = "full"           # small, normal or full
scout_model = 'haiku'
worktrees = "../notes-wt"
# How many jobs cargo gets.
jobs = 4

# What every builder runs.

# Fast.
[[precheck]]
name = "format"
run = "cargo fmt --all --check"   # no tests

# Slower.
[[precheck]]
name = "clippy"
run = "cargo clippy"

[gate]
min_free_gb = 20

[[gate.a]]
name = "tests"
run = "cargo test --workspace"

[[device]]
name = "pi"
note = "on the shelf"

[release]
forbid = ["internal-[0-9]+"]   # never public
"#;

fn change(text: &str, key: &str, v: Value) -> Result<String, String> {
    let key = Key::named(key)?;
    edit(text, key, &Setting::sent(key, &v)?)
}

/// The changed text has to be the old one with this one place replaced.
#[track_caller]
fn only(key: &str, v: Value, old: &str, new: &str) {
    assert_eq!(FULL.matches(old).count(), 1, "{old}");
    assert_eq!(change(FULL, key, v).unwrap(), FULL.replace(old, new));
}

#[test]
fn a_single_value_changes_and_every_other_byte_stays() {
    only("size", json!("small"), "\"full\" ", "\"small\" ");
    only("scout_model", json!("opus"), "'haiku'", "\"opus\"");
    only("jobs", json!(0), "jobs = 4", "jobs = 0");
    only(
        "min_free_gb",
        json!(35),
        "min_free_gb = 20",
        "min_free_gb = 35",
    );
}

#[test]
fn changing_one_step_keeps_the_others() {
    let format = json!({ "name": "format", "run": "cargo fmt --all --check" });
    let clippy = json!({ "name": "clippy", "run": "cargo clippy" });
    only(
        "precheck",
        json!([format, { "name": "clippy", "run": "cargo clippy --all-targets" }]),
        "\"cargo clippy\"",
        "\"cargo clippy --all-targets\"",
    );
    // Another name for the same command.
    only(
        "precheck",
        json!([{ "name": "style", "run": "cargo fmt --all --check" }, clippy]),
        "\"format\"",
        "\"style\"",
    );
    only(
        "devices",
        json!([{ "name": "pi", "note": "in the hall" }]),
        "\"on the shelf\"",
        "\"in the hall\"",
    );
    // One more stands behind the others.
    let more = change(
        FULL,
        "precheck",
        json!([format, clippy, { "name": "docs", "run": "cargo doc" }]),
    );
    let docs = "[[precheck]]\nname = \"docs\"\nrun = \"cargo doc\"\n";
    let at = "run = \"cargo clippy\"\n";
    assert_eq!(more.unwrap(), FULL.replace(at, &format!("{at}\n{docs}")));
    // Another order: the comments are about the places.
    let turned = change(FULL, "precheck", json!([clippy, format])).unwrap();
    assert!(turned.find("clippy") < turned.find("\"format\""));
    assert!(turned.contains("# no tests") && turned.contains("# Slower."));
}

/// The page does not show how a program is called: one of the same name that it sends without that keeps it.
#[test]
fn a_program_keeps_how_it_is_called() {
    const PROGRAMS: &str = "\n# Draws.\n[[program]]\nname = \"Blender\"\ncommand = \"blender-5\"   # the newest\nnote = \"the models\"\n\n[[program]]\nname = \"ffmpeg\"\n";
    let text = &format!("{FULL}{PROGRAMS}");
    let same = |v: Value, old: &str, new: &str| {
        assert_eq!(text.matches(old).count(), 1, "{old}");
        assert_eq!(change(text, "programs", v).unwrap(), text.replace(old, new));
    };
    let values = |text: &str| shown(&rules().red, Some(text)).0["programs"].clone();
    let ffmpeg = json!({ "name": "ffmpeg", "note": "" });
    let blender = json!({ "name": "Blender", "note": "the models", "command": "blender-5" });
    assert_eq!(values(text), json!([blender, ffmpeg]));

    let without = json!({ "name": "Blender", "note": "all models" });
    same(json!([without, ffmpeg]), "the models", "all models");
    // The page sends what it does not show along with a new name. Without it nothing says that it is the same program.
    let renamed = json!({ "name": "Blender-5", "note": "the models", "command": "blender-5" });
    same(json!([renamed, ffmpeg]), "\"Blender\"", "\"Blender-5\"");
    let other = json!({ "name": "Blender", "note": "the models", "command": "/opt/blender" });
    same(json!([other, ffmpeg]), "blender-5", "/opt/blender");
    let mut none = blender.clone();
    none["command"] = json!("");
    let line = "command = \"blender-5\"   # the newest\n";
    same(json!([none, ffmpeg]), line, "");
    same(json!([blender]), "\n[[program]]\nname = \"ffmpeg\"\n", "");

    // Another program in its place does not get its command, whatever else they have in common.
    let quiet = &text.replace("the models", "");
    let godot = |note: &str| json!({ "name": "Godot", "note": note });
    for (text, note) in [(text, "the models"), (text, "plays"), (quiet, "")] {
        let swapped = change(text, "programs", json!([ffmpeg, godot(note)])).unwrap();
        assert_eq!(values(&swapped), json!([ffmpeg, godot(note)]), "{swapped}");
        let swapped = change(text, "programs", json!([godot(note), ffmpeg])).unwrap();
        assert_eq!(values(&swapped), json!([godot(note), ffmpeg]), "{swapped}");
    }

    // In another order each keeps its own.
    let bare = json!({ "name": "Blender", "note": "the models" });
    let turned = change(text, "programs", json!([ffmpeg, bare])).unwrap();
    assert_eq!(values(&turned), json!([ffmpeg, blender]));
    // In a project without any.
    let first = change(FULL, "programs", json!([blender, ffmpeg])).unwrap();
    assert!(first.starts_with(FULL.trim_end()), "{first}");
    assert_eq!(values(&first), json!([blender, ffmpeg]));
    let inline = "program = [{ name = \"Blender\", command = \"b5\" }]\n[project]\nname = \"x\"\n";
    let noted = change(
        inline,
        "programs",
        json!([{ "name": "Blender", "note": "n" }]),
    )
    .unwrap();
    let want = json!([{ "name": "Blender", "note": "n", "command": "b5" }]);
    assert_eq!(values(&noted), want, "{noted}");

    // What `wave-factory` would refuse.
    let mut twice = ffmpeg.clone();
    twice["command"] = json!("blender-5");
    let mut words = ffmpeg.clone();
    words["command"] = json!("ffmpeg -i x");
    for (list, why) in [
        (json!([blender, twice]), "the same command"),
        (json!([words]), "without arguments"),
        (json!([{ "name": "a/b", "note": "" }]), "name"),
        (json!([{ "name": "a", "path": "b" }]), "entries"),
    ] {
        let said = change(text, "programs", list).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
    // The page never sees a hidden one, and cannot change it unseen.
    let secret = text.replace("blender-5", "internal-7");
    let (values, locked) = shown(&rules().red, Some(&secret));
    assert_eq!(
        (&values["programs"], locked),
        (&json!(null), vec!["programs"])
    );
}

#[test]
fn a_removed_step_takes_only_its_own_comment_along() {
    let last = change(
        FULL,
        "precheck",
        json!([{ "name": "format", "run": "cargo fmt --all --check" }]),
    );
    let gone = "\n# Slower.\n[[precheck]]\nname = \"clippy\"\nrun = \"cargo clippy\"\n";
    assert_eq!(last.unwrap(), FULL.replace(gone, ""));
    for (key, words) in [
        ("precheck", "# What every builder runs."),
        ("devices", "never public"),
    ] {
        let none = change(FULL, key, json!([])).unwrap();
        assert!(none.contains(words), "{none}");
        assert!(none.contains("[release]\nforbid"), "{none}");
    }
    // Nothing left of a list, and back again.
    let none = change(FULL, "gate_a", json!([])).unwrap();
    assert!(!none.contains("[[gate.a]]") && none.contains("min_free_gb = 20"));
    let step = json!([{ "name": "tests", "run": "cargo test --workspace" }]);
    let again = change(&none, "gate_a", step.clone()).unwrap();
    assert_eq!(shown(&rules().red, Some(&again)).0["gate_a"], step);
}

#[test]
fn a_list_in_one_line_or_in_brackets_keeps_its_form() {
    let base = "project.name = 'notes'\n";
    let line = format!("{base}device = [{{ name = 'pi' }}, {{ name = 'tv', note = 'x' }}] # two\n");
    let one = change(
        &line,
        "devices",
        json!([{ "name": "pi", "note": "" }, { "name": "tv", "note": "y" }]),
    );
    assert_eq!(one.unwrap(), line.replace("'x'", "\"y\""));
    let block =
        format!("{base}device = [\n    {{ name = 'pi' }}, # here\n    {{ name = 'tv' }},\n]\n");
    let more = change(
        &block,
        "devices",
        json!([{ "name": "pi", "note": "" }, { "name": "tv", "note": "" }, { "name": "new", "note": "" }]),
    )
    .unwrap();
    assert!(
        more.contains("    { name = 'pi' }, # here\n    { name = 'tv' },\n"),
        "{more}"
    );
    assert_eq!(more.matches("name = \"new\"").count(), 1);
    let inline = format!("{base}gate = {{ min_free_gb = 5 }}\n");
    let step = json!([{ "name": "t", "run": "cargo test" }]);
    let more = change(&inline, "gate_a", step.clone()).unwrap();
    assert_eq!(shown(&rules().red, Some(&more)).0["gate_a"], step);
}

#[test]
fn a_file_with_almost_nothing_gets_what_is_new() {
    let small = "[project]\nname = \"notes\"\n";
    for (key, v) in [
        ("size", json!("small")),
        ("jobs", json!(3)),
        ("min_free_gb", json!(9)),
        ("precheck", json!([{ "name": "f", "run": "cargo fmt" }])),
        ("gate_a", json!([{ "name": "t", "run": "cargo test" }])),
        ("gate_b", json!([{ "name": "l", "run": "./load.sh" }])),
        ("devices", json!([{ "name": "hall-1", "note": "größe 1" }])),
    ] {
        let new = change(small, key, v.clone()).unwrap();
        assert!(new.starts_with(small), "{key}: {new}");
        let (values, locked) = shown(&rules().red, Some(&new));
        assert_eq!((&values[key], locked.len()), (&v, 0), "{key}: {new}");
    }
}

#[test]
fn line_ends_the_first_mark_and_a_missing_last_line_end_stay() {
    let want = |text: &str| {
        let new = change(text, "jobs", json!(7)).unwrap();
        assert_eq!(new, text.replace("jobs = 4", "jobs = 7"));
    };
    want(&FULL.replace('\n', "\r\n"));
    want(&format!("\u{feff}{FULL}"));
    want(FULL.trim_end_matches('\n'));
    // Mixed line ends cannot be kept: nothing is changed.
    let mixed = FULL.replacen('\n', "\r\n", 3);
    assert!(change(&mixed, "jobs", json!(7)).is_err());
}

#[test]
fn what_wave_factory_would_refuse_is_no_change() {
    let step = |name: &str, run: &str| json!([{ "name": name, "run": run }]);
    for (key, v) in [
        ("size", json!("huge")),
        ("size", json!(3)),
        ("jobs", json!(-1)),
        ("jobs", json!(1.5)),
        ("jobs", json!("4")),
        ("min_free_gb", json!(u64::MAX)),
        ("precheck", step("", "cargo fmt")),
        ("precheck", json!([{ "name": "a" }])),
        ("precheck", json!([{ "name": "a", "run": "x", "more": 1 }])),
        ("gate_a", json!({ "name": "a" })),
        (
            "gate_a",
            json!([{ "name": "a", "run": "x" }, { "name": "a", "run": "y" }]),
        ),
        ("project", json!("other")),
        ("worktrees", json!("/")),
        ("release", json!({ "yes": true })),
    ] {
        assert!(change(FULL, key, v.clone()).is_err(), "{key} = {v}");
    }
}

#[test]
fn the_page_sees_the_file_s_values_and_which_it_must_not_change() {
    let red = &rules().red;
    let (v, locked) = shown(red, Some(FULL));
    assert_eq!(
        (v["size"].clone(), v["jobs"].clone()),
        (json!("full"), json!(4))
    );
    assert_eq!(
        v["devices"],
        json!([{ "name": "pi", "note": "on the shelf" }])
    );
    assert_eq!((v["gate_b"].clone(), locked.len()), (json!([]), 0));

    let token = ["ghp", "_", "A1b2C3d4E5f6G7h8I9j0K1l2"].concat();
    let secret = FULL.replace("cargo clippy", &format!("TOKEN={token} cargo clippy"));
    let (v, locked) = shown(red, Some(&secret));
    assert_eq!(
        (v["precheck"].clone(), locked),
        (Value::Null, vec!["precheck"])
    );
    let named = FULL.replace("on the shelf", "internal-12");
    let (v, locked) = shown(red, Some(&named));
    assert_eq!(
        (v["devices"].clone(), locked),
        (Value::Null, vec!["devices"])
    );

    for broken in [
        None,
        Some("size = "),
        Some("[project]\nname = 'x'\n[wave]\nsizes = 1\n"),
    ] {
        let (v, locked) = shown(red, broken);
        assert_eq!((v.len(), locked.len()), (9, 9), "{broken:?}");
        assert!(v["size"].is_string());
    }
}

fn here(d: &Disk) -> Here {
    Here {
        places: Places::of(&d.project()),
    }
}

#[test]
fn a_file_is_replaced_whole_with_its_mode_and_behind_its_link() {
    let d = Disk::configured();
    let link = d.root().join(wave_factory::config::FILE);
    let file = d.base().join("a file.toml");
    fs::rename(&link, &file).unwrap();
    fs::set_permissions(&file, Permissions::from_mode(0o666)).unwrap();
    symlink(&file, &link).unwrap();
    here(&d).write_config(CONFIG, "new").unwrap();
    assert!(link.is_symlink());
    assert_eq!(text(&link), Ok(Some("new".into())));
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o666,
        "whatever the umask takes from a new file"
    );
    // What is there and is no text is no missing file.
    fs::write(&file, b"\xff\xfe").unwrap();
    assert!(text(&link).is_err() && text(&d.base()).is_err());
    fs::write(&file, vec![b'#'; (1 << 20) + 1]).unwrap();
    assert!(text(&link).is_err());
    assert_eq!(text(&d.base().join("none.toml")), Ok(None));
    let mut left = fs::read_dir(d.base()).unwrap().flatten();
    assert!(!left.any(|e| e.file_name().to_string_lossy().starts_with(".a file")));
}

#[test]
fn whether_a_file_can_be_written_is_told_without_writing() {
    let d = Disk::new();
    let folder = d.base().join("own");
    let file = folder.join("a.toml");
    assert!(can_write(&file), "the folder would be made");
    d.write(&file, "x");
    assert!(can_write(&file));
    fs::set_permissions(&file, Permissions::from_mode(0o444)).unwrap();
    assert!(!can_write(&file));
    fs::set_permissions(&file, Permissions::from_mode(0o644)).unwrap();
    fs::set_permissions(&folder, Permissions::from_mode(0o555)).unwrap();
    assert!(!can_write(&file));
    fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(text(&file), Ok(Some("x".into())));
}

#[test]
fn a_file_that_changed_a_moment_ago_is_not_written_over() {
    let d = Disk::configured();
    let file = d.root().join(wave_factory::config::FILE);
    let here = here(&d);
    assert!(here.write_config("what the page read", "new").is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), CONFIG);
    here.write_config(CONFIG, "new").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "new");
}
