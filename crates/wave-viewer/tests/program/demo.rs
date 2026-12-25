//! The demo's texts go by the forms that this program's own projects have.

use crate::harness::{Running, at_home, ends, git, program, wave_factory, write};
use serde_json::Value;

/// The demo is where a new user sees the files of `factory/` first, so `doctor` must have nothing to say to them.
#[test]
fn the_demo_s_knowledge_files_have_the_form_that_doctor_wants() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let root = home.join("inkwell");
    write(
        &root.join("wave-factory.toml"),
        "[project]\nname = \"inkwell\"\n",
    );
    let p = Running::start(&mut program(&home, &["--demo", "--port", "0"]));
    let json = |path: &str| -> Value {
        let answer = p.get(path);
        serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap()
    };
    let runs = json("/api/runs");
    let run = runs[0]["id"].as_str().unwrap();
    let keys = [
        "spec",
        "decisions",
        "contracts",
        "open",
        "reds",
        "rules",
        "upkeep",
    ];
    for key in keys {
        let doc = json(&format!("/api/document?run={run}&key={key}"));
        let file = doc["file"].as_str().unwrap();
        assert!(file.starts_with("factory/"), "{file}");
        write(&root.join(file), doc["text"].as_str().unwrap());
    }
    git(&root, &["init", "-q", "-b", "main"]);
    let doctor = || {
        let mut c = at_home(&home, wave_factory(), &["doctor"]);
        String::from_utf8(ends(c.current_dir(&root)).stdout).unwrap()
    };
    let said = doctor();
    assert!(
        said.contains("the entries in factory/ have their form"),
        "{said}"
    );
    write(&root.join("factory/UPKEEP.md"), "- loose\n");
    let said = doctor();
    assert!(said.contains("texts: factory/UPKEEP.md:1: "), "{said}");
}
