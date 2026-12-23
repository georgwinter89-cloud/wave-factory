//! Writing a settings file: in one step, so that no reader ever sees half of it.

use crate::peer::me;
use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

/// The most bytes of a settings file. A larger one is none.
const MOST: u64 = 1 << 20;

/// The file's text; nothing without a file, or for one that is no text.
pub fn text(path: &Path) -> Option<String> {
    let m = fs::metadata(path).ok()?;
    (m.is_file() && m.len() <= MOST).then(|| fs::read_to_string(path).ok())?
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
        let own = Some(m.uid()) == me();
        m.mode() & if own { 0o200 } else { 0o022 } != 0
    };
    folder
        .and_then(|f| fs::metadata(f).ok())
        .is_some_and(writes)
}

/// Puts the text into the file, which keeps its mode; where a link stands, into the file behind it.
pub fn replace(path: &Path, text: &str) -> io::Result<()> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let path = path.canonicalize()?;
    let mode = fs::metadata(&path)?.permissions().mode() & 0o7777;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let beside = path.with_file_name(format!(".{name}.wellenblick-{}-{n}", std::process::id()));
    let mut new = OpenOptions::new();
    let mut file = new.write(true).create_new(true).mode(mode).open(&beside)?;
    let done = file
        .write_all(text.as_bytes())
        // The user's umask may have taken something of the mode away.
        .and_then(|()| file.set_permissions(Permissions::from_mode(mode)))
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&beside, &path));
    if done.is_err() {
        let _ = fs::remove_file(&beside);
    }
    done
}
