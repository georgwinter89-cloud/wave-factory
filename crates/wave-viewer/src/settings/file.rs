//! Reading a file that the page can change, and whether it can be written.

use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use wave_factory::files::{self, Beside};

/// The most bytes of such a file. A larger one is none.
pub const MOST: usize = 1 << 20;

/// The file's text, None where there is no file. One that is there and cannot be read is an error, a sentence for the
/// owner.
pub fn text(path: &Path) -> Result<Option<String>, String> {
    let m = match fs::metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        m => m.map_err(|e| format!("cannot read {}: {e}", path.display()))?,
    };
    if !m.is_file() || m.len() > MOST as u64 {
        return Err(format!("{} is no text of at most 1 MB", path.display()));
    }
    let text = fs::read_to_string(path);
    text.map(Some)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// Whether the error says that there is nothing at that path. A file in the place of one of its folders says it too.
pub fn is_gone(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// Length, time to the nanosecond, and which file it is.
pub type Fingerprint = (u64, i64, i64, u64, u64);

/// Another one as soon as a file was written or replaced.
pub fn fingerprint(m: &Metadata) -> Fingerprint {
    (m.len(), m.mtime(), m.mtime_nsec(), m.ino(), m.dev())
}

/// Replaces a file, with its mode, but only when it still says `old`; false when it says something else or is gone.
pub fn replace(path: &Path, old: &str, new: &str) -> Result<bool, String> {
    let Some(mode) = files::mode(path) else {
        return Ok(false);
    };
    let new = Beside::write(path, new, mode).map_err(|e| e.to_string())?;
    put_over(new, path, old)
}

/// Puts the new text in place when the file still says `old`; else it goes away and the answer is false.
pub fn put_over(new: Beside, path: &Path, old: &str) -> Result<bool, String> {
    let now = text(path);
    if matches!(&now, Ok(Some(now)) if now == old) {
        return new.put().map(|()| true).map_err(|e| e.to_string());
    }
    new.discard().map_err(|e| e.to_string())?;
    now.map(|_| false)
}

/// Whether the file could be replaced, or made where there is none: asked without writing anything.
pub fn can_write(path: &Path) -> bool {
    let real = path.canonicalize();
    let path = real.as_deref().unwrap_or(path);
    if path.exists() && OpenOptions::new().write(true).open(path).is_err() {
        return false;
    }
    // The folders that are missing are made; the first one that is there decides.
    let folder = path.ancestors().skip(1).find(|p| p.is_dir());
    let writes = |m: Metadata| {
        let own = m.uid() == wave_factory::user();
        m.mode() & if own { 0o200 } else { 0o022 } != 0
    };
    folder
        .and_then(|f| fs::metadata(f).ok())
        .is_some_and(writes)
}
