//! What a command does to each knowledge file: a reader never counts as a writer, whatever else the command does.

use super::{call, result, rules};
use crate::classify::classify;
use crate::model::{Dir, Kind};
use crate::python::touched;
use crate::transcript::Parser;
use serde_json::json;

/// The banks of a command by what it does to them, in the order the page gets them.
fn banks(cmd: &str) -> Vec<(Kind, String)> {
    let c = classify(&rules(), "Bash", &json!({ "command": cmd }), false);
    let all = std::iter::once((c.kind, c.target)).chain(c.also);
    all.filter(|(_, target)| target.starts_with("b:")).collect()
}

fn read(bank: &str) -> (Kind, String) {
    (Kind::Read, bank.into())
}

fn written(bank: &str) -> (Kind, String) {
    (Kind::Write, bank.into())
}

const SCRIPT: &str = "cat > try.py <<'E'\nprint('hello')\nE\ngrep -n word factory/CONTRACTS.md";

#[test]
fn a_command_that_writes_one_file_only_reads_the_other() {
    let table = [
        (SCRIPT, vec![read("b:contracts")]),
        (
            "grep x factory/CONTRACTS.md; echo y >> factory/OPEN.md",
            vec![written("b:open"), read("b:contracts")],
        ),
        (
            "echo y >> factory/OPEN.md && cat factory/CONTRACTS.md",
            vec![written("b:open"), read("b:contracts")],
        ),
        (
            "grep x factory/CONTRACTS.md > factory/OPEN.md",
            vec![written("b:open"), read("b:contracts")],
        ),
        // Both to the same file, in either order.
        (
            "cat factory/OPEN.md; sed -i s/a/b/ factory/OPEN.md",
            vec![written("b:open")],
        ),
        (
            "sed -i s/a/b/ factory/OPEN.md; cat factory/OPEN.md",
            vec![written("b:open")],
        ),
        (
            "cp factory/OPEN.md factory/DECISIONS.md",
            vec![written("b:decisions"), read("b:open")],
        ),
        ("cp factory/OPEN.md /tmp/x", vec![read("b:open")]),
        // The rules of a wave, as its agents read them.
        (
            "git -C /home/alice/notes show 1a2b3c:factory/BUILD-RULES.md",
            vec![read("b:rules")],
        ),
        (
            "mv factory/OPEN.md factory/DECISIONS.md",
            vec![written("b:open"), written("b:decisions")],
        ),
        // A build decides the kind of the whole command, not what happens to the files.
        (
            "cat factory/BUILD-RULES.md && cargo build && echo x >> factory/OPEN.md",
            vec![read("b:rules"), written("b:open")],
        ),
    ];
    for (cmd, want) in table {
        assert_eq!(banks(cmd), want, "{cmd}");
    }
}

#[test]
fn python_reads_one_file_and_writes_another() {
    let table = [
        (
            "python3 - <<'E'\nt = open('factory/CONTRACTS.md').read()\nopen('factory/OPEN.md', 'w').write(t)\nE",
            vec![written("b:open"), read("b:contracts")],
        ),
        (
            "python3 - <<'E'\np='factory/OPEN.md'\ns=open(p).read()\nq = 'factory/CONTRACTS.md'\nr=open(q).read()\nopen(p,'w').write(s)\nE",
            vec![written("b:open"), read("b:contracts")],
        ),
        (
            "python3 -c \"from pathlib import Path; Path('factory/OPEN.md').write_text(Path('factory/CONTRACTS.md').read_text())\"",
            vec![written("b:open"), read("b:contracts")],
        ),
        // It writes another file altogether.
        (
            "python3 - <<'E'\n# don't touch open('factory/CONTRACTS.md')\nwith open('out.txt', mode='a') as f: f.write('x')\nE",
            vec![read("b:contracts")],
        ),
        (
            "python3 - <<'E'\nopen('factory/OPEN.md', encoding='utf-8', mode='w').write(open('factory/CONTRACTS.md', encoding='utf-8').read())\nE",
            vec![written("b:open"), read("b:contracts")],
        ),
        (
            "python3 - <<'E'\nt = open('factory/CONTRACTS.md').read()\nwith open(\n    'factory/OPEN.md',\n    'w',\n) as f:\n    f.write(t)\nE",
            vec![written("b:open"), read("b:contracts")],
        ),
        (
            "python3 - <<'E'\nimport os\nt = open('factory/CONTRACTS.md').read()\nopen('factory/OPEN.md.new', 'w').write(t)\nos.replace('factory/OPEN.md.new', 'factory/OPEN.md')\nE",
            vec![written("b:open"), read("b:contracts")],
        ),
        (
            "python3 - factory/OPEN.md <<'E'\nimport sys\nt = open('factory/CONTRACTS.md').read()\nopen(sys.argv[1], 'w').write(t)\nE",
            vec![written("b:contracts"), written("b:open")],
        ),
        (
            "python3 - factory/OPEN.md <<'E'\nimport sys\nprint(open(sys.argv[1]).read())\nE",
            vec![read("b:open")],
        ),
        // The text names the word python, but runs none.
        ("echo \"python 'factory/OPEN.md' 'w'\"", vec![]),
    ];
    for (cmd, want) in table {
        assert_eq!(banks(cmd), want, "{cmd}");
    }
}

#[test]
fn what_python_writes_is_found_through_names() {
    let of = |text: &str| {
        let t = touched(text);
        (t.reads, t.writes)
    };
    for text in [
        "for p in ['factory/OPEN.md', 'a.md']:\n    open(p, 'r+')",
        "files = ['factory/OPEN.md']\nfor f in files:\n    f.write_text('x')",
        "root = Path('.')\n(root / 'factory' / 'OPEN.md').write_text('x')",
        "a, b = 'factory/OPEN.md', 1\nwith a.open('a') as f: pass",
        "open(os.path.join(root, 'factory/OPEN.md'), \"wb\")",
        "shutil.copyfile(tmp, 'factory/OPEN.md')",
        "p = Path('factory/OPEN.md')\nPath('x.md').replace(p)",
        "tmp.rename('factory/OPEN.md')",
        "os.rename('factory/OPEN.md', 'old.md')",
        "os.replace(\n    tmp,\n    os.path.join(root, 'factory/OPEN.md'),\n)",
        // Which file the function writes, nobody can tell from its line.
        "def put(path, s):\n    open(path, 'w').write(s)\nput('factory/OPEN.md', 'x')",
    ] {
        assert_eq!(of(text), (vec![], vec!["b:open"]), "{text}");
    }
    for text in [
        "shutil.copy('factory/OPEN.md', 'x.md')",
        "s = open('factory/OPEN.md').read().replace('a', 'w')",
        "open(  # see (below\nx = 1\nprint('factory/OPEN.md')",
        "open('factory/OPEN.md', 'r', encoding='utf-8')",
        // A bracket in quotes is none.
        "t = open('factory/OPEN.md').read(); print(t.replace(')', ''))",
        "t = open('factory/OPEN.md').read()\nt = t.replace(');', ';')",
        "s = open('src/a.rs').read().replace('foo)', 'bar)')\nopen('src/a.rs', 'w').write(s)\nprint(open('factory/OPEN.md').read())",
        "s = s.replace('foo(', 'bar(')\nq = 'src/b.rs'\nopen(q, 'w').write(s)\nprint(open('factory/OPEN.md').read())",
        "t = open('factory/OPEN.md').read()\nt = t.replace(\"(\", '')\nout = 'notes.txt'\nopen(out, 'w').write(t)",
        // Nor is one in a comment.
        "a = open('a.txt')  # see (below\nq = 'src/b.rs'\nopen(q, 'w').write(open('factory/OPEN.md').read())",
        "a = open(  # the first one\n    'a.txt')\nq = 'src/b.rs'\nopen(q, 'w').write(open('factory/OPEN.md').read())",
    ] {
        assert_eq!(of(text), (vec!["b:open"], vec![]), "{text}");
    }
    // A bracket that nothing closes takes only a few lines with it.
    let far = format!(
        "x = open(\n{}p = 'factory/OPEN.md'\nq = 'factory/CONTRACTS.md'\nopen(p, 'w')",
        "\n".repeat(20)
    );
    assert_eq!(of(&far), (vec!["b:contracts"], vec!["b:open"]));
    let two = "s = s.replace('fn a(', 'fn b(')\np = 'factory/OPEN.md'\nq = 'factory/CONTRACTS.md'\nt = open(q).read()\nopen(p, 'w').write(t)";
    assert_eq!(of(two), (vec!["b:contracts"], vec!["b:open"]));
    let odd = "= = 'factory/OPEN.md\nopen(,'w')\n.write_text(\nopen(((";
    assert_eq!(of(odd).0.len(), 0);
}

#[test]
fn an_own_script_keeps_what_the_command_did_to_each_file() {
    let run = "cat > try.sh <<'E'\ncargo test -p store\nE\nbash try.sh; grep -n word factory/CONTRACTS.md";
    let both = "cat > try.sh <<'E'\ncargo test -p store\nE\nbash try.sh > factory/OPEN.md; cat factory/CONTRACTS.md";
    let (r, w) = ((Kind::Read, "b:contracts"), (Kind::Write, "b:open"));
    for (cmd, want) in [(run, vec![r]), (both, vec![w, r])] {
        let want = [vec![(Kind::Test, "m:tests")], want].concat();
        assert_eq!(of_events(cmd), [want.clone(), want].concat(), "{cmd}");
    }
}

/// The kind and the target of every event the page gets for a command: first the call's, then its answer's.
fn of_events(cmd: &str) -> Vec<(Kind, &'static str)> {
    const KNOWN: [&str; 5] = ["m:tests", "m:files", "b:contracts", "b:open", "b:rules"];
    let mut p = Parser::new("a1", false, rules());
    let mut events = Vec::new();
    for line in [
        call(1, "toolu_1", "Bash", json!({ "command": cmd })),
        result(2, "toolu_1", "done", false),
    ] {
        p.feed(&line.to_string(), &mut events);
    }
    let half = events.len() / 2;
    assert!(events[..half].iter().all(|e| e.dir == Dir::Out));
    assert!(events[half..].iter().all(|e| e.dir == Dir::Back));
    let known = |t: &str| *KNOWN.iter().find(|k| **k == t).expect("a known part");
    events.iter().map(|e| (e.kind, known(&e.target))).collect()
}

/// What the owner saw: the bank said "1 written" while nobody had changed its document.
#[test]
fn the_page_gets_a_reader_as_a_reader() {
    let one = [(Kind::Write, "m:files"), (Kind::Read, "b:contracts")];
    assert_eq!(of_events(SCRIPT), [one, one].concat());
}
