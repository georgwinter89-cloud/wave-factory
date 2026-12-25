//! Addresses of pictures are remembered with where they lead, so that a picture need not wait until git has told the whole
//! wave again; and none leads to anything that the page may not have by now.

use super::changes::{Made, at_work, commit, worker};
use super::computer::Test;
use super::pictures::{SVG, behind, kinds, of, put};
use super::server::of_ctx;
use super::{CONFIG, RUN, git};
use crate::changes::{Addresses, remembered};
use crate::ctx::Ctx;
use crate::source::Files;
use serde_json::Value;
use std::fs;
use std::sync::Arc;

/// The addresses of one file before and after, as the page gets them.
fn urls(v: &Value, file: &str) -> [String; 2] {
    let p = of(v, file);
    ["before", "after"].map(|side| p[side]["url"].as_str().unwrap().to_string())
}

/// Without its branch nobody can look a commit up any more: only what was remembered leads there.
#[test]
fn a_given_address_leads_to_its_picture_without_the_wave() {
    let m = Made::new();
    let root = m.d.root();
    let [png, gif] = [kinds().remove(0).1, kinds().remove(3).1];
    put(&root, "a.png", &png);
    commit(&root, -900, "Picture", "");
    let m = Made {
        base: git(&root, &["rev-parse", "HEAD"]),
        ..m
    };
    let pa = m.worktree("lane/PA-002-search", "main");
    put(&pa, "a.png", &gif);
    put(&pa, "b.svg", SVG.as_bytes());
    commit(&pa, 100, "Draw", "build PA");
    let ctx = Ctx {
        computer: Arc::new(Test::on_disk(&root)),
        ..m.wave(&[worker(1, "build PA", 0, 150)], false)
    };
    let s = of_ctx(&m.d, ctx);
    let v = s.json(&format!("/api/changes?run={RUN}&id=a0000001"));
    let [before, after] = urls(&v, "a.png");
    let drawing = of(&v, "b.svg")["after"]["url"].as_str().unwrap();
    git(&pa, &["checkout", "-q", "--detach"]);
    git(&root, &["branch", "-D", "lane/PA-002-search"]);
    for (url, kind) in [
        (&*before, "image/png"),
        (&*after, "image/gif"),
        (drawing, "image/svg+xml"),
    ] {
        let (status, head, _) = s.get(url);
        assert_eq!(status, 200, "{url}");
        assert!(head.contains(kind), "{head}");
    }
    assert_eq!(s.get(&format!("{after}0")).0, 404);
    // With another config the addresses are gone, too.
    let other = CONFIG.replace("\"format\"", "\"form\"");
    fs::write(root.join("wave-factory.toml"), other).unwrap();
    for url in [&*before, &*after, drawing] {
        assert_eq!(s.get(url).0, 404, "{url}");
    }
}

/// What stood in a folder before its change is what its last commit has: after another commit that is another picture.
#[test]
fn an_address_in_a_folder_is_old_after_a_commit() {
    let m = Made::new();
    let root = m.d.root();
    let [png, jpg, gif] = [0, 1, 3].map(|n| kinds().remove(n).1);
    put(&root, "a.png", &png);
    commit(&root, -900, "Picture", "");
    let pa = m.worktree("lane/PA-002-search", "main");
    put(&pa, "a.png", &gif);
    let ctx = m.wave(&[at_work(1, "build PA")], true);
    let (_, v) = m.ask(&ctx, Some("a.png"), None);
    let before = &of(&v, "a.png")["before"]["url"];
    let rd = ctx.runs().remove(0);
    let src = Files { ctx: &ctx, rd: &rd };
    let key = before.as_str().unwrap().rsplit_once('=').unwrap().1;
    assert!(remembered(&ctx, &src, key).is_none(), "nobody asked yet");
    assert_eq!(behind(&ctx, before).unwrap().1, png);
    let found = remembered(&ctx, &src, key);
    assert_eq!(found.unwrap().unwrap().1, png);
    // Another lane's commit changes nothing here.
    commit(&root, 200, "More", "");
    assert!(remembered(&ctx, &src, key).is_some());
    // Git cleans up now and then, and the branch has no file of its own any more.
    git(&root, &["pack-refs", "--all"]);
    assert!(!root.join(".git/refs/heads/lane/PA-002-search").exists());
    assert!(remembered(&ctx, &src, key).is_some());
    commit(&pa, 300, "Draw", "build PA");
    put(&pa, "a.png", &jpg);
    assert!(remembered(&ctx, &src, key).is_none());
    assert_eq!(behind(&ctx, before).unwrap().1, gif);
}

#[test]
fn the_remembered_addresses_have_an_end() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    put(&pa, "a.gif", &kinds().remove(3).1);
    let ctx = m.wave(&[at_work(1, "build PA")], true);
    let (_, v) = m.ask(&ctx, Some("a.gif"), None);
    let url = &of(&v, "a.gif")["after"]["url"];
    behind(&ctx, url).unwrap();
    let key = url.as_str().unwrap().rsplit_once('=').unwrap().1;
    let address = ctx.kept.address(RUN, key).unwrap();
    let many = |from: usize, n: usize| (from..from + n).map(|n| (n.to_string(), address.clone()));
    let mut all = Addresses::default();
    let has = |all: &Addresses, run: &str, n: usize| all.find(run, &n.to_string()).is_some();
    all.remember("one", many(0, 2000).collect());
    all.remember("one", many(2000, 2000).collect());
    assert!(has(&all, "one", 0) && has(&all, "one", 3999) && !has(&all, "two", 0));
    all.remember("one", many(4000, 1).collect());
    assert!(!has(&all, "one", 0) && has(&all, "one", 4000));
    all.remember("two", many(0, 5000).collect());
    let left = (0..5000).filter(|n| has(&all, "two", *n)).count();
    assert_eq!((left, has(&all, "one", 4000)), (4000, false));
}
