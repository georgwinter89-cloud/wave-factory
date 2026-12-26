//! Free disk space. A disk that fills up in the middle of a run fails tests as if the code were wrong.

use crate::fail::{OrBroken, Res, refused};
use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub const GB: u64 = 1 << 30;

/// The magic number of a tmpfs, from linux/magic.h.
#[cfg(target_os = "linux")]
const TMPFS: i64 = 0x0102_1994;

/// The file system that holds a path, in bytes.
pub struct FileSystem {
    /// What an ordinary user can still write.
    pub free: u64,
    pub used: u64,
    /// It is memory, and no disk.
    pub is_memory: bool,
}

pub fn file_system(path: &Path) -> Res<FileSystem> {
    let doing = || format!("cannot read the space of {}", path.display());
    let name = CString::new(path.as_os_str().as_bytes()).or_broken(doing)?;
    // SAFETY: statfs is plain numbers, for which zero is valid; name and the struct outlive the call.
    let stat = unsafe {
        let mut stat: libc::statfs = std::mem::zeroed();
        if libc::statfs(name.as_ptr(), &mut stat) != 0 {
            return Err(io::Error::last_os_error()).or_broken(doing);
        }
        stat
    };
    #[cfg(target_os = "macos")]
    let (block, is_memory) = (
        u64::from(stat.f_bsize),
        unsafe { std::ffi::CStr::from_ptr(stat.f_fstypename.as_ptr()) } == c"tmpfs",
    );
    // The unit of the counts; a file system that names none counts in its usual blocks.
    #[cfg(target_os = "linux")]
    let block = if stat.f_frsize > 0 {
        stat.f_frsize
    } else {
        stat.f_bsize
    } as u64;
    #[cfg(target_os = "linux")]
    let is_memory = stat.f_type as i64 == TMPFS;
    let bytes = |blocks: u64| blocks.saturating_mul(block);
    Ok(FileSystem {
        free: bytes(stat.f_bavail),
        used: bytes(stat.f_blocks.saturating_sub(stat.f_bfree)),
        is_memory,
    })
}

/// Whole gigabytes an ordinary user can still write on the disk of `path`.
pub fn free_gb(path: &Path) -> Res<u64> {
    Ok(file_system(path)?.free / GB)
}

/// Refuses when the disk of one of `paths` has less than `min_gb` free, and names each of them.
pub fn need_free(min_gb: u64, paths: &[&Path]) -> Res<()> {
    let mut full = Vec::new();
    for path in paths {
        let free = free_gb(path)?;
        if free < min_gb {
            full.push(format!("{free} GB free on the disk of {}", path.display()));
        }
    }
    if full.is_empty() {
        return Ok(());
    }
    Err(refused(format!(
        "only {}, [gate] min_free_gb asks for {min_gb}: free some space first (the target folders of old worktrees are \
         the usual place)",
        full.join(" and ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    const NO_SPACE: &str = "/proc";
    #[cfg(target_os = "macos")]
    const NO_SPACE: &str = "/dev";

    #[test]
    fn only_a_folder_in_memory_is_memory() {
        assert!(!file_system(Path::new(NO_SPACE)).unwrap().is_memory);
        // Every Linux has this one in memory.
        #[cfg(target_os = "linux")]
        assert!(file_system(Path::new("/dev/shm")).unwrap().is_memory);
        assert!(file_system(Path::new("/nowhere")).is_err());
    }

    #[test]
    fn every_disk_counts() {
        // The gate asks for the worktree's and the state folder's. /proc, and on macOS /dev, is a disk of its own without any
        // space.
        let (here, full) = (Path::new("."), Path::new(NO_SPACE));
        assert!(need_free(0, &[here, full]).is_ok());
        let why = need_free(1, &[full]).unwrap_err().to_string();
        assert!(why.contains(NO_SPACE), "{why}");
        let least = free_gb(here).unwrap().min(1);
        assert!(need_free(least, &[here]).is_ok());
        assert!(least == 0 || need_free(least, &[here, full]).is_err());
    }
}
