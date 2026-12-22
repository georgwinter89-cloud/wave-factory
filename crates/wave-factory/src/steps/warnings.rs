//! Counting warnings in what cargo printed. cargo repeats the warnings of what it did not build again, so a second
//! run counts the same and no clean build is needed.

/// Counts line by line.
#[derive(Default)]
pub struct Counter {
    single: usize,
    summed: usize,
}

impl Counter {
    /// Whether this line is a warning of its own.
    pub fn line(&mut self, line: &str) -> bool {
        if !line.starts_with("warning:") && !line.starts_with("warning[") {
            return false;
        }
        // cargo's own remark after an error, not about the code.
        if line.starts_with("warning: build failed, waiting for other jobs") {
            return false;
        }
        if let Some(n) = summary(line) {
            self.summed += n;
            return false;
        }
        self.single += 1;
        true
    }

    /// The warnings themselves; when only their sums were printed, those.
    pub fn total(&self) -> usize {
        if self.single > 0 {
            self.single
        } else {
            self.summed
        }
    }
}

/// The number in "`parser` (lib) generated 2 warnings" and "2 warnings emitted".
fn summary(line: &str) -> Option<usize> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let is_noun = |w: &&str| {
        w.trim_end_matches(';')
            .trim_start_matches('(')
            .starts_with("warning")
    };
    let at = |i: usize| words.get(i)?.parse::<usize>().ok();
    if let Some(i) = words.iter().position(|w| *w == "generated")
        && words.get(1).is_some_and(|w| w.starts_with('`'))
        && words.get(i + 2).is_some_and(is_noun)
    {
        return at(i + 1);
    }
    (words.len() == 4 && is_noun(&words[2]) && words[3] == "emitted")
        .then(|| at(1))
        .flatten()
}

/// The line without colour codes and other control characters: for counting, and for a terminal that must not obey
/// what a test prints.
pub fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            // The sequence ends with its first letter-like character.
            for c in chars.by_ref() {
                if ('\u{40}'..='\u{7e}').contains(&c) {
                    break;
                }
            }
        } else if !c.is_control() || c == '\t' {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(text: &str) -> usize {
        let mut c = Counter::default();
        for line in text.lines() {
            c.line(&plain(line));
        }
        c.total()
    }

    #[test]
    fn each_warning_counts_once_and_its_sum_does_not() {
        let text = "warning: unused variable: `x`\n --> src/lib.rs:2:9\n  = note: ...\n\n\
                    warning[E0133]: call to an unsafe function\n\
                    warning: `parser` (lib) generated 2 warnings (run `cargo fix --lib -p parser` to apply 1 suggestion)\n\
                    warning: 2 warnings emitted\n    Finished dev\n";
        assert_eq!(count(text), 2);
    }

    #[test]
    fn a_sum_alone_still_counts() {
        assert_eq!(
            count("warning: `parser` (lib test) generated 3 warnings (3 duplicates)\n"),
            3
        );
        assert_eq!(count("warning: 1 warning emitted\n"), 1);
    }

    #[test]
    fn colours_do_not_hide_a_warning() {
        assert_eq!(
            count("\u{1b}[1m\u{1b}[33mwarning\u{1b}[0m\u{1b}[1m: unused import\u{1b}[0m\n"),
            1
        );
    }

    #[test]
    fn a_build_script_and_a_config_warning_count() {
        assert_eq!(
            count(
                "warning: parser@0.1.0: no compiler found\nwarning: unused manifest key: package.x\n"
            ),
            2
        );
    }

    #[test]
    fn other_lines_do_not_count() {
        assert_eq!(
            count("test warnings::a ... ok\n  warning: inside\nwarnings: 3\n"),
            0
        );
        assert_eq!(
            count("warning: build failed, waiting for other jobs to finish...\n"),
            0
        );
    }

    #[test]
    fn a_warning_that_talks_about_generated_warnings_is_one() {
        assert_eq!(count("warning: the macro generated 5 warnings\n"), 1);
    }
}
