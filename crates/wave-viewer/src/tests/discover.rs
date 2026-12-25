use super::{Disk, RUN, agent, args, lines, started, told};
use crate::discover::{Folder, folders, is_wave, labelled_wave, slug, valid_agent, valid_run};
use serde_json::Value;
use std::fs;
use std::path::Path;

#[test]
fn a_folder_is_named_with_dashes() {
    assert_eq!(
        slug(Path::new("/home/alice/my_app.v2")),
        "-home-alice-my-app-v2"
    );
    // As Claude Code counts them: one dash for each UTF-16 unit.
    assert_eq!(slug(Path::new("/ä/🦀")), "-----");
}

#[test]
fn the_projects_folder_and_its_parents_are_looked_at() {
    let d = Disk::configured();
    let root = d.root();
    let (alice, base) = (root.parent().unwrap().to_path_buf(), d.base());
    for f in [&root, &alice, &base, &root.join("src")] {
        fs::create_dir_all(d.sessions(f)).unwrap();
    }
    let p = d.project();
    let own = Folder {
        path: d.sessions(&root),
        own: true,
    };
    let above = Folder {
        path: d.sessions(&alice),
        own: false,
    };
    // Not further up than the folder the checkout lies in, and nothing below the project.
    assert_eq!(folders(&d.claude(), &p.root, &p.checkout), [own, above]);
}

#[test]
fn a_very_long_folder_name_is_found_by_its_beginning() {
    let d = Disk::new();
    // The repository's own path is already too long, so that its name and the project's are cut alike.
    let repository = d.root().join("x".repeat(120)).join("y".repeat(120));
    let long = repository.join("app");
    fs::create_dir_all(&repository).unwrap();
    super::git(&repository, &["init", "-q"]);
    d.write(&long.join("wave-factory.toml"), "");
    let cut = format!("{}-1a2b3c", &slug(&long)[..200]);
    fs::create_dir_all(d.claude().join("projects").join(&cut)).unwrap();
    let p = crate::project::Project::find(&long, &d.base()).unwrap().0;
    let found = folders(&d.claude(), &p.root, &p.checkout);
    assert_eq!(found.len(), 1);
    assert!(found[0].own && found[0].path.ends_with(&cut));
}

#[test]
fn only_ids_that_are_no_paths_are_accepted() {
    assert!(valid_run("wf_0a1b2c3d-4e5") && valid_agent("a0123456789abcdef"));
    for bad in [
        "",
        "wf_",
        "wf_..",
        "wf_../x",
        "wf_ABCxyz",
        "0a1b",
        "wf_a/b",
        &format!("wf_{}", "a".repeat(50)),
    ] {
        assert!(!valid_run(bad), "{bad}");
    }
    for bad in ["", "..", "a/b", "a.b", "a b", &"a".repeat(50)] {
        assert!(!valid_agent(bad), "{bad}");
    }
}

#[test]
fn a_wave_is_told_by_its_labels() {
    let wave = |labels: &[&str]| {
        let l: Vec<Value> = labels.iter().map(|l| started("a1", l)).collect();
        is_wave(&lines(&l), None)
    };
    assert!(
        wave(&["scout PA", "scout CL"]),
        "a full wave that has only begun"
    );
    assert!(wave(&["build PA", "check PA all"]));
    assert!(
        !wave(&["build PA", "summarise the week"]),
        "another workflow"
    );
    assert!(!wave(&["check PA all"]), "no builder");
    let goes_on = |labels: &[&str]| {
        let l: Vec<Value> = labels.iter().map(|l| started("a1", l)).collect();
        let args = args("small", "/home/alice/notes".as_ref(), &[("PA", "")]);
        is_wave(&lines(&l), Some(&args))
    };
    assert!(goes_on(&["check PA all"]), "it went on after the builder");
    assert!(
        goes_on(&["check PA all", "write a poem"]),
        "the arguments say what it is, and one label nobody knows hides nothing"
    );
    assert!(!goes_on(&["write a poem"]) && !goes_on(&[]));
    let other = Some(serde_json::json!({ "topic": "tides" }));
    let poem = lines(&[started("a1", "build PA"), started("a2", "write a poem")]);
    assert!(!is_wave(&poem, other.as_ref()));
    assert!(!wave(&[]));
    assert!(!is_wave("garbage\n{\"type\":\"started\"", None));
    let journal = lines(&[
        started("a1", "build PA"),
        started("a2", "branch int/002-search"),
    ]);
    assert_eq!(labelled_wave(&journal).as_deref(), Some("002-search"));
}

#[test]
fn runs_of_other_projects_and_other_workflows_are_left_out() {
    let d = Disk::configured();
    let (root, above) = (d.root(), d.root().parent().unwrap().to_path_buf());
    let ours = |id: &str| {
        let ctx = d.ctx();
        let rd = ctx.runs().into_iter().find(|r| r.id == id).unwrap();
        ctx.is_ours(&rd)
    };
    d.run(&root, "wf_01", &[agent(1, "build PA", "Build", 0, 60)]);
    assert!(ours("wf_01"), "a wave in the project's own folder");
    d.run(&root, "wf_02", &[agent(1, "write a poem", "", 0, 60)]);
    assert!(!ours("wf_02"), "another workflow");

    // Started one folder up: the arguments or an agent's task must name the project.
    d.run(&above, "wf_03", &[agent(1, "build PA", "Build", 0, 60)]);
    assert!(!ours("wf_03"), "nothing names a project");
    let mut a = agent(1, "build PA", "Build", 0, 60);
    a.lines[0] = told(0, "x", &format!("Work in {}/src.", root.display()));
    d.run(&above, "wf_04", &[a]);
    assert!(ours("wf_04"), "the task names the project");
    let mut a = agent(1, "build PA", "Build", 0, 60);
    a.lines[0] = told(0, "x", &format!("Work in {}-old/src.", root.display()));
    d.run(&above, "wf_05", &[a]);
    assert!(!ours("wf_05"), "a project whose name only begins the same");
    d.launched(&above, "wf_03", args("small", &root, &[("PA", "")]));
    assert!(ours("wf_03"), "the arguments name the project");
    d.launched(
        &above,
        "wf_04",
        args("small", Path::new("/home/alice/other"), &[("PA", "")]),
    );
    assert!(!ours("wf_04"), "the arguments name another one");
}

#[test]
fn a_run_folder_with_a_strange_name_is_no_run() {
    let d = Disk::configured();
    let dir = d.run(&d.root(), RUN, &[]);
    fs::create_dir(dir.with_file_name("wf_not a run")).unwrap();
    fs::write(dir.with_file_name("wf_0f"), "a file").unwrap();
    let runs = d.ctx().runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        (runs[0].id.as_str(), &runs[0].session_file, runs[0].own),
        (RUN, &d.desk(&d.root()), true)
    );
    assert!(runs[0].record.is_none());
}

#[test]
fn a_label_the_journal_does_not_name_comes_from_the_agents_meta_file() {
    let d = Disk::configured();
    let dir = d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    let bare = serde_json::json!({ "type": "started", "agentId": "a0000001" });
    d.write(&dir.join("journal.jsonl"), &lines(&[bare]));
    let ctx = d.ctx();
    assert!(ctx.is_ours(&ctx.runs()[0]));
}
