use crate::harness::{PLAIN, REDS_HEAD, World, finish, pid_in};

const ROWS: &str = "| `lexer::slow` | timed out | load | alice | 2026-01-02 | 2026-01-05 | 001-parser | open |\n\
                    | `lexer::old` | want a \\| b | bug | alice | 2026-01-02 | 2026-01-05 | 2026-02-01 | closed |\n\
                    | `writer::flush` | broken pipe | race | alice | 2026-01-02 | 2026-01-05 | 9999-01-01 | open |\n";

fn world(rows: &str) -> World {
    let w = World::new(PLAIN);
    w.write("factory/KNOWN-REDS.md", &format!("{REDS_HEAD}{rows}"));
    w
}

#[test]
fn the_open_rows_are_listed() {
    let w = world(ROWS);
    for args in [&["reds"][..], &["reds", "list"]] {
        let ran = w
            .run(args)
            .expect(0, &["lexer::slow", "writer::flush", "2 open, 1 closed"]);
        assert!(!ran.out.contains("lexer::old"));
    }
}

#[test]
fn check_names_line_and_error() {
    world(ROWS)
        .run(&["reds", "check"])
        .expect(0, &["GREEN: factory/KNOWN-REDS.md: 3 rows"]);
    let bad = ROWS.replace("| race |", "| flaky |");
    let ran = world(&bad)
        .run(&["reds", "check"])
        .expect(1, &["factory/KNOWN-REDS.md:7: class \"flaky\""]);
    assert_eq!(
        ran.last_line(),
        "RED: factory/KNOWN-REDS.md: 1 error",
        "{}",
        ran.out
    );
    let w = world("");
    std::fs::remove_file(w.root.join("factory/KNOWN-REDS.md")).unwrap();
    w.run(&["reds", "check"]).expect(1, &["wave-factory init"]);
}

#[test]
fn a_row_is_overdue_after_its_date_or_its_merged_wave() {
    let w = world(ROWS);
    w.run(&["reds", "overdue"])
        .expect(0, &["no known red is overdue"]);
    w.commit("Reds");
    w.git(
        &w.root,
        &[
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "Merge the parser",
            "-m",
            "Wave: 001-parser",
        ],
    );
    let ran = w
        .run(&["reds", "overdue"])
        .expect(1, &["lexer::slow", "1 overdue"]);
    assert!(!ran.out.contains("writer::flush"));
    w.write(
        "factory/KNOWN-REDS.md",
        &format!("{REDS_HEAD}{}", ROWS.replace("9999-01-01", "2026-01-06")),
    );
    w.run(&["reds", "overdue"])
        .expect(1, &["writer::flush", "2 overdue"]);
}

#[test]
fn three_greens_mean_load_and_one_red_means_real() {
    let w = world("");
    w.run(&["reds", "rerun", "sh", "-c", "echo x >> runs"])
        .expect(0, &["load: green 3 of 3"]);
    assert_eq!(
        std::fs::read_to_string(w.root.join("runs")).unwrap(),
        "x\nx\nx\n"
    );
    // Red the second time only.
    let script = "echo x >> count; [ $(wc -l < count) != 2 ]";
    w.run(&["reds", "rerun", "sh", "-c", script])
        .expect(1, &["real: green only 2 of 3"]);
    w.run(&["reds", "rerun", "--", "false"])
        .expect(1, &["green only 0 of 3"]);
}

#[test]
fn without_a_test_there_is_no_verdict() {
    let w = world("");
    w.run(&["reds", "rerun", "no-such-program"])
        .expect(2, &["no verdict"]);
    w.run(&["reds", "rerun", "echo", "running 0 tests"])
        .expect(2, &["ran no test at all"]);
}

/// With a real harness: a test that would fail, but is ignored, must not be called green.
#[test]
fn an_ignored_test_gives_no_verdict() {
    let w = world("");
    w.write(
        "Cargo.toml",
        "[package]\nname = \"parser\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    w.write(
        "src/lib.rs",
        "#[test]\n#[ignore]\nfn slow() {\n    panic!(\"a real bug\");\n}\n",
    );
    let rerun = ["reds", "rerun", "cargo", "test", "--offline", "slow"];
    w.run(&rerun).expect(2, &["ran no test at all"]);
    w.run(&[&rerun[..], &["--", "--ignored"]].concat())
        .expect(1, &["real: green only 0 of 3"]);
}

#[test]
fn cargo_that_gives_up_before_a_test_gives_no_verdict() {
    let w = world("");
    w.write(
        "Cargo.toml",
        "[package]\nname = \"parser\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    let test = ["reds", "rerun", "nice", "cargo", "test", "--offline"];
    w.write("src/lib.rs", "pub fn parse() -> u8 {}\n");
    w.run(&test).expect(2, &["could not compile", "no verdict"]);
    w.write("src/lib.rs", "#[test]\nfn t() {\n    panic!();\n}\n");
    w.run(&["reds", "rerun", "cargo", "tset"])
        .expect(2, &["no verdict"]);
    w.run(&test).expect(1, &["real: green only 0 of 3"]);
}

#[test]
fn a_rerun_waits_for_the_gate() {
    let w = World::new(
        "[[gate.a]]\nname = \"t\"\nrun = \"echo $$ > target/pid; sleep 0.5; touch target/done\"\n",
    );
    std::fs::create_dir(w.root.join("target")).unwrap();
    let gate = w.start(&["gate", "a", "--wave", "001-parser"]);
    pid_in(&w.root.join("target/pid"));
    w.run(&["reds", "rerun", "test", "-e", "target/done"])
        .expect(0, &["waiting for the gate", "load"]);
    finish(gate).expect(0, &[]);
}
