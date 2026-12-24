//! Finding secrets in text. What is found is a place and a pattern's name; the value itself is never handed out as
//! text, so that no message, log or page can show it.

use regex_lite::Regex;
use std::ops::Range;

/// The shapes of the tokens the scan knows. A match counts only when it has a letter and a digit, unless the shape
/// alone is proof.
const SHAPES: [(&str, &str, bool); 7] = [
    ("GitHub token", r"\bgh[pousr]_[A-Za-z0-9]{36,}", false),
    ("GitHub token", r"\bgithub_pat_[A-Za-z0-9_]{40,}", false),
    ("AWS access key", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b", true),
    ("Anthropic key", r"\bsk-ant-[A-Za-z0-9_-]{20,}", true),
    (
        "OpenAI key",
        r"\bsk-(?:proj-|svcacct-|admin-)?[A-Za-z0-9_-]{32,}",
        false,
    ),
    ("Slack token", r"\bxox[abeoprs]-[A-Za-z0-9-]{10,}", true),
    (
        KEY,
        r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----",
        true,
    ),
];

/// What [`SHAPES`] calls the first line of a private key.
const KEY: &str = "private key";

/// Stands for a value that was hidden.
pub const HIDDEN: &str = "•••";

const SECRET_NAME: &str = r"(?:password|passwd|passphrase|secret[_-]access[_-]key|secret[_-]?key|secret|access[_-]?token|token|api[_-]?key)";

/// What may follow the name: `DB_PASSWORD_PROD`, `SECRET_KEY_BASE`, `TOKEN_2`. Only words that leave it a secret:
/// `token_url` and `password_file` are none.
const NAME_ENDING: &str = r"(?:[_-](?:prod|production|staging|stage|dev|development|test|live|base|main|old|new|v?[0-9]+))?";

/// Parts of a value that stands for a secret without being one.
const STAND_INS: [&str; 13] = [
    "<",
    "${",
    "$(",
    "{{",
    "xxxx",
    "****",
    "example",
    "changeme",
    "change-me",
    "placeholder",
    "your",
    "dummy",
    "redacted",
];

/// How a text writes its values, which decides what counts as an assignment. A value in quotes counts everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writing {
    /// Source code: what stands behind `token =` without quotes is an expression.
    Code,
    /// Everything else, commit messages too: scripts, settings, documents.
    Text,
    /// A text in which `ENV NAME value` sets a value as well.
    Dockerfile,
    /// A text in which `password value` is enough.
    Netrc,
}

const CODE_ENDINGS: [&str; 26] = [
    "rs", "c", "h", "cc", "cpp", "hpp", "cs", "css", "dart", "ex", "go", "java", "js", "jsx",
    "mjs", "cjs", "ts", "tsx", "kt", "lua", "php", "py", "rb", "scala", "swift", "zig",
];

/// How the file of this name writes its values.
pub fn writing(path: &str) -> Writing {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    if CODE_ENDINGS.contains(&ending) {
        Writing::Code
    } else if name.starts_with("dockerfile")
        || name.starts_with("containerfile")
        || ending == "dockerfile"
    {
        Writing::Dockerfile
    } else if name.ends_with("netrc") {
        Writing::Netrc
    } else {
        Writing::Text
    }
}

#[derive(Debug)]
pub struct Patterns {
    shapes: Vec<(String, Regex, bool)>,
    /// Added by the project; a list of names, places or people that must not become public.
    forbidden: Vec<(String, Regex)>,
    allowed: Vec<Regex>,
    quoted: Regex,
    plain: Regex,
    docker: Regex,
    netrc: Regex,
}

/// Something found in a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The pattern's name.
    pub name: String,
    /// The bytes of the line that hold the value.
    pub at: Range<usize>,
}

impl Hit {
    /// Whether a private key begins here. Its other lines have no shape of their own, so nothing behind it may be kept.
    pub fn opens_a_key(&self) -> bool {
        self.name == KEY
    }
}

impl Patterns {
    /// The built-in patterns, `forbid` as further ones, and `allow` for lines that are false alarms. The error names
    /// the expression that is none.
    pub fn new(forbid: &[String], allow: &[String]) -> Result<Patterns, String> {
        let own = |key: &str, i: usize, text: &str| {
            Regex::new(text).map_err(|e| format!("[release] {key}, entry {}: {e}", i + 1))
        };
        let fixed = |text: &str| Regex::new(text).expect("a pattern of this file");
        let forbidden = forbid.iter().enumerate().map(|(i, text)| {
            Ok((
                format!("[release] forbid, entry {}", i + 1),
                own("forbid", i, text)?,
            ))
        });
        Ok(Patterns {
            shapes: SHAPES
                .iter()
                .map(|(name, text, proof)| (name.to_string(), fixed(text), *proof))
                .collect(),
            forbidden: forbidden.collect::<Result<_, String>>()?,
            allowed: allow
                .iter()
                .enumerate()
                .map(|(i, text)| own("allow", i, text))
                .collect::<Result<_, _>>()?,
            quoted: fixed(&format!(
                r#"(?i){SECRET_NAME}{NAME_ENDING}["']?\s*(?:=>|:=|=|:)\s*(?:"([^"\s]{{8,}})"|'([^'\s]{{8,}})')"#
            )),
            // A # inside a value belongs to it, one in front of it makes a comment; a second : or = is an operator.
            plain: fixed(&format!(
                r#"(?i){SECRET_NAME}{NAME_ENDING}["']?\s*(?::=|\?=|=|:)\s*([^\s"'#:=][^\s"']{{7,}})"#
            )),
            docker: fixed(&format!(
                r#"(?i)^\s*ENV\s+[A-Z0-9_]*{SECRET_NAME}{NAME_ENDING}\s+["']?([^\s"'=]{{8,}})"#
            )),
            netrc: fixed(r#"(?i)\bpassword\s+["']?([^\s"']{8,})"#),
        })
    }

    /// Whether the project says that this line is a false alarm.
    pub fn is_allowed(&self, line: &str) -> bool {
        self.allowed.iter().any(|r| r.is_match(line))
    }

    /// Everything in the line that looks like a secret, from left to right. `kind` is [`writing`] of the file's name.
    pub fn secrets(&self, line: &str, kind: Writing) -> Vec<Hit> {
        let mut hits: Vec<Hit> = Vec::new();
        let mut add = |name: &str, at: Range<usize>| {
            // One value can fit two patterns; the first, more exact one names it.
            if !hits
                .iter()
                .any(|h| h.at.start < at.end && at.start < h.at.end)
            {
                hits.push(Hit {
                    name: name.to_string(),
                    at,
                });
            }
        };
        for (name, shape, proof) in &self.shapes {
            for m in shape
                .find_iter(line)
                .filter(|m| *proof || is_mixed(m.as_str()))
            {
                add(name, m.range());
            }
        }
        let assigned = self
            .quoted
            .captures_iter(line)
            .filter_map(|c| c.get(1).or(c.get(2)));
        let bare: &[&Regex] = match kind {
            Writing::Code => &[],
            Writing::Text => &[&self.plain],
            Writing::Dockerfile => &[&self.plain, &self.docker],
            Writing::Netrc => &[&self.plain, &self.netrc],
        };
        let bare = bare
            .iter()
            .flat_map(|r| r.captures_iter(line))
            .filter_map(|c| c.get(1));
        for value in assigned.chain(bare).filter(|v| is_real(v.as_str())) {
            add("password-like assignment", value.range());
        }
        hits.sort_by_key(|h| h.at.start);
        hits
    }

    /// Everything in the line that the project's own `forbid` names.
    pub fn forbidden(&self, line: &str) -> Vec<Hit> {
        let found = |(name, regex): &(String, Regex)| {
            Some(Hit {
                name: name.clone(),
                at: regex.find(line)?.range(),
            })
        };
        self.forbidden.iter().filter_map(found).collect()
    }
}

fn is_mixed(value: &str) -> bool {
    value.bytes().any(|b| b.is_ascii_digit()) && value.bytes().any(|b| b.is_ascii_alphabetic())
}

/// A label, a type or a placeholder stands behind `password:` far more often than a password does.
fn is_real(value: &str) -> bool {
    let low = value.to_lowercase();
    is_mixed(value)
        && !low.starts_with(['$', '%', '{'])
        && !STAND_INS.iter().any(|s| low.contains(s))
}

#[cfg(test)]
mod tests {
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
}
