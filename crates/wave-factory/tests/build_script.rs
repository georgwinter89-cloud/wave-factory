//! Builds the build script by itself and runs it as cargo would, for one system and for another.

use std::path::Path;
use std::process::{Command, Output};

#[test]
fn it_builds_for_linux_and_says_so_everywhere_else() {
    let dir = tempfile::tempdir().unwrap();
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let script = dir.path().join("build");
    let built = Command::new("rustc")
        .args(["--edition", "2024", "--crate-name", "build", "-o"])
        .args([&script, &project.join("build.rs")])
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", said(&built));
    let templates = dir.path().join("templates.rs");
    let run = |system: &str| {
        let done = Command::new(&script)
            .env("CARGO_MANIFEST_DIR", project)
            .env("OUT_DIR", dir.path())
            .env("CARGO_CFG_TARGET_OS", system)
            .output()
            .unwrap();
        assert!(done.status.success(), "{}", said(&done));
        String::from_utf8(done.stdout).unwrap()
    };
    // cargo shows such a line, and builds nothing that needs this library.
    for system in ["macos", "windows", "android"] {
        let error = "cargo::error=Wave Factory runs on Linux only\n";
        assert_eq!(run(system), error, "{system}");
        assert!(!templates.exists(), "{system}");
    }
    let lines = run("linux");
    assert!(!lines.contains("error"), "{lines}");
    assert!(templates.exists());
}

fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
