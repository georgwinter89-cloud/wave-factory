//! Small work with files that several commands share.

use crate::clock;
use crate::fail::{OrBroken, Res};
use std::fs::{File, Permissions};
use std::io::{Read, Write};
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

/// The same, with exactly this mode, in a folder where others keep files too.
pub fn replace_as(path: &Path, text: &str, mode: u32) -> Res<()> {
    Beside::write(path, text, mode)?.put()
}

/// The new text of a file, on the disk beside it. Writing it can take seconds while others write, too: whoever must not lose
/// what somebody else saves meanwhile puts it in place with `put_over`. The name is one that nobody else
/// has, and nothing is removed that this did not make.
pub struct Beside {
    path: PathBuf,
    beside: PathBuf,
}

impl Beside {
    pub fn write(path: &Path, text: &str, mode: u32) -> Res<Beside> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let new = Beside {
            path: path.into(),
            beside: path.with_file_name(format!(
                ".{name}.wave-factory-{}-{}-{}",
                std::process::id(),
                clock::now_ms(),
                COUNT.fetch_add(1, Ordering::Relaxed)
            )),
        };
        match write_new(&new.beside, text, mode, true) {
            Ok(()) => Ok(new),
            // What was there under that name is somebody else's.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => new.failed(e),
            Err(e) => {
                remove(&new.beside)?;
                new.failed(e)
            }
        }
    }

    /// Puts it in place of the file.
    pub fn put(self) -> Res<()> {
        match std::fs::rename(&self.beside, &self.path) {
            Ok(()) => Ok(()),
            Err(e) => {
                remove(&self.beside)?;
                self.failed(e)
            }
        }
    }

    /// The same, but only when the file still says `old`; else the new text goes away and the answer is false. `now` is
    /// what the file says, read after the new text was written.
    pub fn put_over(self, now: Res<Option<String>>, old: Option<&str>) -> Res<bool> {
        if matches!(&now, Ok(now) if now.as_deref() == old) {
            return self.put().map(|()| true);
        }
        remove(&self.beside)?;
        now.map(|_| false)
    }

    fn failed<T>(&self, e: std::io::Error) -> Res<T> {
        Err(e).or_broken(|| format!("cannot write {}", self.path.display()))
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

/// The same of a file that may be of any size: None when it has more than `most` bytes. Messages call it `shown`.
pub fn bounded_text(path: &Path, shown: &str, most: u64) -> Res<Option<String>> {
    let doing = || format!("cannot read {shown}");
    let mut bytes = Vec::new();
    let file = File::open(path).or_broken(doing)?;
    file.take(most.saturating_add(1))
        .read_to_end(&mut bytes)
        .or_broken(doing)?;
    if bytes.len() as u64 > most {
        return Ok(None);
    }
    String::from_utf8(bytes).map(Some).or_broken(doing)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_read_up_to_its_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        let read = |most| bounded_text(&path, "a.txt", most);
        std::fs::write(&path, "four").unwrap();
        assert_eq!(read(4).unwrap().as_deref(), Some("four"));
        assert_eq!(read(3).unwrap(), None);
        std::fs::write(&path, b"\xff").unwrap();
        assert!(
            read(4)
                .unwrap_err()
                .to_string()
                .starts_with("cannot read a.txt: ")
        );
        std::fs::remove_file(&path).unwrap();
        assert!(
            read(4)
                .unwrap_err()
                .to_string()
                .starts_with("cannot read a.txt: ")
        );
    }

    /// The text beside it is the owner's, too, and a commit of the folder would take it along.
    #[test]
    fn a_text_that_cannot_be_put_in_place_leaves_nothing_beside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("SPEC.md");
        let new = Beside::write(&path, "new", 0o644).unwrap();
        // No file can take the place of a folder.
        make_folder(&path.join("inside")).unwrap();
        assert!(new.put().is_err());
        let left = std::fs::read_dir(dir.path()).unwrap();
        let left: Vec<_> = left.map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(left, ["SPEC.md"]);
        assert!(path.join("inside").is_dir());
    }

    /// Writing the new text takes a while, and Claude Code may save a permission in that time.
    #[test]
    fn what_is_saved_while_the_new_text_is_written_stays() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.local.json");
        let put = |old| {
            let new = Beside::write(&file, "ours", 0o600).unwrap();
            new.put_over(text(&file), old).unwrap()
        };
        std::fs::write(&file, "theirs").unwrap();
        assert!(!put(Some("before")));
        assert!(!put(None));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "theirs");
        let left = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(left, 1, "no helper file stays");
        assert!(put(Some("theirs")));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "ours");
    }
}
