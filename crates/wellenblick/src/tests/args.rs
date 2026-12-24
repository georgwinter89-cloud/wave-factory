use crate::{Args, Stop, parse};

fn read(words: &[&str]) -> Result<Args, String> {
    parse(words.iter().map(|w| w.to_string())).map_err(|e| match e {
        Stop::Help => "help".into(),
        Stop::Version => "version".into(),
        Stop::Wrong(m) => m,
    })
}

#[test]
fn the_defaults_and_every_option() {
    let a = read(&[]).unwrap();
    assert_eq!(
        (a.project.to_str(), a.port, a.demo, &*a.lang),
        (Some("."), 8790, false, "")
    );
    assert!(a.run.is_none() && a.claude.is_none());
    let a = read(&[
        "--project",
        "/p",
        "--port",
        "0",
        "--run",
        "wf_0a1b-2",
        "--lang",
        "de",
        "--claude-dir",
        "/c",
    ])
    .unwrap();
    assert_eq!(
        (a.project.to_str(), a.port, a.demo, &*a.lang),
        (Some("/p"), 0, false, "de")
    );
    assert_eq!(a.run.as_deref(), Some("wf_0a1b-2"));
    assert_eq!(a.claude.unwrap().to_str(), Some("/c"));
    let a = read(&["--lang", "en", "--demo", "--port", "9000"]).unwrap();
    assert_eq!((a.port, a.demo, &*a.lang), (9000, true, "en"));
    assert!(!a.programs);
    let a = read(&[
        "--programs",
        "--project",
        "/p",
        "--run",
        "wf_0a",
        "--claude-dir",
        "/c",
    ]);
    assert!(a.unwrap().programs);
}

#[test]
fn a_wrong_option_says_what_is_wrong() {
    for (words, part) in [
        (&["--film"][..], "unknown option --film"),
        (&["--port"], "--port needs a value"),
        (&["--port", "70000"], "--port needs a number"),
        (&["--run", "../../etc"], "--run needs a run id"),
        (&["--lang", "fr"], "--lang knows en and de"),
        (&["--demo", "--run", "wf_0a"], "--run does not go with it"),
        (&["--project", "/p", "--demo"], "--project does not go with"),
        (&["--programs", "--demo"], "--programs does not go with it"),
        (&["--programs", "--port", "0"], "--port does not go with it"),
        (
            &["--lang", "de", "--programs"],
            "--lang does not go with it",
        ),
        (&["--help"], "help"),
        (&["-V"], "version"),
    ] {
        let said = read(words).err().unwrap();
        assert!(said.contains(part), "{words:?} said {said}");
    }
}
