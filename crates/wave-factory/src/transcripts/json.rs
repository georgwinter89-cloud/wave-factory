//! Fields of JSON values whose shape nobody promises: what is missing or of another kind reads as empty.

use serde_json::Value;

/// A text field, or an empty text.
pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// The entries of a list field, or none.
pub fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v.get(key).and_then(Value::as_array).into_iter().flatten()
}

/// A whole number, if the field holds one.
pub fn number(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(Value::as_i64)
}
