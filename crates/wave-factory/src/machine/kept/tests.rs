use super::*;

fn runner_in(files: &[&str]) -> Option<Vec<String>> {
    let configs: Vec<_> = files
        .iter()
        .map(|text| (PathBuf::from("/home/alice/parser"), text.parse().unwrap()))
        .collect();
    let configs = Configs {
        files: configs,
        ..Configs::default()
    };
    let facts = || Ok(["unix", "target_os=\"linux\""].map(String::from).into());
    let words = configured_runner("x86_64-unknown-linux-gnu", &configs, facts).unwrap()?;
    Some(
        words
            .into_iter()
            .map(|w| w.into_string().unwrap())
            .collect(),
    )
}

#[test]
fn a_runner_is_found_as_cargo_finds_it() {
    let text = "[target.x86_64-unknown-linux-gnu]\nrunner = \"tools/run  -v\"\n";
    let list = "[target.'cfg(unix)']\nrunner = [\"sudo-less\", \"a b\"]\n";
    let other = "[target.thumbv7em-none-eabihf]\nrunner = \"probe\"\n\
                 [target.'cfg(target_os = \"none\")']\nrunner = \"probe\"\n";
    let plain = Some(vec!["/home/alice/parser/tools/run".into(), "-v".into()]);
    assert_eq!(runner_in(&[text]), plain);
    assert_eq!(
        runner_in(&[list, text]),
        plain,
        "the exact name counts first"
    );
    let cfg = Some(vec!["sudo-less".into(), "a b".into()]);
    assert_eq!(runner_in(&[other, list]), cfg);
    assert_eq!(runner_in(&[other, "[target.x]\nlinker = \"cc\"\n"]), None);
}

/// To find the target the compiler may be asked, and when that fails no test starts.
#[test]
fn the_target_is_looked_for_only_when_there_is_a_runner() {
    let gnu = host_targets().remove(0);
    let configs = |text: &str| vec![(PathBuf::from("/"), text.parse().unwrap())];
    let mine = format!("[target.{gnu}]\nrunner = \"r\"\n");
    let never = || -> Res<String> { panic!("looked for without need") };
    let none = |_: &str| None;
    for text in ["", "[target.'cfg(unix)']\nlinker = \"cc\"\n"] {
        let files = Configs {
            files: configs(text),
            ..Configs::default()
        };
        assert_eq!(runner_for(&files, none, never).unwrap(), [""; 0], "{text}");
    }
    let files = Configs {
        files: configs(&mine),
        ..Configs::default()
    };
    assert_eq!(runner_for(&files, none, || Ok(gnu.clone())).unwrap(), ["r"]);
    let kept = |target: &str| (target == gnu).then(|| "k -v".into());
    let of = runner_for(&files, kept, || Ok(gnu.clone())).unwrap();
    assert_eq!(of, ["k", "-v"], "what the variable kept counts first");
    // Here cargo calls the runner itself, but whether another one is meant hangs on the target.
    let given = Configs {
        given: configs(&mine),
        ..Configs::default()
    };
    for (configs, kept) in [
        (&given, &none as &dyn Fn(&str) -> Option<OsString>),
        (&Configs::default(), &kept),
    ] {
        runner_for(configs, kept, || Err(broken("no rustc"))).unwrap_err();
    }
}

#[test]
fn the_compiler_is_asked_only_when_it_matters_and_no_answer_is_an_error() {
    let ask = |text: &str| {
        let configs = Configs {
            files: vec![(PathBuf::from("/"), text.parse().unwrap())],
            ..Configs::default()
        };
        configured_runner("x86_64-unknown-linux-gnu", &configs, || {
            Err(crate::fail::broken("no rustc"))
        })
    };
    for fine in [
        "",
        "[target.'cfg(unix)']\nlinker = \"cc\"\n",
        "[target.x86_64-unknown-linux-gnu]\nrunner = \"r\"\n[target.'cfg(unix)']\nrunner = \"r\"\n",
    ] {
        ask(fine).unwrap();
    }
    let why = ask("[target.'cfg(unix)']\nrunner = \"r\"\n").unwrap_err();
    let why = why.to_string();
    assert!(
        why.contains("cfg(unix)") && why.contains("no rustc"),
        "{why}"
    );
}
