//! Secrets go before a text is kept: a test prints whatever it works with.

use crate::secrets::{HIDDEN, Patterns, Trail, Writing};
use std::sync::OnceLock;

/// Kept of a test's name.
pub const NAME: usize = 1000;

pub struct Hidden {
    pub text: String,
    /// A private key begins here. Its other lines have no shape of their own, so nothing behind it may be kept.
    pub is_key: bool,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| Patterns::new(&[], &[]).expect("the scan's own patterns"))
}

/// Whether a private key without a first line ends in this line, the next one of a text that `trail` goes along with. Gives
/// the `at` of the line that it began in.
pub fn end_of_key(trail: &mut Trail, line: &str, at: usize) -> Option<usize> {
    let key = patterns().end_of_key(trail, line, || at.to_string())?;
    Some(key.place.parse().expect("the number put there"))
}

/// One line without what looks like a secret. It has to be the whole line: a token that was cut is not found any more.
pub fn hide(line: &str) -> Hidden {
    let mut text = line.to_string();
    let mut is_key = false;
    for hit in patterns().secrets(line, Writing::Text).iter().rev() {
        // The key itself may stand on the same line, with its line ends written as \n.
        let is_begin = hit.opens_a_key();
        let end = if is_begin { text.len() } else { hit.at.end };
        text.replace_range(hit.at.start..end, HIDDEN);
        is_key |= is_begin;
    }
    Hidden { text, is_key }
}

/// A test's name as it is kept. A program can make names of what it works with, so secrets go here too, before the cut. Every place
/// that reads a name has to use this, or the names do not match each other.
pub fn kept_name(name: &str) -> String {
    cut(&hide(name).text, NAME).to_string()
}

/// At most so many bytes, cut between two characters.
pub fn cut(text: &str, most: usize) -> &str {
    &text[..text.floor_char_boundary(most)]
}
