use crate::harness::World;

fn world(steps: &[(&str, &str)]) -> World {
    let steps: Vec<String> = steps
        .iter()
        .map(|(name, run)| format!("[[precheck]]\nname = \"{name}\"\nrun = '''{run}'''\n"))
        .collect();
    World::new(&steps.concat())
}

#[test]
fn the_last_line_is_green_or_red() {
    let ran = world(&[("one", "true"), ("two", "echo fine")])
        .run(&["precheck"])
        .expect(0, &["fine"]);
    assert!(ran.last_line().starts_with("GREEN: "), "{}", ran.out);

    let w = world(&[("one", "exit 3"), ("two", "echo still runs")]);
    let ran = w.run(&["precheck"]).expect(1, &["still runs", "exit 3"]);
    assert!(
        ran.last_line().starts_with("RED: precheck: one"),
        "{}",
        ran.out
    );
}

#[test]
fn a_warning_is_red() {
    let ran = world(&[("lint", "echo 'warning: unused variable: x' >&2")])
        .run(&["precheck"])
        .expect(1, &[]);
    assert!(ran.last_line().contains("lint (1 warning)"), "{}", ran.out);
}

#[test]
fn nothing_to_run_is_not_green() {
    World::new("")
        .run(&["precheck"])
        .expect(2, &["no [[precheck]]"]);
}

/// The one test with a real compiler: what cargo prints for an unused variable is what the counter must count, also
/// when cargo only repeats it from its cache.
#[test]
fn cargos_own_warnings_are_counted() {
    let w = world(&[(
        "check",
        "CARGO_TERM_PROGRESS_WHEN=never cargo check --offline",
    )]);
    w.write(
        "Cargo.toml",
        "[package]\nname = \"parser\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    w.write(
        "src/lib.rs",
        "pub fn parse() {\n    let unused = 1;\n    let other = 2;\n}\n",
    );
    for _ in 0..2 {
        let ran = w.run(&["precheck"]).expect(1, &["unused variable"]);
        assert!(
            ran.last_line().contains("check (2 warnings)"),
            "{}",
            ran.out
        );
    }
    w.write("src/lib.rs", "pub fn parse() {}\n");
    w.run(&["precheck"]).expect(0, &["GREEN"]);
}

#[test]
fn an_agent_runs_it_in_its_worktree() {
    let w = world(&[("where", "pwd")]);
    w.run(&["worktree", "add", "PA", "001-parser", "main"])
        .expect(0, &[]);
    let lane = w.worktree("001-parser", "PA");
    w.run_as_agent(&lane, &["precheck"])
        .expect(0, &["parser-wt/001-parser-PA"]);
}
