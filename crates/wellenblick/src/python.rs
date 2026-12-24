//! Which knowledge files a piece of Python reads and which it writes. Agents edit files with short scripts such as
//! `p='factory/OPEN.md'` … `open(p,'w')`, and one script often reads one file and writes another.

use crate::classify::bank_of;
use regex_lite::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

type Banks = Vec<&'static str>;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Touched {
    pub reads: Banks,
    pub writes: Banks,
}

struct Patterns {
    /// A text in quotes that can be a path. The command around it may have put a backslash before them, and the signs that
    /// are left out keep an apostrophe in a comment from pairing with the quote of a path.
    quoted: Regex,
    name: Regex,
    /// `a = `, `a, b = `
    assigned: Regex,
    /// `for a in `
    looped: Regex,
    /// `open(X, 'w'`: what is opened.
    opened: Regex,
    /// `X.open('w'`, `X.write_text(`: X stands before it.
    written: Regex,
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| {
        let re = |pattern: &str| Regex::new(pattern).expect("a fixed pattern");
        let mode = r#"(?:mode\s*=\s*)?\\?["'][rbt]*[wax+]"#;
        Patterns {
            quoted: re(r#""([^"'\\(),=]*)\\?"|'([^'"\\(),=]*)\\?'"#),
            name: re(r"[A-Za-z_][A-Za-z0-9_]*"),
            assigned: re(r"^\s*([A-Za-z_][A-Za-z0-9_, ]*?)\s*=([^=].*)$"),
            looped: re(r"\bfor\s+([A-Za-z_][A-Za-z0-9_, ]*?)\s+in\s+(.*)$"),
            opened: re(&format!(
                r"\bopen\(\s*([^,()]*(?:\([^()]*\)[^,()]*)*),\s*{mode}"
            )),
            written: re(&format!(
                r"\.(?:write_text\(|write_bytes\(|open\(\s*{mode})"
            )),
        }
    })
}

fn add(list: &mut Banks, more: &[&'static str]) {
    for bank in more {
        if !list.contains(bank) {
            list.push(bank);
        }
    }
}

/// The names that stand for a path, with the knowledge files each can mean: none for any other file.
type Known<'a> = HashMap<&'a str, Banks>;

/// What an expression names: a path in quotes, or a name that stands for one. None when nobody can tell.
fn meant(expression: &str, known: &Known) -> Option<Banks> {
    let p = patterns();
    let quoted: Vec<&str> = p
        .quoted
        .captures_iter(expression)
        .filter_map(|c| c.get(1).or(c.get(2)))
        .map(|m| m.as_str())
        .collect();
    let mut banks = Vec::new();
    for text in &quoted {
        add(&mut banks, bank_of(text).as_slice());
    }
    let bare = p.quoted.replace_all(expression, " ");
    let mut is_known = !quoted.is_empty();
    for name in p.name.find_iter(&bare) {
        if let Some(its) = known.get(name.as_str()) {
            is_known = true;
            add(&mut banks, its);
        }
    }
    is_known.then_some(banks)
}

/// The knowledge files that a Python text names, by what it does with them. A text can hide which file it writes, in a
/// function of its own for example: then every one that it names counts as written.
pub fn touched(text: &str) -> Touched {
    let p = patterns();
    let (mut known, mut writes, mut is_hidden) = (Known::new(), Vec::new(), false);
    let mut named = Vec::new();
    for part in text.lines().flat_map(|line| line.split(';')) {
        for quoted in p.quoted.captures_iter(part) {
            let text = quoted.get(1).or(quoted.get(2)).map_or("", |m| m.as_str());
            add(&mut named, bank_of(text).as_slice());
        }
        for sets in [&p.looped, &p.assigned] {
            let Some(set) = sets.captures(part) else {
                continue;
            };
            let (names, value) = (set.get(1), set.get(2));
            let value = value.and_then(|v| meant(v.as_str(), &known));
            if let (Some(names), Some(banks)) = (names, value) {
                let names = names.as_str().split(',').map(str::trim);
                known.extend(names.map(|name| (name, banks.clone())));
            }
        }
        let opened = p.opened.captures_iter(part).filter_map(|c| c.get(1));
        let mut from = 0;
        let before = p.written.find_iter(part).map(|m| {
            let before = &part[from..m.start()];
            from = m.end();
            // `a = X.write_text(`, `with X.open(`: only what stands right before it is written.
            before.rsplit(['=', ' ', ',']).next().unwrap_or(before)
        });
        for file in opened.map(|m| m.as_str()).chain(before) {
            match meant(file, &known) {
                Some(banks) => add(&mut writes, &banks),
                None => is_hidden = true,
            }
        }
    }
    if is_hidden {
        add(&mut writes, &named);
    }
    named.retain(|bank| !writes.contains(bank));
    Touched {
        reads: named,
        writes,
    }
}
