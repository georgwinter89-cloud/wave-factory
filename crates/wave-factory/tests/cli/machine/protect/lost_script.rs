//! The script that our entry names is gone: `doctor` says so first, and each of the two commands that it names repairs it.

use super::{KEY, SETTINGS, protect, script, settings_file, text, through, unprotect};
use crate::harness::{PLAIN, Ran, World};
use crate::machine::{PROGRAM, ran};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

fn state(w: &World) -> PathBuf {
    w.dir.path().join("state/wave-factory")
}

/// What is lost, and how that comes about.
type Loss = (&'static str, fn(&World));
const LOSSES: [Loss; 5] = [
    ("the script", |w| std::fs::remove_file(script(w)).unwrap()),
    ("its folder", |w| {
        std::fs::remove_dir_all(script(w).parent().unwrap()).unwrap();
    }),
    ("the state folder", |w| {
        std::fs::remove_dir_all(state(w)).unwrap();
    }),
    ("the state folder and the list of protected projects", |w| {
        std::fs::remove_dir_all(state(w)).unwrap();
        std::fs::remove_file(settings_file(w)).unwrap();
    }),
    ("the right to run it", |w| {
        std::fs::set_permissions(script(w), PermissionsExt::from_mode(0o600)).unwrap();
    }),
];

/// What `doctor` says of the shared memory, line by line.
fn memory(ran: &Ran) -> Vec<&str> {
    let lines = ran.out.lines();
    lines
        .filter(|line| line.contains(" shared memory: "))
        .collect()
}

/// The commands between backticks that `doctor` names for a lost script.
#[track_caller]
fn ways_out(w: &World) -> [String; 2] {
    let ran = w.run(&["doctor"]).expect(1, &[]);
    let said = memory(&ran);
    assert_eq!(said.len(), 1, "{}", ran.out);
    for words in [
        "missing shared memory: ",
        w.root.join(SETTINGS).to_str().unwrap(),
        script(w).to_str().unwrap(),
        "no command of Claude Code works in this project until that is repaired",
    ] {
        assert!(said[0].contains(words), "{words} in {}", said[0]);
    }
    // Before the settings and the queue, too.
    let place = |words: &str| ran.out.find(words).unwrap_or(usize::MAX);
    assert!(place(said[0]) < place("machine.toml: ").min(place(" slots: ")));
    let mut commands = said[0].split('`').skip(1).step_by(2).map(str::to_string);
    let both = [commands.next().unwrap(), commands.next().unwrap()];
    assert_eq!(commands.next(), None);
    both
}

/// A command as somebody types it in the project.
fn typed(w: &World, command: &str) -> Ran {
    w.fake("wave-factory", &format!("exec '{PROGRAM}' \"$@\""));
    let mut sh = Command::new("sh");
    sh.current_dir(&w.root).args(["-c", command]);
    w.prepare(&mut sh);
    ran(&mut sh)
}

fn works(w: &World, script: &Path) {
    let line = "echo \"[${RUSTC_WRAPPER##*/}]\"";
    ran(&mut through(w, script, &w.root, line)).expect(0, &["[rustc-slot]"]);
}

/// Nothing is said any more, and nothing is left to repair.
fn is_quiet(w: &World) {
    let ran = w.run(&["doctor"]).expect(0, &[]);
    let said = memory(&ran);
    // macOS has no shared memory to say more about.
    let word = if cfg!(target_os = "macos") {
        "ok "
    } else {
        "note "
    };
    assert!(said.len() == 1 && said[0].starts_with(word), "{said:?}");
}

/// The folder has a space, so the command works only when it is quoted.
#[test]
fn each_command_that_doctor_names_repairs_a_script_that_is_gone() {
    for (what, lose) in LOSSES {
        println!("without {what}");
        let lost = || {
            let w = World::named("My Project", PLAIN);
            protect(&w).expect(0, &[]);
            works(&w, &script(&w));
            lose(&w);
            let before = text(&w);
            let ways = ways_out(&w);
            assert_eq!(text(&w), before, "it only looks");
            (w, ways)
        };
        let (w, [again, _]) = lost();
        assert!(
            again.starts_with("wave-factory machine protect '"),
            "{again}"
        );
        typed(&w, &again).expect(0, &[]);
        works(&w, &script(&w));
        is_quiet(&w);

        let (w, [_, out]) = lost();
        assert_eq!(out, "wave-factory machine unprotect --all");
        typed(&w, &out).expect(0, &["parser, ", "not protected any more"]);
        assert!(!text(&w).contains(KEY), "{}", text(&w));
        is_quiet(&w);
    }
}

/// Without our entry nothing sends a command through the script.
#[test]
fn a_project_without_our_entry_has_nothing_to_repair() {
    let w = World::new(PLAIN);
    is_quiet(&w);
    protect(&w).expect(0, &[]);
    let own = text(&w);
    unprotect(&w).expect(0, &[]);
    std::fs::remove_dir_all(state(&w)).unwrap();
    is_quiet(&w);
    w.write(
        SETTINGS,
        &format!("{{\"env\": {{\"{KEY}\": \"/nowhere/nice\"}}}}"),
    );
    is_quiet(&w);
    // `--all` in this folder takes out no entry of somebody else's.
    let foreign = text(&w);
    typed(&w, "wave-factory machine unprotect --all").expect(0, &["no project is protected"]);
    assert_eq!(text(&w), foreign);

    // Broken settings of this computer are named behind it: they stop no command.
    w.write(SETTINGS, &own);
    crate::harness::write(&settings_file(&w), "slot = 3\n");
    let ran = w.run(&["doctor"]).expect(2, &["missing machine.toml: "]);
    let at = |words: &str| ran.out.find(words).unwrap();
    assert!(at("missing shared memory: ") < at("missing machine.toml: "));
}

const ALL: &str = "wave-factory machine unprotect --all";

/// A protected project after the state folder and the list of protected projects were deleted.
fn on_no_list() -> World {
    let w = World::new(PLAIN);
    protect(&w).expect(0, &[]);
    std::fs::remove_dir_all(state(&w)).unwrap();
    std::fs::remove_file(settings_file(&w)).unwrap();
    w
}

/// What `--all` says when the lock is there and the list of known projects cannot be written. A full disk is like that, too.
fn typed_without_a_list(w: &World) -> Ran {
    crate::harness::write(&state(w).join("machine.lock"), "");
    let mode = |mode| {
        std::fs::set_permissions(state(w), PermissionsExt::from_mode(mode)).unwrap();
    };
    mode(0o500);
    let ran = typed(w, ALL);
    mode(0o700);
    ran
}

#[test]
fn it_is_taken_out_when_no_list_can_be_written() {
    let w = on_no_list();
    typed_without_a_list(&w).expect(0, &["parser", "not protected any more"]);
    assert!(!text(&w).contains(KEY), "{}", text(&w));
}

/// Whether the list of protected projects still names it or not.
#[test]
fn it_is_taken_out_when_the_list_of_known_projects_is_broken() {
    for is_listed in [true, false] {
        let w = World::new(PLAIN);
        protect(&w).expect(0, &[]);
        if !is_listed {
            std::fs::remove_file(settings_file(&w)).unwrap();
        }
        crate::harness::write(&state(&w).join("projects.json"), "{");
        // Others may be left, so it is no success.
        let ran = typed(&w, ALL).expect(1, &["not protected any more", "could not be looked for"]);
        assert!(!text(&w).contains(KEY), "{}", text(&w));
        assert!(!ran.out.contains("may be left"), "{}", ran.out);
        assert_eq!(ran.out.matches("is no list of folders").count(), 1);
    }
}

/// Nobody hears of a success while the entry is still there.
#[test]
fn an_entry_that_cannot_be_taken_out_is_named() {
    let spoiled: [fn(&World); 2] = [
        |w| w.write(SETTINGS, &text(w).replacen('{', "{,", 1)),
        |w| {
            let (link, kept) = (w.root.join(SETTINGS), w.dir.path().join("kept.json"));
            std::fs::rename(&link, &kept).unwrap();
            symlink(&kept, &link).unwrap();
        },
    ];
    for spoil in spoiled {
        // Also when it cannot be put on the list of known projects.
        for known in ["[]", "{"] {
            let w = on_no_list();
            spoil(&w);
            crate::harness::write(&state(&w).join("projects.json"), known);
            let before = text(&w);
            typed(&w, ALL).expect(1, &["its entry stays", SETTINGS]);
            assert_eq!(text(&w), before);
        }
    }
}

/// `--all`, typed in another folder.
fn typed_elsewhere(w: &World) -> Ran {
    let mut command = w.program(w.dir.path(), &["machine", "unprotect", "--all"]);
    ran(&mut command)
}

/// It is on no list, and once its settings are repaired the next call has to find it from anywhere.
#[test]
fn one_that_refuses_and_is_on_no_list_is_known_from_then_on() {
    let w = on_no_list();
    let good = text(&w);
    w.write(SETTINGS, &good.replacen('{', "{,", 1));
    let ran = typed(&w, ALL).expect(1, &["its entry stays"]);
    assert!(!ran.out.contains("will not find it"), "{}", ran.out);
    w.write(SETTINGS, &good);
    typed_elsewhere(&w).expect(0, &["not protected any more"]);
    assert!(!text(&w).contains(KEY), "{}", text(&w));
}

/// The list of protected projects leads to it when the state folder is gone, so a project that refuses stays on it.
#[test]
fn one_that_refuses_stays_on_the_list_also_when_it_is_the_one_at_hand() {
    let w = World::new(PLAIN);
    protect(&w).expect(0, &[]);
    let (good, projects) = (text(&w), state(&w).join("projects.json"));
    w.write(SETTINGS, &good.replacen('{', "{,", 1));
    crate::harness::write(&projects, "{");
    typed(&w, ALL).expect(1, &["its entry stays", "Until then keep"]);
    assert!(super::is_listed(&w));

    // From another folder, and also when nothing but that list is left.
    std::fs::remove_dir_all(state(&w)).unwrap();
    typed_elsewhere(&w).expect(1, &["its entry stays"]);
    w.write(SETTINGS, &good);
    typed_elsewhere(&w).expect(0, &["not protected any more"]);
    assert!(!text(&w).contains(KEY) && !super::is_listed(&w));
}

/// It is on no list and cannot be put on one, and its settings refuse.
#[test]
fn an_entry_that_stays_is_no_success_when_no_list_can_be_written() {
    let w = on_no_list();
    w.write(SETTINGS, &text(&w).replacen('{', "{,", 1));
    let before = text(&w);
    let lost = "`--all` will not find it from another folder: ";
    typed_without_a_list(&w).expect(1, &["its entry stays", SETTINGS, lost]);
    assert_eq!(text(&w), before);
}

/// The usual line about the shared memory does not always get as far as this file.
#[test]
fn settings_that_cannot_be_read_are_named_whatever_else_is_wrong() {
    let w = World::new(PLAIN);
    protect(&w).expect(0, &[]);
    w.write(SETTINGS, &text(&w).replacen('{', "{,", 1));
    let ran = ran(w
        .program(&w.root, &["doctor"])
        .env("WAVE_FACTORY_SLICE", "no slice"));
    let said = memory(&ran);
    assert_eq!(said.len(), 1, "{}", ran.out);
    assert!(said[0].starts_with("note ") && said[0].contains(SETTINGS));
}
