//! What the agents at work have changed in their worktrees and not committed yet.

use super::commits::{ONE, PLAIN, first_file, touched};
use super::{Patch, Touched};
use crate::git::{read_most, read_parts};
use crate::gitlog::rails;
use crate::long::{self, LONG};
use crate::plan::Plan;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, Metadata};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// The most new files of one worktree, and the most bytes that git may say about it.
const NEW: usize = 500;
const SAID: usize = 4 << 20;

/// A lane's worktree with every file that differs from its last commit, and when that file changed (ms).
#[derive(Clone, Debug)]
pub struct Folder {
    pub lane: String,
    pub path: PathBuf,
    pub files: Vec<(Touched, Option<i64>)>,
    /// The files git does not know yet.
    new: Vec<OsString>,
    pub cut: bool,
}

impl Folder {
    /// One of the invented wave, which lies nowhere.
    pub fn invented(lane: &str, files: Vec<(Touched, Option<i64>)>) -> Folder {
        Folder {
            lane: lane.into(),
            path: PathBuf::new(),
            files,
            new: Vec::new(),
            cut: false,
        }
    }
}

/// The worktrees of these lanes. One without its folder, or in which git cannot read, is left out.
pub fn folders(repo: &Path, plan: &Plan, lanes: &[&str]) -> Vec<Folder> {
    if lanes.is_empty() {
        return Vec::new();
    }
    let trees = wave_factory::git::worktrees(repo).unwrap_or_default();
    rails(repo, plan)
        .unwrap_or_default()
        .into_iter()
        .filter(|(rail, _)| lanes.contains(&rail.as_str()))
        .filter_map(|(rail, branch)| {
            let tree = trees.iter().find(|t| t.branch.as_ref() == Some(&branch))?;
            folder(rail, tree.path.clone()).ok()
        })
        .collect()
}

fn folder(lane: String, path: PathBuf) -> Result<Folder, String> {
    let diff = ["diff", "HEAD", "--numstat", "-z", "--ignore-submodules"];
    let args: Vec<&OsStr> = diff.iter().chain(&PLAIN).map(OsStr::new).collect();
    let (known, mut cut) = read_parts(&path, &args, SAID)?;
    let args = ["ls-files", "--others", "--exclude-standard", "-z"].map(OsStr::new);
    let (new, more) = read_parts(&path, &args, SAID)?;
    let new: Vec<OsString> = new
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| OsStr::from_bytes(p).to_os_string())
        .collect();
    cut |= more || new.len() > NEW;
    let mut files: Vec<Touched> = known.split(|b| *b == 0).filter_map(touched).collect();
    files.extend(new.iter().take(NEW).map(|p| Touched {
        added: text_of(&path.join(p)).map(|(text, _)| text.lines().count() as u64),
        removed: Some(0),
        path: p.clone(),
    }));
    let time = |f: &Touched| {
        fs::symlink_metadata(path.join(&f.path))
            .ok()
            .and_then(|m| changed(&m))
    };
    Ok(Folder {
        files: files
            .into_iter()
            .map(|f| {
                let t = time(&f);
                (f, t)
            })
            .collect(),
        lane,
        path,
        new,
        cut,
    })
}

fn changed(m: &Metadata) -> Option<i64> {
    let since = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_millis()).ok()
}

/// One file's change against the last commit.
pub fn patch_in(f: &Folder, path: &OsStr) -> Option<Patch> {
    if f.new.iter().any(|p| p == path) {
        let (text, cut) = text_of(&f.path.join(path))?;
        return Some((as_new(&path.to_string_lossy(), &text), cut));
    }
    let how = ["--literal-pathspecs", "diff", "HEAD", "--ignore-submodules"];
    let mut args: Vec<&OsStr> = how.iter().chain(&PLAIN).map(OsStr::new).collect();
    args.extend([OsStr::new("--"), path]);
    first_file(read_most(&f.path, &args, ONE).ok()?)
}

/// The beginning of a text file, and whether there is more. A link is not followed, because it can lead out of the
/// project, and what is no file or no text has none.
fn text_of(file: &Path) -> Option<Patch> {
    let named = fs::symlink_metadata(file).ok().filter(Metadata::is_file)?;
    let opened = File::open(file).ok()?;
    let it = opened.metadata().ok()?;
    if (it.dev(), it.ino()) != (named.dev(), named.ino()) {
        return None;
    }
    let mut bytes = Vec::new();
    opened.take(ONE as u64).read_to_end(&mut bytes).ok()?;
    if bytes.contains(&0) {
        return None;
    }
    let text = String::from_utf8_lossy(&bytes);
    let (head, cut) = long::cut(&text, LONG);
    Some((head.to_string(), cut))
}

/// A new file the way git writes one down.
fn as_new(name: &str, text: &str) -> String {
    let n = text.lines().count();
    let mut out = format!("diff --git a/{name} b/{name}\nnew file\n--- /dev/null\n+++ b/{name}\n");
    if n > 0 {
        out += &format!("@@ -0,0 +1,{n} @@\n");
        out.extend(text.lines().flat_map(|l| ["+", l, "\n"]));
        if !text.ends_with('\n') {
            out += "\\ No newline at end of file\n";
        }
    }
    out
}
