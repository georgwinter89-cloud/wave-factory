//! The files of a project as a commit has them.

use super::cut;
use crate::changes;
use crate::documents::MOST;
use crate::git::{read, read_parts};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::Path;

/// The most bytes of the list of all files.
const LIST: usize = 16 << 20;
/// The most files that are read for one answer.
const READS: usize = 600;

type Read<'a> = Box<dyn Fn(&str) -> Option<Vec<u8>> + 'a>;

pub struct State<'a> {
    files: BTreeSet<String>,
    read: Read<'a>,
    left: Cell<usize>,
    /// The short hash of the commit.
    pub commit: Option<String>,
    /// Whether it is the commit that was asked for.
    pub exact: bool,
}

impl<'a> State<'a> {
    pub fn new(
        files: impl IntoIterator<Item = String>,
        read: impl Fn(&str) -> Option<Vec<u8>> + 'a,
        commit: Option<String>,
        exact: bool,
    ) -> State<'a> {
        State {
            files: files.into_iter().collect(),
            read: Box::new(read),
            left: Cell::new(READS),
            commit,
            exact,
        }
    }

    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(String::as_str)
    }

    pub fn has(&self, path: &str) -> bool {
        self.files.contains(path)
    }

    /// The beginning of a file, and whether there is more. Only a file of the list is ever read.
    pub fn text(&self, path: &str) -> Option<(String, bool)> {
        if !self.has(path) {
            return None;
        }
        self.left.set(self.left.get().checked_sub(1)?);
        Some(cut(&(self.read)(path)?))
    }
}

/// The state of the commit that a record names, or that of the main branch when it is gone.
pub fn of_git<'a>(checkout: &'a Path, main: &str, commit: &str) -> Option<State<'a>> {
    let known = |name: &str| wave_factory::git::commit(checkout, name).ok().flatten();
    let is_hash = commit.len() >= 7 && commit.bytes().all(|b| b.is_ascii_hexdigit());
    // A branch can have a name that looks like a hash.
    let its = is_hash.then(|| known(commit)).flatten();
    let its = its.filter(|full| full.starts_with(commit));
    let exact = its.is_some();
    let full = its.or_else(|| known(main))?;
    let args = ["ls-tree", "-r", "-z", "--name-only", "--full-tree", &full].map(OsStr::new);
    let (list, _) = read_parts(checkout, &args, LIST).ok()?;
    let names = list.split(|b| *b == 0).filter(|name| !name.is_empty());
    let names = names.filter_map(|name| String::from_utf8(name.to_vec()).ok());
    let short = read(checkout, &["rev-parse", "--short", &full]).ok();
    let text = move |path: &str| {
        let blob = changes::blob(checkout, &full, OsStr::new(path), MOST + 1)?;
        Some(blob.bytes)
    };
    Some(State::new(
        names,
        text,
        short.map(|s| s.trim().to_string()),
        exact,
    ))
}
