//! `.key` ends the name of a file with a secret, and is as well a field that much source code has. Only where the text
//! around it shows a field for certain it is taken for one: `x.key` alone could be either, and then it stays a file.

use regex_lite::{Captures, Regex};
use std::sync::OnceLock;

struct Forms {
    /// What only code writes around a field.
    code: Vec<Regex>,
    /// A search, and what it looks for. With other options than these the next word could be a file.
    search: Regex,
    /// A line that a search or a reader numbered: `src/lib.rs:12:`, `12:`, `12→`.
    numbered: Regex,
    field: Regex,
}

fn forms() -> &'static Forms {
    static F: OnceLock<Forms> = OnceLock::new();
    F.get_or_init(|| {
        let re = |pattern: &str| Regex::new(pattern).expect("a fixed pattern");
        Forms {
            code: vec![
                re(r"((?:\w\(|[&!\[])\w[\w.]*)\.key\b"),
                re(r"([\w)\]])\.key(\s*(?:==|!=|=>|\()|\s+=\s|\.\w+\()"),
            ],
            search: re(
                r#"\b(?:grep|rg)\s+(?:-(?:[a-zA-Z]*[ABCm]\s*\d+|[nrRilwoEFPcqsHN]+)\s+)*(?:"[^"]*"|'[^']*'|[^\s"'|;&<>]+)"#,
            ),
            numbered: re(r"^(\s*(?:[^\s:]+:)?\d+(?:[:-]|\t|→))(.*)$"),
            field: re(r"\.key\b"),
        }
    })
}

/// The text without the `.key` of its fields; everything else stays.
pub fn leave_out(text: &str) -> String {
    let f = forms();
    let mut s = text.to_string();
    if !f.field.is_match(&s) {
        return s;
    }
    let bare = |s: &str| f.field.replace_all(s, "").into_owned();
    // The file such a line comes from is named before the number, and the rest of it is that file's text.
    if let Some(c) = f.numbered.captures(&s) {
        return format!("{}{}", &c[1], bare(&c[2]));
    }
    s = f
        .search
        .replace_all(&s, |c: &Captures| bare(&c[0]))
        .into_owned();
    for code in &f.code {
        let kept = |c: &Captures| {
            let part = |n: usize| c.get(n).map_or("", |m| m.as_str());
            format!("{}{}", part(1), part(2))
        };
        s = code.replace_all(&s, kept).into_owned();
    }
    s
}

/// What a search looks for, which names no file.
pub fn leave_out_of_search(pattern: &str) -> String {
    forms().field.replace_all(pattern, "").into_owned()
}
