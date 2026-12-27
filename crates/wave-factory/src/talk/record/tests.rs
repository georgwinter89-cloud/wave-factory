use super::*;
use serde_json::json;

fn line(n: u64) -> String {
    let message = Message {
        n,
        at: 1,
        kind: Kind::Tell,
        from: "build PA".into(),
        to: "PB".into(),
        re: None,
        text: "It is called `parse`".into(),
        files: Vec::new(),
    };
    serde_json::to_string(&message).unwrap()
}

/// A leave of the desk, as JSON.
fn leave(n: u64) -> serde_json::Value {
    let message = Message {
        n,
        at: 1,
        kind: Kind::Allow,
        from: DESK.into(),
        to: "PA".into(),
        re: None,
        text: String::new(),
        files: vec!["tests/common/mod.rs".into()],
    };
    serde_json::to_value(message).unwrap()
}

fn numbers(text: &str) -> (Vec<u64>, Vec<usize>) {
    let record = Record::parse(text.as_bytes());
    let numbers = record.messages.iter().map(|m| m.n).collect();
    (numbers, record.broken)
}

/// Whatever stands in a line, the others are read, and the line is named.
#[test]
fn a_line_that_is_no_message_is_left_out_and_named() {
    let good = |n| line(n) + "\n";
    let other = |from: &str, to: &str| good(2).replace(from, to);
    for broken in [
        "\n".to_string(),
        "{\"n\":2,\"at\"\n".into(),
        "[]\n".into(),
        good(1),
        good(MOST_NUMBER + 1),
        other("build PA", "check PA safety"),
        other("build PA", "somebody"),
        other("\"PB\"", "\"../x\""),
        other("\"tell\"", "\"ask\"").replace("\"PB\"", "\"all\""),
        other("\"re\":null", "\"re\":1"),
        other("\"tell\"", "\"answer\""),
        other("It is", &"x".repeat(MOST_TEXT + 1)),
        other("It is", "\\u001b[2J"),
    ] {
        let text = format!("{}{broken}{}", good(1), good(3));
        assert_eq!(numbers(&text), (vec![1, 3], vec![2]), "{broken}");
    }
    assert_eq!(numbers(""), (vec![], vec![]));
}

/// A leave opens files, so nothing that only looks like one counts.
#[test]
fn only_a_whole_leave_of_the_desk_is_one() {
    let read = |it: &serde_json::Value| numbers(&format!("{}\n{it}\n", line(1)));
    assert_eq!(read(&leave(2)), (vec![1, 2], vec![]));
    let long: Vec<String> = (0..100).map(|n| format!("docs/page-{n:03}.md")).collect();
    for (key, value) in [
        ("from", json!("build PB")),
        ("to", json!("IN")),
        ("to", json!("desk")),
        ("to", json!("all")),
        ("text", json!("a\u{1b}[2J")),
        ("text", json!(" ")),
        ("files", json!([])),
        ("files", json!(["src/a.rs", "../a.rs"])),
        ("files", json!(["/etc/passwd"])),
        ("files", json!(["src/"])),
        ("files", json!(["./src/a.rs"])),
        ("files", json!(["a`b"])),
        ("files", json!(["a\tb"])),
        ("files", json!("src/a.rs")),
        ("files", json!(long)),
        ("kind", json!("tell")),
    ] {
        let mut broken = leave(2);
        broken[key] = value;
        assert_eq!(read(&broken), (vec![1], vec![2]), "{broken}");
    }
    let mut without = leave(2);
    without.as_object_mut().unwrap().remove("files");
    assert_eq!(read(&without), (vec![1], vec![2]));
    let mut tell: serde_json::Value = serde_json::from_str(&line(2)).unwrap();
    tell["text"] = json!("x");
    assert_eq!(read(&tell).0, [1, 2]);
    tell["files"] = json!(["src/a.rs"]);
    assert_eq!(read(&tell), (vec![1], vec![2]), "no other kind has files");
}

/// Half a line of a writer that was killed is not glued to the next one, and its number is not given again.
#[test]
fn behind_half_a_line_the_next_one_is_whole() {
    let dir = tempfile::tempdir().unwrap();
    let exchange = Exchange::of(dir.path(), "001-parser");
    let file = dir.path().join("001-parser/talk.jsonl");
    std::fs::create_dir(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!("{}\n{{\"n\":2,\"at", line(1))).unwrap();
    let n = exchange.append(&Draft {
        kind: Kind::Ask,
        from: DESK,
        to: "PA",
        re: None,
        text: "How?",
        files: &[],
    });
    assert_eq!(n.unwrap(), 3);
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(numbers(&text), (vec![1, 3], vec![2]));
    assert!(text.ends_with("\n"));
}

#[test]
fn a_file_without_an_end_is_read_so_far_and_takes_no_more() {
    let dir = tempfile::tempdir().unwrap();
    let exchange = Exchange::of(dir.path(), "001-parser");
    let file = dir.path().join("001-parser/talk.jsonl");
    std::fs::create_dir(file.parent().unwrap()).unwrap();
    std::fs::write(&file, line(1) + "\n").unwrap();
    let whole = OpenOptions::new().write(true).open(&file).unwrap();
    whole.set_len(MOST_BYTES * 4).unwrap();
    let record = exchange.read().unwrap();
    assert_eq!((record.messages.len(), record.broken), (1, vec![2]));
    let draft = Draft {
        kind: Kind::Ask,
        from: DESK,
        to: "PA",
        re: None,
        text: "How?",
        files: &[],
    };
    assert!(exchange.append(&draft).is_err());
}

#[test]
fn an_answer_that_was_waited_for_is_marked_for_whoever_ran_then() {
    let dir = tempfile::tempdir().unwrap();
    let exchange = Exchange::of(dir.path(), "001-parser");
    exchange.mark("build PA", [2, 5]).unwrap();
    exchange.mark(DESK, [3]).unwrap();
    let marked = |by, since| -> Vec<u64> {
        let all = exchange.marked(by, since).unwrap();
        all.into_iter().collect()
    };
    assert_eq!(marked("build PA", 0), [2, 5]);
    assert_eq!(marked(DESK, 0), [3]);
    let later = clock::now_ms() + 60_000;
    assert!(marked("build PA", later).is_empty(), "another agent");
}

/// Whoever writes a reader of the record goes by that page.
#[test]
fn the_documented_record_is_this_one() {
    let document = include_str!("../../../../../docs/formats.md");
    let (_, from) = document.split_once("### The messages of a wave").unwrap();
    let (section, _) = from.split_once("\n## ").unwrap();
    let row = |line: &str| Some(line.strip_prefix("| `")?.split_once('`')?.0.to_string());
    let mut documented: Vec<String> = section.lines().filter_map(row).collect();
    let mut own: Vec<String> = leave(1).as_object().unwrap().keys().cloned().collect();
    documented.sort();
    own.sort();
    assert_eq!(documented, own);
    let (_, example) = section.split_once("```json\n").unwrap();
    let (example, _) = example.split_once("```").unwrap();
    assert_eq!(numbers(example), (vec![1, 2, 3], vec![]));
}
