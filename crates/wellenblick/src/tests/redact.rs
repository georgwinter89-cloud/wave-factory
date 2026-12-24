use super::rules;
use crate::redact::{Redactor, cap};
use crate::secrets::{HIDDEN, is_secret_file, touches};

/// Tokens are put together here, so that no scanner takes this file for a leak.
fn token(start: &str, n: usize) -> String {
    let body: String = "aB3dE6gH9jK2mN5pQ8sT1vW4yZ7"
        .chars()
        .cycle()
        .take(n)
        .collect();
    format!("{start}{body}")
}

#[test]
fn every_kind_of_secret_is_hidden() {
    let red = &rules().red;
    let mut secrets = Vec::new();
    for start in [
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "sk-",
        "sk-ant-api03-",
        "xoxb-",
        "glpat-",
        "sk_live_",
    ] {
        let t = token(start, 17);
        secrets.push((format!("curl -d {t} x"), t));
    }
    let aws = format!("AKIA{}", "ABCD2345EFGH6789");
    secrets.push((format!("id {aws}"), aws));
    let word = "correct-horse-7";
    for text in [
        format!("curl -H 'Authorization: Bearer {word}' host"),
        format!("tool --token {word}"),
        format!("tool --password={word}"),
        format!("PASSWORD={word} ./run"),
        format!("passphrase := '{word}'"),
        format!("token => \"{word}\""),
        format!("{{\"api_key\": \"{word}\"}}"),
        format!("git clone https://alice:{word}@example.org/x"),
    ] {
        secrets.push((text, word.into()));
    }
    // As agents write them on a command line, and as files and programs print them.
    for text in [
        r#"curl -d "{\"password\":\"hunter2\"}" http://127.0.0.1:3000/login"#,
        r#"curl -d "{\"Authorization\": \"Bearer hunter2\"}" host"#,
        r#"echo "{\\\"token\\\": \\\"hunter2\\\"}""#,
        r#"password="a \"b hunter2""#,
        "password='cut off hunter2",
        "password=a,hunter2",
        "tool --auth-token hunter2",
        "tool --access-token hunter2",
        "tool --client-secret=hunter2",
        "curl -u alice:hunter2 host",
        "curl -sSu alice:hunter2 host",
        "curl --user 'alice:hunter2' host",
        "sshpass -p hunter2 ssh pi",
        "cargo login hunter2",
        "cargo login --registry mine hunter2",
        "gh secret set TOKEN --body hunter2",
        "gh secret set TOKEN -b hunter2",
        "redis-cli -u redis://:hunter2@host",
        "git clone https://hunter2@example.org/x",
        "DB_PASS=hunter2 ./run",
        "db_pwd: hunter2",
        "credential = hunter2",
        "Cookie: session=hunter2; theme=dark",
        r#"curl -H "Cookie: theme=dark; session=hunter2" host"#,
        "curl -H 'Set-Cookie: a=1; b=hunter2' host",
        "Authorization: Digest username=\"alice\", response=\"hunter2\"",
        r#"curl -H "Authorization: Digest username=\"alice\", response=\"hunter2\"" host"#,
        "X-Auth: Bearer hunter2",
        "password hunter2",
        "machine example.org login alice password hunter2",
        "aws configure set aws_secret_access_key hunter2",
        // Pieces that touch are one value for a shell.
        "tool --password=ab'hunter2' x",
        "tool --token ab,'hunter2'",
        "curl -u alice:'hunter2' host",
        r#"PASSWORD='ab'"hunter2""#,
        r"tool --passphrase 'ab'\''hunter2' x",
        "TOKEN=$(printf hunter2) ./run",
        // Headers as programs write them.
        r#"{"Authorization": ["Basic hunter2"]}"#,
        r#"{"cookie": ["theme=dark", "sid=hunter2"]}"#,
        "{'Authorization': f'Basic hunter2'}",
        // Commands with an option of their own for it.
        "curl -b id=hunter2 host",
        "curl --cookie 'id=hunter2' host",
        "docker login -u alice -p hunter2 example.org",
        "mysql -u alice -phunter2 notes",
        "echo hunter2 | docker login -u alice --password-stdin",
        "printf '%s' hunter2 | gh secret set TOKEN",
        "gh auth login --with-token <<< hunter2",
        "gh secret set TOKEN -b\"hunter2\"",
        "psql postgres://alice:a@hunter2@host/notes",
        // Two colons are no path when no name follows, or when a job of GitHub's says a value so.
        "DB_PASSWORD::=hunter2",
        "::set-output name=password::hunter2",
        "::save-state name=api_token::hunter2",
        "\"password\"::\"hunter2\"",
        "\"password\"::hunter2",
        // Only the scan of `wave-factory` knows these.
        "DB_PASSWORD_PROD=correct-hunter2",
    ] {
        secrets.push((text.into(), "hunter2".into()));
    }
    let hex = "0123456789abcdef".repeat(2);
    secrets.push((format!("sum {hex} file"), hex));
    let pem = format!(
        "-----BEGIN {} KEY-----\nabcdef\n-----END {} KEY-----",
        "PRIVATE", "PRIVATE"
    );
    secrets.push((pem, "abcdef".into()));
    secrets.push(("host 2001:db8::1 up".into(), "2001:db8::1".into()));
    secrets.push(("see internal-42 there".into(), "internal-42".into()));
    for (text, secret) in secrets {
        let shown = red.redact(&text);
        assert!(!shown.contains(&secret), "{text} became {shown}");
        assert!(shown.contains(HIDDEN), "{text} became {shown}");
    }
}

#[test]
fn what_stands_around_a_secret_stays() {
    let red = &rules().red;
    for (text, want) in [
        (
            "curl -H 'Authorization: Digest hunter2' http://127.0.0.1:3000/notes",
            "curl -H 'Authorization: •••' http://127.0.0.1:3000/notes",
        ),
        (
            "curl -H \"Cookie: a=hunter2\" -H \"Accept: text/html\" host",
            "curl -H \"Cookie: •••\" -H \"Accept: text/html\" host",
        ),
        (
            "{\"Authorization\": \"Bearer hunter2\", \"page\": 2}",
            "{\"Authorization\": •••, \"page\": 2}",
        ),
        ("tool --token hunter2 --all", "tool --token ••• --all"),
        ("curl -u alice host", "curl -u alice host"),
        ("curl -b jar.txt host", "curl -b jar.txt host"),
        (
            "{\"cookie\": [\"a=hunter2\", \"b=2\"], \"page\": 2}",
            "{\"cookie\": •••], \"page\": 2}",
        ),
        ("TOKEN=hunter2; ls", "TOKEN=•••; ls"),
        (
            "lexer::token::tests::reads_a_number, use token::{next, peek}, token::<u8>()",
            "lexer::token::tests::reads_a_number, use token::{next, peek}, token::<u8>()",
        ),
    ] {
        assert_eq!(red.redact(text), want);
    }
}

#[test]
fn ordinary_text_stays_as_it_is() {
    let red = &rules().red;
    for text in [
        "cargo test -p store pass",
        "cargo test -p store a_token_is_kept",
        "docker run -u 1000:1000 image",
        "cargo test -p store --lib",
        "crates/store/src/a_rather_long_file_name_for_a_module_in_this_project.rs",
        "git log --oneline -20 10:35:12",
        "https://example.org/docs/page",
        "0 failed; 214 passed",
        "mkdir -p target/x; mysql notes",
        "echo done | tee log",
        // A Rust path assigns nothing, whatever its module is called.
        "test lexer::token::tests::reads_a_number ... FAILED",
        "thread 'lexer::token::tests::reads' (12) panicked at src/token.rs:12:5:",
        "api_key::tests::ends, password::tests::is_long",
    ] {
        assert_eq!(red.redact(text), text);
    }
    // But what is assigned behind one is hidden all the same.
    for text in [
        "token::parse(secret=hunter2)",
        "store::password::set token=hunter2",
    ] {
        let shown = red.redact(text);
        assert!(
            !shown.contains("hunter2") && shown.contains("::"),
            "{shown}"
        );
    }
}

#[test]
fn a_file_of_secrets_is_known_by_its_path() {
    for path in [
        "certs/server.key",
        "01-ca.key",
        "2024-server.key",
        "1-certs/server.key",
        "12:ca.key",
        "deploy/.env",
    ] {
        assert!(is_secret_file(path), "{path}");
    }
    for path in ["src/key.rs", "01-keys.md", "src/token/mod.rs"] {
        assert!(!is_secret_file(path), "{path}");
    }
}

#[test]
fn a_long_line_of_quotes_ends_neither_the_program_nor_its_patience() {
    let line = format!("\"authorization\": \"{}", "\\\"".repeat(100_000));
    // As much stack as a thread of the server has.
    let small = std::thread::Builder::new().stack_size(2 << 20);
    let shown = small
        .spawn(move || {
            [
                rules().red.text(&line),
                rules().red.text(&(line + "\" end")),
            ]
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(shown[0], format!("\"authorization\": {HIDDEN}"));
    assert_eq!(shown[1], format!("\"authorization\": {HIDDEN} end"));
    // Many names, each with a path behind it.
    let paths = "token::".repeat(20_000);
    assert_eq!(rules().red.redact(&paths), paths);
}

#[test]
fn paths_get_short_and_lines_get_cut() {
    let red = &rules().red;
    let line = |s: &str| red.line(s, 80);
    assert_eq!(line("/home/alice/notes/src/lib.rs"), "src/lib.rs");
    assert_eq!(
        line("cd /home/alice/notes-wt/002-search-PA"),
        "cd wt/002-search-PA"
    );
    assert_eq!(line("/home/alice/.bashrc"), "~/.bashrc");
    assert_eq!(line("a\n  b\tc"), "a b c");
    assert_eq!(cap("abcdef", 4), "abc…");
    assert_eq!(cap("äöü", 3), "äöü");
    assert_eq!(red.first_line("\n\n  first \nsecond", 80), "first");
}

#[test]
fn commands_that_print_secrets_are_known() {
    for cmd in [
        "cat .env",
        "cat ~/.ssh/id_ed25519",
        "gh auth token",
        "cat server.pem",
        "cat ./api-token",
        "cat ~/password.txt",
        "cat passphrase",
        "cat ~/.npmrc",
        "cat ~/.pypirc",
        "cat ~/.pgpass",
        "head ~/.aws/config",
        "cat ~/.ssh/work",
        "cat id_ecdsa",
        "openssl rsa -in server.key",
        "base64 cert.p12",
        "cat cert.pfx",
        "cat ~/.config/gh/hosts.yml",
        "cat .envrc",
        "printenv",
        "cat x.key",
        "cat self.key",
        "cat *.key",
        "keys=(server.key ca.key); cat ${keys[0]}",
        "grep -rh --include *.key '' .",
        "cat \"server.key\"",
        "(cat certs/server.key; ls)",
        "grep -rn key server.key",
        "cat server.key | grep x.key",
        "cp server.key.pem /tmp",
        "server.key:3:MIIEpAIBAAKCAQEA",
    ] {
        assert!(touches(cmd), "{cmd}");
    }
    for cmd in [
        "cargo test tokens",
        "cat src/env.rs",
        "cat src/keys.rs",
        "ls",
        // Fields of source code, not files.
        "grep -rn 'x.key' src/",
        "rg -A 3 x\\.key src/lib.rs",
        "src/lib.rs:12:    let k = x.key;",
        "12:        entry.key,",
        "    12→    entry.key",
        "if a.key == b.key.len() { sort_by(|e| e.key.cmp(&x.key)) }",
        "entry.key = name;",
    ] {
        assert!(!touches(cmd), "{cmd}");
    }
}

/// Line by line nothing of it looks like a secret.
#[test]
fn a_private_key_without_its_first_line_is_hidden_and_not_committed() {
    let red = Redactor::default();
    let full = format!("{}\n", "a1B2c3D4".repeat(8));
    let end = format!("{0}END PRIVATE {1}{0}", "-----", "KEY");
    let text = format!("the file:\n{}MIIE==\n{end}\ntwo", full.repeat(3));
    assert!(red.holds_hidden(&text));
    assert_eq!(red.redact(&text), "the file:\n•••\ntwo");
    assert!(!red.holds_hidden(&text.replace(&end, "the end")));
    // Only a key goes over several lines: these say nothing.
    assert!(!red.holds_hidden("the password:\na1b2c3d4e5f6\n"));
    assert!(!red.holds_hidden("the password:\na1b2c3d4e5f6\n-----\n"));
    // One with its first line and no end goes on behind an odd line.
    let begin = format!("{0}BEGIN PRIVATE {1}{0}", "-----", "KEY");
    let cut = format!("a\n{begin}\n{}<- cut here\nMIIEmore\n", full.repeat(3));
    assert!(!red.redact(&cut).contains("MIIEmore"));
    // Nor does one stay that shares its dashes with the end of the one above.
    let glued = format!("{0}{end}{1}\n{0}MIIE==\n", full.repeat(3), &begin[5..]);
    assert_eq!(red.redact(&glued), "••••••\n");
    let closed = format!(
        "{0}{end}{1}\n{full}MIIEshort==\n{end}\ntwo\n",
        full.repeat(3),
        &begin[5..]
    );
    assert_eq!(red.redact(&closed), "••••••\ntwo\n");
}
