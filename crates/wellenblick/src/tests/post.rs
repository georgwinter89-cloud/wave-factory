//! The one request that changes something, and everybody it is refused to.

use super::computer::{Test, Trouble};
use super::server::{Server, of_ctx, of_demo, of_strangers};
use super::{CONFIG, Disk};
use crate::computer::Computer;
use serde_json::{Value, json};
use std::sync::Arc;

const PATH: &str = "/api/settings";
const JSON: &str = "Content-Type: application/json\r\n";

fn body(s: &Server, jobs: u64) -> String {
    json!({ "seen": s.json(PATH)["seen"], "project": { "jobs": jobs } }).to_string()
}

fn own(s: &Server) -> String {
    format!("Origin: http://127.0.0.1:{}\r\n", s.port())
}

struct Place {
    _d: Disk,
    s: Server,
    c: Arc<Test>,
}

fn place(trouble: Trouble) -> Place {
    let d = Disk::configured();
    let c = Arc::new(Test::new(&d.root(), CONFIG, trouble));
    let s = of_ctx(&d, d.ctx_on(c.clone()));
    Place { _d: d, s, c }
}

#[test]
fn the_page_itself_can_save() {
    let p = place(Trouble::default());
    let text = body(&p.s, 7);
    let headers = format!(
        "{}Sec-Fetch-Site: same-origin\r\nContent-Type: application/json; charset=utf-8\r\n",
        own(&p.s)
    );
    let (status, answer) = p.s.post(PATH, &headers, &text);
    assert_eq!(status, 200, "{answer}");
    let v: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(
        (&v["done"], &v["project"]["values"]["jobs"]),
        (&json!(["jobs"]), &json!(7))
    );
    assert_eq!(p.s.json(PATH)["seen"], v["seen"]);
    assert!(p.c.config().contains("jobs = 7"));
    assert_eq!(p.s.post(PATH, &headers, &text).0, 409, "seen is old now");
    let wrong = json!({ "seen": v["seen"], "project": { "size": "huge" } }).to_string();
    let (status, answer) = p.s.post(PATH, &headers, &wrong);
    let v: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!((status, &v["errors"][0]["key"]), (422, &json!("size")));
}

#[test]
fn everybody_else_is_refused_and_nothing_is_written() {
    let p = place(Trouble::default());
    let (own, port, text) = (own(&p.s), p.s.port(), body(&p.s, 7));
    let before = (p.c.machine_text(), p.c.config_text());
    let large = format!("{text}{}", " ".repeat(64 << 10));
    for (headers, text, status) in [
        (JSON.to_string(), &text, 403),
        (format!("Origin: https://example.org\r\n{JSON}"), &text, 403),
        (format!("Origin: null\r\n{JSON}"), &text, 403),
        (
            format!("Origin: http://localhost:{port}\r\n{JSON}"),
            &text,
            403,
        ),
        (format!("Origin: http://127.0.0.1:1\r\n{JSON}"), &text, 403),
        (
            format!("Origin: https://127.0.0.1:{port}\r\n{JSON}"),
            &text,
            403,
        ),
        (format!("{own}{own}{JSON}"), &text, 403),
        (
            format!("{own}Sec-Fetch-Site: cross-site\r\n{JSON}"),
            &text,
            403,
        ),
        (format!("{own}Sec-Fetch-Site: none\r\n{JSON}"), &text, 403),
        (own.clone(), &text, 415),
        (format!("{own}Content-Type: text/plain\r\n"), &text, 415),
        (
            format!("{own}Content-Type: application/x-www-form-urlencoded\r\n"),
            &text,
            415,
        ),
        (format!("{own}{JSON}{JSON}"), &text, 415),
        (format!("{own}{JSON}"), &large, 413),
    ] {
        assert_eq!(p.s.post(PATH, &headers, text).0, status, "{headers}");
    }
    let all = format!("{own}{JSON}");
    for path in ["/", "/api/info", "/api/runs", "/api/report", "/api/live"] {
        assert_eq!(p.s.post(path, &all, &text).0, 405, "{path}");
    }
    assert_eq!((p.c.machine_text(), p.c.config_text()), before);
    assert!(p.c.written.lock().unwrap().is_empty());
}

/// A saved step runs later with the owner's rights, and every user of this computer reaches the port.
#[test]
fn a_program_that_is_not_known_to_be_the_owner_s_is_refused() {
    let d = Disk::configured();
    let c = Arc::new(Test::new(&d.root(), CONFIG, Trouble::default()));
    let s = of_strangers(&d, d.ctx_on(c.clone()));
    let (status, _) = s.post(PATH, &format!("{}{JSON}", own(&s)), &body(&s, 7));
    assert_eq!(status, 403);
    assert!(c.written.lock().unwrap().is_empty());
    assert_eq!(c.config(), CONFIG);
}

#[test]
fn an_agent_s_page_changes_nothing() {
    let p = place(Trouble {
        agent: true,
        ..Trouble::default()
    });
    let (status, answer) =
        p.s.post(PATH, &format!("{}{JSON}", own(&p.s)), &body(&p.s, 7));
    assert_eq!(status, 403);
    assert!(answer.contains("settings.agent"), "{answer}");
    assert!(p.c.written.lock().unwrap().is_empty());
}

#[test]
fn the_demo_changes_only_itself() {
    let s = of_demo();
    let mut open = s.live();
    let first = open.wait_for(&["\"machine\":{"]);
    assert!(first.contains("\"slots\":8"), "{first}");
    let text = json!({ "seen": s.json(PATH)["seen"], "machine": { "slots": 3 }, "project": { "size": "small" } });
    let (status, answer) = s.post(PATH, &format!("{}{JSON}", own(&s)), &text.to_string());
    assert_eq!(status, 200, "{answer}");
    let v = s.json(PATH);
    assert_eq!(
        (
            &v["machine"]["values"]["slots"],
            &v["project"]["values"]["size"]
        ),
        (&json!(3), &json!("small"))
    );
    // The computer that the stream tells of is the same one, also on a page that is open already.
    open.wait_for(&["event: machine", "\"slots\":3"]);
    s.live().wait_for(&["\"slots\":3"]);
    assert_eq!(of_demo().json(PATH)["machine"]["values"]["slots"], 0);
}
