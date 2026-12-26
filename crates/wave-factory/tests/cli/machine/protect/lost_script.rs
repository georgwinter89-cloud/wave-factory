//! The script that our entry names is gone: `doctor` says so first, and each of the two commands that it names repairs it.

use super::{KEY, SETTINGS, protect, script, settings_file, text, through, unprotect};
use crate::harness::{PLAIN, Ran, World};
use crate::machine::{PROGRAM, ran};
use std::os::unix::fs::PermissionsExt;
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
    assert!(said.len() == 1 && said[0].starts_with("note "), "{said:?}");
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
