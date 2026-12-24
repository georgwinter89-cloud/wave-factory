//! Whether an answer about the notes would still be the same. The page asks every few seconds, and making the answer starts
//! several git processes: looking at the files it comes from starts none.

use super::{Places, WAVES};
use crate::gitfiles::GitFiles;
use crate::settings::file::{self, Fingerprint, fingerprint, is_gone};
use crate::settings::mark;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use wave_factory::config::FILE;

/// The file behind a name, who may write it and its folder, and what it holds.
type Held = (PathBuf, [(u32, u32); 2], Result<Vec<u8>, Fingerprint>);

impl Places {
    /// Some letters that stay the same as long as the answer does. None when that cannot be told.
    pub fn stamp(&self) -> Option<String> {
        // Beside the notes themselves the answer tells what `wave-factory plan` finds in the other files of `factory/`. Which
        // ones it looks at is its own matter: all of them count.
        let mut files = vec![self.root.join(FILE)];
        files.extend(inside(&self.root.join("factory"))?);
        files.extend(inside(&self.root.join(WAVES))?);
        let mut held = Vec::new();
        for path in files {
            held.push(holds(&path).ok()?);
        }
        // A wave has begun when a gate ran for it.
        let mut gates = Vec::new();
        for wave in inside(&self.state.join("results"))? {
            let records = inside(&wave)?.into_iter();
            gates.extend(records.filter(|r| {
                let name = r.file_name().unwrap_or_default();
                name.as_encoded_bytes().starts_with(b"gate-")
            }));
        }
        let git = GitFiles::of(&self.checkout)?.stamp()?;
        Some(mark((held, gates, git)))
    }
}

/// What is directly in a folder, in order; nothing where there is no folder, None when it cannot be read.
fn inside(folder: &Path) -> Option<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Err(e) if is_gone(&e) => return Some(Vec::new()),
        entries => entries.ok()?,
    };
    let mut all = Vec::new();
    for entry in entries {
        all.push(entry.ok()?.path());
    }
    all.sort();
    Some(all)
}

fn holds(path: &Path) -> Result<Option<Held>, std::io::Error> {
    let real = match path.canonicalize() {
        Err(e) if is_gone(&e) => return Ok(None),
        real => real?,
    };
    let m = fs::metadata(&real)?;
    let folder = fs::metadata(real.parent().unwrap_or(&real))?;
    let content = if m.is_file() && m.len() <= file::MOST as u64 {
        Ok(fs::read(&real)?)
    } else {
        // Too long to be shown, or no file at all.
        Err(fingerprint(&m))
    };
    let writers = [&m, &folder].map(|m| (m.mode(), m.uid()));
    Ok(Some((real, writers, content)))
}
