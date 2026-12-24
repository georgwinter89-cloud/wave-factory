//! What a record says of a program that a test ended, with a program that rustc has built.

use super::{WAVE, folder, only, sums};
use crate::harness::{World, finish_within, spawn};
use crate::machine::{cargo, package, protected};
use serde_json::{Value, json};

const LIB: &str = "#[test]\nfn a_good() {\n    println!(\"it is\\nok\");\n}\n\n\
                   #[test]\nfn b_aborts() {\n    println!(\"words\");\n    std::process::abort();\n}\n\n\
                   #[test]\nfn c_never() {}\n";

fn record(w: &World, line: &str, threads: Option<&str>) -> Value {
    let mut command = cargo(w, line);
    command.env("WAVE_FACTORY_WAVE", WAVE);
    match threads {
        Some(n) => command.env("RUST_TEST_THREADS", n),
        None => command.env_remove("RUST_TEST_THREADS"),
    };
    finish_within(spawn(&mut command), 120).expect(101, &["signal: 6"]);
    let record = only(w);
    std::fs::remove_dir_all(folder(w)).unwrap();
    record
}

#[test]
fn with_one_thread_the_record_names_the_test_that_ended_the_program() {
    let w = protected("");
    package(&w.root, &[("src/lib.rs", LIB)]);
    let line = "cargo test --lib -- --test-threads";
    for (args, threads) in [
        (format!("{line}=1"), None),
        (format!("{line} 1 --nocapture"), Some("4")),
        ("cargo test --lib".into(), Some("1")),
    ] {
        let record = record(&w, &args, threads);
        assert_eq!(record["running"], json!(["b_aborts"]), "{args}");
        assert_eq!(record["total"], 3, "{args}");
        assert_eq!(sums(&record), json!([1, 0, 0, true, 134]), "{args}");
    }
    // The program did not say it, so nobody does.
    for (args, threads) in [
        (format!("{line}=2"), Some("1")),
        (format!("{line}=1 -q"), None),
    ] {
        let record = record(&w, &args, threads);
        assert_eq!(record["running"], json!([]), "{args}");
        assert_eq!(record["total"], 3, "{args}");
    }
}
