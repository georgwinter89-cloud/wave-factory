//! `machine`, `machine set`, what `doctor` says, and part B of the gate.

use super::{holds, list, protected, ran, settings_file, shell, shows};
use crate::harness::{PLAIN, World, finish, write};

#[test]
fn the_listing_has_one_line_for_each_thing() {
    let w = protected("memory_gb = 3\nslots = 7\nreserve_gb = 1");
    let out = w.run(&["machine"]).expect(0, &[]).out;
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 5, "{out}");
    assert!(lines[0].starts_with("limit: 3.0 GB"), "{out}");
    assert_eq!(lines[1], "used: nothing");
    assert!(
        lines[2].contains(" free of ") && lines[2].contains("below 1.0 GB"),
        "{out}"
    );
    assert_eq!(lines[3], "slots: 7, 0 held, 0 waiting");
    let project = format!("project: parser, protected, {}", w.root.display());
    assert_eq!(lines[4], project);
}

#[test]
fn a_change_is_written_and_what_cannot_be_is_refused() {
    let w = protected("slots = 7");
    w.run(&["machine", "set", "--memory-gb", "4", "--reserve-gb", "0"])
        .expect(0, &["wrote ", "from the next command"]);
    let text = std::fs::read_to_string(settings_file(&w)).unwrap();
    for line in [
        "memory_gb = 4",
        "slots = 7",
        "reserve_gb = 0",
        "[[project]]",
    ] {
        assert!(text.contains(line), "{text}");
    }
    w.run(&["machine", "set"]).expect(2, &["nothing to set"]);
    w.run(&["machine", "set", "--memory-gb", "900000"])
        .expect(1, &["this computer has only"]);
    w.run(&["machine", "set", "--slots", "5000"])
        .expect(1, &["1024 at most"]);
    for args in [
        &["machine", "set", "--slots", "1"][..],
        &["machine", "protect", "."],
        &["machine", "unprotect", "."],
    ] {
        w.run_as_agent(&w.root, args)
            .expect(1, &["the desk's alone", "build PA"]);
    }
    assert_eq!(std::fs::read_to_string(settings_file(&w)).unwrap(), text);
    w.run_as_agent(&w.root, &["machine"])
        .expect(0, &["slots: 7"]);
}

#[test]
fn doctor_says_whether_the_project_is_protected_and_names_a_broken_file() {
    let w = World::new(PLAIN);
    w.run(&["doctor"]).expect(
        0,
        &[
            "note    shared memory: this project is not protected",
            "machine protect",
            "ok      slots: ",
        ],
    );
    list(&w, "");
    w.run(&["doctor"])
        .expect(0, &["on the list of protected ones, but", "has no entry"]);
    w.run(&["machine", "protect", "."]).expect(0, &[]);
    w.run(&["doctor"]).expect(
        0,
        &["note    shared memory: this shell is not in the shared slice"],
    );
    write(&settings_file(&w), "");
    w.run(&["doctor"])
        .expect(0, &["has the entry, but the project is not on the list"]);
    write(&settings_file(&w), "slot = 3\n");
    w.run(&["doctor"])
        .expect(2, &["missing machine.toml: ", "slot", "the defaults hold"]);
    w.run(&["machine"]).expect(2, &["machine.toml", "slot"]);
}

#[test]
fn the_gate_uses_the_queue_and_part_b_names_who_else_builds() {
    let w = protected("");
    let seen = "echo wrapper=$RUSTC_WRAPPER project=$WAVE_FACTORY_PROJECT";
    let steps = format!(
        "[project]\nname = \"parser\"\n[gate]\nmin_free_gb = 0\n[[gate.a]]\nname = \"a\"\nrun = \"{seen}; exit 1\"\n\
         [[gate.b]]\nname = \"b\"\nrun = \"true\"\n"
    );
    w.write("wave-factory.toml", &steps);
    w.commit("Another gate");
    // A red step shows its output.
    let wrapper = format!("run/wave-factory/rustc-slot project={}", w.root.display());
    w.run(&["gate", "a", "--wave", "001-parser"])
        .expect(1, &[&wrapper]);
    let quiet = w.run(&["gate", "b", "--wave", "001-parser"]).expect(0, &[]);
    assert!(!quiet.out.contains("not quiet"), "{}", quiet.out);

    let (holder, go) = holds(&w, "build LX");
    shows(&w, &["holds: parser, build LX: sh (pid"]);
    w.run(&["gate", "b", "--wave", "001-parser"]).expect(
        0,
        &["the computer is not quiet", "parser, build LX: sh", "GREEN"],
    );
    std::fs::write(go, "").unwrap();
    finish(holder).expect(0, &[]);

    // One that is not on the list has a gate as before.
    write(&settings_file(&w), "");
    w.run(&["gate", "a", "--wave", "001-parser"])
        .expect(1, &["wrapper= project=\n"]);
    ran(&mut shell(&w, "true")).expect(0, &[]);
}

#[test]
fn the_example_in_the_documents_is_valid_and_every_key_is_explained() {
    let docs = include_str!("../../../../../docs/config.md");
    let section = docs.split_once("\n# machine.toml\n").unwrap().1;
    let example = section.split("```text\n").nth(1).unwrap();
    let example = example.split("```").next().unwrap();
    let w = World::new(PLAIN);
    write(&settings_file(&w), example);
    w.run(&["machine"]).expect(0, &["below 2.0 GB free"]);
    let settings = wave_factory::machine::Settings::default();
    let keys = serde_json::to_value(settings).unwrap();
    for key in keys.as_object().unwrap().keys() {
        assert!(example.contains(&format!("{key} = ")), "{key}");
        assert!(section.contains(&format!("| `{key}` | ")), "{key}");
    }
    assert!(example.contains("[[project]]"));
}
