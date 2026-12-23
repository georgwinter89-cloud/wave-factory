//! Small work with files that several commands share.

use crate::fail::{OrBroken, Res};
use std::fs::Permissions;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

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

/// Puts a file in place in one step: beside, then renamed, so that a reader never sees half of it.
pub fn replace(path: &Path, text: &str) -> Res<()> {
    replace_with(path, text, 0o666, false)
}

/// The same for a file that only its owner may read.
pub fn replace_private(path: &Path, text: &str) -> Res<()> {
    replace_with(path, text, 0o600, false)
}

/// The same with exactly this mode.
pub fn replace_as(path: &Path, text: &str, mode: u32) -> Res<()> {
    replace_with(path, text, mode, true)
}

/// `mode` holds from the first byte on, less what the user's umask takes away; `exactly` gives that back at the end.
fn replace_with(path: &Path, text: &str, mode: u32, exactly: bool) -> Res<()> {
    let beside = path.with_extension("new");
    let doing = || format!("cannot write {}", path.display());
    // One that a stopped run left would keep its own mode.
    match std::fs::remove_file(&beside) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e).or_broken(doing),
        _ => {}
    }
    let mut new = std::fs::OpenOptions::new();
    let new = new.write(true).create_new(true).mode(mode).open(&beside);
    new.and_then(|mut file| {
        file.write_all(text.as_bytes())?;
        if exactly {
            file.set_permissions(Permissions::from_mode(mode))?;
        }
        Ok(())
    })
    .or_broken(doing)?;
    std::fs::rename(&beside, path).or_broken(doing)
}

/// A file's text, None when there is no such file.
pub fn text(path: &Path) -> Res<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).or_broken(|| format!("cannot read {}", path.display())),
    }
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
