//! Secrets go before a text is kept: a test prints whatever it works with.

use crate::secrets::{Patterns, Writing};
use std::sync::OnceLock;

/// Stands for what was hidden, as on Wellenblick's page.
const HIDDEN: &str = "•••";

pub struct Hidden {
    pub text: String,
    /// A private key begins here. Its other lines have no shape of their own, so nothing behind it may be kept.
    pub is_key: bool,
}

/// One line without what looks like a secret. It has to be the whole line: a token that was cut is not found any more.
pub fn hide(line: &str) -> Hidden {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    let patterns =
        PATTERNS.get_or_init(|| Patterns::new(&[], &[]).expect("the scan's own patterns"));
    let mut text = line.to_string();
    let mut is_key = false;
    for hit in patterns.secrets(line, Writing::Text).iter().rev() {
        // The key itself may stand on the same line, with its line ends written as \n.
        let is_begin = line[hit.at.clone()].starts_with("-----BEGIN");
        let end = if is_begin { text.len() } else { hit.at.end };
        text.replace_range(hit.at.start..end, HIDDEN);
        is_key |= is_begin;
    }
    Hidden { text, is_key }
}

/// At most so many bytes, cut between two characters.
pub fn cut(text: &str, most: usize) -> &str {
    &text[..text.floor_char_boundary(most)]
}
