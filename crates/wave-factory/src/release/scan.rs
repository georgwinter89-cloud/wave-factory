//! The secret scan before a release: the tracked files with their names, and everything the commits since the last tag
//! say, add and are signed with. A secret that a later commit removed is still public once the history is.

use super::history::{self, Added};
use crate::config::FILE;
use crate::fail::{OrBroken, Res, refused};
use crate::git;
use crate::out;
use crate::project::Project;
use crate::secrets::{HeadlessKey, Patterns, Trail, Writing, writing};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// Places the report lists at most.
const SHOWN: usize = 50;

struct Report<'a> {
    patterns: &'a Patterns,
    places: Vec<String>,
    allowed: usize,
}

impl<'a> Report<'a> {
    fn new(patterns: &'a Patterns) -> Report<'a> {
        Report {
            patterns,
            places: Vec::new(),
            allowed: 0,
        }
    }

    /// The names of the patterns that hit the line, unless the project says it is a false alarm.
    fn hits(&mut self, path: Option<&str>, text: &str) -> Vec<String> {
        let mut hits = self
            .patterns
            .secrets(text, path.map_or(Writing::Text, writing));
        // The config holds the forbidden expressions themselves and would always find them.
        if path != Some(FILE) {
            hits.extend(self.patterns.forbidden(text));
        }
        if !hits.is_empty() && self.patterns.is_allowed(text) {
            self.allowed += 1;
            return Vec::new();
        }
        hits.into_iter().map(|h| h.name).collect()
    }

    fn add(&mut self, place: impl Fn() -> String, hits: Vec<String>) {
        for name in hits {
            self.places.push(format!("{}: {name}", place()));
        }
    }

    /// The next line of a text that is read line by line: its hits, and a private key that ends in it.
    fn line(
        &mut self,
        trail: &mut Trail<String>,
        path: Option<&str>,
        text: &str,
        place: impl Fn() -> String,
    ) {
        let hits = self.hits(path, text);
        self.add(&place, hits);
        if let Some(key) = self.key(trail, text, &place) {
            self.add_key(key);
        }
    }

    /// The key without a first line that ends here, unless the project says it is a false alarm.
    fn key<P>(
        &mut self,
        trail: &mut Trail<P>,
        text: &str,
        place: impl FnOnce() -> P,
    ) -> Option<HeadlessKey<P>> {
        let key = self.patterns.end_of_key(trail, text, place)?;
        self.allowed += usize::from(key.is_allowed);
        (!key.is_allowed).then_some(key)
    }

    fn add_key(&mut self, key: HeadlessKey<String>) {
        self.places
            .push(format!("{}: {}", key.place, HeadlessKey::<String>::NAME));
    }
}

/// The added lines of a history as texts that hang together: a key goes on only from one line to the next.
#[derive(Default)]
struct Hunks {
    trail: Trail<String>,
    commit: String,
    path: String,
    /// Of the last line.
    number: usize,
}

impl Hunks {
    /// The trail that this line goes on with.
    fn at(&mut self, added: &Added) -> &mut Trail<String> {
        let is_next = self.number + 1 == added.number;
        if !is_next || self.path != added.path || self.commit != added.commit {
            self.trail = Trail::default();
            self.commit = added.commit.into();
            self.path = added.path.into();
        }
        self.number = added.number;
        &mut self.trail
    }
}

/// Refuses when there is a hit, naming places and patterns, never values. `since` is the last tag; without one the
/// whole history counts. `head` is the commit that goes out.
pub fn scan(p: &Project, patterns: &Patterns, since: Option<&str>, head: &str) -> Res<()> {
    let mut report = Report::new(patterns);
    let files = tracked(p, &mut report)?;
    let range = since.map_or(head.into(), |tag| format!("refs/tags/{tag}..{head}"));
    let commits = messages(p, &range, &mut report)?;
    names(p, &range, &mut report)?;
    identity(p, &mut report)?;
    // A merge shows again what its commits have shown.
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut seen_keys: HashSet<(String, u64)> = HashSet::new();
    let mut hunks = Hunks::default();
    history::added_lines(&p.root, &range, |a: Added| {
        let place = || format!("commit {} {}:{}", &a.commit[..12], a.path, a.number);
        let hits = report.hits(Some(a.path), a.text);
        if !hits.is_empty() && seen.insert((a.path.into(), a.text.into())) {
            report.add(place, hits);
        }
        if let Some(key) = report.key(hunks.at(&a), a.text, place)
            && seen_keys.insert((a.path.into(), key.id))
        {
            report.add_key(key);
        }
    })?;
    if report.allowed > 0 {
        out::say(format!(
            "secret scan: {} skipped because of [release] allow",
            out::count(report.allowed, "line")
        ));
    }
    if report.places.is_empty() {
        out::say(format!(
            "secret scan: {} and {}, nothing found",
            out::count(files, "file"),
            out::count(commits, "commit")
        ));
        return Ok(());
    }
    out::plain(listed(&report.places).trim_start_matches('\n'));
    Err(refused(format!(
        "the secret scan has {} (values are not shown): a secret that was committed counts as known, so replace it \
         where it is used; then take it out of the files and the history. A false alarm goes into [release] allow",
        out::count(report.places.len(), "hit")
    )))
}

/// Where a worktree's changes, of tracked files and of new ones that git does not ignore, have what must not get into
/// the history. The folder of builds and logs does not count.
pub fn uncommitted(worktree: &Path, patterns: &Patterns) -> Res<Vec<String>> {
    let mut report = Report::new(patterns);
    let mut hunks = Hunks::default();
    history::uncommitted_lines(worktree, |a: Added| {
        let place = || format!("{}:{}", a.path, a.number);
        report.line(hunks.at(&a), Some(a.path), a.text, place);
    })?;
    let new = ["ls-files", "--others", "--exclude-standard", "-z"];
    let new = git::read_bytes(worktree, &new)?;
    for name in parts(&new).filter(|n| !n.starts_with(b"target/")) {
        file(worktree, name, &mut report)?;
    }
    Ok(report.places)
}

/// The places as further lines of a message.
pub fn listed(places: &[String]) -> String {
    let mut text: String = places
        .iter()
        .take(SHOWN)
        .map(|p| format!("\n  {p}"))
        .collect();
    if places.len() > SHOWN {
        text += &format!("\n  and {} more", places.len() - SHOWN);
    }
    text
}

/// What stands between the zero bytes of git's `-z`.
fn parts(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(|b| *b == 0).filter(|part| !part.is_empty())
}

fn tracked(p: &Project, report: &mut Report) -> Res<usize> {
    let names = git::read_bytes(&p.root, &["ls-files", "-z"])?;
    let mut files = 0;
    for name in parts(&names) {
        files += usize::from(file(&p.root, name, report)?);
    }
    Ok(files)
}

/// Looks at the name and, when it is a file, at every line; says whether it is one.
fn file(root: &Path, name: &[u8], report: &mut Report) -> Res<bool> {
    let path = root.join(OsStr::from_bytes(name));
    let shown = String::from_utf8_lossy(name);
    let doing = || format!("cannot read {}", path.display());
    let hits = report.hits(None, &shown);
    report.add(|| format!("{shown}, its name"), hits);
    let meta = std::fs::symlink_metadata(&path).or_broken(doing)?;
    // A link's target is a file of its own or outside the project; a submodule is another repository.
    if !meta.is_file() {
        return Ok(false);
    }
    let mut reader = BufReader::new(std::fs::File::open(&path).or_broken(doing)?);
    let mut raw = Vec::new();
    let mut number = 0;
    let mut trail = Trail::default();
    while reader.read_until(b'\n', &mut raw).or_broken(doing)? > 0 {
        number += 1;
        let text = String::from_utf8_lossy(&raw);
        let text = text.trim_end_matches(['\n', '\r']);
        report.line(&mut trail, Some(&shown), text, || {
            format!("{shown}:{number}")
        });
        raw.clear();
    }
    Ok(true)
}

fn messages(p: &Project, range: &str, report: &mut Report) -> Res<usize> {
    let format = "--format=%H%n%an <%ae>%n%cn <%ce>%n%B";
    let log = ["log", "-z", format, "--no-show-signature", range, "--"];
    let text = git::read_bytes(&p.root, &log)?;
    let mut commits = 0;
    let mut people: HashSet<String> = HashSet::new();
    for entry in parts(&text) {
        commits += 1;
        let entry = String::from_utf8_lossy(entry);
        let mut lines = entry.lines();
        let hash = lines.next().unwrap_or_default();
        let hash = hash.get(..12).unwrap_or(hash);
        for (what, who) in ["author", "committer"].into_iter().zip(lines.by_ref()) {
            // Once each: they are the same in most commits.
            if people.insert(who.into()) {
                let hits = report.hits(None, who);
                report.add(|| format!("commit {hash}, its {what}"), hits);
            }
        }
        let mut trail = Trail::default();
        for line in lines {
            report.line(&mut trail, None, line, || {
                format!("commit {hash}, its message")
            });
        }
    }
    Ok(commits)
}

/// The names the commits give their files, those that are gone since among them.
fn names(p: &Project, range: &str, report: &mut Report) -> Res<()> {
    let log = [
        "log",
        "-z",
        "--format=",
        "--name-only",
        "--no-renames",
        "--diff-filter=d",
        "--diff-merges=first-parent",
        "--no-show-signature",
        range,
        "--",
    ];
    let text = git::read_bytes(&p.root, &log)?;
    let now = git::read_bytes(&p.root, &["ls-files", "-z"])?;
    let mut seen: HashSet<&[u8]> = parts(&now).collect();
    for name in parts(&text).filter(|name| seen.insert(name)) {
        let name = String::from_utf8_lossy(name);
        let hits = report.hits(None, &name);
        report.add(|| format!("the history, the file name {name}"), hits);
    }
    Ok(())
}

/// What the release signs its own commit and tag with.
fn identity(p: &Project, report: &mut Report) -> Res<()> {
    for (what, name) in [
        ("author", "GIT_AUTHOR_IDENT"),
        ("committer", "GIT_COMMITTER_IDENT"),
    ] {
        let hits = report.hits(None, &git::read(&p.root, &["var", name])?);
        report.add(|| format!("the {what} git is set to here"), hits);
    }
    Ok(())
}
