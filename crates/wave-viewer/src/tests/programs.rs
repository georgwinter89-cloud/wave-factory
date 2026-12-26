//! Programs of their own: which word of a command is one, and which command of a line decides.

use super::{Disk, rules};
use crate::classify::{Call, classify};
use crate::model::Kind;
use crate::shell::{READERS, WRITERS};
use serde_json::json;

fn bash(cmd: &str) -> Call {
    classify(&rules(), "Bash", &json!({ "command": cmd }), false)
}

/// The program that a command shows; none when it shows something else.
fn shown(cmd: &str) -> Option<String> {
    let c = bash(cmd);
    let name = c.target.strip_prefix("m:app-").map(String::from);
    assert_eq!(name.is_some(), c.kind == Kind::App, "{cmd}: {c:?}");
    if let Some(name) = &name {
        let say = serde_json::to_value(&c.say).unwrap();
        assert_eq!(
            say,
            json!({ "key": "act.program", "args": { "name": name } })
        );
    }
    name
}

#[test]
fn a_program_of_its_own_is_found_behind_what_starts_it() {
    for (cmd, name) in [
        ("blender -b a.blend -o out.png", "blender"),
        (
            "/opt/blender-5.0/blender -b a.blend > render.log 2>&1",
            "blender",
        ),
        ("~/apps/godot --headless", "godot"),
        (
            "cd /home/alice/notes && nice -n 19 timeout 600 ffmpeg -i a.mp4 b.gif",
            "ffmpeg",
        ),
        (
            "sudo -u alice env -u DISPLAY ffmpeg -i a.mp4 b.gif",
            "ffmpeg",
        ),
        (
            "xvfb-run -a -s '-screen 0 1280x720x24' blender -b a.blend",
            "blender",
        ),
        (
            "xvfb-run --server-args='-screen 0 1x1x24' -- blender -b a.blend",
            "blender",
        ),
        (
            "flatpak run --branch stable --filesystem=home org.blender.Blender -b a.blend",
            "Blender",
        ),
        (
            "flatpak --user run org.inkscape.Inkscape//stable a.svg",
            "Inkscape",
        ),
        ("for f in *.blend; do blender -b \"$f\"; done", "blender"),
        ("if ! blender -b a.blend; then exit 1; fi", "blender"),
        ("(blender -b a.blend)", "blender"),
        ("OUT=$(blender --version | head -1); echo $OUT", "blender"),
        ("OUT=\"$(blender --version)\"", "blender"),
        (
            "render() { blender -b \"$1\"; }; render a.blend; render b.blend",
            "blender",
        ),
        (
            "bash -c 'mkdir -p out && blender -b a.blend' && cat out/log",
            "blender",
        ),
        (
            "render(){ blender -b \"$1\"; }; render a.blend; render b.blend",
            "blender",
        ),
        (
            "function render { blender -b \"$1\"; }; render a.blend",
            "blender",
        ),
        (
            "function render () { blender -b \"$1\"; }; render a.blend",
            "blender",
        ),
        (
            "function render(){ blender -b \"$1\"; }; render a.blend",
            "blender",
        ),
        ("render()(blender -b a.blend); render", "blender"),
        // One definition right inside of another.
        ("f(){ g(){ blender -b x; }; g; }; f", "blender"),
        ("function f { g (){ blender -b x; }; g; }; f", "blender"),
        ("f () { function g { blender -b x; }; g; }; f", "blender"),
        ("$HOME/apps/godot --headless", "godot"),
        ("\"${HOME}/apps/godot\" --headless", "godot"),
        ("g++ -o x x.cpp", "g++"),
        ("/usr/bin/clang++ -o x x.cpp", "clang++"),
        ("OUT=\"$(blender -b \"a b.blend\" | tail -1)\"", "blender"),
        ("echo \"$(date \"+%F\")\" && blender -b a.blend", "blender"),
        // The bracket is never closed: then it is a text like any other.
        ("echo \"$(\"; blender -b a.blend", "blender"),
        ("cat a.txt | ffmpeg -i - b.gif | tee log", "ffmpeg"),
        ("blender -b a.blend & sleep 5; wait", "blender"),
        (
            "cp a.blend b.blend && sed -i s/a/b/ x && blender -b b.blend",
            "blender",
        ),
    ] {
        assert_eq!(shown(cmd).as_deref(), Some(name), "{cmd}");
    }
}

/// Such a name would hide the program that has it.
#[test]
fn brackets_in_an_argument_define_no_function() {
    assert_eq!(crate::bash::functions("grep 'main()' x.rs"), [""; 0]);
    assert_eq!(
        crate::bash::functions("f(){ function g { h; }; }"),
        ["f", "g"]
    );
}

/// Every way to write a function shows what it runs, and hides its own name.
#[test]
fn the_programs_in_a_function_are_seen_however_it_is_written() {
    for form in [
        "render (){ BODY; }",
        "function render (){ BODY; }",
        "render ()( BODY )",
        "render ()(BODY)",
        "render ( ) { BODY; }",
        "function render ( ) { BODY; }",
        "render ()\n{\n  BODY\n}",
        "render()\n{\n  BODY\n}",
        "function render ()\n{\n  BODY\n}",
        "function render()\n{\n  BODY\n}",
        "function render\n{\n  BODY\n}",
        "function render () {\n  BODY\n}",
    ] {
        let run = |body: &str| format!("{}\nrender a; render b", form.replace("BODY", body));
        let cmd = run("blender -b \"$1\"");
        assert_eq!(shown(&cmd).as_deref(), Some("blender"), "{cmd}");
        let cmd = run("cat \"$1\"");
        assert_eq!(shown(&cmd), None, "{cmd}");
    }
}

#[test]
fn a_word_that_is_no_program_of_its_own_gets_no_card() {
    for cmd in [
        "./load-it a b",
        "tools/render a.blend",
        "/home/alice/notes/tools/render a",
        "/home/alice/notes-wt/002-search-PA/tools/render a",
        "/tmp/build/render a",
        "/opt/other/target/release/render a",
        "/home/alice/.local/../notes/tools/render a",
        "bash render.sh",
        "sh -x ./render.sh",
        "$TOOL -b a.blend",
        "${TOOL} -b a.blend",
        "`which blender` -b a.blend",
        "command -v blender ffmpeg",
        "which blender",
        "flatpak install org.blender.Blender",
        "flatpak list",
        "HEAD=$(git rev-parse HEAD)",
        "files=(one two three); echo ${files[@]}",
        "files=(\n  one\n  two\n)\necho",
        "case $x in blender) echo yes;; esac",
        "for blender in a b; do echo $blender; done",
        "render() { cat \"$1\"; }; render a; render b",
        "function render { cat \"$1\"; }; render a",
        "r(){ cat \"$1\"; }; r a; r b",
        "function r(){ cat a; }; r a",
        "function r () { cat a; }; r a",
        "r()(cat a); r",
        "echo \"$(grep -E \"passed|green|GREEN\" f | tail -1)\"",
        "N=\"$(grep -E \"passed|green\" f | tail -1)\"; echo $N",
        "echo \"$(sed 's/)//' f | grep -v \"$(cat a | grep \"x|green\")\") passed|green\"",
        "echo \"$(cat f # it's a|green)\n)\"",
        "echo \"$(cat f # it's\n grep \"x|green|y\" f)\"",
        "echo \"$(grep -E \"a\\\"|green|y\" f)\"",
        "echo \"$(cat \"$(sed 's/\"//' a)\" | grep \"x|green|y\")\"",
        "$HOME/notes/tools/render a",
        "${HOME}/notes-wt/002-search-PA/tools/render a",
        "++ a",
        "[[ -f blender ]] && echo yes",
        "python3.12 render.py",
        "/usr/bin/node render.js",
        "/usr/bin/tar xf a.tar",
        "ssh pi blender -b a.blend",
        "npm run render",
        "internal-42 a",
        "cat > note.md <<'EOF'\nblender -b a.blend\nEOF",
    ] {
        assert_eq!(shown(cmd), None, "{cmd}");
    }
    for name in READERS.iter().chain(&WRITERS) {
        assert_eq!(shown(&format!("{name} a")), None, "{name}");
    }
}

/// What stands in a command inside of quotes is cut nowhere: neither its brackets nor its own quotes end what is around them.
#[test]
fn a_command_inside_of_quotes_stays_whole() {
    for inner in [
        r#"$( (cat a; cat b) | grep "x|green")"#,
        r#"$(grep "a(" f | grep "x|green")"#,
        r#"$(grep ")" f; grep ')' f; grep "x|green" f)"#,
        r#"$(tr '\' / < f; grep "x|green" f)"#,
        r#"$(grep " # " f | grep "x|green")"#,
        r#"$(cat "$(sed 's/"//' a)" | grep "x|green")"#,
    ] {
        let line = format!("echo \"{inner} b|c\"");
        let whole = [(line.clone(), false)];
        assert_eq!(crate::quotes::segments(&line), whole);
        let word = format!("{inner} b|c");
        assert_eq!(crate::quotes::words(&line), ["echo", &word]);
    }
}

/// Brackets that are never closed are looked for once. Again behind each of them, this would take minutes.
#[test]
fn a_long_text_of_open_brackets_is_read_once() {
    let text = format!("echo \"{}", "$(".repeat(100_000));
    assert_eq!(crate::quotes::segments(&text), [(text.clone(), false)]);
    assert_eq!(crate::quotes::words(&text), ["echo", &text[6..]]);
}

/// Once a bracket has no end, none is looked for behind it: the next quote ends the text, and the bar parts two commands.
#[test]
fn a_bracket_that_is_never_closed_hides_no_command_behind_it() {
    let segments = crate::quotes::segments(r#"echo "$( $(grep "a|b" f)"#);
    assert_eq!(segments.len(), 2, "{segments:?}");
}

/// Where the config names no folder for the worktrees they lie where `wave-factory` puts them.
#[test]
fn a_tool_in_a_worktree_is_the_project_s_own_without_a_word_in_the_config() {
    let d = Disk::new();
    let config = "[project]\nname = \"papers\"\n";
    d.write(&d.root().join("wave-factory.toml"), config);
    let tool = d.base().join("alice/papers-wt/002-search-PA/tools/render");
    let shown = d.ctx().rules.red.line(tool.to_str().unwrap(), 200);
    assert_eq!(shown, "wt/002-search-PA/tools/render");

    let p = crate::project::Project::from_config(
        &config.parse().unwrap(),
        "/home/alice/notes".into(),
        "/home/alice/notes".into(),
        std::path::Path::new("/home/alice/.local/state"),
        Vec::new(),
    );
    let rules = crate::rules::Rules::new(&p, Default::default());
    let shown = |cmd: &str| classify(&rules, "Bash", &json!({ "command": cmd }), false).target;
    assert_eq!(
        shown("/home/alice/papers-wt/002-search-PA/tools/render a"),
        ""
    );
    assert_eq!(shown("/home/alice/other/tools/render a"), "m:app-render");
}

/// A build, a test, a held device and what goes to git or the web tell more than a program; files tell less.
#[test]
fn a_more_telling_command_beside_a_program_decides() {
    for (cmd, target) in [
        ("blender -b a.blend && cargo build", "m:compiler"),
        ("cargo test -p store; blender -b a.blend", "m:tests"),
        (
            "wave-factory device hold pi --who me -- blender -b a.blend",
            "m:dev-pi",
        ),
        ("blender -b a.blend && git commit -m x", "m:git"),
        ("cargo fmt && blender -b a.blend", "m:app-blender"),
        ("blender -b a.blend && cat factory/OPEN.md", "m:app-blender"),
    ] {
        let c = bash(cmd);
        assert_eq!(c.target, target, "{cmd}");
        assert!(c.also.iter().all(|(_, t)| !t.starts_with("m:app-")));
    }
    let c = bash("blender -b a.blend && cat factory/OPEN.md");
    assert_eq!(c.also, [(Kind::Read, "b:open".to_string())]);
}
