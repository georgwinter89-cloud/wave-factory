//! Server-Sent Events framing: `event:` and one `data:` line per line of the payload, then a blank line.

pub fn frame(event: &str, data: &str) -> String {
    let mut out = String::with_capacity(data.len() + event.len() + 16);
    if !event.is_empty() {
        out.push_str("event: ");
        out.push_str(&event.replace(['\r', '\n'], " "));
        out.push('\n');
    }
    for l in data.split('\n') {
        out.push_str("data: ");
        out.push_str(l.trim_end_matches('\r'));
        out.push('\n');
    }
    out.push('\n');
    out
}

/// A comment line keeps proxies and the browser from closing an idle stream.
pub fn ping() -> String {
    ": ping\n\n".to_string()
}
