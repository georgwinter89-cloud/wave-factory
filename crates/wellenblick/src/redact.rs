//! Every text that reaches the page passes through here: secrets and what the project forbids become a mark without
//! words, paths get shorter, and lengths are capped.

use crate::project::Project;
use crate::say::{Key, Say};
use crate::secrets;
use regex_lite::Regex;
use std::path::Path;
use std::sync::OnceLock;
use wave_factory::secrets::{HeadlessKey, Hit, Patterns, Writing};

/// The first and the last line of a private key have this, and hardly any other one.
const DASHES: &str = "-----";

/// Hides and shortens for one project.
pub struct Redactor {
    /// Long path → what the page shows, the longest first.
    paths: Vec<(String, String)>,
    /// The project's own patterns (`[release] forbid`).
    forbid: Vec<Regex>,
    scan: Patterns,
}

impl Default for Redactor {
    fn default() -> Self {
        Redactor {
            paths: Vec::new(),
            forbid: Vec::new(),
            scan: Patterns::new(&[], &[]).expect("the scan's own patterns"),
        }
    }
}

impl Redactor {
    /// The project's redactor, and a note for every own pattern that is no regex, by its place in the list.
    pub fn new(p: &Project, home: &Path) -> (Self, Vec<Say>) {
        let mut paths = vec![
            (folder(&p.root), String::new()),
            (folder(&p.state), "state/".into()),
            (folder(&p.worktrees), "wt/".into()),
        ];
        paths.push((folder(home), "~/".into()));
        paths.sort_by_key(|(long, _)| std::cmp::Reverse(long.len()));
        let (mut forbid, mut notes) = (Vec::new(), Vec::new());
        for (i, entry) in p.forbid.iter().enumerate() {
            match entry.as_deref().map(Regex::new) {
                Some(Ok(r)) => forbid.push(r),
                // The page must not show the entry itself: it holds what is to stay hidden.
                _ => notes.push(Say::new(Key::BadPattern).with("n", i as i64 + 1)),
            }
        }
        let red = Redactor {
            paths,
            forbid,
            ..Redactor::default()
        };
        (red, notes)
    }

    /// Hides secrets in `s`; the result is safe to show.
    pub fn redact(&self, s: &str) -> String {
        self.redact_as(s, Writing::Text)
    }

    /// The same for a line of a file that writes its values in this way.
    pub fn redact_as(&self, s: &str, writing: Writing) -> String {
        let mut s = s.to_string();
        for f in &self.forbid {
            s = f.replace_all(&s, secrets::HIDDEN).into_owned();
        }
        if !secrets::may_hold(&s) {
            return secrets::hide_tokens(&s);
        }
        // Before the lines of a private key are hidden one by one: without them its last ones are not known any more.
        for hit in self.keys(&s).into_iter().rev() {
            // One with its first line is hidden below, and more behind it when its end is missing.
            if !s[hit.at.clone()].starts_with(DASHES) {
                s.replace_range(hit.at, secrets::HIDDEN);
            }
        }
        let mut s = match writing {
            Writing::Code => secrets::hide_in_code(&s),
            _ => secrets::hide(&s),
        };
        // What the secret scan of `wave-factory` knows is hidden here too, whatever this program's own patterns miss.
        for hit in self.scan.secrets(&s, writing).iter().rev() {
            s.replace_range(hit.at.clone(), secrets::HIDDEN);
        }
        s
    }

    /// Whether a text holds what the project forbids or the secret scan of `wave-factory` knows. That is what must not be
    /// committed or shown as it is; [`Redactor::redact`] hides more, a word behind `key:` for example.
    pub fn holds_hidden(&self, s: &str) -> bool {
        let is_one = |line: &str| {
            self.forbid.iter().any(|f| f.is_match(line))
                || !self.scan.secrets(line, Writing::Text).is_empty()
        };
        s.lines().any(is_one) || !self.keys(s).is_empty()
    }

    /// The private keys in a text of several lines. One without its first line shows only there; the other patterns would join the
    /// lines of a harmless text.
    fn keys(&self, s: &str) -> Vec<Hit> {
        if !s.contains(DASHES) {
            return Vec::new();
        }
        let mut hits = self.scan.secrets(s, Writing::Text);
        hits.retain(|hit| hit.name == HeadlessKey::NAME);
        hits
    }

    /// Paths as the page shows them: relative to the project, its worktrees or the home folder.
    pub fn short_path(&self, p: &str) -> String {
        let mut s = p.to_string();
        for (long, short) in &self.paths {
            s = s.replace(long.as_str(), short);
        }
        scratch(&s)
    }

    /// The whole path of one that a command writes as `~/bin/x` or `$HOME/bin/x`.
    pub fn whole_path(&self, p: &str) -> String {
        let home = self.paths.iter().find(|(_, short)| short == "~/");
        let mut written = ["~/", "$HOME/", "${HOME}/"].iter();
        match (written.find_map(|at| p.strip_prefix(at)), home) {
            (Some(rest), Some((home, _))) => format!("{home}{rest}"),
            _ => p.to_string(),
        }
    }

    /// One line for the page: shortened, redacted, single-line, at most `n` characters.
    pub fn line(&self, s: &str, n: usize) -> String {
        let one = s.split_whitespace().collect::<Vec<_>>().join(" ");
        cap(&self.redact(&self.short_path(&one)), n)
    }

    /// The first non-empty line of a text, redacted and capped; never the whole text.
    pub fn first_line(&self, s: &str, n: usize) -> String {
        let first = s
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        self.line(first, n)
    }
}

/// At most `n` characters, with an ellipsis when cut.
pub fn cap(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let mut out: String = s.chars().take(n.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn folder(p: &Path) -> String {
    format!("{}/", p.display())
}

/// A session's scratch folder has a long random path that tells nobody anything.
fn scratch(s: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"/tmp/claude-[^\s/]+/[^\s]*?/scratchpad/").expect("a fixed pattern")
    })
    .replace_all(s, "scratch/")
    .into_owned()
}
