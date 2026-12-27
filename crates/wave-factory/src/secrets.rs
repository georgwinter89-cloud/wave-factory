//! Finding secrets in text. What is found is a place and a pattern's name; the value itself is never handed out as
//! text, so that no message, log or page can show it.

mod keys;

pub use keys::{BLOCK_BEGIN, BLOCK_END, Key, Trail, lines_to_hide};

use keys::Keys;
use regex_lite::Regex;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

/// The shapes of the tokens the scan knows. A match counts only when it has a letter and a digit, unless the shape
/// alone is proof.
const SHAPES: [(&str, &str, bool); 6] = [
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
];

/// The name of the pattern for a private key, which is more than one line and has no shape here.
pub const PRIVATE_KEY: &str = "private key";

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
    keys: Keys,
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
    /// The bytes of the text that hold the value; of a private key all of them, from its first line to its last.
    pub at: Range<usize>,
    /// Whether it is a private key whose end is missing.
    is_open: bool,
}

/// A private key without its first line, which stands in lines that were read one by one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessKey<P = String> {
    /// Where its first full line stands.
    pub place: P,
    /// Whether the project says that it is a false alarm, by that line or its last one.
    pub is_allowed: bool,
    /// The same for the same key at another place.
    pub id: u64,
}

impl Hit {
    /// Whether it is a private key whose end was not in the text. Further lines of it may follow, which have no shape of their
    /// own: so nothing behind it may be kept.
    pub fn opens_a_key(&self) -> bool {
        self.is_open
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
            keys: Keys::new(),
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

    /// The next line of a longer text whose lines go through [`Patterns::secrets`] one by one. `trail` stays the same from the
    /// first line to the last. Gives a private key that ends here and whose first line is missing, by its first full line.
    pub fn end_of_key<P: Default>(
        &self,
        trail: &mut Trail<P>,
        line: &str,
        place: impl Fn() -> P,
    ) -> Option<HeadlessKey<P>> {
        let first = trail.line(&self.keys, line, place)?;
        let mut id = DefaultHasher::new();
        first.line.hash(&mut id);
        Some(HeadlessKey {
            place: first.place,
            is_allowed: self.is_allowed(&first.line) || self.is_allowed(line),
            id: id.finish(),
        })
    }

    /// The private keys in a text of several lines, from left to right, and nothing else.
    pub fn keys(&self, text: &str) -> Vec<Key> {
        self.keys.find(text)
    }

    /// Everything in the line that looks like a secret, from left to right. `kind` is [`writing`] of the file's name. A text of
    /// several lines may be given as well: then a private key is found as a whole.
    pub fn secrets(&self, line: &str, kind: Writing) -> Vec<Hit> {
        // Before all others: what looks like a token inside a key must not make the key shorter.
        let keys = self.keys(line).into_iter();
        let mut hits: Vec<Hit> = keys
            .map(|key| Hit {
                name: PRIVATE_KEY.into(),
                at: key.at,
                is_open: key.is_open,
            })
            .collect();
        let mut add = |name: &str, at: Range<usize>| {
            // One value can fit two patterns; the first, more exact one names it.
            if !hits
                .iter()
                .any(|h| h.at.start < at.end && at.start < h.at.end)
            {
                hits.push(Hit {
                    name: name.to_string(),
                    at,
                    is_open: false,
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
                is_open: false,
            })
        };
        self.forbidden.iter().filter_map(found).collect()
    }

    /// The name of the first pattern that a text of a few lines fits: a secret, or what the project forbids. Lines that the
    /// project allows are passed over.
    pub fn in_text(&self, text: &str) -> Option<String> {
        let in_line = text
            .lines()
            .filter(|line| !self.is_allowed(line))
            .find_map(|line| {
                let mut hits = self.secrets(line, Writing::Text);
                hits.extend(self.forbidden(line));
                hits.into_iter().next()
            });
        // Without its first line a key shows only in all of its lines together.
        let is_key = || {
            self.keys(text).into_iter().any(|key| {
                let mut lines = text[key.at].lines();
                let ends = [lines.next(), lines.next_back()];
                !ends.into_iter().flatten().any(|l| self.is_allowed(l))
            })
        };
        in_line
            .map(|hit| hit.name)
            .or_else(|| is_key().then(|| PRIVATE_KEY.into()))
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
mod tests;
