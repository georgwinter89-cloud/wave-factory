//! What the desk commits on the main branch while a wave runs is told beside what the agents do, and nothing else of that
//! branch is.

use super::changes::*;
use super::{RUN, T0, git};
use serde_json::{Value, json};
use std::path::Path;

/// Every change as its subject, who made it and whether an agent is named, in the order of the page.
fn told(m: &Made, live: bool, agents: &[super::Agent]) -> Vec<(String, String, bool)> {
    let ctx = m.wave(agents, live);
    let (list, _) = m.ask(&ctx, None, None);
    assert_eq!(list["cut"], false);
    let (_, v) = m.ask(&ctx, None, None);
    let all = v["changes"].as_array().unwrap().iter();
    let text = |v: &Value| v.as_str().unwrap().to_string();
    all.map(|c| (text(&c["subject"]), text(&c["who"]), c["agent"].is_string()))
        .collect()
}

fn note(m: &Made, folder: &Path, t: i64, subject: &str, by: &str) {
    m.write(folder, &format!("{subject}.md"), "x\n");
    commit(folder, t, subject, by);
}

fn is(subject: &str, who: &str) -> (String, String, bool) {
    (subject.into(), who.into(), who.contains(' '))
}

#[test]
fn the_desk_s_commits_during_a_wave_are_its_changes() {
    let m = Made::new();
    let root = m.d.root();
    let pa = m.worktree("lane/PA-002-search", "main");
    note(&m, &root, -500, "Before", "");
    note(&m, &root, 10, "Decided", "");
    note(&m, &pa, 20, "Built", "build PA");
    // Even one that names an agent: whoever puts it on this branch is the desk.
    note(&m, &root, 30, "Repaired", "build PA");
    let agents = [worker(1, "build PA", 0, 50)];
    let built = is("Built", "build PA");
    let mut want = vec![is("Decided", "desk"), built, is("Repaired", "desk")];
    // The wave ends after an hour, and what comes then belongs to no wave.
    note(&m, &root, 3700, "Afterwards", "");
    assert_eq!(told(&m, false, &agents), want);

    // Taken over later: until then the desk works on it. The merge itself brings only what the wave did.
    git(
        &root,
        &[
            "merge",
            "-q",
            "--no-commit",
            "--no-ff",
            "lane/PA-002-search",
        ],
    );
    commit(&root, 3800, "Merge it\n\nWave: 002-search", "");
    note(&m, &root, 3900, "The next wave", "");
    want.push(is("Afterwards", "desk"));
    assert_eq!(told(&m, false, &agents), want);
}

#[test]
fn while_a_wave_runs_every_commit_of_the_desk_counts() {
    let m = Made::new();
    let root = m.d.root();
    let pa = m.worktree("lane/PA-002-search", "main");
    note(&m, &pa, 20, "Built", "build PA");
    note(&m, &root, 5000, "Decided", "");
    // What the main branch has of the wave is there once.
    git(
        &root,
        &["merge", "-q", "--no-ff", "--no-edit", "lane/PA-002-search"],
    );
    let all = told(&m, true, &[at_work(1, "build PA")]);
    assert_eq!(all, [is("Built", "build PA"), is("Decided", "desk")]);

    let m = Made {
        base: String::new(),
        ..m
    };
    let all = told(&m, true, &[at_work(1, "build PA")]);
    assert_eq!(all, [is("Built", "build PA")], "nobody knows from where on");
}

/// Taken over without a merge commit the main branch has the wave's own commits, and they are no other ones.
#[test]
fn a_branch_taken_over_as_it_is_brings_no_commit_of_the_desk() {
    let m = Made::new();
    let root = m.d.root();
    let pa = m.worktree("lane/PA-002-search", "main");
    note(&m, &pa, 20, "Built", "build PA");
    git(&root, &["merge", "-q", "--ff-only", "lane/PA-002-search"]);
    let all = told(&m, true, &[at_work(1, "build PA")]);
    assert_eq!(all, [is("Built", "build PA")]);
}

/// Agents name themselves in their commits. In a wave from before that, a commit without a name is no sign of the desk.
#[test]
fn a_wave_without_any_name_does_not_blame_the_desk() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    note(&m, &pa, 20, "Built", "");
    note(&m, &pa, 900, "Late", "");
    note(&m, &m.d.root(), 30, "Decided", "");
    let agents = [worker(1, "build PA", 0, 50)];
    let decided = is("Decided", "desk");
    let built = (is("Built", "build PA"), "covered by the agent's time");
    let all = told(&m, false, &agents);
    assert_eq!(all[0], built.0, "{}", built.1);
    assert_eq!(all[1..], [decided, is("Late", "")]);
    // Once one of them has a name, the others are the desk's.
    note(&m, &pa, 950, "Named", "build PA");
    let all = told(&m, false, &agents);
    assert_eq!(all[2..], [is("Late", "desk"), is("Named", "build PA")]);
}

/// The page offers whoever stands in a file's `by`, and asks for the changes of that one.
#[test]
fn the_desk_and_nobody_can_be_chosen_like_an_agent() {
    let m = Made::new();
    let root = m.d.root();
    let pa = m.worktree("lane/PA-002-search", "main");
    note(&m, &pa, 20, "Built", "");
    m.write(&pa, "Built.md", "y\n");
    commit(&pa, 900, "Late", "");
    note(&m, &root, 30, "Decided", "");
    let ctx = m.wave(&[worker(1, "build PA", 0, 50)], false);
    let of = |id: Option<&str>| {
        let (_, v) = m.ask(&ctx, None, id);
        let all = v["changes"].as_array().unwrap().iter();
        all.map(|c| c["subject"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let (list, _) = m.ask(&ctx, None, None);
    assert_eq!(file(&list, "Built.md")["by"], json!(["a0000001", ""]));
    assert_eq!(file(&list, "Decided.md")["by"], json!(["desk"]));
    assert_eq!(of(None), ["Built", "Decided", "Late"]);
    assert_eq!(of(Some("a0000001")), ["Built"]);
    assert_eq!(of(Some("desk")), ["Decided"]);
    assert_eq!(of(Some("")), ["Late"]);

    // An empty name in the address is no missing one.
    let s = super::server::of_ctx(&m.d, ctx);
    let subjects = |ask: &str| {
        let v = s.json(&format!("/api/changes?run={RUN}&{ask}"));
        let all = v["changes"].as_array().unwrap().iter();
        all.map(|c| c["subject"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(subjects("id="), ["Late"]);
    assert_eq!(subjects("id=desk"), ["Decided"]);
}

#[test]
fn a_file_of_the_desk_is_in_the_list_and_has_its_patch() {
    let m = Made::new();
    let root = m.d.root();
    m.worktree("lane/PA-002-search", "main");
    m.write(&root, "factory/OPEN.md", "# Open\n");
    let short = commit(&root, 10, "Note it", "");
    let ctx = m.wave(&[worker(1, "build PA", 0, 50)], false);
    let (list, v) = m.ask(&ctx, Some("factory/OPEN.md"), None);
    assert_eq!(
        file(&list, "factory/OPEN.md"),
        &json!({ "path": "factory/OPEN.md", "added": 1, "removed": 0, "by": ["desk"], "open": false, "time": T0 + 10_000 })
    );
    let c = &v["changes"][0];
    assert_eq!(
        (&c["agent"], &c["who"], &c["commit"], &c["time"]),
        (
            &json!(null),
            &json!("desk"),
            &json!(short),
            &json!(T0 + 10_000)
        ),
        "{RUN}"
    );
    assert!(c["patch"].as_str().unwrap().ends_with("+# Open\n"));
}
