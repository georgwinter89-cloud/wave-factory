//! The points of factory/SPEC.md that a wave builds, and the lanes that the owner took out of it.

use crate::harness::{PLAIN, World, lane, wave_file};
use serde_json::{Value, json};

const WAVE: &str = "001-parser";
const SPEC: &str = "# Spec\n\n## Pages\n- S1 [fixed, built] One page\n  for each file.\n- S2 [open] Into `site`.\n\
                    - S3 [fixed] And when it is there?\n  Answer (2027-03-04): it asks\n";

fn building(id: &str, owned: &str, points: &[&str]) -> Value {
    let mut lane = lane(id, owned);
    lane["spec"] = json!(points);
    lane
}

fn off(mut lane: Value) -> Value {
    lane["off"] = json!(true);
    lane
}

fn after(mut lane: Value, id: &str) -> Value {
    lane["after"] = json!(id);
    lane
}

fn world() -> World {
    let w = World::new(PLAIN);
    // Not committed: the owner may just have switched a point.
    w.write("factory/SPEC.md", SPEC);
    w
}

#[test]
fn a_lane_gets_the_texts_of_its_points() {
    let w = world();
    let lanes = vec![
        building("PA", "src/a.rs", &["S3", "S1"]),
        lane("PB", "src/b.rs"),
    ];
    let ran = w.plan_file(&wave_file(WAVE, "lean", lanes)).expect(
        0,
        &[
            "builds S3, S1",
            "no point of factory/SPEC.md is named in `spec` of: PB",
        ],
    );
    let args: Value = serde_json::from_str(&ran.out).unwrap();
    assert_eq!(
        args["lanes"][0]["points"],
        json!([
            { "id": "S3", "text": "And when it is there?\nAnswer (2027-03-04): it asks" },
            { "id": "S1", "text": "One page\nfor each file." },
        ])
    );
    assert_eq!(args["lanes"][1]["points"], json!([]));
    let stored = std::fs::read_to_string(w.state().join("results/001-parser/wave.json")).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&stored).unwrap(), args);
}

/// A lane's worktree holds the file as it was when the lane began, or not at all.
#[test]
fn the_points_come_from_the_main_checkout() {
    let w = world();
    w.run(&["worktree", "add", "PA", "000-before", "main"])
        .expect(0, &[]);
    let folder = w.worktree("000-before", "PA");
    assert!(!folder.join("factory/SPEC.md").exists());
    let wave = wave_file(WAVE, "small", vec![building("PA", "src/", &["S1"])]);
    let file = w.root.join("wave.json");
    crate::harness::write(&file, &wave.to_string());
    let plan = || w.run_in(&folder, &["plan", file.to_str().unwrap()]);
    plan().expect(0, &["builds S1"]);
    // An old copy in which the point is still fixed does not count.
    crate::harness::write(&folder.join("factory/SPEC.md"), SPEC);
    w.write("factory/SPEC.md", &SPEC.replace("S1 [fixed", "S1 [open"));
    plan().expect(1, &["S1, which is open"]);
}

#[test]
fn a_wave_that_would_build_an_open_or_unknown_point_does_not_start() {
    let w = world();
    let plan = |points: &[&str]| {
        w.plan_file(&wave_file(
            WAVE,
            "small",
            vec![building("PA", "src/", points)],
        ))
    };
    let one = |points: &[&str], words: &[&str]| {
        let ran = plan(points).expect(1, words);
        assert_eq!(
            (ran.out.as_str(), ran.err.lines().count()),
            ("", 2),
            "{}",
            ran.err
        );
    };
    one(
        &["S1", "S2"],
        &[
            "S2, which is open: \"Into `site`.\"",
            "The owner decides it, in the chat or in the viewer",
        ],
    );
    one(
        &["S4"],
        &["lane PA builds S4, which factory/SPEC.md does not have"],
    );
    one(&["7"], &["want S and a number"]);
    assert!(!w.state().join("results").exists(), "nothing is stored");
    w.write("factory/SPEC.md", &SPEC.replace("S2 [open]", "S2 [fixed]"));
    plan(&["S1", "S2"]).expect(0, &[]);
    // One of another form is named once, as such.
    w.write("factory/SPEC.md", &SPEC.replace("S2 [open]", "S2 [maybe]"));
    one(&["S2"], &["factory/SPEC.md:6: want `- S<number>"]);
    std::fs::remove_file(w.root.join("factory/SPEC.md")).unwrap();
    one(&["S1"], &["there is no factory/SPEC.md"]);
    let ran = plan(&[]).expect(0, &[]);
    assert!(!ran.err.contains("SPEC.md"), "{}", ran.err);
}

/// Only what it would do beside the others does not count for a lane that is off.
#[test]
fn a_lane_that_is_off_is_not_in_the_wave() {
    let w = world();
    let config = std::fs::read_to_string(w.root.join("wave-factory.toml")).unwrap();
    let ports = "paths = [\"src/\"]\nports = [20000, 20099]";
    w.write(
        "wave-factory.toml",
        &config.replace("paths = [\"src/\"]", ports),
    );
    // The same path, an open point, and the second lane of a small wave.
    let out = off(building("PB", "src/", &["S2"]));
    let lanes = vec![
        building("PA", "src/", &["S1"]),
        out,
        off(after(lane("PC", "x"), "PB")),
    ];
    let ran = w
        .plan_file(&wave_file(WAVE, "small", lanes))
        .expect(0, &["PB    A lane (off", "PC    A lane (off", "at least 2"]);
    assert!(!ran.err.contains("is named in `spec` of"), "{}", ran.err);
    let args: Value = serde_json::from_str(&ran.out).unwrap();
    assert_eq!(args["lanes"].as_array().unwrap().len(), 1);
    assert_eq!(args["lanes"][0]["id"], "PA");
    assert_eq!(args["lanes"][0]["ports"], json!([[20000, 20099]]));
}

#[test]
fn a_lane_that_is_off_is_checked_and_holds_up_those_behind_it() {
    let w = world();
    let refused = |lanes: Vec<Value>, words: &str| {
        let ran = w
            .plan_file(&wave_file(WAVE, "lean", lanes))
            .expect(1, &[words]);
        assert_eq!(ran.err.lines().count(), 2, "{}", ran.err);
    };
    let first = || lane("PA", "src/a.rs");
    refused(
        vec![off(first()), after(lane("PB", "src/b.rs"), "PA")],
        "lane PB comes after PA, which is off",
    );
    refused(vec![off(first())], "every lane of this wave is off");
    refused(
        vec![first(), off(building("PB", "src/b.rs", &["S9"]))],
        "lane PB builds S9",
    );
    let mut odd = off(lane("PB", "src/b.rs"));
    odd["areas"] = json!(["net"]);
    refused(vec![first(), odd], "PB works in the area \"net\"");
}

/// The owner may take a point out that only a planned wave names.
#[test]
fn a_point_that_was_taken_out_stops_the_plan_and_says_so() {
    let w = world();
    w.write(
        "factory/SPEC.md",
        &SPEC.replace("## Pages\n", "Gone: S9\n\n## Pages\n"),
    );
    let lanes = vec![building("PA", "src/a.rs", &["S9"])];
    w.plan_file(&wave_file(WAVE, "small", lanes)).expect(
        1,
        &["lane PA builds S9, which was taken out of factory/SPEC.md"],
    );
}

/// A wave that was planned before there were points, programs and frozen rules goes on to its end.
#[test]
fn stored_args_of_an_earlier_version_are_still_read() {
    let w = World::new(PLAIN);
    w.plan(WAVE, "small", &[("PA", "src/")]).expect(0, &[]);
    let file = w.state().join("results/001-parser/wave.json");
    let mut args: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let lane = args["lanes"][0].as_object_mut().unwrap();
    assert_eq!(lane.remove("points"), Some(json!([])));
    let all = args.as_object_mut().unwrap();
    assert_eq!(all.remove("programs"), Some(json!([])));
    assert_eq!(all.remove("has_build_rules"), Some(json!(false)));
    assert_eq!(all.remove("has_upkeep"), Some(json!(false)));
    std::fs::write(&file, args.to_string()).unwrap();
    w.run(&["worktree", "add", "PA", WAVE, "main"])
        .expect(0, &[]);
    let folder = w.worktree(WAVE, "PA");
    crate::harness::write(&folder.join("src/new.rs"), "pub fn new() {}\n");
    w.commit_in(&folder, "PA: a new function");
    // The gate reads the plan to know whose worktree holds the result.
    w.run_in(&folder, &["gate", "a", "--wave", WAVE])
        .expect(0, &["GREEN"]);
    w.run(&["merge", WAVE, "--owner-said", "yes"])
        .expect(0, &[]);
}
