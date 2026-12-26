//! Shell text cut into its commands and those into words. What stands in quotes, and what in a command inside of them, is
//! never cut.

/// Splits on `&&`, `||`, `;`, `|`, `&` and newlines outside quotes; a trailing `&` marks background. Comments go.
pub fn segments(s: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let chars: Vec<char> = s.chars().collect();
    let mut inner = Inner::default();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if quote == Some('"')
            && let Some(end) = inner.end(&chars, i)
        {
            cur.extend(&chars[i..end]);
            i = end;
            continue;
        }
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
                // The entries of `files=(…)` may stand on lines of their own, and none of them is a command.
                '(' if cur.ends_with('=') => {
                    quote = Some(')');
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

/// The commands inside of double quotes: `"$(grep "a|b" f)"`. The quotes in them are their own and end nothing outside.
#[derive(Default)]
struct Inner {
    /// The signs that were read for a command without an end. When there are any, no end is looked for again: behind that one
    /// is none either, and a long text would be read again at each bracket in it.
    read_in_vain: usize,
}

impl Inner {
    /// Where the `$(…)` that begins at `at` ends, behind its bracket; none when there is no whole one.
    fn end(&mut self, chars: &[char], at: usize) -> Option<usize> {
        if self.read_in_vain > 0 || chars[at..].get(..2) != Some(&['$', '(']) {
            return None;
        }
        // What closes each part that is open.
        let mut open = vec![')'];
        let mut i = at + 2;
        while let Some(&c) = chars.get(i) {
            let is_quoted = matches!(open.last(), Some('\'' | '"'));
            match c {
                '\\' if open.last() != Some(&'\'') => i += 1,
                _ if open.last() == Some(&c) => {
                    open.pop();
                    if open.is_empty() {
                        return Some(i + 1);
                    }
                }
                '$' if open.last() == Some(&'"') && chars.get(i + 1) == Some(&'(') => {
                    open.push(')');
                    i += 1;
                }
                '(' if !is_quoted => open.push(')'),
                '\'' | '"' if !is_quoted => open.push(c),
                '#' if !is_quoted && matches!(chars[i - 1], ' ' | '\t' | '\n' | '(') => {
                    while chars.get(i + 1).is_some_and(|c| *c != '\n') {
                        i += 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        self.read_in_vain += chars.len() - at;
        None
    }
}

/// Shell words with quotes removed (no expansion). A command inside of double quotes keeps its own.
pub fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    let chars: Vec<char> = s.chars().collect();
    let mut inner = Inner::default();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if quote == Some('"')
            && let Some(end) = inner.end(&chars, i)
        {
            cur.extend(&chars[i..end]);
            i = end;
            continue;
        }
        i += 1;
        match quote {
            Some(q) if c == q => quote = None,
            Some('"') if c == '\\' && matches!(chars.get(i), Some('"' | '\\' | '$' | '`')) => {
                cur.push(chars[i]);
                i += 1;
            }
            Some(_) => cur.push(c),
            None if c == '\\' => {
                cur.extend(chars.get(i));
                i += 1;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The work is counted and not timed: with a look at each bracket this is red at the second one, and does not run on.
    #[test]
    fn a_text_of_brackets_without_an_end_is_not_read_again_at_each_of_them() {
        let text: Vec<char> = "$(".repeat(100_000).chars().collect();
        let mut inner = Inner::default();
        for at in (0..text.len()).step_by(2) {
            assert_eq!(inner.end(&text, at), None);
            let read = inner.read_in_vain;
            assert_eq!(read, text.len(), "read once, at bracket {}", at / 2 + 1);
        }
    }
}
