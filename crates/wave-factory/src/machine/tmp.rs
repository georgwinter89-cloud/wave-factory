//! What lies in /tmp. On many systems that is memory, and what a killed session left there is not given back.

use super::memory::{GB, shown};
use crate::fail::{OrBroken, Res};
use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub const TMP: &str = "/tmp";
/// More than that is worth a word.
const MUCH: u64 = 2 * GB;
/// The most files that are looked at: `doctor` shall answer at once.
const MOST_FILES: usize = 200_000;
/// How many folders are named.
const NAMED: usize = 3;
/// The magic number of a tmpfs, from linux/magic.h.
const TMPFS: i64 = 0x0102_1994;

/// Why the folder needs a look, None when it is fine or no memory.
pub fn too_full(folder: &Path) -> Res<Option<String>> {
    let Some(used) = memory_in(folder)?.filter(|used| *used > MUCH) else {
        return Ok(None);
    };
    let named: Vec<String> = biggest(folder)
        .iter()
        .map(|(path, bytes)| format!("{} ({})", path.display(), shown(*bytes)))
        .collect();
    Ok(Some(format!(
        "{} is memory here, and {} lie in it. The most lies in {}. What no program needs any more can go; nothing is \
         deleted for you",
        folder.display(),
        shown(used),
        named.join(", ")
    )))
}

/// The bytes that the file system of `folder` holds in memory, None when it lies on a disk.
fn memory_in(folder: &Path) -> Res<Option<u64>> {
    let doing = || format!("cannot look at {}", folder.display());
    let name = CString::new(folder.as_os_str().as_bytes()).or_broken(doing)?;
    // SAFETY: statfs is plain numbers, for which zero is valid; name and the struct outlive the call.
    let stat = unsafe {
        let mut stat: libc::statfs = std::mem::zeroed();
        if libc::statfs(name.as_ptr(), &mut stat) != 0 {
            return Err(io::Error::last_os_error()).or_broken(doing);
        }
        stat
    };
    let used = (stat.f_blocks - stat.f_bfree) * stat.f_bsize as u64;
    Ok((stat.f_type as i64 == TMPFS).then_some(used))
}

/// The biggest entries. While one folder holds nearly everything, it is opened: its name alone would say little.
fn biggest(folder: &Path) -> Vec<(PathBuf, u64)> {
    let mut left = MOST_FILES;
    let mut folder = folder.to_path_buf();
    loop {
        let mut all: Vec<(PathBuf, u64)> = entries(&folder)
            .map(|path| {
                let size = size(&path, &mut left);
                (path, size)
            })
            .collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let sum: u64 = all.iter().map(|(_, bytes)| bytes).sum();
        match all.first() {
            Some((path, bytes))
                if left > 0 && is_folder(path) && *bytes > sum / 10 * 8 && has_folders(path) =>
            {
                folder = path.clone();
            }
            _ => {
                all.truncate(NAMED);
                return all;
            }
        }
    }
}

fn has_folders(folder: &Path) -> bool {
    entries(folder).any(|path| is_folder(&path))
}

fn is_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|meta| meta.is_dir())
}

/// What cannot be read belongs to somebody else and is left out.
fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let list = std::fs::read_dir(folder).into_iter().flatten();
    list.flatten().map(|entry| entry.path())
}

/// The bytes below a path, until `left` files are counted.
fn size(path: &Path, left: &mut usize) -> u64 {
    let mut sum = 0;
    let mut open = vec![path.to_path_buf()];
    while let Some(path) = open.pop()
        && *left > 0
    {
        *left -= 1;
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        // The kernel counts in blocks of 512 bytes, whatever the file system does.
        sum += meta.blocks() * 512;
        if meta.is_dir() {
            open.extend(entries(&path));
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_that_holds_the_most_is_named_and_not_the_one_around_it() {
        let dir = std::env::temp_dir().join(format!("wave-factory-tmp-{}", std::process::id()));
        for (file, kb) in [
            ("s/1/a/big", 900),
            ("s/1/b/small", 100),
            ("s/2/little", 8),
            ("x", 4),
        ] {
            let file = dir.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, vec![1; kb * 1024]).unwrap();
        }
        let named = biggest(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        let names: Vec<_> = named
            .iter()
            .map(|(p, _)| p.strip_prefix(&dir).unwrap())
            .collect();
        assert_eq!(names[0], Path::new("s/1/a"));
        assert!(named[0].1 >= 900 * 1024 && named.len() <= 3);
    }

    #[test]
    fn only_a_folder_in_memory_counts() {
        assert_eq!(memory_in(Path::new("/proc")).unwrap(), None);
        // Every Linux has this one in memory.
        assert!(memory_in(Path::new("/dev/shm")).unwrap().is_some());
        assert!(memory_in(Path::new("/nowhere")).is_err());
    }
}
