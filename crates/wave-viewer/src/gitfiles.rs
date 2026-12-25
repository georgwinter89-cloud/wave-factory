//! What git keeps in files of its own, read without starting it: the commit that is checked out, and whether any
//! branch has moved.
//! Only the usual way of keeping branches is known here. For any other one there is no answer, and the caller asks git.

use crate::settings::file::{fingerprint, is_gone};
use crate::settings::mark;
use std::fs;
use std::path::{Path, PathBuf};
use wave_factory::files::text;

/// More branches and tags in files of their own than this are not compared.
const MOST: usize = 5000;

pub struct GitFiles {
    /// The folder of this worktree: it has a HEAD of its own.
    own: PathBuf,
    /// The one that all worktrees share.
    common: PathBuf,
}

impl GitFiles {
    /// Those of a checkout: `.git` is a folder in it, or a file that names one, as in every further worktree.
    pub fn of(checkout: &Path) -> Option<GitFiles> {
        let dot = checkout.join(".git");
        let own = if dot.is_dir() {
            dot
        } else {
            let named = text(&dot).ok()??;
            checkout.join(named.strip_prefix("gitdir: ")?.trim_end())
        };
        let common = match text(&own.join("commondir")).ok()? {
            Some(named) => own.join(named.trim_end()),
            None => own.clone(),
        };
        // `reftable` is the other way, and there `refs` is there for show.
        let is_known = common.join("refs").is_dir() && !common.join("reftable").exists();
        is_known.then_some(GitFiles { own, common })
    }

    /// The commit that is checked out.
    pub fn head(&self) -> Option<String> {
        let mut said = text(&self.own.join("HEAD")).ok()??;
        // One name can stand for another; more than a few in a row are a circle.
        for _ in 0..5 {
            let Some(name) = said.strip_prefix("ref: ") else {
                let hash = said.trim();
                let is_hash = hash.len() >= 40 && hash.chars().all(|c| c.is_ascii_hexdigit());
                return is_hash.then(|| hash.to_string());
            };
            said = self.named(name.trim())?;
        }
        None
    }

    /// What a full name such as `refs/heads/main` stands for.
    fn named(&self, name: &str) -> Option<String> {
        if let Some(own) = text(&self.common.join(name)).ok()? {
            return Some(own);
        }
        let packed = text(&self.common.join("packed-refs")).ok()??;
        let mut lines = packed.lines().filter_map(|l| l.split_once(' '));
        lines.find(|(_, n)| *n == name).map(|(hash, _)| hash.into())
    }

    /// Some letters that stay the same as long as HEAD, every branch and every tag do.
    pub fn stamp(&self) -> Option<String> {
        let head = text(&self.own.join("HEAD")).ok()??;
        let mut refs = Vec::new();
        below(&self.common.join("refs"), &mut refs)?;
        refs.sort();
        // It can be long, and git only ever puts a new file in its place.
        let packed = match fs::metadata(self.common.join("packed-refs")) {
            Ok(m) => Some(fingerprint(&m)),
            Err(e) if is_gone(&e) => None,
            Err(_) => return None,
        };
        Some(mark((head, refs, packed)))
    }
}

/// Every file below a folder with what it holds; None when one cannot be read, or when there are too many.
fn below(folder: &Path, out: &mut Vec<(PathBuf, String)>) -> Option<()> {
    for entry in fs::read_dir(folder).ok()? {
        let entry = entry.ok()?;
        let path = entry.path();
        // A link to a folder is not followed: it can lead in a circle.
        if entry.file_type().ok()?.is_dir() {
            below(&path, out)?;
        } else if path.extension().is_none_or(|e| e != "lock")
            // One that went between the two looks was moved into the packed ones.
            && let Some(text) = text(&path).ok()?
        {
            out.push((path, text));
        }
        if out.len() > MOST {
            return None;
        }
    }
    Some(())
}
