//! Pictures that a wave changed: which are given out, as what, and that no address leads anywhere else.

use super::changes::{Made, at_work, commit, file, worker};
use super::server::{Server, of_ctx, of_demo};
use super::{RUN, T0, git};
use crate::changes::Wave;
use crate::runs::{self, Ctx};
use crate::source::Files;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

pub const SVG: &str = "<?xml version=\"1.0\"?>\n<!-- a -- drawing > -->\n<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>\n";

/// The first bytes of each kind, with its type.
pub fn kinds() -> Vec<(&'static str, Vec<u8>, &'static str)> {
    let bmp = [&b"BM\x46\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0"[..], &[0; 40]].concat();
    vec![
        (
            "a.png",
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec(),
            "image/png",
        ),
        (
            "a.jpg",
            b"\xff\xd8\xff\xe0\0\x10JFIF".to_vec(),
            "image/jpeg",
        ),
        (
            "a.jpeg",
            b"\xff\xd8\xff\xe1\0\x10Exif".to_vec(),
            "image/jpeg",
        ),
        ("a.gif", b"GIF89a\x01\0\x01\0".to_vec(), "image/gif"),
        ("a.webp", b"RIFF\x10\0\0\0WEBPVP8 ".to_vec(), "image/webp"),
        (
            "a.avif",
            b"\0\0\0\x1cftypmif1\0\0\0\0mif1avifmiaf\0\0".to_vec(),
            "image/avif",
        ),
        ("a.bmp", bmp, "image/bmp"),
        ("a.svg", SVG.as_bytes().to_vec(), "image/svg+xml"),
        // The name says one thing, the bytes another.
        ("odd.png", b"GIF87a\x01\0\x01\0".to_vec(), "image/gif"),
        ("LOUD.PNG", b"\xff\xd8\xff\xdb".to_vec(), "image/jpeg"),
    ]
}

pub fn put(folder: &Path, name: &str, bytes: &[u8]) {
    let path = folder.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// The one change of a file, with its pictures.
pub fn of<'a>(answer: &'a Value, path: &str) -> &'a Value {
    let mut all = answer["changes"].as_array().unwrap().iter();
    let c = all.rfind(|c| c["path"] == path);
    &c.unwrap_or_else(|| panic!("no {path}"))["picture"]
}

/// The bytes and the type behind an address.
pub fn behind(ctx: &Ctx, url: &Value) -> Option<(&'static str, Vec<u8>)> {
    let rd = ctx.runs().remove(0);
    let src = Files { ctx, rd: &rd };
    let red = &ctx.rules.red;
    let found = runs::describe(red, &src, crate::live::now_ms());
    let start = format!("/api/picture?run={RUN}&key=");
    let key = url.as_str().unwrap().strip_prefix(&start).unwrap();
    Wave::read(&ctx.project, &src, &found).picture(red, &src, key)
}

#[test]
fn each_kind_is_known_by_its_first_bytes() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    for (name, bytes, _) in kinds() {
        put(&pa, name, &bytes);
    }
    let text = b"<html><script>alert(1)</script></html>";
    put(&pa, "page.png", text);
    put(&pa, "page.svg", b"<!DOCTYPE html><svg></svg>x<html>");
    put(&pa, "svgs.svg", b"<svgs/>");
    put(
        &pa,
        "note.bmp",
        b"BM is short for many things, and none is a picture",
    );
    put(&pa, "none.png", b"");
    put(&pa, "a.txt", b"GIF89a\x01\0\x01\0");
    commit(&pa, 100, "Draw", "build PA");
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (_, v) = m.ask(&ctx, None, None);
    for (name, bytes, kind) in kinds() {
        let p = of(&v, name);
        assert_eq!(p["before"], Value::Null, "{name} is new");
        assert_eq!(p["after"]["bytes"], bytes.len(), "{name}");
        let got = behind(&ctx, &p["after"]["url"]);
        assert_eq!(got, Some((kind, bytes)), "{name}");
    }
    for name in [
        "page.png", "page.svg", "svgs.svg", "note.bmp", "none.png", "a.txt",
    ] {
        assert_eq!(of(&v, name), &Value::Null, "{name}");
    }
}

/// Every line of the head with this name.
fn headers<'a>(head: &'a str, name: &str) -> Vec<&'a str> {
    let all = head.lines().filter_map(|l| l.strip_prefix(name));
    all.map(|l| l.trim_start_matches(": ")).collect()
}

#[test]
fn a_drawing_with_a_script_may_do_nothing() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    put(&pa, "docs/a.svg", SVG.as_bytes());
    commit(&pa, 100, "Draw", "build PA");
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let s = of_ctx(&m.d, ctx);
    let v = s.json(&format!("/api/changes?run={RUN}&file=docs%2Fa.svg"));
    let url = of(&v, "docs/a.svg")["after"]["url"].as_str().unwrap();
    let (status, head, body) = s.get(url);
    assert_eq!((status, body.as_str()), (200, SVG));
    let policy =
        "default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; sandbox";
    assert_eq!(headers(&head, "content-security-policy"), [policy]);
    assert_eq!(headers(&head, "content-type"), ["image/svg+xml"]);
    assert_eq!(headers(&head, "x-content-type-options"), ["nosniff"]);
    assert_eq!(headers(&head, "cache-control"), ["no-store"]);
}

#[test]
fn a_change_shows_what_was_there_before_and_after() {
    let m = Made::new();
    let root = m.d.root();
    let [png, gif] = [kinds().remove(0).1, kinds().remove(3).1];
    put(&root, "went.png", &png);
    put(&root, "changed.png", &png);
    put(&root, "open.png", &png);
    let base = {
        commit(&root, -900, "Pictures", "");
        git(&root, &["rev-parse", "HEAD"])
    };
    let m = Made { base, ..m };
    let pa = m.worktree("lane/PA-002-search", "main");
    fs::remove_file(pa.join("went.png")).unwrap();
    put(&pa, "changed.png", &gif);
    commit(&pa, 100, "Change them", "build PA");
    put(&pa, "open.png", &gif);
    put(&pa, "new.png", &gif);
    fs::remove_file(pa.join("changed.png")).unwrap();
    std::os::unix::fs::symlink(root.join("went.png"), pa.join("link.png")).unwrap();
    let ctx = m.wave(&[at_work(1, "build PA")], true);
    let (list, v) = m.ask(&ctx, None, None);
    let sides = |path: &str| {
        let p = of(&v, path);
        let one = |side: &str| {
            p[side]["url"]
                .as_str()
                .map(|_| behind(&ctx, &p[side]["url"]).unwrap().1)
        };
        (one("before"), one("after"))
    };
    let (png, gif) = (Some(png), Some(gif));
    assert_eq!(sides("went.png"), (png.clone(), None));
    assert_eq!(sides("open.png"), (png.clone(), gif.clone()));
    assert_eq!(sides("new.png"), (None, gif.clone()));
    // The last change of it is the open one, which took it away.
    assert_eq!(sides("changed.png"), (gif.clone(), None));
    let committed = &v["changes"].as_array().unwrap()[0];
    assert_eq!(committed["path"], "changed.png");
    let before = &committed["picture"]["before"]["url"];
    assert_eq!(behind(&ctx, before).map(|(_, b)| b), png);
    assert_eq!(of(&v, "link.png"), &Value::Null, "a link is not followed");

    // The list names the latest change: that of a commit, or of the file itself.
    assert_eq!(file(&list, "went.png")["time"], T0 + 100_000);
    let of_file = fs::metadata(pa.join("open.png"))
        .unwrap()
        .modified()
        .unwrap();
    let ms = of_file
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    assert_eq!(file(&list, "open.png")["time"], ms);
    // Nobody knows when a file went that is no longer there: the commit before it is the latest that is known.
    assert_eq!(file(&list, "changed.png")["time"], T0 + 100_000);
}

#[test]
fn a_large_picture_and_a_pointer_have_no_address() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    let most = 20 << 20;
    let mut large = kinds().remove(0).1;
    large.resize(most + 1, 0);
    put(&pa, "large.png", &large);
    large.truncate(most);
    put(&pa, "fits.png", &large);
    let pointer = "version https://git-lfs.github.com/spec/v1\noid sha256:4d7a\nsize 12345\n";
    put(&pa, "far.png", pointer.as_bytes());
    commit(&pa, 100, "Draw", "build PA");
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (_, v) = m.ask(&ctx, None, None);
    let after = |path: &str| of(&v, path)["after"].clone();
    assert_eq!(
        after("large.png"),
        json!({ "url": null, "bytes": most + 1, "why": "large" })
    );
    assert_eq!(
        after("far.png"),
        json!({ "url": null, "bytes": 12345, "why": "lfs" })
    );
    let fits = after("fits.png");
    assert_eq!(behind(&ctx, &fits["url"]).unwrap().1.len(), most);
}

#[test]
fn what_is_to_stay_hidden_is_no_picture() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    let gif = kinds().remove(3).1;
    // One is a file of secrets by its name, one matches the project's own `forbid`.
    put(&pa, "secrets/a.gif", &gif);
    put(&pa, "internal-7.gif", &gif);
    put(&pa, "plain.gif", &gif);
    let drawn = SVG.replace("alert(1)", "internal-42");
    put(&pa, "told.svg", drawn.as_bytes());
    let token = format!("ghp_{}", "a1B2c3D4".repeat(5));
    put(&pa, "token.svg", SVG.replace("alert(1)", &token).as_bytes());
    commit(&pa, 100, "Draw", "build PA");
    let ctx = m.wave(&[worker(1, "build PA", 0, 150)], false);
    let (_, v) = m.ask(&ctx, None, None);
    let shown: Vec<&Value> = v["changes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["picture"] != Value::Null)
        .map(|c| &c["path"])
        .collect();
    assert_eq!(shown, ["plain.gif"]);
}

fn status(s: &Server, path: &str) -> u16 {
    s.get(path).0
}

#[test]
fn an_address_that_nobody_gave_out_leads_nowhere() {
    let m = Made::new();
    let pa = m.worktree("lane/PA-002-search", "main");
    let gif = kinds().remove(3).1;
    put(&pa, "a.gif", &gif);
    commit(&pa, 100, "Draw", "build PA");
    put(&m.d.base(), "outside.gif", &gif);
    let s = of_ctx(&m.d, m.wave(&[worker(1, "build PA", 0, 150)], false));
    let v = s.json(&format!("/api/changes?run={RUN}"));
    assert_eq!(v["files"][0]["path"], "a.gif");
    let v = s.json(&format!("/api/changes?run={RUN}&file=a.gif"));
    let url = v["changes"][0]["picture"]["after"]["url"].as_str().unwrap();
    assert_eq!(status(&s, url), 200);
    for key in [
        "",
        "a.gif",
        "..%2F..%2Foutside.gif",
        "%2Fetc%2Fpasswd",
        "HEAD:a.gif",
        "--output%3Dx",
        "%00",
        "0000000000000000",
    ] {
        let path = format!("/api/picture?run={RUN}&key={key}");
        assert_eq!(status(&s, &path), 404, "{key}");
    }
    assert_eq!(status(&s, &url.replace(RUN, "wf_99")), 404);
    assert_eq!(status(&s, &format!("/api/picture?run={RUN}")), 400);
}

#[test]
fn the_demo_shows_one_picture() {
    let s = of_demo();
    let run = s.json("/api/runs")[0]["id"].as_str().unwrap().to_string();
    let v = s.json(&format!("/api/changes?run={run}&file=docs%2Flist.svg"));
    let c = &v["changes"][0];
    let text = |side: &str| {
        let (status, head, body) = s.get(c["picture"][side]["url"].as_str().unwrap());
        assert_eq!(status, 200);
        assert!(head.contains("content-type: image/svg+xml"));
        assert_eq!(c["picture"][side]["bytes"], body.len());
        body
    };
    let (before, after) = (text("before"), text("after"));
    // Its patch is the difference of the two.
    let (mut old, mut new) = (before.lines().skip(2), after.lines().skip(2));
    for line in c["patch"].as_str().unwrap().lines().skip(4) {
        let (sign, line) = line.split_at(1);
        if sign != "+" {
            assert_eq!(old.next(), Some(line));
        }
        if sign != "-" {
            assert_eq!(new.next(), Some(line));
        }
    }
    let rest: Vec<&str> = old.collect();
    assert_eq!(rest, new.collect::<Vec<_>>());
}
