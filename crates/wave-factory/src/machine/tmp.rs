//! What lies in /tmp. On many systems that is memory, and what a killed session left there is not given back.

use super::memory::shown;
use crate::fail::Res;
use crate::space::{self, GB};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub const TMP: &str = "/tmp";
/// More than that is worth a word.
const MUCH: u64 = 2 * GB;
/// The most files that are looked at: `doctor` shall answer at once.
const MOST_FILES: usize = 200_000;
/// How many folders are named.
const NAMED: usize = 3;

/// Percent of a folder that count as nearly all of it.
const NEARLY_ALL: u64 = 80;

/// Why the folder needs a look, None when it is fine or no memory.
pub fn too_full(folder: &Path) -> Res<Option<String>> {
    let system = space::file_system(folder)?;
    Ok(warning(folder, system.is_memory.then_some(system.used)))
}

/// `used` are the bytes it holds in memory, None when it lies on a disk.
fn warning(folder: &Path, used: Option<u64>) -> Option<String> {
    let used = used.filter(|used| *used > MUCH)?;
    let named: Vec<String> = biggest(folder)
        .iter()
        .map(|(path, bytes)| format!("{} ({})", path.display(), shown(*bytes)))
        .collect();
    Some(format!(
        "{} is memory here, and {} lie in it. The most lies in {}. What no program needs any more can go; nothing is \
         deleted for you",
        folder.display(),
        shown(used),
        named.join(", ")
    ))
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
                if left > 0
                    && is_folder(path)
                    && *bytes > sum / 100 * NEARLY_ALL
                    && has_folders(path) =>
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
        let said = |used| warning(&dir, used);
        let (much, fine, disk) = (said(Some(MUCH + 1)), said(Some(MUCH)), said(None));
        std::fs::remove_dir_all(&dir).unwrap();
        let names: Vec<_> = named
            .iter()
            .map(|(p, _)| p.strip_prefix(&dir).unwrap())
            .collect();
        assert_eq!(names[0], Path::new("s/1/a"));
        assert!(named[0].1 >= 900 * 1024 && named.len() <= 3);
        // Only above 2 GB, and only in memory.
        let much = much.unwrap();
        let big = format!("{}/s/1/a (", dir.display());
        assert!(
            much.contains("2.0 GB lie in it") && much.contains(&big),
            "{much}"
        );
        assert_eq!((fine, disk), (None, None));
    }

    #[test]
    fn a_folder_that_cannot_be_looked_at_is_an_error() {
        assert!(too_full(Path::new("/nowhere")).is_err());
        assert_eq!(
            too_full(Path::new(if cfg!(target_os = "linux") {
                "/proc"
            } else {
                "/dev"
            }))
            .unwrap(),
            None
        );
    }
}
