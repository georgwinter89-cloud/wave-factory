//! Reading a file that the page can change, and whether it can be written.

use std::fs::{self, OpenOptions};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use wave_factory::files;

/// The most bytes of such a file. A larger one is none.
pub const MOST: usize = 1 << 20;

/// The file's text, None where there is no file. One that is there and cannot be read is an error, a sentence for the
/// owner.
pub fn text(path: &Path) -> Result<Option<String>, String> {
    let m = match fs::metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        m => m.map_err(|e| format!("cannot read {}: {e}", path.display()))?,
    };
    if !m.is_file() || m.len() > MOST as u64 {
        return Err(format!("{} is no text of at most 1 MB", path.display()));
    }
    let text = fs::read_to_string(path);
    text.map(Some)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// Replaces a file, with its mode, but only when it still says `old`; false when it says something else or is gone.
pub fn replace(path: &Path, old: &str, new: &str) -> Result<bool, String> {
    let Some(mode) = files::mode(path) else {
        return Ok(false);
    };
    Ready::write(path, new, mode)?.put_over(old)
}

/// The new text of a file, on the disk beside it. Writing it can take seconds while others write, too, so the file is only
/// compared after that: whoever changes it until then loses nothing.
pub struct Ready {
    path: PathBuf,
    beside: PathBuf,
}

impl Ready {
    pub fn write(path: &Path, new: &str, mode: u32) -> Result<Ready, String> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let beside = format!(".{name}.wellenblick-{}-{count}", std::process::id());
        let beside = path.with_file_name(beside);
        files::replace_as(&beside, new, mode).map_err(|e| e.to_string())?;
        let path = path.into();
        Ok(Ready { path, beside })
    }

    /// Puts it in place when the file still says `old`; else it goes away and the answer is false.
    pub fn put_over(self, old: &str) -> Result<bool, String> {
        let done = text(&self.path).and_then(|now| {
            if now.as_deref() != Some(old) {
                return Ok(false);
            }
            let done = fs::rename(&self.beside, &self.path);
            done.map(|()| true)
                .map_err(|e| format!("cannot write {}: {e}", self.path.display()))
        });
        if done != Ok(true) {
            files::remove(&self.beside).map_err(|e| e.to_string())?;
        }
        done
    }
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
    let writes = |m: fs::Metadata| {
        let own = m.uid() == wave_factory::user();
        m.mode() & if own { 0o200 } else { 0o022 } != 0
    };
    folder
        .and_then(|f| fs::metadata(f).ok())
        .is_some_and(writes)
}
