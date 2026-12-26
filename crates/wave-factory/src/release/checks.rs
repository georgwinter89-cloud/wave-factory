//! What must hold before a version can go out. Both `dry` and `publish` ask all of it.

use super::lock_files::{self, Follower};
use super::remote::Remote;
use super::scan;
use super::version::Version;
use super::version_file::{self, VersionFile};
use super::version_text::VersionText;
use crate::config::FILE;
use crate::desk;
use crate::doctor;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::git;
use crate::out;
use crate::project::Project;
use crate::steps::record;
use std::path::{Path, PathBuf};

/// A version that may go out.
pub struct Plan {
    pub version: Version,
    /// All that hold the version of the project, also those that have the new one already.
    pub version_files: Vec<VersionFile>,
    /// The texts that name the tag of the version, also those that need nothing.
    pub version_texts: Vec<VersionText>,
    /// The lock files of cargo that have to follow them.
    pub lock_files: Vec<Follower>,
    /// The text of the release.
    pub notes: String,
    pub main: String,
    /// The commit all of this was checked for: only it and the release's own commit on top may go out.
    pub head: String,
    pub remote: Remote,
    pub build: String,
    pub artifacts: Vec<String>,
}

impl Plan {
    pub fn tag(&self) -> String {
        format!("v{}", self.version)
    }

    /// The files that do not have the version yet.
    pub fn to_set(&self) -> impl Iterator<Item = &VersionFile> {
        self.version_files.iter().filter(|f| !f.is(&self.version))
    }

    /// The first line of the release's commit and tag.
    pub fn title(&self) -> String {
        format!("Release {}", self.tag())
    }
}

pub fn check(p: &Project, version: &str, what: &str) -> Res<Plan> {
    let keys = p.config.release.clone().ok_or_else(|| {
        broken(format!(
            "{FILE} has no [release] table: add the line `[release]`, which alone takes every default (docs/config.md in Wave \
             Factory's repository has the keys)"
        ))
    })?;
    let version: Version = version.parse().map_err(broken)?;
    desk::main_and_clean(p, what)?;
    let head = git::head(&p.root)?;
    gate_is_green(p, &head)?;
    let last = last_tag(p)?;
    if let Some(last) = last.as_ref().filter(|last| version <= **last) {
        return Err(refused(format!(
            "version {version} is not newer than the last tag, v{last}"
        )));
    }
    let path = p.root.join(&keys.notes);
    let text =
        std::fs::read_to_string(&path).or_broken(|| format!("cannot read {}", path.display()))?;
    let notes = notes_of(&text, &version.to_string()).ok_or_else(|| {
        refused(format!(
            "{} has no text under a line `## {version}`: write what is new, then try again",
            keys.notes
        ))
    })?;
    let named = keys.version_files().chain(&keys.version_texts);
    for path in named.chain([&keys.notes]) {
        no_link(&p.root, path, "name the file itself")?;
        // git would neither show nor publish a change to it.
        if !git::tracks(&p.root, path)? {
            return Err(refused(format!(
                "git does not track {path}, so it would not be part of the release: commit it first"
            )));
        }
    }
    let version_files = keys
        .version_files()
        .map(|name| VersionFile::read(&p.root, name))
        .collect::<Res<Vec<_>>>()?;
    let old = version_file::agree(&version_files, &version)?;
    let version_texts = keys
        .version_texts
        .iter()
        .map(|name| VersionText::read(&p.root, name, old, &version))
        .collect::<Res<Vec<_>>>()?;
    let mut lock_files = Vec::new();
    for name in lock_files::of(&p.root, &version_files, &version)? {
        no_link(&p.root, &name, "put the file itself in its place")?;
        lock_files.push(Follower::read(&p.root, name)?);
    }
    let remote = Remote::of(p)?;
    if doctor::starts("gh", &["--version"]).is_none() {
        return Err(refused(
            "gh is missing or does not start: install the GitHub CLI and log in with `gh auth login`",
        ));
    }
    scan::scan(
        p,
        &p.config.patterns()?,
        last.map(|v| format!("v{v}")).as_deref(),
        &head,
    )?;
    Ok(Plan {
        version,
        version_files,
        version_texts,
        lock_files,
        notes,
        main: p.config.project.main.clone(),
        head,
        remote,
        build: keys.build,
        artifacts: keys.artifacts,
    })
}

/// Refuses a file behind a link: the release would change or publish it without git noticing.
fn no_link(root: &Path, path: &str, instead: &str) -> Res<()> {
    let link = link_in(root, path).or_broken(|| format!("cannot read {path}"))?;
    link.map_or(Ok(()), |link| {
        Err(refused(format!(
            "{path} leads through the link {}: {instead}",
            link.display()
        )))
    })
}

/// The first symbolic link on the way to `path` below `root`.
pub fn link_in(root: &Path, path: &str) -> std::io::Result<Option<PathBuf>> {
    let mut at = root.to_path_buf();
    for part in Path::new(path) {
        at.push(part);
        if std::fs::symlink_metadata(&at)?.is_symlink() {
            return Ok(Some(at));
        }
    }
    Ok(None)
}

/// Refuses when main has got another commit since the checks: nothing has looked at it.
pub fn still_there(p: &Project, plan: &Plan) -> Res<()> {
    let now = git::head(&p.root)?;
    if now == plan.head {
        return Ok(());
    }
    Err(refused(format!(
        "{} is at {} now, and what was checked is {}: start again",
        plan.main,
        &now[..12],
        &plan.head[..12]
    )))
}

/// The head of main itself is a merge commit that no gate has seen; a green run on a commit with the same files says
/// the same about it.
fn gate_is_green(p: &Project, head: &str) -> Res<()> {
    let parts = p.config.parts();
    if parts.is_empty() {
        return Err(refused(format!(
            "{FILE} has no gate step, so nothing says that this version works"
        )));
    }
    let tree = git::tree(&p.root, head)?;
    let runs = record::all(&p.results())?;
    let mut same: Vec<String> = Vec::new();
    for (_, record) in &runs {
        if !same.contains(&record.commit) && git::tree(&p.root, &record.commit)? == tree {
            same.push(record.commit.clone());
        }
    }
    let red: Vec<String> = parts
        .into_iter()
        .filter_map(|part| record::newest_green(&runs, part, |c| same.iter().any(|s| s == c)).err())
        .collect();
    if red.is_empty() {
        return Ok(());
    }
    Err(refused(format!(
        "{} is at {}: {}. Run `wave-factory gate all --wave <the last wave>` here first",
        p.config.project.main,
        &head[..12],
        red.join("; ")
    )))
}

/// The highest version among the tags `v...`; other tags do not count.
fn last_tag(p: &Project) -> Res<Option<Version>> {
    let tags = git::read(&p.root, &["tag", "--list", "v*"])?;
    let last = tags
        .lines()
        .filter_map(|t| t.strip_prefix('v')?.parse::<Version>().ok())
        .max();
    out::say(
        last.as_ref()
            .map_or("no version was tagged before".into(), |v| {
                format!("the last tag is v{v}")
            }),
    );
    Ok(last)
}

/// The text under `## <version>` (a date may follow on that line) up to the next heading of that level or above.
fn notes_of(text: &str, version: &str) -> Option<String> {
    let is_ours = |line: &str| {
        line.strip_prefix("## ")
            .is_some_and(|l| l.split_whitespace().next() == Some(version))
    };
    let body: Vec<&str> = text
        .lines()
        .skip_while(|l| !is_ours(l))
        .skip(1)
        .take_while(|l| !l.starts_with("## ") && !l.starts_with("# "))
        .collect();
    let body = body.join("\n").trim().to_string();
    (!body.is_empty()).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notes_are_the_section_of_exactly_this_version() {
        let text = "# Changes\n\n## 1.2.10\n\nTen.\n\n## 1.2.1 2026-02-03\n\nOne.\n\n### Fixed\n\nA bug.\n\n## 1.2.0\n";
        assert_eq!(
            notes_of(text, "1.2.1").as_deref(),
            Some("One.\n\n### Fixed\n\nA bug.")
        );
        assert_eq!(notes_of(text, "1.2.10").as_deref(), Some("Ten."));
        assert_eq!(notes_of(text, "1.2.0"), None, "an empty section");
        assert_eq!(notes_of(text, "1.2"), None);
    }
}
