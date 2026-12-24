//! Small work with files that several commands share.

use crate::clock;
use crate::fail::{OrBroken, Res};
use std::fs::Permissions;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// Makes the folder and what is missing above it.
pub fn make_folder(path: &Path) -> Res<()> {
    std::fs::create_dir_all(path).or_broken(|| format!("cannot make {}", path.display()))
}

/// The same for a folder that only its owner gets into.
pub fn make_private_folder(path: &Path) -> Res<()> {
    make_folder(path)?;
    let doing = || format!("cannot close {} to other users", path.display());
    let mode = std::fs::metadata(path)
        .or_broken(doing)?
        .permissions()
        .mode();
    if mode & 0o077 != 0 {
        std::fs::set_permissions(path, Permissions::from_mode(0o700)).or_broken(doing)?;
    }
    Ok(())
}

/// Removes a file; that it is gone already is fine.
pub fn remove(path: &Path) -> Res<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).or_broken(|| format!("cannot remove {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Puts a file of the factory in place in one step: beside, then renamed, so that a reader never sees half of it.
pub fn replace(path: &Path, text: &str) -> Res<()> {
    replace_own(path, text, 0o666)
}

/// The same for a file that only its owner may read.
pub fn replace_private(path: &Path, text: &str) -> Res<()> {
    replace_own(path, text, 0o600)
}

/// `mode` is that of a new file, less what the user's umask takes away.
fn replace_own(path: &Path, text: &str, mode: u32) -> Res<()> {
    let beside = path.with_extension("new");
    // One that a stopped run left would keep its own mode.
    remove(&beside)?;
    write_new(&beside, text, mode, false)
        .and_then(|()| std::fs::rename(&beside, path))
        .or_broken(|| format!("cannot write {}", path.display()))
}

/// The same, with exactly this mode, in a folder where others keep files too: the name beside is one that nobody else has,
/// and nothing is removed that this call did not make.
pub fn replace_as(path: &Path, text: &str, mode: u32) -> Res<()> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let beside = path.with_file_name(format!(
        ".{name}.wave-factory-{}-{}-{}",
        std::process::id(),
        clock::now_ms(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let doing = || format!("cannot write {}", path.display());
    let done = write_new(&beside, text, mode, true).and_then(|()| std::fs::rename(&beside, path));
    match done {
        // What was there under that name is somebody else's.
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
            remove(&beside)?;
            Err(e).or_broken(doing)
        }
        done => done.or_broken(doing),
    }
}

/// `mode` holds from the first byte on; `exactly` also gives back what the user's umask has taken away, and waits for the
/// disk: such a file is the owner's, and must not be empty when the power fails right after the rename.
fn write_new(path: &Path, text: &str, mode: u32, exactly: bool) -> std::io::Result<()> {
    let mut new = std::fs::OpenOptions::new();
    let mut file = new.write(true).create_new(true).mode(mode).open(path)?;
    file.write_all(text.as_bytes())?;
    if exactly {
        file.set_permissions(Permissions::from_mode(mode))?;
        file.sync_all()?;
    }
    Ok(())
}

/// The mode of a file, None when there is none.
pub fn mode(path: &Path) -> Option<u32> {
    let meta = std::fs::metadata(path).ok()?;
    Some(meta.permissions().mode() & 0o7777)
}

/// A file's text, None when there is no such file.
pub fn text(path: &Path) -> Res<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).or_broken(|| format!("cannot read {}", path.display())),
    }
}

/// Whether the file was written less than `than` ago. One that is not there is old, and so is one from the future: the
/// clock was set back.
pub fn is_younger(path: &Path, than: Duration) -> bool {
    let written = path.metadata().and_then(|meta| meta.modified());
    written.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < than))
}

/// The path without links; of a folder that is gone, its parent's.
pub fn real(path: &Path) -> PathBuf {
    let parent = || Some(path.parent()?.canonicalize().ok()?.join(path.file_name()?));
    path.canonicalize()
        .ok()
        .or_else(parent)
        .unwrap_or_else(|| path.into())
}

/// The value of the line `<key>=<value>`.
pub fn value_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
}
