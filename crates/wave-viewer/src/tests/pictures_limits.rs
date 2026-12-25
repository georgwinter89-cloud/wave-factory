//! Pictures: what is too much, what changes under the server's hands, and folders that lead elsewhere.

use super::changes::{Made, at_work, commit, file, worker};
use super::git;
use super::pictures::{SVG, behind, kinds, of, put};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;

/// A drawing with this many bytes.
fn drawn(bytes: usize) -> Vec<u8> {
    let line = "<path d=\"M10 10 L90 10 L90 90 Z\" fill=\"none\"/>\n";
    let mut all = SVG.to_string() + &line.repeat(bytes / line.len());
    all.truncate(bytes);
    all.into_bytes()
}

/// Every drawing is searched, and all other answers wait for that.
#[test]
fn only_so_much_is_searched_of_drawings() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    let most = 1 << 20;
    put(&pa, "a.svg", &drawn(most));
    put(&pa, "b.svg", &drawn(most + 1));
    put(&pa, "c.svg", &drawn(most));
    put(&pa, "d.svg", SVG.as_bytes());
    commit(&pa, 100, "Draw", "build PA");
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (_, v) = m.ask(&ctx, None, None);
    assert_eq!(
        of(&v, "b.svg")["after"],
        json!({ "url": null, "bytes": most + 1, "why": "large" })
    );
    for name in ["a.svg", "c.svg"] {
        assert!(of(&v, name)["after"]["url"].is_string(), "{name}");
    }
    // The large one was not searched, so it does not count; the last one is beyond what is left.
    assert_eq!((&v["cut"], of(&v, "d.svg")), (&json!(true), &Value::Null));
    let (_, v) = m.ask(&ctx, Some("d.svg"), None);
    assert_eq!(v["cut"], false);
    assert!(of(&v, "d.svg")["after"]["url"].is_string());
}

/// A file in a worktree can be another one by the time the page asks for it.
#[test]
fn an_address_is_looked_at_again_when_it_is_opened() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    put(&pa, "a.svg", SVG.as_bytes());
    let ctx = m.wave(&[at_work(1, "build PA")], true);
    let (_, v) = m.ask(&ctx, None, None);
    let url = &of(&v, "a.svg")["after"]["url"];
    let found = |bytes: &[u8]| {
        put(&pa, "a.svg", bytes);
        behind(&ctx, url).map(|(kind, _)| kind)
    };
    assert_eq!(found(SVG.as_bytes()), Some("image/svg+xml"));
    let hidden = SVG.replace("alert(1)", "internal-42");
    assert_eq!(found(hidden.as_bytes()), None);
    assert_eq!(found(b"<html><script>alert(1)</script></html>"), None);
    assert_eq!(found(&drawn((1 << 20) + 1)), None);
    let mut large = kinds().remove(0).1;
    assert_eq!(found(&large), Some("image/png"));
    large.resize((20 << 20) + 1, 0);
    assert_eq!(found(&large), None);
}

/// Git says that the picture is gone when its folder is a link now, whatever lies behind that link.
#[test]
fn a_folder_that_is_a_link_is_not_followed() {
    let [png, gif] = [kinds().remove(0).1, kinds().remove(3).1];
    for outside in [true, false] {
        let m = Made::new();
        let root = m.d.root();
        put(&root, "docs/img/a.png", &png);
        put(&root, "other/a.png", &gif);
        commit(&root, -900, "Pictures", "");
        let base = git(&root, &["rev-parse", "HEAD"]);
        let m = Made { base, ..m };
        let pa = m.worktree("lane/PA-002-search", "main");
        put(&m.d.base(), "elsewhere/a.png", &gif);
        let target = if outside {
            m.d.base().join("elsewhere")
        } else {
            pa.join("other")
        };
        fs::remove_dir_all(pa.join("docs/img")).unwrap();
        symlink(target, pa.join("docs/img")).unwrap();
        let ctx = m.wave(&[at_work(1, "build PA")], true);
        let (list, v) = m.ask(&ctx, None, None);
        let p = of(&v, "docs/img/a.png");
        assert_eq!(p["after"], Value::Null, "{outside}");
        assert_eq!(behind(&ctx, &p["before"]["url"]).unwrap().1, png);
        // Nor is it told when that other file changed.
        assert_eq!(file(&list, "docs/img/a.png")["time"], Value::Null);
    }
}
