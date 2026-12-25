//! What of a change is hidden or cut, and projects that git tells nothing of.

use super::changes::*;
use super::*;
use crate::secrets::HIDDEN;

#[test]
fn a_secret_in_a_patch_is_hidden_and_a_long_one_is_cut() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    let token = ["ghp", "_", "A1b2C3d4E5f6G7h8I9j0K1l2"].concat();
    m.write(
        &pa,
        "src/a.rs",
        &format!("let x = \"{token}\";\n// internal-42\n"),
    );
    m.write(&pa, "long.txt", &"a line of words\n".repeat(20_000));
    m.write(&pa, "internal-7.txt", "x\n");
    commit(&pa, 100, &format!("Use {token}"), &format!("build {token}"));
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (list, v) = m.ask(&ctx, None, None);
    let all = format!("{list}{v}");
    assert!(
        !all.contains(&token) && !all.contains("internal-"),
        "{}",
        &all[..2000]
    );
    let (_, a) = m.ask(&ctx, Some("src/a.rs"), None);
    let patch = a["changes"][0]["patch"].as_str().unwrap();
    assert!(patch.contains(&format!("+// {HIDDEN}\n")), "{patch}");
    let (_, l) = m.ask(&ctx, Some("long.txt"), None);
    let long = &l["changes"][0];
    assert_eq!(long["cut"], true);
    let text = long["patch"].as_str().unwrap();
    assert!(text.len() <= 200 << 10 && text.ends_with("+a line of words\n"));
    // A hidden name is found by the name the page has.
    let (_, h) = m.ask(&ctx, Some(&format!("{HIDDEN}.txt")), None);
    assert_eq!(h["changes"].as_array().unwrap().len(), 1);
}

#[test]
fn all_patches_together_have_a_limit() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    for n in 0..14 {
        m.write(
            &pa,
            &format!("f{n:02}.txt"),
            &"a line of words\n".repeat(20_000),
        );
    }
    commit(&pa, 100, "Much", "");
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (list, v) = m.ask(&ctx, None, None);
    assert_eq!(
        (list["files"].as_array().unwrap().len(), &list["cut"]),
        (14, &json!(false))
    );
    assert_eq!(v["cut"], true);
    let size: usize = v["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["patch"].as_str().unwrap().len())
        .sum();
    assert!(size > 2 << 20 && size < (2 << 20) + (200 << 10), "{size}");
}

#[test]
fn a_wave_without_a_base_or_a_repository_does_no_harm() {
    let mut m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    m.write(&pa, "src/a.rs", "x\n");
    commit(&pa, 100, "Build it", "");
    m.base = "f".repeat(40);
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (list, _) = m.ask(&ctx, None, None);
    assert_eq!(
        list["files"].as_array().unwrap().len(),
        1,
        "the time bounds the log: {list}"
    );
    fs::remove_dir_all(m.d.root().join(".git")).unwrap();
    m.d.write(&m.d.root().join(".git"), "gitdir: /nowhere\n");
    // Nothing can be read: that is no wave without changes.
    let (list, v) = m.ask(&ctx, None, None);
    assert_eq!(list, json!({ "files": [], "cut": true }));
    assert_eq!(v, json!({ "changes": [], "cut": true }));
}

#[test]
fn a_project_inside_the_checkout_has_its_own_paths() {
    let d = Disk::new();
    let inner = d.root().join("tools/notes");
    d.write(&inner.join(wave_factory::config::FILE), super::CONFIG);
    commit(&d.root(), -1000, "Start", "");
    let base = git(&d.root(), &["rev-parse", "HEAD"]);
    git(
        &d.root(),
        &["checkout", "-q", "-b", &format!("lane/PA-{WAVE}")],
    );
    d.write(&inner.join("SPEC.md"), "own\n");
    d.write(&d.root().join("README.md"), "all\n");
    commit(&d.root(), 100, "Write", "");
    let mut a = args("small", &inner, &[("PA", "")]);
    a["base"] = json!(base);
    d.launched(&inner, RUN, a);
    d.run(&inner, RUN, &[worker(1, "build PA", 0, 150)]);
    d.finished(&inner, RUN, 60);
    let p = crate::project::Project::find(&inner, &d.base().join("state"))
        .unwrap()
        .0;
    let (rules, _) = crate::setup(&p, &d.base());
    let computer = std::sync::Arc::new(crate::demo::Invented::new(&p.root, super::CONFIG));
    let ctx = Ctx::new(p, rules, d.claude(), d.base(), computer);
    let m = Made { d, base };
    let (list, _) = m.ask(&ctx, None, None);
    file(&list, "SPEC.md");
    file(&list, "../../README.md");
    let (_, v) = m.ask(&ctx, Some("../../README.md"), None);
    assert!(v["changes"][0]["patch"].as_str().unwrap().contains("+all"));
}
