//! Shell commands as the agents write them, cut into the simple commands that matter: wrappers such as `cd`,
//! `nice`, `timeout`, `source .env` and `setsid nohup sh -c` are peeled off, heredoc bodies and comments dropped.

use crate::waits::seconds;

/// One simple command: its words, and whether it was started in the background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Simple {
    pub words: Vec<String>,
    pub background: bool,
    /// The file an output redirection (`>` or `>>`) writes, if any.
    pub writes_to: Option<String>,
}

/// Cuts a shell command into its simple commands, in order.
pub fn simple_commands(cmd: &str) -> Vec<Simple> {
    let body = drop_heredocs(cmd);
    let mut out = Vec::new();
    for (seg, bg) in segments(&body) {
        peel(&seg, bg, &mut out, 0);
    }
    out
}

/// Heredoc bodies are data (a script or file text), not commands; the page shows the command without them.
pub fn drop_heredocs(cmd: &str) -> String {
    let mut out = String::new();
    let mut lines = cmd.lines();
    while let Some(l) = lines.next() {
        out.push_str(l);
        out.push('\n');
        if let Some(tag) = heredoc_tag(l) {
            for body in lines.by_ref() {
                if body.trim() == tag {
                    break;
                }
            }
        }
    }
    out
}

/// The heredocs of a command: the file each one is written into (none when it feeds a program) and its text.
pub fn heredocs(cmd: &str) -> Vec<(Option<String>, String)> {
    let mut out = Vec::new();
    let mut lines = cmd.lines();
    while let Some(l) = lines.next() {
        let Some(tag) = heredoc_tag(l) else { continue };
        let body: Vec<&str> = lines.by_ref().take_while(|b| b.trim() != tag).collect();
        let (seg, _) = segments(l)
            .into_iter()
            .find(|(s, _)| s.contains("<<"))
            .unwrap_or_default();
        let w = words(&seg);
        let file = w
            .iter()
            .enumerate()
            .find_map(|(i, x)| match x.trim_start_matches('>') {
                "" if x.starts_with('>') => w.get(i + 1).cloned(),
                f if x.starts_with('>') && !f.starts_with('&') => Some(f.to_string()),
                _ => None,
            });
        out.push((file, body.join("\n")));
    }
    out
}

fn heredoc_tag(line: &str) -> Option<String> {
    let at = line.find("<<")?;
    let rest = line[at + 2..].trim_start_matches('-').trim_start();
    let tag: String = rest
        .trim_start_matches(['\'', '"', '\\'])
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (!tag.is_empty()).then_some(tag)
}

/// Splits on `&&`, `||`, `;`, `|`, `&` and newlines outside quotes; a trailing `&` marks background. Comments go.
pub fn segments(s: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if c == '\\' && q == '"' && i + 1 < chars.len() {
                    cur.push(c);
                    i += 1;
                    cur.push(chars[i]);
                    i += 1;
                    continue;
                }
                cur.push(c);
            }
            None => match c {
                // Outside quotes a backslash takes the next character as it is, and joins two lines.
                '\\' if i + 1 < chars.len() => {
                    i += 1;
                    if chars[i] != '\n' {
                        cur.extend([c, chars[i]]);
                    }
                }
                '#' if cur.is_empty() || cur.ends_with([' ', '\t', '(']) => {
                    while i + 1 < chars.len() && chars[i + 1] != '\n' {
                        i += 1;
                    }
                }
                '\'' | '"' => {
                    quote = Some(c);
                    cur.push(c);
                }
                ';' | '\n' | '|' => push(&mut out, &mut cur, false),
                '&' => {
                    let next = chars.get(i + 1).copied();
                    let prev = if i > 0 {
                        chars.get(i - 1).copied()
                    } else {
                        None
                    };
                    if next == Some('&') {
                        push(&mut out, &mut cur, false);
                        i += 1;
                    } else if next == Some('>') || prev == Some('>') {
                        cur.push(c);
                    } else {
                        push(&mut out, &mut cur, true);
                    }
                }
                _ => cur.push(c),
            },
        }
        i += 1;
    }
    push(&mut out, &mut cur, false);
    out
}

fn push(out: &mut Vec<(String, bool)>, cur: &mut String, bg: bool) {
    let t = cur.trim();
    if !t.is_empty() {
        out.push((t.to_string(), bg));
    }
    cur.clear();
}

/// Shell words with quotes removed (no expansion).
pub fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            Some('"') if c == '\\' && matches!(chars.peek(), Some('"' | '\\' | '$' | '`')) => {
                cur.extend(chars.next());
            }
            Some(_) => cur.push(c),
            None if c == '\\' => cur.extend(chars.next()),
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                any = true;
            }
            None if c.is_whitespace() => {
                if !cur.is_empty() || any {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            None => cur.push(c),
        }
    }
    if !cur.is_empty() || any {
        out.push(cur);
    }
    out
}

const WRAPPERS: [&str; 9] = [
    "nice", "timeout", "time", "nohup", "setsid", "env", "exec", "command", "sudo",
];

/// The simple commands of a command that is already cut into words (`… -- sh -c 'a && b'`).
pub fn simple_of(words: Vec<String>) -> Vec<Simple> {
    let mut out = Vec::new();
    peel_words(words, false, &mut out, 0);
    out
}

fn peel(seg: &str, bg: bool, out: &mut Vec<Simple>, depth: u8) {
    peel_words(words(seg), bg, out, depth);
}

fn peel_words(mut w: Vec<String>, bg: bool, out: &mut Vec<Simple>, depth: u8) {
    let mut writes_to = None;
    if let Some(i) = w.iter().position(|x| x == ">" || x == ">>") {
        writes_to = w.get(i + 1).cloned();
        w.truncate(i);
    } else if let Some(i) = w
        .iter()
        .position(|x| x.starts_with('>') && x.len() > 1 && !x.starts_with(">&"))
    {
        writes_to = Some(w[i].trim_start_matches('>').to_string());
        w.truncate(i);
    }
    w.retain(|x| !x.starts_with("2>") && x != "2>&1" && !x.starts_with("<"));
    let mut i = 0;
    while i < w.len() {
        let x = w[i].as_str();
        if is_assignment(x) {
            i += 1;
        } else if WRAPPERS.contains(&x) {
            i += 1;
            // Skip the wrapper's own options and numbers (`nice -n 19`, `timeout 540`).
            while i < w.len() && is_wrapper_arg(&w[i]) {
                i += 1;
            }
        } else {
            break;
        }
    }
    let w: Vec<String> = w[i..].to_vec();
    let Some(head) = w.first() else { return };
    // `echo` matters only when it writes a file.
    let writes = writes_to.is_some() && matches!(head.as_str(), "echo" | "printf");
    if !writes
        && matches!(
            head.as_str(),
            "cd" | "source" | "." | "export" | "set" | "true" | "echo" | "printf" | "mkdir"
        )
    {
        return;
    }
    if matches!(head.as_str(), "sh" | "bash") && w.get(1).is_some_and(|x| x.ends_with(".sh")) {
        out.push(Simple {
            words: w[1..].to_vec(),
            background: bg,
            writes_to,
        });
        return;
    }
    if matches!(head.as_str(), "sh" | "bash")
        && w.get(1).is_some_and(|x| x == "-c")
        && depth < 3
        && let Some(inner) = w.get(2)
    {
        for (s, b) in segments(&drop_heredocs(inner)) {
            peel(&s, b || bg, out, depth + 1);
        }
        return;
    }
    out.push(Simple {
        words: w,
        background: bg,
        writes_to,
    });
}

fn is_wrapper_arg(x: &str) -> bool {
    x.starts_with('-') || seconds(x).is_some()
}

fn is_assignment(x: &str) -> bool {
    let Some((name, _)) = x.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !name.starts_with(|c: char| c.is_ascii_digit())
}
