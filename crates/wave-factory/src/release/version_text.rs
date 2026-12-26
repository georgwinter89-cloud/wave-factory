//! A text that says how to install the project by the tag of its version, such as a README.

use super::version::Version;
use super::version_file;
use crate::fail::{OrBroken, Res, broken, refused};
use regex_lite::Regex;
use std::fs::File;
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};

const MOST_BYTES: u64 = 4 << 20;

/// `v` and a digit, and what can stand in a version: a longer one that begins alike is another version. A name like
/// `v<version>` or `nightly` is none. It ends before the full stop of a sentence.
const VERSION: &str = "v([0-9](?:[0-9A-Za-z.+_-]*[0-9A-Za-z+_-])?)";

/// One of them, as it was read.
pub struct VersionText {
    path: PathBuf,
    /// Relative to the project's root.
    name: String,
    text: String,
    /// The versions to replace, without their `v`.
    old: Vec<Range<usize>>,
    new: String,
}

impl VersionText {
    /// `old` is the version that is raised, None when all version files have the new one already.
    pub fn read(root: &Path, name: &str, old: Option<&str>, new: &Version) -> Res<VersionText> {
        let path = root.join(name);
        let text = bounded(&path, name)?;
        let new = new.to_string();
        let tags = tags(&text);
        if tags.is_empty() {
            return Err(refused(format!(
                "{name} is one of version_texts in [release] and has no tag of a version: a release knows `--tag v<version>` \
                 and `tag = \"v<version>\"`. Write it in one of these forms, or take the file out of the list"
            )));
        }
        for at in &tags {
            let tag = &text[at.clone()];
            if tag == new || Some(tag) == old {
                continue;
            }
            let line = text[..at.start].matches('\n').count() + 1;
            return Err(refused(match old {
                Some(old) => format!(
                    "{name}:{line} has the tag v{tag}, and the release raises v{old} to v{new}: write v{old} there, commit \
                     it and run the gate, then try again. Is it the tag of another project? Then take the file out of \
                     version_texts in [release]"
                ),
                None => format!(
                    "{name}:{line} has the tag v{tag}, and the version files have {new} already: write v{new} there, commit \
                     it and run the gate, then try again"
                ),
            }));
        }
        let old = tags.into_iter().filter(|at| text[at.clone()] != new);
        Ok(VersionText {
            path,
            name: name.into(),
            old: old.collect(),
            text,
            new,
        })
    }

    pub fn shown(&self) -> &str {
        &self.name
    }

    /// How many places the release raises.
    pub fn places(&self) -> usize {
        self.old.len()
    }

    /// Writes the new version in each place and leaves every other byte alone. Refuses when somebody has changed the
    /// file since it was read.
    pub fn set(&self) -> Res<()> {
        let mut text = String::with_capacity(self.text.len());
        let mut done = 0;
        for at in &self.old {
            text += &self.text[done..at.start];
            text += &self.new;
            done = at.end;
        }
        text += &self.text[done..];
        version_file::replace(&self.path, &self.name, &self.text, &text)
    }

    /// Whether this form of the file, git's perhaps, has the new version everywhere.
    pub fn is_raised_in(&self, text: &str) -> bool {
        tags(text).into_iter().all(|at| text[at] == self.new)
    }
}

fn bounded(path: &Path, name: &str) -> Res<String> {
    let doing = || format!("cannot read {name}");
    let mut bytes = Vec::new();
    let file = File::open(path).or_broken(doing)?;
    file.take(MOST_BYTES + 1)
        .read_to_end(&mut bytes)
        .or_broken(doing)?;
    if bytes.len() as u64 > MOST_BYTES {
        return Err(broken(format!(
            "{name} is larger than {} MB: a release raises the version in no such text",
            MOST_BYTES >> 20
        )));
    }
    String::from_utf8(bytes).or_broken(doing)
}

/// Where versions stand that are named as a tag, in the text's order and without their `v`: behind the option `--tag`, or
/// as the whole value of a key `tag`. `image_tag` and `my-tag` are other keys.
fn tags(text: &str) -> Vec<Range<usize>> {
    let start = "(?:^|[^0-9A-Za-z_-])";
    let option = format!("{start}--tag[ =]{VERSION}");
    let key = |quote: &str| format!("{start}tag[ \t]*=[ \t]*{quote}{VERSION}{quote}");
    let mut found = Vec::new();
    for form in [option, key("\""), key("'")] {
        let form = Regex::new(&form).expect("the forms are right");
        for tag in form.captures_iter(text) {
            let version = tag.get(1).expect("each form has one group");
            found.push(version.range());
        }
    }
    found.sort_by_key(|at| at.start);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_was_changed_since_it_was_read_is_not_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("README.md");
        std::fs::write(&path, "--tag v0.1.0, --tag v0.2.0").unwrap();
        let new = "0.2.0".parse().unwrap();
        let text = VersionText::read(dir.path(), "README.md", Some("0.1.0"), &new).unwrap();
        assert_eq!(text.places(), 1);
        std::fs::write(&path, "--tag v0.1.0, mine").unwrap();
        let why = text.set().unwrap_err().to_string();
        assert_eq!(why, "README.md was changed meanwhile");
        let now = std::fs::read_to_string(&path).unwrap();
        assert_eq!(now, "--tag v0.1.0, mine");
    }
}
