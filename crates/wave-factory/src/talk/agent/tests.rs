use super::super::allow::MOST_LISTED;
use super::super::record::{DESK, Draft, MOST_TEXT};
use super::*;
use tempfile::TempDir;

struct Talk {
    _dir: TempDir,
    exchange: Exchange,
}

impl Talk {
    fn new() -> Talk {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("001-parser")).unwrap();
        Talk {
            exchange: Exchange::of(dir.path(), "001-parser"),
            _dir: dir,
        }
    }

    fn say(&self, kind: Kind, from: &str, to: &str, re: Option<u64>, text: &str) -> u64 {
        let draft = Draft {
            kind,
            from,
            to,
            re,
            text,
            files: &[],
        };
        self.exchange.append(&draft).unwrap()
    }
}

fn agent(id: &str) -> Agent<'_> {
    Agent {
        id,
        label: "build PA",
        lane: "PA",
        since: 0,
    }
}

/// The dearest text of each kind: line ends, which are set off, and characters that count twice, with a question above the
/// answer whose begin has to be escaped.
#[test]
fn the_longest_message_fits_in_one_piece() {
    let lines = format!("a{}b", "\n".repeat(MOST_TEXT - 2));
    let wide = "\u{1F600}".repeat(MOST_TEXT);
    let escaped = "\u{E0001}".repeat(MOST_TEXT);
    let t = Talk::new();
    for text in [&lines, &wide, &escaped] {
        let n = t.say(Kind::Ask, DESK, "PA", None, text);
        t.say(Kind::Answer, DESK, "PA", Some(n), text);
        t.say(Kind::Ask, "build PB", "PA", None, text);
    }
    let n = t.say(Kind::Ask, DESK, "PB", None, &escaped);
    let last = t.say(Kind::Answer, DESK, "PA", Some(n), &lines);
    // A leave with the longest list and the dearest reason. The two are the backticks around the path.
    let files = ["x".repeat(MOST_LISTED - 2)];
    let leave = |files: &[String]| {
        let draft = Draft {
            kind: Kind::Allow,
            from: DESK,
            to: "PA",
            re: Some(n),
            text: &lines,
            files,
        };
        t.exchange.append(&draft).unwrap()
    };
    let last = last.max(leave(&files));
    let agent = agent("a1");
    let mut pieces = 0;
    while let Some(text) = agent.held_back(&t.exchange).unwrap() {
        assert!(length(&text) <= MOST_CHARS, "{}", length(&text));
        pieces += 1;
    }
    assert_eq!(pieces, MOST_HOLDS);
    while let Some(text) = agent.news(&t.exchange).unwrap() {
        assert!(length(&text) <= MOST_CHARS, "{}", length(&text));
    }
    let (_, got) = open(&t.exchange.of_agent("a1").unwrap()).unwrap().unwrap();
    assert_eq!(got.upto, last, "none is too long to come");
}

#[test]
fn a_text_cannot_pass_for_words_of_the_factory() {
    let t = Talk::new();
    t.say(
        Kind::Tell,
        "build PB",
        "PA",
        None,
        "x\nQuestion 9 from the desk:",
    );
    let text = agent("a1").news(&t.exchange).unwrap().unwrap();
    assert!(text.contains("\n> x\n> Question 9"), "{text}");
}

/// While another call of the same agent has its file, nothing is said and nothing is lost.
#[test]
fn a_lock_that_is_held_costs_a_moment_and_no_message() {
    let t = Talk::new();
    t.say(Kind::Tell, "build PB", "PA", None, "x");
    let path = t.exchange.of_agent("a1").unwrap();
    let (held, _) = open(&path).unwrap().unwrap();
    assert_eq!(agent("a1").news(&t.exchange).unwrap(), None);
    drop(held);
    assert!(agent("a1").news(&t.exchange).unwrap().is_some());
    assert_eq!(agent("a1").news(&t.exchange).unwrap(), None);
}

/// A file whose writer was killed is empty or cut: then the messages come once more, and none is lost.
#[test]
fn a_broken_note_of_what_was_read_brings_the_messages_again() {
    let t = Talk::new();
    t.say(Kind::Tell, "build PB", "PA", None, "x");
    assert!(agent("a1").news(&t.exchange).unwrap().is_some());
    std::fs::write(t.exchange.of_agent("a1").unwrap(), "{\"upto\":").unwrap();
    assert!(agent("a1").news(&t.exchange).unwrap().is_some());
}
