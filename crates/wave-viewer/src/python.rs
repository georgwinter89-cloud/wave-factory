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
    /// It writes a file that its text does not name: one of the command's own arguments, for example.
    pub is_hidden: bool,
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
    /// `open(X, 'w'`, `open(X, encoding='utf-8', mode='w'`: what is opened.
    opened: Regex,
    /// `X.open('w'`, `X.write_text(`: X stands before it. `X.replace(Y)`: X goes away, and Y is written.
    written: Regex,
    /// `shutil.copy(X, Y)`: Y is written. `os.replace(X, Y)`: X goes away, too.
    moved: Regex,
    /// What of these can go on in the next line.
    begun: Regex,
    /// What says nothing about the brackets of a line: texts in quotes, and a comment behind the code.
    aside: Regex,
}

/// The most lines that one of these calls is looked for in. A bracket that nothing closes, in a comment for example, takes
/// no more of the text with it.
const LINES: usize = 12;

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| {
        let re = |pattern: &str| Regex::new(pattern).expect("a fixed pattern");
        let quoted = r#"\\?["'][rbt]*[wax+][bt+]*\\?["']"#;
        let named = format!(r"(?:[^()]*,\s*)?mode\s*=\s*{quoted}");
        // An argument can hold a call, but no call in a call.
        let one = r"[^,()]*(?:\([^()]*\)[^,()]*)*";
        // `t.replace(')', '')` names no file: a bracket in quotes ends no call.
        let text = r#"'[^']*'|"[^"]*""#;
        Patterns {
            quoted: re(r#""([^"'\\(),=]*)\\?"|'([^'"\\(),=]*)\\?'"#),
            name: re(r"[A-Za-z_][A-Za-z0-9_]*"),
            assigned: re(r"^\s*([A-Za-z_][A-Za-z0-9_, ]*?)\s*=([^=].*)$"),
            looped: re(r"\bfor\s+([A-Za-z_][A-Za-z0-9_, ]*?)\s+in\s+(.*)$"),
            opened: re(&format!(r"\bopen\(\s*({one}),\s*(?:{quoted}|{named})")),
            written: re(&format!(
                r#"\.(?:write_text\(|write_bytes\(|open\(\s*(?:{quoted}|{named})|(?:replace|rename)\(\s*((?:{text}|\([^()]*\)|[^'",()=])+),?\s*\))"#
            )),
            moved: re(&format!(
                r"\b(?:os\.(replace|rename)|shutil\.(?:(move)|copy2?|copyfile))\(\s*({one}),\s*({one})"
            )),
            begun: re(r"\bopen\(|\.(?:replace|rename|move|copy2?|copyfile)\("),
            aside: re(&format!("{text}|#.*")),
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

/// The lines of a text; one in which such a call begins and does not end has those behind it as well.
fn lines(text: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    // The last line without what stands aside, and how many more it may take.
    let (mut bare, mut open) = (String::new(), 0);
    for line in text.lines() {
        let own = patterns().aside.replace_all(line, "");
        match all.last_mut().filter(|_| open > 0) {
            Some(last) => {
                last.push(' ');
                last.push_str(line);
                bare.push(' ');
                bare.push_str(&own);
                open -= 1;
            }
            None => {
                all.push(line.into());
                bare = own.into_owned();
                open = LINES;
            }
        }
        if !goes_on(&bare) {
            open = 0;
        }
    }
    all
}

/// Whether such a call begins in this line and does not end. Quoted texts and comments are gone from it.
fn goes_on(bare: &str) -> bool {
    let Some(call) = patterns().begun.find(bare) else {
        return false;
    };
    let count = |sign: char| bare[call.start()..].matches(sign).count();
    count('(') > count(')')
}

/// The knowledge files that a Python text names, by what it does with them. A text can hide which file it writes, in a
/// function of its own for example: then every one that it names counts as written.
pub fn touched(text: &str) -> Touched {
    let p = patterns();
    let (mut known, mut writes, mut is_hidden) = (Known::new(), Vec::new(), false);
    let mut named = Vec::new();
    let lines = lines(text);
    for part in lines.iter().flat_map(|line| line.split(';')) {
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
        let mut written: Vec<&str> = opened.map(|m| m.as_str()).collect();
        // A file that goes away is mostly one that the script made itself: of an unknown one nothing follows.
        let mut gone: Vec<&str> = Vec::new();
        let mut from = 0;
        for call in p.written.captures_iter(part) {
            let (Some(m), target) = (call.get(0), call.get(1)) else {
                continue;
            };
            // `a = X.write_text(`, `with X.open(`: only what stands right before it is written.
            let before = &part[from..m.start()];
            let before = before.rsplit(['=', ' ', ',']).next().unwrap_or(before);
            from = m.end();
            match target {
                Some(target) => {
                    written.push(target.as_str());
                    gone.push(before);
                }
                None => written.push(before),
            }
        }
        for call in p.moved.captures_iter(part) {
            let is_gone = call.get(1).or(call.get(2)).is_some();
            gone.extend(call.get(3).filter(|_| is_gone).map(|m| m.as_str()));
            written.extend(call.get(4).map(|m| m.as_str()));
        }
        for file in written {
            match meant(file, &known) {
                Some(banks) => add(&mut writes, &banks),
                None => is_hidden = true,
            }
        }
        for file in gone {
            add(&mut writes, &meant(file, &known).unwrap_or_default());
        }
    }
    if is_hidden {
        add(&mut writes, &named);
    }
    named.retain(|bank| !writes.contains(bank));
    Touched {
        reads: named,
        writes,
        is_hidden,
    }
}
