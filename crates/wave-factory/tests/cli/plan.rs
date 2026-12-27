use crate::harness::{PLAIN, World, commands_told, lane, wave_file};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const RICH: &str = "[wave]\njobs = 4\nscout_model = \"haiku\"\n[[lens]]\nkey = \"grammar\"\ntext = \"Compare with the grammar\"\n\
                    [[device]]\nname = \"board\"\nnote = \"on the shelf\"\n\
                    [[program]]\nname = \"Blender\"\nnote = \"bakes the models\"\ncommand = \"blender-5\"\n[[gate.b]]\nname = \"slow\"\nrun = \"true\"\n";

/// Every field with its path, `lanes[].id`.
fn fields(value: &Value, at: &str, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                let path = if at.is_empty() {
                    key.clone()
                } else {
                    format!("{at}.{key}")
                };
                fields(inner, &path, found);
                found.insert(path);
            }
        }
        Value::Array(list) => list
            .iter()
            .for_each(|inner| fields(inner, &format!("{at}[]"), found)),
        _ => {}
    }
}

#[test]
fn the_arguments_have_exactly_the_fields_of_the_sample() {
    let w = World::new(&format!("{PLAIN}{RICH}"));
    w.write("factory/SPEC.md", "## Pages\n- S1 [fixed] One page.\n");
    let mut second = lane("PB", "docs/");
    second["spec"] = json!(["S1"]);
    second["after"] = json!("PA");
    second["shared"] = json!(["Cargo.toml"]);
    let ran = w
        .plan_file(&wave_file(
            "001-parser",
            "full",
            vec![lane("PA", "src/"), second],
        ))
        .expect(0, &[]);
    let args: Value = serde_json::from_str(&ran.out)
        .expect("standard output holds the arguments and nothing else");
    let sample: Value =
        serde_json::from_str(include_str!("../../../../plugin/tests/args-sample.json")).unwrap();
    let (mut have, mut want) = (BTreeSet::new(), BTreeSet::new());
    fields(&args, "", &mut have);
    fields(&sample, "", &mut want);
    if cfg!(target_os = "macos") {
        assert_eq!(args["system"], "macos");
        assert!(have.remove("system"));
    } else {
        assert!(args.get("system").is_none());
    }
    assert_eq!(have, want);
}

/// The other side of the contract: the workflow script takes the very bytes this program prints.
#[test]
fn the_workflow_accepts_what_is_printed_and_starts_as_many_agents() {
    let accepts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin/tests/accepts.mjs");
    // The ids that the script's fake agents know.
    let lanes = [("PA", "src/a.rs"), ("FE", "src/b.rs"), ("RE", "src/c.rs")];
    for (size, lanes) in [("small", &lanes[..1]), ("lean", &lanes), ("full", &lanes)] {
        let w = World::new(&format!("{PLAIN}{RICH}"));
        let ran = w.plan("001-parser", size, lanes).expect(0, &[]);
        let mut node = Command::new("node")
            .arg(&accepts)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the tests need Node");
        let mut args = node.stdin.take().unwrap();
        args.write_all(ran.out.as_bytes()).unwrap();
        drop(args);
        let out = node.wait_with_output().unwrap();
        assert!(out.status.success(), "{size}: the script refuses the plan");
        let said = String::from_utf8(out.stdout).unwrap();
        let agents = said.split_whitespace().nth(1).unwrap();
        let least = format!("agents: at least {agents} ");
        assert!(ran.err.contains(&least), "{size}: {said}{}", ran.err);
    }
}

/// The checkers for upkeep get the file of the base, as every agent gets the build rules. The desk hears what differs from the
/// one in its checkout, committed or not.
#[test]
fn the_upkeep_file_is_that_of_the_base() {
    const FILE: &str = "factory/UPKEEP.md";
    const POINTS: &str = "# Upkeep\n\nHow to look.\n\n1. **a.** x\n2. **b.** x\n3. **c.** x\n";
    let w = World::new(PLAIN);
    let planned = || {
        let ran = w.plan("001-parser", "small", &[("PA", "src/")]);
        let ran = ran.expect(0, &[]);
        let args: Value = serde_json::from_str(&ran.out).unwrap();
        (args["has_upkeep"].clone(), args["base"].clone(), ran.err)
    };
    let (has, _, err) = planned();
    assert_eq!(has, false);
    assert!(err.contains(&format!("the project has no {FILE}")), "{err}");
    w.write(FILE, POINTS);
    let (has, _, err) = planned();
    assert_eq!(has, false);
    assert!(err.contains(&format!("{FILE} is not in the base")), "{err}");

    let base = w.commit("Agree on what to look for");
    let (has, _, err) = planned();
    assert_eq!(has, true);
    assert!(!err.contains("UPKEEP"), "they are the same: {err}");
    let here = |text: &str, what: &str| {
        w.write(FILE, text);
        let (has, at, err) = planned();
        assert_eq!((has, at), (json!(true), json!(base)));
        let note = format!(
            "{FILE} here is not the one of the base {}, which holds for the whole wave: {what}. ",
            &base[..12]
        );
        assert!(err.contains(&note), "{err}");
    };
    let other = POINTS
        .replace("1. **a.** x\n", "")
        .replace("c.** x", "c.** y");
    here(
        &format!("{other}5. **d.** x\n"),
        "new: point 5; gone: point 1; changed: point 3",
    );
    here(
        &POINTS.replace("How", "Where"),
        "other words or groups around the same points",
    );
    // A later commit moves the wave only when `base` is named anew; here it is the newest commit of main.
    w.commit("Look elsewhere");
    let mut wave = wave_file("001-parser", "small", vec![lane("PA", "src/")]);
    wave["base"] = json!(base);
    let ran = w.plan_file(&wave).expect(0, &["the same points"]);
    let args: Value = serde_json::from_str(&ran.out).unwrap();
    let told = commands_told(&args.to_string());
    let shows: BTreeSet<&String> = told.iter().filter(|c| c.contains("UPKEEP")).collect();
    let [command] = shows.into_iter().collect::<Vec<_>>()[..] else {
        panic!("one command: {told:?}");
    };
    let mut shell = Command::new("sh");
    shell.args(["-c", command]).current_dir("/");
    w.prepare(&mut shell);
    let out = shell.output().unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), POINTS, "{command}");
}

#[test]
fn everything_is_filled_in() {
    let w = World::new(&format!("{PLAIN}{RICH}"));
    let ran = w
        .plan(
            "001-parser",
            "lean",
            &[("PA", "src/a.rs"), ("PB", "src/b.rs")],
        )
        .expect(0, &[]);
    let args: Value = serde_json::from_str(&ran.out).unwrap();
    assert_eq!(args["base"], w.git(&w.root, &["rev-parse", "main"]));
    assert_eq!(args["lanes"][1]["branch"], "lane/PB-001-parser");
    assert_eq!(
        args["lanes"][1]["worktree"],
        w.worktree("001-parser", "PB").display().to_string()
    );
    assert_eq!(args["lanes"][0]["after"], Value::Null);
    let joined = w.worktree("001-parser", "IN").display().to_string();
    assert_eq!(
        args["integrator"],
        json!({ "id": "IN", "branch": "int/001-parser", "worktree": joined })
    );
    assert_eq!(
        args["project"]["factory"],
        w.root.join("factory").display().to_string()
    );
    assert_eq!(
        (args["jobs"].as_u64(), args["scout_model"].as_str()),
        (Some(4), Some("haiku"))
    );
    assert_eq!(args["has_gate_b"], true);
    // How it is called is nothing for an agent.
    let programs = json!([{ "name": "Blender", "note": "bakes the models" }]);
    assert_eq!(args["programs"], programs);
    let stored = std::fs::read_to_string(w.state().join("results/001-parser/wave.json")).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&stored).unwrap(), args);
    assert!(
        ran.err.contains("PA") && ran.err.contains("agents: at least 8"),
        "{}",
        ran.err
    );
}

#[test]
fn the_size_of_the_config_counts_when_the_wave_names_none() {
    let w = World::new(PLAIN);
    let mut wave = wave_file("001-parser", "", vec![lane("PA", "src/")]);
    wave.as_object_mut().unwrap().remove("size");
    let ran = w.plan_file(&wave).expect(0, &["at least 2", "at most 4"]);
    let args: Value = serde_json::from_str(&ran.out).unwrap();
    assert_eq!(
        (args["size"].as_str(), &args["integrator"]),
        (Some("small"), &Value::Null)
    );
}

#[test]
fn lanes_in_one_area_share_its_ports_out() {
    let w = World::new(PLAIN);
    let config = std::fs::read_to_string(w.root.join("wave-factory.toml")).unwrap();
    let with = |ports: &str| {
        config.replace(
            "paths = [\"src/\"]",
            &format!("paths = [\"src/\"]\nports = {ports}"),
        )
    };
    w.write("wave-factory.toml", &with("[20000, 20099]"));
    let lanes = [("PA", "src/a.rs"), ("PB", "src/b.rs")];
    let args: Value =
        serde_json::from_str(&w.plan("001-parser", "lean", &lanes).expect(0, &[]).out).unwrap();
    assert_eq!(args["lanes"][0]["ports"], json!([[20000, 20049]]));
    assert_eq!(args["lanes"][1]["ports"], json!([[20050, 20099]]));
    w.write("wave-factory.toml", &with("[20000, 20000]"));
    w.plan("001-parser", "lean", &lanes)
        .expect(1, &["share the area core", "fewer ports"]);
}

#[test]
fn each_error_has_its_own_message() {
    let w = World::new(PLAIN);
    let two = |change: &dyn Fn(&mut Value)| {
        let mut wave = wave_file(
            "001-parser",
            "lean",
            vec![lane("PA", "src/a.rs"), lane("PB", "src/b.rs")],
        );
        change(&mut wave);
        wave
    };
    let cases: [(Value, &str); 14] = [
        (
            two(&|w| w["lanes"][0]["areas"] = json!(["net"])),
            "the area \"net\", which wave-factory.toml does not have",
        ),
        (
            two(&|w| w["lanes"][0]["areas"] = json!([])),
            "lane PA works in no area",
        ),
        (
            two(&|w| w["lanes"][1]["owned"] = json!(["src/"])),
            "PA and PB both own src/a.rs",
        ),
        (
            two(&|w| w["lanes"][1]["owned"] = json!([])),
            "PB owns no path",
        ),
        (
            two(&|w| w["lanes"][1]["owned"] = json!(["../x"])),
            "leaves the project",
        ),
        (
            two(&|w| w["lanes"][1]["id"] = json!("PA")),
            "the lane id PA is there twice",
        ),
        (
            two(&|w| w["lanes"][1]["id"] = json!("IN")),
            "the integrator's",
        ),
        (
            two(&|w| w["lanes"][1]["id"] = json!("p")),
            "2 to 4 capitals",
        ),
        (
            two(&|w| w["lanes"][1]["after"] = json!("PC")),
            "\"PC\", which is no lane",
        ),
        (
            two(&|w| {
                w["lanes"][0]["after"] = json!("PB");
                w["lanes"][1]["after"] = json!("PA");
            }),
            "in a circle: PA after PB after PA",
        ),
        (
            two(&|w| w["size"] = json!("small")),
            "size small has exactly one lane",
        ),
        (
            two(&|w| w["wave"] = json!("New Parser")),
            "the wave name \"New Parser\"",
        ),
        (
            two(&|w| w["base"] = json!("nowhere")),
            "base: \"nowhere\" is no commit",
        ),
        (
            two(&|w| w["lanes"][0]["text"] = json!(" ")),
            "PA has no text",
        ),
    ];
    for (wave, message) in cases {
        let ran = w
            .plan_file(&wave)
            .expect(1, &["the wave cannot start", message]);
        assert_eq!(ran.out, "", "nothing for the workflow");
        assert_eq!(
            ran.err.lines().count(),
            2,
            "one error, one line: {}",
            ran.err
        );
    }
    assert!(
        !w.state().join("results").exists(),
        "a refused plan is not stored"
    );
}

#[test]
fn all_errors_come_at_once_and_a_field_that_is_not_known_is_named() {
    let w = World::new(PLAIN);
    let mut wave = wave_file(
        "001-parser",
        "small",
        vec![lane("PA", "src/"), lane("PA", "src/")],
    );
    w.plan_file(&wave)
        .expect(1, &["exactly one lane", "there twice", "both own"]);
    wave["lanes"][0]["own"] = json!("src/");
    w.plan_file(&wave).expect(2, &["unknown field `own`"]);
}

#[test]
fn a_shared_file_may_be_in_two_lanes() {
    let w = World::new(PLAIN);
    let (mut a, mut b) = (lane("PA", "src/"), lane("PB", "src/lib.rs"));
    a["shared"] = json!(["src/lib.rs"]);
    w.plan_file(&wave_file("001-parser", "lean", vec![a.clone(), b.clone()]))
        .expect(1, &["both own src/lib.rs"]);
    b["shared"] = json!(["src/lib.rs"]);
    w.plan_file(&wave_file("001-parser", "lean", vec![a, b]))
        .expect(0, &["shares src/lib.rs"]);
}

#[test]
fn a_used_name_is_refused_but_planning_again_is_not() {
    let w = World::new(PLAIN);
    let plan = |wave| w.plan(wave, "small", &[("PA", "src/")]);
    plan("001-parser").expect(0, &[]);
    plan("001-parser").expect(0, &[]);
    w.git(&w.root, &["branch", "lane/PA-001-parser"]);
    plan("001-parser").expect(1, &["used already", "lane/PA-001-parser"]);
    // A name that only ends like a used one is free.
    plan("parser").expect(0, &[]);
    w.git(&w.root, &["branch", "int/002-lexer"]);
    plan("002-lexer").expect(1, &["used already", "int/002-lexer"]);
    w.run(&["gate", "a", "--wave", "003-writer"]).expect(0, &[]);
    plan("003-writer").expect(1, &["a gate ran for it"]);
    w.git(
        &w.root,
        &[
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "Merge the fast parser",
            "-m",
            "Wave: 004-fast",
        ],
    );
    plan("004-fast").expect(1, &["it is merged"]);
}

#[test]
fn a_base_without_the_config_is_refused() {
    let w = World::empty();
    w.git(&w.root, &["init", "--quiet"]);
    w.write("src/lib.rs", "");
    w.commit("No config yet");
    w.write(
        "wave-factory.toml",
        "[project]\nname = \"parser\"\n[areas.core]\npaths = [\"src/\"]\n",
    );
    w.plan("001-parser", "small", &[("PA", "src/")])
        .expect(1, &["has no wave-factory.toml", "commit it first"]);
}
