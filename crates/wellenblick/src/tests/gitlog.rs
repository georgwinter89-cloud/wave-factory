use super::{Disk, args, git, rules};
use crate::gitlog::{BranchLog, events, logs, rail_of};
use crate::plan::Plan;
use crate::say::Key;

#[test]
fn a_branch_belongs_to_a_lane_of_this_wave_or_to_the_integrator() {
    let of = |b: &str| rail_of(b, "002-search", "IN");
    assert_eq!(of("lane/PA-002-search").as_deref(), Some("PA"));
    assert_eq!(of("int/002-search").as_deref(), Some("IN"));
    for other in [
        "lane/PA-001-parser",
        "lane/PA",
        "int/001-parser",
        "main",
        "PA-002-search",
    ] {
        assert_eq!(of(other), None, "{other}");
    }
    assert_eq!(rail_of("int/002-search", "002-search", ""), None);
}

#[test]
fn the_waves_commits_and_joins_come_from_git() {
    let d = Disk::configured();
    let repo = d.root();
    let commit = |text: &str| git(&repo, &["commit", "-q", "--allow-empty", "-m", text]);
    commit("start");
    let base = git(&repo, &["rev-parse", "HEAD"]);
    git(&repo, &["checkout", "-q", "-b", "lane/PA-002-search"]);
    commit("store: an index");
    git(&repo, &["checkout", "-q", "-b", "lane/HT-002-search"]); // starts from PA's branch
    commit("page: a search field");
    git(
        &repo,
        &["checkout", "-q", "-b", "lane/PA-001-parser", "main"],
    );
    commit("another wave");
    git(&repo, &["checkout", "-q", "-b", "int/002-search", "main"]);
    git(
        &repo,
        &["merge", "-q", "--no-ff", "--no-edit", "lane/PA-002-search"],
    );
    // As the workflow tells the integrator to: by hash, so that only the message names the lane.
    let ht = git(&repo, &["rev-parse", "lane/HT-002-search"]);
    let message = "Merge lane/HT-002-search";
    git(&repo, &["merge", "-q", "--no-ff", "-m", message, &ht]);
    let mut a = args("lean", &repo, &[("HT", "PA"), ("PA", "")]);
    a["base"] = base.into();
    let plan = Plan::read(&a).unwrap();
    let now = crate::live::now_ms();
    let found = logs(&repo, &plan, now - 600_000, now + 60_000).unwrap();
    let rails: Vec<_> = found.iter().map(|b| &*b.rail).collect();
    assert_eq!(
        rails,
        ["PA", "HT", "IN"],
        "a lane before the one that starts from it"
    );
    let mut seen: Vec<_> = events(&rules().red, &found)
        .iter()
        .map(|e| {
            (
                e.target.clone(),
                e.detail.split_once(' ').unwrap().1.to_string(),
            )
        })
        .collect();
    seen.sort();
    let want = [
        ("join:HT>IN", "Merge lane/HT-002-search"),
        (
            "join:PA>IN",
            "Merge branch 'lane/PA-002-search' into int/002-search",
        ),
        ("rail:HT", "page: a search field"),
        ("rail:PA", "store: an index"),
    ];
    assert_eq!(seen, want.map(|(a, b)| (a.to_string(), b.to_string())));
    assert!(
        logs(&repo, &plan, now + 600_000, now + 700_000)
            .unwrap()
            .iter()
            .all(|b| b.lines.is_empty())
    );
}

#[test]
fn a_base_this_repository_does_not_have_hides_no_commit() {
    let d = Disk::configured();
    let repo = d.root();
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "start"]);
    git(&repo, &["checkout", "-q", "-b", "lane/PA-002-search"]);
    let mut a = args("small", &repo, &[("PA", "")]);
    a["base"] = "0123456789abcdef".into();
    let now = crate::live::now_ms();
    let plan = Plan::read(&a).unwrap();
    let found = logs(&repo, &plan, now - 600_000, now + 60_000).unwrap();
    assert_eq!((found.len(), found[0].lines.len()), (1, 1));
}

#[test]
fn a_folder_git_cannot_read_is_an_error_and_not_an_empty_log() {
    let d = Disk::without_git();
    let plan = Plan::read(&args("small", &d.root(), &[("PA", "")])).unwrap();
    let said = logs(&d.root(), &plan, 0, i64::MAX / 2).unwrap_err();
    assert!(said.contains("valid repository"), "{said}");
}

#[test]
fn odd_log_lines_are_passed_over() {
    let log = BranchLog {
        rail: "PA".into(),
        branch: "lane/PA-002-search".into(),
        lines: [
            "",
            "abc",
            "abc\tnever\t\tx",
            "abc\t99999999999999999999\t\tx",
            "abc1234\t1772445600\tdef\tlane/HT is next",
        ]
        .map(String::from)
        .into(),
    };
    let ev = events(&rules().red, &[log]);
    assert_eq!(
        (ev.len(), ev[0].say.key),
        (1, Key::CommitOn),
        "a commit with one parent joins nothing"
    );
}
