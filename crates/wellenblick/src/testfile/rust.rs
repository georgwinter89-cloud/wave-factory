//! The functions and modules of a Rust file with their lines. It reads no more of the language than that: comments and
//! texts in quotes are passed over, and what stands in anything but a module is left out.

#[derive(Debug, PartialEq, Eq)]
pub struct Item {
    /// How many modules of this file are around it.
    pub deep: usize,
    pub what: What,
}

#[derive(Debug, PartialEq, Eq)]
pub enum What {
    /// From its first attribute, or from its own first line, to the brace that closes it.
    Function { first: usize, last: usize },
    /// `mod name;`, with the path that an attribute gives it.
    Module { path: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Word(String),
    Sign(char),
    /// A text in quotes, as it is written.
    Text(String),
}

/// What a bracket has opened.
enum Open {
    /// One on the way to what is looked for.
    Module,
    Function {
        at: usize,
    },
    Other,
}

/// The functions with this path and the modules on the way to it that lie in files of their own. `wanted` is
/// `["parse", "tests", "finds"]`. Nothing else is kept, because a file can hold any number of them, as deep as it likes.
pub fn items(text: &str, wanted: &[&str]) -> Vec<Item> {
    let tokens = tokens(text);
    let mut found: Vec<Item> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    // The line and the path of the attributes above the next item.
    let (mut first, mut path) = (None, None);
    // The function whose body comes next, and the brackets around it.
    let mut body: Option<(Option<usize>, usize)> = None;
    let mut i = 0;
    while let Some((token, line)) = tokens.get(i) {
        let next = tokens.get(i + 1).map(|(t, _)| t);
        i += 1;
        let is_item = open.iter().all(|o| matches!(o, Open::Module)) && body.is_none();
        match token {
            Token::Sign('#') if is_item && next == Some(&Token::Sign('[')) => {
                let end = i + closing(&tokens[i..]);
                first = first.or(Some(*line));
                path = path.or_else(|| path_in(&tokens[i..end]));
                i = end;
            }
            Token::Word(word) if is_item && matches!(word.as_str(), "fn" | "mod") => {
                let Some(Token::Word(name)) = next else {
                    continue;
                };
                // Only modules on the way are open here, so what is around this one is right.
                let deep = open.len();
                let is_it = wanted.get(deep) == Some(&name.as_str());
                let is_last = deep + 1 == wanted.len();
                let on_the_way = is_it && !is_last;
                i += 1;
                if word == "fn" {
                    let first = first.take().unwrap_or(*line);
                    let at = (is_it && is_last).then_some(found.len());
                    if at.is_some() {
                        let what = What::Function { first, last: *line };
                        found.push(Item { deep, what });
                    }
                    body = Some((at, deep));
                } else if tokens.get(i).is_some_and(|(t, _)| *t == Token::Sign('{')) {
                    open.push(if on_the_way {
                        Open::Module
                    } else {
                        Open::Other
                    });
                    (first, path) = (None, None);
                    i += 1;
                } else {
                    let path = path.take();
                    if on_the_way {
                        let what = What::Module { path };
                        found.push(Item { deep, what });
                    }
                }
            }
            Token::Sign(sign @ ('{' | '(' | '[')) => {
                let starts = body.take_if(|(_, around)| *sign == '{' && *around == open.len());
                if *sign == '{' {
                    (first, path) = (None, None);
                }
                let at = starts.and_then(|(at, _)| at);
                open.push(at.map_or(Open::Other, |at| Open::Function { at }));
            }
            Token::Sign(sign @ ('}' | ')' | ']')) => {
                if let Some(Open::Function { at }) = open.pop()
                    && let What::Function { last, .. } = &mut found[at].what
                {
                    *last = *line;
                }
                if *sign == '}' {
                    (first, path) = (None, None);
                }
            }
            Token::Sign(';') => {
                // One without a body, as in a trait or an `extern` block.
                body = body.filter(|(_, around)| *around != open.len());
                (first, path) = (None, None);
            }
            _ => {}
        }
    }
    found
}

/// How many tokens it takes to close the bracket that the first one opens.
fn closing(tokens: &[(Token, usize)]) -> usize {
    let mut depth = 0usize;
    for (n, (token, _)) in tokens.iter().enumerate() {
        match token {
            Token::Sign('[' | '(' | '{') => depth += 1,
            Token::Sign(']' | ')' | '}') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return n + 1;
                }
            }
            _ => {}
        }
    }
    tokens.len()
}

/// `[path = "..."]`
fn path_in(attribute: &[(Token, usize)]) -> Option<String> {
    let mut all = attribute.iter().map(|(t, _)| t);
    let is_path = all.next() == Some(&Token::Sign('['))
        && matches!(all.next(), Some(Token::Word(w)) if w == "path")
        && all.next() == Some(&Token::Sign('='));
    match all.next() {
        Some(Token::Text(path)) if is_path => Some(path.clone()),
        _ => None,
    }
}

/// The tokens with their lines, without comments, numbers and single letters in quotes.
fn tokens(text: &str) -> Vec<(Token, usize)> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut line = 1;
    while let Some(c) = rest.chars().next() {
        let at = line;
        let (token, length) = one(rest, c);
        line += rest[..length].matches('\n').count();
        rest = &rest[length..];
        out.extend(token.map(|t| (t, at)));
    }
    out
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The first token of a text that begins with `c`, None for what is passed over, and how many bytes it has.
fn one(s: &str, c: char) -> (Option<Token>, usize) {
    if s.starts_with("//") {
        return (None, s.find('\n').unwrap_or(s.len()));
    }
    if s.starts_with("/*") {
        return (None, comment(s));
    }
    if c == '"' {
        return quoted(s, 0);
    }
    if c == '\'' {
        return (None, letter(s));
    }
    if !is_word(c) {
        let sign = (!c.is_whitespace()).then_some(Token::Sign(c));
        return (sign, c.len_utf8());
    }
    let word = &s[..s.find(|c| !is_word(c)).unwrap_or(s.len())];
    let behind = &s[word.len()..];
    let is_raw = matches!(word, "r" | "br" | "cr");
    if is_raw && behind.starts_with(['"', '#']) {
        let marks = behind.len() - behind.trim_start_matches('#').len();
        if behind[marks..].starts_with('"') {
            let end = format!("\"{}", "#".repeat(marks));
            let start = word.len() + marks + 1;
            let inner = s[start..].find(&end);
            let inner = inner.unwrap_or(s.len() - start);
            let text = Token::Text(s[start..start + inner].into());
            return (Some(text), (start + inner + end.len()).min(s.len()));
        }
        if word == "r" && marks == 1 {
            // A name that is also a word of the language.
            let name = &behind[1..];
            let name = &name[..name.find(|c| !is_word(c)).unwrap_or(name.len())];
            return (Some(Token::Word(name.into())), 2 + name.len());
        }
    }
    if matches!(word, "b" | "c") && behind.starts_with('"') {
        return quoted(s, 1);
    }
    if word == "b" && behind.starts_with('\'') {
        return (None, 1 + letter(behind));
    }
    (Some(Token::Word(word.into())), word.len())
}

/// A comment can hold others.
fn comment(s: &str) -> usize {
    let (mut depth, mut at) = (0usize, 0);
    while at < s.len() {
        let rest = &s.as_bytes()[at..];
        if rest.starts_with(b"/*") {
            depth += 1;
            at += 2;
        } else if rest.starts_with(b"*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += 1;
        }
    }
    s.len()
}

/// A text whose quote stands behind `prefix` bytes.
fn quoted(s: &str, prefix: usize) -> (Option<Token>, usize) {
    let start = prefix + 1;
    let mut is_escaped = false;
    for (at, c) in s[start..].char_indices() {
        if is_escaped {
            is_escaped = false;
        } else if c == '\\' {
            is_escaped = true;
        } else if c == '"' {
            let text = Token::Text(s[start..start + at].into());
            return (Some(text), start + at + 1);
        }
    }
    (None, s.len())
}

/// The length of `'x'` or `'\n'`; of a lifetime only the sign, because its name does no harm.
fn letter(s: &str) -> usize {
    let mut all = s.char_indices().skip(1);
    match (all.next(), all.next()) {
        (Some((_, '\\')), Some((at, c))) => {
            let behind = at + c.len_utf8();
            let end = s[behind..].find(['\'', '\n']);
            end.map_or(s.len(), |end| behind + end + 1)
        }
        (Some(_), Some((at, '\''))) => at + 1,
        _ => 1,
    }
}
