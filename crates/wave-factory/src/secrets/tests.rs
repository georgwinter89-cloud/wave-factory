use super::*;

// Every value is put together at run time: written out here, it would be a hit of the scan itself.
fn mixed(n: usize) -> String {
    "a1B2c3D4".chars().cycle().take(n).collect()
}

fn names(line: &str, kind: Writing) -> Vec<String> {
    let patterns = Patterns::new(&[], &[]).unwrap();
    let hits = patterns.secrets(line, kind);
    for h in &hits {
        assert!(line.get(h.at.clone()).is_some());
    }
    hits.into_iter().map(|h| h.name).collect()
}

#[test]
fn known_shapes_are_found_and_named() {
    let dashes = "-".repeat(5);
    for (line, name) in [
        (format!("x gh{}_{} y", "p", mixed(36)), "GitHub token"),
        (format!("github_{}_{}", "pat", mixed(60)), "GitHub token"),
        (
            format!("id = AK{}{}", "IA", "A1B2C3D4E5F6G7H8"),
            "AWS access key",
        ),
        (format!("sk-{}-{}", "ant", mixed(30)), "Anthropic key"),
        (format!("sk-{}-{}", "proj", mixed(40)), "OpenAI key"),
        (format!("xox{}-{}", "b", mixed(20)), "Slack token"),
        (
            format!("{dashes}BEGIN OPENSSH PRIVATE {}{dashes}", "KEY"),
            "private key",
        ),
    ] {
        assert_eq!(names(&line, Writing::Code), [name], "{name}");
        let hits = Patterns::new(&[], &[])
            .unwrap()
            .secrets(&line, Writing::Code);
        assert_eq!(hits[0].opens_a_key(), line.contains("BEGIN"), "{name}");
    }
}

#[test]
fn an_assignment_needs_a_real_value() {
    let value = mixed(12);
    let q = '"';
    for line in [
        format!("password = {q}{value}{q}"),
        format!("{q}api_key{q}: {q}{value}{q},"),
        format!("DB_PASSWORD='{value}'"),
        format!("let access_token = {q}{value}{q};"),
    ] {
        assert_eq!(
            names(&line, Writing::Code),
            ["password-like assignment"],
            "{line}"
        );
    }
    for line in [
        "password: String,",
        "password: \"Enter your password\"",
        "password = \"auth.password.label\"",
        "token = \"<token-1234>\"",
        "secret = \"${SECRET_V2_NAME}\"",
        "api_key = \"your-api-key-123\"",
        "tokens = \"a1b2c3d4e5f6\"",
    ] {
        assert!(names(line, Writing::Code).is_empty(), "{line}");
    }
}

#[test]
fn a_value_without_quotes_counts_everywhere_but_in_code() {
    let (name, value) = (format!("API_{}", "KEY"), mixed(16));
    for (path, line) in [
        ("deploy/.env", format!("{name}={value}")),
        (".env.prod", format!("DB_{}_PROD={value}", "PASSWORD")),
        ("app.env", format!("{}_BASE={value}", "SECRET_KEY")),
        ("app.env", format!("{}_2={value}", "TOKEN")),
        ("scripts/deploy.sh", format!("export {name}={value}")),
        ("deploy", format!("{name}={value} ./run --now")),
        (
            "README.md",
            format!("Start it with `{name}={value} ./run`."),
        ),
        ("a/config.yml", format!("  {name}: {value} # the new one")),
        ("Makefile", format!("{name} := {value}")),
        (
            ".aws/credentials",
            format!("aws_{} = {value}", "secret_access_key"),
        ),
        ("Dockerfile", format!("ENV {name}={value}")),
        ("Dockerfile.test", format!("ENV DB_{} {value}", "PASSWORD")),
        (
            ".netrc",
            format!("machine example.com login alice {} {value}", "password"),
        ),
    ] {
        assert_eq!(
            names(&line, writing(path)),
            ["password-like assignment"],
            "{path}: {line}"
        );
    }
    for path in ["src/env.rs", "web/app.ts", "tools/run.py"] {
        let line = format!("{name} = {value};");
        assert!(names(&line, writing(path)).is_empty(), "{path}");
    }
    for line in [
        "PASSWORD=$(cat /run/secret1)",
        "TOKEN=${CI_TOKEN_2}",
        "password: # 12 letters or more",
        "token::parse2::Error9",
        "the password must have 8 letters",
        "secret=<your-secret-1>",
        "token_url: https://login2.example.org/token",
        "token_count=1234567a",
        "password_file=/run/secrets/db1",
    ] {
        assert!(names(line, Writing::Text).is_empty(), "{line}");
    }
}

#[test]
fn forbid_adds_and_a_bad_expression_is_named() {
    let p = Patterns::new(&["alice@home".into()], &["^fixture".into()]).unwrap();
    assert_eq!(
        p.forbidden("mail alice@home now")[0].name,
        "[release] forbid, entry 1"
    );
    assert!(p.is_allowed("fixture: x") && !p.is_allowed("a fixture"));
    assert!(
        Patterns::new(&["ok".into(), "(".into()], &[])
            .unwrap_err()
            .contains("forbid, entry 2")
    );
}
