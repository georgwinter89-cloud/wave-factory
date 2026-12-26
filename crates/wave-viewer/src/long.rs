//! Long texts for the page: an agent's report, a patch, a document. They keep their lines, so they are redacted line by
//! line, and what reaches over several lines is found first.

use crate::redact::Redactor;
use crate::secrets::{HIDDEN, NAMES};
use regex_lite::Regex;
use serde_json::{Map, Value};
use std::sync::OnceLock;
use wave_factory::secrets::{Writing, lines_to_hide};

/// The most of one text that the page gets, in bytes.
pub const LONG: usize = 200 << 10;

/// The text up to the last line that fits into `most` bytes, and whether something is missing. It is cut before it is
/// redacted, and never inside a word: half a token has no shape any more by which it is known.
pub fn cut(s: &str, most: usize) -> (&str, bool) {
    if s.len() <= most {
        return (s, false);
    }
    let mut end = most;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    let head = &s[..end];
    let end = head.rfind('\n').or_else(|| head.rfind(char::is_whitespace));
    (&head[..end.map_or(0, |at| at + 1)], true)
}

impl Redactor {
    /// A text of several lines, safe to show.
    pub fn text(&self, s: &str) -> String {
        self.lines(s, Writing::Text, false)
    }

    /// The text of a file that writes its values in this way.
    pub fn source(&self, s: &str, writing: Writing) -> String {
        self.lines(s, writing, false)
    }

    /// A unified diff of a file that writes its values in this way. The sign before each line stays, and is no part of
    /// it: a pattern such as `^host` means the file's own line.
    pub fn patch(&self, s: &str, writing: Writing) -> String {
        self.lines(s, writing, true)
    }

    /// A JSON value of any shape: every text in it, and every name.
    pub fn value(&self, v: Value) -> Value {
        match v {
            Value::String(s) => {
                let (head, is_cut) = cut(&s, LONG);
                let shown = self.text(&self.short_path(head));
                Value::String(if is_cut { shown + "…" } else { shown })
            }
            Value::Number(n) => {
                let text = n.to_string();
                if self.redact(&text) == text {
                    Value::Number(n)
                } else {
                    HIDDEN.into()
                }
            }
            Value::Array(list) => list.into_iter().map(|v| self.value(v)).collect(),
            Value::Object(fields) => {
                let mut shown = Map::new();
                for (name, v) in fields {
                    let v = match v {
                        Value::String(_) | Value::Number(_) if self.is_secret_name(&name) => {
                            HIDDEN.into()
                        }
                        v => self.value(v),
                    };
                    let mut name = self.redact(&name);
                    // Two hidden names look the same, and none may push the other out.
                    while shown.contains_key(&name) {
                        name.push('•');
                    }
                    shown.insert(name, v);
                }
                Value::Object(shown)
            }
            v => v,
        }
    }

    /// Whether the name of a field says that its value is a secret, whatever that looks like.
    fn is_secret_name(&self, name: &str) -> bool {
        let field = format!("\"{name}\": \"x\"");
        // As in source code, where a name such as `key` alone means nothing.
        self.redact_as(&field, Writing::Code) != field && self.redact(name) == name
    }

    fn lines(&self, s: &str, writing: Writing, signed: bool) -> String {
        let lines: Vec<(&str, &str)> = s.split('\n').map(|l| sign_of(l, signed)).collect();
        // Without the signs, which are no part of a key.
        let keys = lines_to_hide(&lines.iter().map(|(_, line)| *line).collect::<Vec<_>>());
        let mut out = String::with_capacity(s.len());
        // The line before ended with a name and a colon, and the value stands on this one.
        let mut named = false;
        for (i, (sign, line)) in lines.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(sign);
            let is_value = named && line.split_whitespace().count() == 1;
            if keys[i] || is_value {
                out.push_str(HIDDEN);
            } else {
                out.push_str(&self.redact_as(line, writing));
            }
            named = open().is_match(line);
        }
        out
    }
}

/// The sign of a line in a patch, and the line.
fn sign_of(line: &str, signed: bool) -> (&str, &str) {
    if signed && line.starts_with(['+', '-', ' ']) {
        line.split_at(1)
    } else {
        ("", line)
    }
}

/// A secret's name at the end of a line, with its value to come.
fn open() -> &'static Regex {
    static OPEN: OnceLock<Regex> = OnceLock::new();
    OPEN.get_or_init(|| {
        let pattern = format!(r#"(?i)(?:{NAMES})["']?\s*(?:=>|:=|=|:)\s*[|>\\]?-?\s*$"#);
        Regex::new(&pattern).expect("a fixed pattern")
    })
}
