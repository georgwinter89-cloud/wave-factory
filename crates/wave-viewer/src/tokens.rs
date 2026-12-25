//! Secrets without a name beside them: long runs of characters that look random, and IPv6 addresses.

use crate::secrets::HIDDEN;
use std::net::Ipv6Addr;

/// From this length on a run of mixed characters is taken for a key.
const LONG: usize = 32;

/// Hides keys and IPv6 addresses, found run by run.
pub fn hide(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut run = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || "+/=_-:%.".contains(c) {
            run.push(c);
        } else {
            out.push_str(&judge(&std::mem::take(&mut run)));
            out.push(c);
        }
    }
    out.push_str(&judge(&run));
    out
}

fn judge(run: &str) -> String {
    if is_ipv6(run) {
        return HIDDEN.to_string();
    }
    let parts = run.split_inclusive([':', '=']);
    parts
        .map(|part| {
            let name = part.trim_end_matches([':', '=']);
            let hidden = if is_base64(name) {
                HIDDEN.to_string()
            } else {
                pieces(name)
            };
            hidden + &part[name.len()..]
        })
        .collect()
}

/// A path or a dotted name is judged piece by piece, so one long key inside it hides only that piece.
fn pieces(name: &str) -> String {
    name.split_inclusive(['/', '.'])
        .map(|piece| {
            let end = piece.trim_end_matches(['/', '.']);
            let shown = if end.len() >= LONG && looks_random(end) {
                HIDDEN
            } else {
                end
            };
            format!("{shown}{}", &piece[end.len()..])
        })
        .collect()
}

/// A key in base64 may hold slashes, and its pieces alone are short. A path has a leading slash, a dot, a dash or an
/// underscore, or no capitals or digits.
fn is_base64(name: &str) -> bool {
    let bare = name.bytes().filter(|b| !matches!(b, b'/' | b'+')).count();
    bare >= LONG
        && !name.starts_with('/')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'+'))
        && is_mixed(name)
}

fn looks_random(p: &str) -> bool {
    p.bytes().all(|b| b.is_ascii_hexdigit())
        || is_mixed(p)
        || (p.len() >= 48 && !p.contains('_') && p.bytes().any(|b| b.is_ascii_digit()))
}

fn is_mixed(p: &str) -> bool {
    p.bytes().any(|b| b.is_ascii_uppercase())
        && p.bytes().any(|b| b.is_ascii_lowercase())
        && p.bytes().any(|b| b.is_ascii_digit())
}

fn is_ipv6(run: &str) -> bool {
    let t = run.trim_matches(['.', '/', '=', '-', '_']);
    let t = t.split(['%', '/']).next().unwrap_or("");
    t.matches(':').count() >= 2
        && t.bytes().any(|c| c.is_ascii_digit())
        && t.parse::<Ipv6Addr>().is_ok()
}
