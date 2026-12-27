//! Secrets by their shape, by the name beside them, or by the command that takes them. Known shapes only: a password
//! that stands somewhere without a hint cannot be told from any other word.

use crate::fields;
use crate::tokens;
use regex_lite::{Captures, Regex};
use std::sync::OnceLock;
use wave_factory::secrets::{BLOCK_BEGIN, BLOCK_END};

pub use wave_factory::secrets::HIDDEN;

/// Pieces of a value in quotes. A shell joins pieces that touch: `ab'c d'"e"` is one value. A quote that never closes,
/// because the text was cut, ends with the text.
const QUOTED: &str =
    r#"\\+["'].*?(?:\\+["']|$)|"(?:\\.|[^"\\])*(?:"|$)|'[^']*(?:'|$)|\$\([^)]*(?:\)|$)|\\."#;

/// A value in a file or a list: without quotes it ends at a space or a closing sign.
fn listed() -> String {
    format!(r#"(?:{QUOTED}|[^\s"',;&|)}}\]\\]|,[^\s"'])+"#)
}

/// A value on a command line: without quotes it ends at a space.
fn word() -> String {
    format!(r#"(?:{QUOTED}|[^\s"'\\])+"#)
}

/// The names that mean a secret wherever a value is given to them, also in source code. They begin or end other names as
/// well: `DB_PASSWORD`, `token_2`.
pub const NAMES: &str = "token|password|passwd|passphrase|secret|psk|api_?key";
/// What each of them holds; a test asks each name of `NAMES` for its word.
const NAMES_HOLD: [&str; 5] = ["token", "pass", "secret", "psk", "key"];

struct Patterns {
    /// Every text that a pattern matches holds one of its words, in small letters. A patch has ten thousand lines, and to
    /// ask each pattern about each takes many seconds.
    words: Vec<&'static str>,
    pem: Regex,
    shapes: Regex,
    header: Regex,
    url: Regex,
    /// What stands before a value; the value goes, the rest stays.
    named: Vec<Regex>,
    /// The same for any assignment: the name and its sign. Source code is full of them, and most hold no secret.
    assigned: Regex,
    /// The value right behind them.
    value: Regex,
    /// The names of `assigned` that mean a secret also in source code: `key` alone does not.
    strong: Regex,
    curl_user: Regex,
    curl_cookie: Regex,
    /// `echo X | tool --password-stdin`
    piped: Regex,
    risky: Regex,
}

/// Whether one of the patterns can match, here or in the scan of `wave-factory`: a test holds the words here to all that the
/// scan looks for. A text without them has only what [`tokens`] finds. A long word with a digit counts too: the scan may
/// learn a new shape of token.
pub fn may_hold(s: &str) -> bool {
    let low = s.to_ascii_lowercase();
    let is_token = |w: &str| w.len() >= 16 && w.bytes().any(|b| b.is_ascii_digit());
    let in_word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    let mut words = patterns().words.iter();
    words.any(|word| low.contains(word)) || low.split(|c| !in_word(c)).any(is_token)
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| {
        let mut words: Vec<&'static str> = Vec::new();
        // Each pattern stands beside the words it needs.
        let mut with = |own: &[&'static str], pattern: &str| {
            words.extend(own);
            re(pattern)
        };
        let named = |before: &str| format!("(?i)({before}){}", listed());
        let option = |before: &str| format!("(?i)({before}){}", word());
        let names = [&NAMES_HOLD[..], &["pwd", "credential"]].concat();
        let pem = with(
            // The scan looks for the last line of a private key as well.
            &["-----begin", "-----end"],
            &format!(r"{BLOCK_BEGIN}[\s\S]*?({BLOCK_END}|$)"),
        );
        // GitHub, AWS, GitLab, Stripe, Anthropic and OpenAI, Slack.
        let shapes = with(
            &[
                "gho_", "ghp_", "ghs_", "ghu_", "ghr_", "github_pat_", "akia", "asia", "glpat-", "k_live_", "sk-", "xox",
            ],
            concat!(
                r"\b(gh[opusr]_[A-Za-z0-9]{16,}|github_pat_[A-Za-z0-9_]{16,}|(AKIA|ASIA)[A-Z0-9]{12,}|",
                r"glpat-[A-Za-z0-9_-]{16,}|[rs]k_live_[A-Za-z0-9]{16,}|",
                r"sk-[A-Za-z0-9_-]{16,}|xox[a-z]-[A-Za-z0-9-]{8,})"
            ),
        );
        let named = vec![
            // What is written into a command that takes a secret from its input.
            with(&["secret"], &option(r"\bsecret\s+set\s.*?<<<\s*")),
            with(
                &["pass", "token"],
                &option(r"(?:--password-stdin|--with-token).*?<<<\s*"),
            ),
            // `--auth-token X`, `--password=X`
            with(
                &names,
                &option(&format!(
                    r"--[a-z0-9-]*(?:{NAMES}|pass|credentials?|key)(?:\s+|=)"
                )),
            ),
            // `aws configure set aws_secret_access_key X`
            with(
                &["key", "token"],
                &named(r"(?:secret_access_key|secret_key|access_token|auth_token|api_?key)\s+"),
            ),
            // A .netrc
            with(
                &["login"],
                &named(r"\blogin\s+\S+\s+(?:account\s+\S+\s+)?password\s+"),
            ),
            with(&["pass"], &named(r"^\s*password\s+")),
            with(&["bearer"], &named(r"\bbearer\s+")),
            with(&["pass"], &option(r"\bsshpass\s+-p\s*")),
            with(
                &["login"],
                &option(r"\bcargo\s+login\s+(?:--(?:registry|config|color)\s+\S+\s+|-\S+\s+)*"),
            ),
            with(
                &["secret"],
                &option(r"\bsecret\s+set\s.*?\s(?:--body|-b)(?:\s+|=|\b)"),
            ),
            with(&["login"], &option(r"\bdocker\s+login\s(?:.*?\s)?-p\s*")),
            with(
                &["mysql", "mariadb"],
                &option(r"\b(?:mysql|mysqldump|mysqladmin|mariadb)\s(?:.*?\s)?-p"),
            ),
        ];
        Patterns {
            pem,
            shapes,
            named,
            header: with(
                &["authorization", "cookie"],
                r#"(?i)(?:authorization|cookie)\\*["']?\s*[:=]\s*"#,
            ),
            // Up to the last @ before the path: a password can hold one.
            url: with(&["://"], r"://[^/\s]+@"),
            // `"api_key": X`, `DB_PASS=X`, `token => X`. The short names only as whole words.
            assigned: with(
                &names,
                &format!(
                    r#"(?i)(?:{NAMES}|key|(?:^|[^a-z])(?:pass|pwd|credentials?))\\*["']?\s*(?:=>|:=|=|:)\s*"#
                ),
            ),
            value: re(&format!("^{}", listed())),
            strong: re(&format!("(?i){NAMES}")),
            curl_user: with(
                &["curl"],
                &format!(
                    r"(?i)(\s-[a-z]*u\s*|\s--(?:proxy-)?user(?:\s+|=))({})",
                    word()
                ),
            ),
            curl_cookie: with(
                &["curl"],
                &format!(r"(\s-b\s*|\s--cookie(?:\s+|=))({})", word()),
            ),
            piped: with(
                &["pass", "token", "secret"],
                &format!(
                    r"(?i)(\b(?:echo|printf)\s+(?:-[a-z]+\s+|'%s(?:\\n)?'\s+)*)({}[^|]*)(\|[^|]*(?:--password-stdin|--with-token|\bsecret\s+set\b))",
                    word()
                ),
            ),
            // It hides nothing by itself.
            risky: re(concat!(
                r"(?i)(\.env(rc)?\b|\.netrc|\.npmrc|\.pypirc|\.pgpass|\.ssh/|\.aws/|gh/hosts\.yml|\bprintenv\b|",
                r"\bid_(rsa|dsa|ecdsa|ed25519)|\.(pem|key|p12|pfx|kdbx)\b|credentials|secret|passwd|password|passphrase|",
                r"\bauth token\b|access_token|api_?key|[/._-]token(\s|$|[\x22']))"
            )),
            words,
        }
    })
}

/// The text with a mark in place of every secret that is known by its shape or its name.
pub fn hide(s: &str) -> String {
    hide_in(s, false)
}

/// The same for a line of source code. There `key: String` and `let token = next();` hold no secret: of what is assigned
/// only a value in quotes behind a telling name goes.
pub fn hide_in_code(s: &str) -> String {
    hide_in(s, true)
}

fn hide_in(s: &str, code: bool) -> String {
    let p = patterns();
    let s = p.pem.replace_all(s, HIDDEN);
    let s = p.shapes.replace_all(&s, HIDDEN);
    let mut s = headers(&p.header, &s, code);
    let hidden = |c: &Captures| format!("{}{HIDDEN}", &c[1]);
    for named in &p.named {
        s = named.replace_all(&s, hidden).into_owned();
    }
    s = assignments(p, &s, code);
    s = p
        .piped
        .replace_all(&s, |c: &Captures| format!("{}{HIDDEN} {}", &c[1], &c[3]))
        .into_owned();
    if s.contains("curl") {
        // `-u alice` alone asks for the password, `-b jar.txt` names a file; only `-u alice:X` and `-b id=X` hold one.
        for (option, mark) in [(&p.curl_user, ':'), (&p.curl_cookie, '=')] {
            s = option
                .replace_all(&s, |c: &Captures| {
                    let value = if c[2].contains(mark) { HIDDEN } else { &c[2] };
                    format!("{}{value}", &c[1])
                })
                .into_owned();
        }
    }
    let s = p.url.replace_all(&s, format!("://{HIDDEN}@"));
    tokens::hide(&s)
}

/// What [`hide`] leaves to do for a text that [`may_hold`] nothing else.
pub fn hide_tokens(s: &str) -> String {
    tokens::hide(s)
}

/// Whether what this command prints may be a secret: then none of it is shown.
pub fn touches(text: &str) -> bool {
    patterns().risky.is_match(&fields::leave_out(text))
}

/// The same for what a file of this name holds. In a path nothing is a field of source code: `01-ca.key` is a file, and no
/// line that a search has numbered.
pub fn is_secret_file(path: &str) -> bool {
    patterns().risky.is_match(path)
}

/// Hides what is assigned to a telling name.
fn assignments(p: &Patterns, s: &str, code: bool) -> String {
    let (mut out, mut from) = (String::with_capacity(s.len()), 0);
    let mut at = 0;
    while let Some(name) = p.assigned.find_at(s, at) {
        let rest = &s[name.end()..];
        // What is no secret may still hold one: the search goes on right behind the sign.
        at = name.end();
        let is_secret = !is_path(&s[..name.end()], name.as_str(), rest)
            && (!code || p.strong.is_match(name.as_str()) && opening(rest).is_some());
        if is_secret && let Some(value) = p.value.find(rest) {
            out.push_str(&s[from..name.end()]);
            out.push_str(HIDDEN);
            at += value.end();
            from = at;
        }
    }
    out + &s[from..]
}

/// Whether the sign behind the name is the first half of the one in `token::tests::reads`, which assigns nothing. `before`
/// ends with it. In `::set-output name=token::X` a job of GitHub's names a value, and X is that.
fn is_path(before: &str, name: &str, rest: &str) -> bool {
    let Some(part) = rest.strip_prefix(':').filter(|_| name.ends_with(':')) else {
        return false;
    };
    let begins = |c: char| c.is_alphabetic() || matches!(c, '_' | '<' | '{' | '*');
    let in_word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    let said = before.trim_end_matches(':').trim_end_matches(in_word);
    let mut commands = ["::set-output name=", "::save-state name="].iter();
    !name.contains(['"', '\''])
        // The text may have been cut right there.
        && part.chars().next().is_none_or(begins)
        && !commands.any(|command| said.ends_with(command))
}

/// Hides the values of `Authorization` and `Cookie`, which have words and spaces of their own: up to the quote that
/// closes the value or the whole header, else to the end. In source code only those in quotes: `let cookie = next();`.
fn headers(header: &Regex, s: &str, code: bool) -> String {
    let (mut out, mut from) = (String::with_capacity(s.len()), 0);
    for m in header.find_iter(s) {
        if m.start() < from {
            continue;
        }
        let rest = &s[m.end()..];
        let end = if opening(rest).is_some() {
            values(rest)
        } else {
            let quote = opened_by(&s[..m.start()]);
            if code && quote.is_none() {
                continue;
            }
            quote.and_then(|quote| closing(rest, &quote))
        };
        out.push_str(&s[from..m.end()]);
        out.push_str(HIDDEN);
        from = m.end() + end.unwrap_or(rest.len());
    }
    out + &s[from..]
}

/// Where a value in quotes ends, or the last one of a list: `"X"`, `["X", "Y"`, `f'X'`.
fn values(s: &str) -> Option<usize> {
    let mut end = 0;
    while let Some((quote, start)) = opening(&s[end..]) {
        let start = end + start;
        end = start + closing(&s[start..], &quote)? + quote.len();
        if !s.trim_start().starts_with(['[', '(']) {
            break;
        }
    }
    Some(end)
}

/// The quote a text begins with, with its backslashes, and where its value starts. A list, a comma and a prefix such as
/// Python's `f` may stand before it.
fn opening(s: &str) -> Option<(String, usize)> {
    let bare = s.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '[' | '(' | ','));
    let bare = bare.trim_start_matches(['b', 'f', 'r', 'u']);
    let quote = bare.trim_start_matches('\\');
    let mark = quote.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let slashes = &bare[..bare.len() - quote.len()];
    Some((format!("{slashes}{mark}"), s.len() - quote.len() + 1))
}

/// The quote right before a header's name, as in `-H "Set-Cookie: …"`.
fn opened_by(before: &str) -> Option<String> {
    let name = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let before = before.trim_end_matches(name);
    let bare = before.strip_suffix(['"', '\''])?;
    let start = bare.trim_end_matches('\\').len();
    Some(before[start..].to_string())
}

/// Where the quote closes; one with more backslashes before it belongs to the value.
fn closing(s: &str, quote: &str) -> Option<usize> {
    let is_end = |at: &usize| quote.starts_with('\'') || !s[..*at].ends_with('\\');
    s.match_indices(quote).map(|(at, _)| at).find(is_end)
}
