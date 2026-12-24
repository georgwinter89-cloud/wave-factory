use super::*;

fn words(line: &str) -> Vec<OsString> {
    line.split(' ').map(OsString::from).collect()
}

#[test]
fn a_question_is_told_from_a_build() {
    for question in [
        "rustc -vV",
        "clippy-driver rustc -vV",
        "rustc - --crate-name ___ --print=file-names --crate-type bin",
        "rustc --print cfg",
        "rustc --print=sysroot",
    ] {
        assert!(asks_only(&words(question)), "{question}");
    }
    for build in [
        "rustc --crate-name parser src/lib.rs",
        "clippy-driver rustc --crate-name parser src/lib.rs",
        "rustc --crate-name parser --print native-static-libs src/lib.rs",
        "rustc @/home/alice/parser/args",
        "rustc --crate-name=probe -",
    ] {
        assert!(!asks_only(&words(build)), "{build}");
    }
    assert_eq!(
        crate_name(&words("rustc --crate-name=probe -")).unwrap(),
        "probe"
    );
}

#[test]
fn a_killed_program_hears_which_memory_ran_out() {
    let ends = |killed, at_limit| Ends { killed, at_limit };
    let why = |after| why_killed(ends(2, 5), after);
    assert_eq!(why(ends(2, 5)), None, "somebody else killed it");
    assert_eq!(why(ends(2, 6)), None);
    assert!(
        why(ends(3, 6))
            .unwrap()
            .contains("the shared memory limit. The code")
    );
    assert!(why(ends(3, 5)).unwrap().contains("the whole computer"));
}

#[test]
fn what_cargo_run_starts_is_told_from_a_test() {
    let dir = std::env::temp_dir().join(format!("wave-factory-slot-{}", std::process::id()));
    let built = dir.join("my project/target/debug");
    std::fs::create_dir_all(built.join("examples")).unwrap();
    std::fs::write(built.join(".cargo-lock"), "").unwrap();
    for (path, runs) in [
        ("server", true),
        ("examples/server", true),
        ("examples/server-49278ba82886ae27", false),
        ("deps/server-49278ba82886ae27", false),
        ("deps/server", false),
    ] {
        assert_eq!(is_built_to_run(&built.join(path)), runs, "{path}");
    }
    assert!(!is_built_to_run(&dir.join("rustdoctestGGVm3C/rust_out")));
    std::fs::remove_dir_all(dir).unwrap();
}
