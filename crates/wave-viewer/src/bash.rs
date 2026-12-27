//! Shell commands as the agents write them, cut into the simple commands that matter: wrappers such as `cd`,
//! `nice`, `timeout`, `source .env` and `setsid nohup sh -c` are peeled off, heredoc bodies and comments dropped.

use crate::quotes::{segments, words};
use crate::wrappers::{OPENERS, WRAPPERS, assigned, behind_options, close, flatpak_app};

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

/// The names of the functions that a command defines for itself: what it calls by them is no program.
pub fn functions(cmd: &str) -> Vec<String> {
    let mut names = Vec::new();
    for (seg, _) in segments(&drop_heredocs(cmd)) {
        let w = with_brackets_apart(words(&seg));
        for (i, x) in w.iter().enumerate() {
            if x == "()" && i > 0 {
                names.push(w[i - 1].clone());
            } else if x == "function" {
                names.extend(w.get(i + 1).cloned());
            }
        }
    }
    names
}

/// A definition with its brackets as one word of their own: `render(){`, `render ()(blender …)` and `render ( ) {` become what
/// `render () {` is. Only the beginning of a command can be one, and the beginning of a definition's body.
fn with_brackets_apart(mut w: Vec<String>) -> Vec<String> {
    let is_before = |x: &String| x == "function" || OPENERS.contains(&x.as_str());
    let mut from = 0;
    while let Some(name) = (from..w.len()).find(|i| !is_before(&w[*i])) {
        let i = name + 1;
        if w.get(i).is_some_and(|x| x == "(") && w.get(i + 1).is_some_and(|x| x == ")") {
            w.splice(i..=i + 1, ["()".to_string()]);
        }
        // Behind the name, `main()` is an argument, and only a word that begins with the brackets belongs to it.
        let glued = defined(&w[name]).map(|parts| (name, parts));
        let behind = || Some((i, defined(w.get(i)?).filter(|(name, _)| name.is_empty())?));
        if let Some((at, (name, rest))) = glued.or_else(behind) {
            let parts = [name, "()", rest].map(String::from);
            w.splice(at..=at, parts.into_iter().filter(|x| !x.is_empty()));
        }
        if w.get(i).is_some_and(|x| x == "()") {
            from = i + 1;
        } else if name > 0 && w[name - 1] == "function" {
            from = i;
        } else {
            break;
        }
    }
    w
}

/// What stands before and right behind the brackets of a definition, in a word such as `render()`, `render(){` or `(){`.
fn defined(x: &str) -> Option<(&str, &str)> {
    let (name, rest) = x.split_once("()")?;
    let is_name = !name.contains(|c: char| c.is_whitespace() || "'\"`$=;(){}".contains(c))
        && (rest.is_empty() || rest.starts_with(['{', '(']));
    is_name.then_some((name, rest))
}

/// The simple commands of a command that is already cut into words (`… -- sh -c 'a && b'`).
pub fn simple_of(words: Vec<String>) -> Vec<Simple> {
    let mut out = Vec::new();
    peel_words(words, false, &mut out, 0);
    out
}

fn peel(seg: &str, bg: bool, out: &mut Vec<Simple>, depth: u8) {
    peel_words(words(seg), bg, out, depth);
}

fn peel_words(w: Vec<String>, bg: bool, out: &mut Vec<Simple>, depth: u8) {
    let mut w = with_brackets_apart(w);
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
        if let Some(value) = assigned(x) {
            if value.starts_with('(') {
                return; // a list of words
            }
            if let Some(inner) = value.strip_prefix("$(").filter(|_| depth < 3) {
                let Some(whole) = inner.strip_suffix(')') else {
                    // `OUT=$(blender -b a.blend)`: the rest of the words belongs to the command inside.
                    let mut rest = vec![inner.to_string()];
                    rest.extend_from_slice(&w[i + 1..]);
                    close(&mut rest);
                    return peel_words(rest, bg, out, depth + 1);
                };
                for (s, b) in segments(whole) {
                    peel(&s, b || bg, out, depth + 1);
                }
            }
            i += 1;
        } else if OPENERS.contains(&x) {
            i += 1;
        } else if x == "function" {
            i += if w.get(i + 2).is_some_and(|x| x == "()") {
                3
            } else {
                2
            };
        } else if w.get(i + 1).is_some_and(|x| x == "()") {
            i += 2;
        } else if x.starts_with('(') && !x.starts_with("((") {
            w[i].remove(0);
            close(&mut w);
        } else if x == "command" && w.get(i + 1).is_some_and(|x| x == "-v" || x == "-V") {
            return; // it only asks whether there is such a program
        } else if let Some((_, valued)) = WRAPPERS.iter().find(|(name, _)| *name == x) {
            i = behind_options(&w, i + 1, valued);
        } else if x.rsplit('/').next() == Some("wave-factory")
            && w.get(i + 1).is_some_and(|x| x == "detach")
            && let Some(split) = w[i..].iter().position(|x| x == "--")
        {
            i += split + 1; // on macOS it stands where `setsid` stands on Linux
        } else if x == "flatpak"
            && let Some(app) = flatpak_app(&w, i)
        {
            i = app;
            let id = w[i].split('/').next().unwrap_or("");
            w[i] = id.rsplit('.').next().unwrap_or(id).to_string();
            break;
        } else {
            break;
        }
    }
    let w: Vec<String> = w.get(i..).unwrap_or(&[]).to_vec();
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
