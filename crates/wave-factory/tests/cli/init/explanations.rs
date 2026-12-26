//! The explanations in `factory/OPEN.md` and `factory/waves/README.md`: `doctor` names those that are not this version's, and
//! `init` prints these and changes nothing.

use crate::harness::{Ran, World};

const OPEN: &str = "factory/OPEN.md";
const WAVES: &str = "factory/waves/README.md";

fn set_up() -> World {
    let w = World::empty();
    w.run(&["init"]).expect(0, &[]);
    w
}

/// What `doctor` says of them, with the word before it.
fn said(w: &World) -> Option<String> {
    let ran = w.run(&["doctor"]);
    let mut lines = ran.out.lines().filter(|l| l.contains(" explanations: "));
    let line = lines.next().map(str::to_string);
    assert_eq!(lines.count(), 0, "{}", ran.out);
    line
}

fn text(w: &World, file: &str) -> String {
    std::fs::read_to_string(w.root.join(file)).unwrap()
}

/// Runs `init` once more, which leaves both files as they are, byte by byte.
#[track_caller]
fn again(w: &World) -> Ran {
    let read = || [OPEN, WAVES].map(|file| std::fs::read(w.root.join(file)).ok());
    let before = read();
    let ran = w.run(&["init"]).expect(0, &[]);
    for (before, now) in before.into_iter().zip(read()) {
        assert!(before.is_none() || before == now);
    }
    ran
}

const HEAD: &str = "What is still to do. The desk keeps it";
const BELOW: &str = "## For the next wave";
const README: &str = "One file per wave, `<wave>.json`";

#[test]
fn those_of_this_version_are_right_however_they_are_wrapped() {
    let w = set_up();
    let ok =
        Some("ok      explanations: the explanations in factory/ are those of this version".into());
    assert_eq!(said(&w), ok);
    // The entries are the project's own, and so is every group.
    let open = text(&w, OPEN);
    let own = open.replace(
        "## Later\n",
        "## Ideas\n- A point.\n\nMore words of its own.\n",
    );
    let head = own.find(BELOW).unwrap();
    let (head, below) = own.split_at(head);
    w.write(OPEN, &format!("{}\n\n{below}", head.replace('\n', " ")));
    let waves = text(&w, WAVES);
    w.write(WAVES, &waves.replace(' ', "\r\n"));
    assert_eq!(said(&w), ok);
    let ran = again(&w);
    for words in [HEAD, README, BELOW] {
        assert!(!ran.out.contains(words), "{words} in {}", ran.out);
    }
}

#[test]
fn each_file_with_other_words_is_named_and_gets_those_of_this_version_from_init() {
    let w = set_up();
    let (open, waves) = (text(&w, OPEN), text(&w, WAVES));
    for (file, whole, printed, other) in
        [(OPEN, &open, HEAD, README), (WAVES, &waves, README, HEAD)]
    {
        w.write(file, &whole.replacen("wave", "surge", 1));
        let note = said(&w).unwrap();
        assert!(note.starts_with("note "), "{note}");
        for words in [
            file,
            "an earlier one or because somebody changed them",
            "`wave-factory init`",
        ] {
            assert!(note.contains(words), "{words} in {note}");
        }
        let its = if file == OPEN { WAVES } else { OPEN };
        assert!(!note.contains(its), "{note}");
        let ran = again(&w).expect(0, &[&format!("{file} was there"), printed]);
        assert!(
            !ran.out.contains(other) && !ran.out.contains(BELOW),
            "{}",
            ran.out
        );
        w.write(file, whole);
    }
    // Both at once are one line. Nothing of it is missing: the project works with the old ones.
    w.write(OPEN, "# Open\n\n## Later\n- A point.\n");
    w.write(WAVES, "Ours.\n");
    let note = said(&w).unwrap();
    assert!(
        note.contains(&format!("in {OPEN} and {WAVES} are")),
        "{note}"
    );
    assert!(note.starts_with("note "), "{note}");
    again(&w).expect(0, &[HEAD, README]);
}

/// The branch is one of the values that they are filled in with.
#[test]
fn the_project_s_own_values_stand_in_them() {
    let w = set_up();
    let config = text(&w, "wave-factory.toml");
    let trunk = config.replace("main = \"main\"", "main = \"trunk\"");
    assert_ne!(trunk, config);
    w.write("wave-factory.toml", &trunk);
    assert!(said(&w).unwrap().contains(&format!("in {WAVES} are")));
    again(&w).expect(0, &["git rev-parse trunk"]);
    let waves = text(&w, WAVES);
    w.write(WAVES, &waves.replace("rev-parse main", "rev-parse trunk"));
    assert!(said(&w).unwrap().starts_with("ok "));
}

#[test]
fn a_file_that_is_missing_is_no_matter_of_theirs() {
    let w = set_up();
    std::fs::remove_file(w.root.join(WAVES)).unwrap();
    assert!(said(&w).unwrap().starts_with("ok "));
    std::fs::remove_file(w.root.join(OPEN)).unwrap();
    assert_eq!(said(&w), None);
}

/// The project works without them, and one that cannot be read hides nothing of the other.
#[test]
fn a_file_that_cannot_be_read_is_a_note_beside_the_other_one() {
    let w = set_up();
    std::fs::write(w.root.join(OPEN), b"# Open \xff\n\n## Later\n").unwrap();
    let note = said(&w).unwrap();
    assert!(note.starts_with("note "), "{note}");
    assert!(note.contains(&format!("cannot read {OPEN}")), "{note}");
    assert!(!note.contains(WAVES), "{note}");
    w.write(WAVES, "Ours.\n");
    let note = said(&w).unwrap();
    assert!(note.starts_with("note "), "{note}");
    for words in [&format!("cannot read {OPEN}"), &format!("in {WAVES} are")] {
        assert!(note.contains(words), "{words} in {note}");
    }
}
