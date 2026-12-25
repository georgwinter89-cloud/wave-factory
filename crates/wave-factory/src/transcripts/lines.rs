//! The lines of a transcript: which are messages, when they were written and what a tool answered in them.

use super::json;
use serde_json::Value;

/// Whether a line may be a user's or an assistant's message; the big request records are ruled out by their start.
pub fn is_message_line(raw: &str) -> bool {
    !raw.starts_with("{\"type\":\"api-request")
        && !raw.starts_with("{\"type\":\"data-flow")
        && (raw.contains("\"user\"") || raw.contains("\"assistant\""))
}

/// The text of a tool result: a string, or blocks with text in them.
pub fn result_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => {
            let texts = a.iter().map(|b| json::text(b, "text"));
            texts
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        }
        _ => String::new(),
    }
}

/// The timestamp of a raw line, found without parsing the JSON.
pub fn line_time(raw: &str) -> Option<i64> {
    const FIELD: &str = "\"timestamp\":\"";
    let at = raw.find(FIELD)? + FIELD.len();
    parse_time(raw[at..].split('"').next()?)
}

/// Whether a raw line is the owner's request that newer versions of Claude Code put before each agent's task. It carries
/// the time at which the whole workflow began, so it says nothing about when the agent did.
pub fn is_relayed_request(raw: &str) -> bool {
    // A text that quotes such a line has a backslash before the quotation mark.
    const HEAD: &str = ":\"[Workflow harness";
    raw.split_once(HEAD)
        .and_then(|(_, rest)| rest.split_once(']'))
        .is_some_and(|(title, _)| title.ends_with("user request"))
}

/// `2026-01-05T09:05:15.096Z` as milliseconds since the epoch.
pub fn parse_time(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[10] != b'T' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, mo, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (h, mi, sec) = (n(11..13)?, n(14..16)?, n(17..19)?);
    let frac: String = s
        .get(19..)?
        .strip_prefix('.')
        .unwrap_or("")
        .chars()
        .take_while(char::is_ascii_digit)
        .take(3)
        .collect();
    let ms = format!("{frac:0<3}").parse::<i64>().ok()?;
    Some((days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + sec) * 1000 + ms)
}

/// Days since 1970-01-01 of a date in the Gregorian calendar.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_772_445_600_000;

    #[test]
    fn times_are_read_from_the_text() {
        assert_eq!(parse_time("2026-03-02T10:00:00.000Z"), Some(T0));
        assert_eq!(parse_time("2026-03-02T10:00:00Z"), Some(T0));
        assert_eq!(
            parse_time("2024-02-29T23:59:59.5Z"),
            Some(1_709_251_199_500)
        );
        assert_eq!(parse_time("1970-01-01T00:00:00.007Z"), Some(7));
        for bad in [
            "",
            "yesterday",
            "2026-03-02 10:00:00",
            "2026-03-02Tzz:00:00Z",
        ] {
            assert_eq!(parse_time(bad), None, "{bad}");
        }
        assert_eq!(
            line_time("{\"type\":\"user\",\"timestamp\":\"2026-03-02T10:00:09.000Z\"}"),
            Some(T0 + 9000)
        );
        assert_eq!(line_time("{}"), None);
    }

    #[test]
    fn only_the_line_of_the_harness_is_the_relayed_request() {
        let line = |text: &str| {
            serde_json::json!({ "type": "user", "message": { "role": "user", "content": text } })
                .to_string()
        };
        let request = "[Workflow harness — user request] The harness relays:\n  Go.";
        assert!(is_relayed_request(&line(request)));
        assert!(!is_relayed_request(&line(
            "[Workflow harness — computed task] The task follows, no user request:\n  ITEM PA: x"
        )));
        assert!(!is_relayed_request(&line(&line(request))));
        assert!(!is_relayed_request(&line("Go.")));
    }
}
