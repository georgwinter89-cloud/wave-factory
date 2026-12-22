//! Free disk space. A disk that fills up in the middle of a run fails tests as if the code were wrong.

use crate::fail::{OrBroken, Res, refused};
use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

const GB: u64 = 1 << 30;

/// Whole gigabytes an ordinary user can still write on the disk of `path`.
pub fn free_gb(path: &Path) -> Res<u64> {
    let doing = || format!("cannot read the free space of {}", path.display());
    let name = CString::new(path.as_os_str().as_bytes()).or_broken(doing)?;
    // SAFETY: statvfs is plain numbers, for which zero is valid; name and the struct outlive the call.
    let stat = unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(name.as_ptr(), &mut stat) != 0 {
            return Err(io::Error::last_os_error()).or_broken(doing);
        }
        stat
    };
    Ok(stat.f_bavail.saturating_mul(stat.f_frsize) / GB)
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

    #[test]
    fn every_disk_counts() {
        // The gate asks for the worktree's and the state folder's. /proc is a disk of its own without any space.
        let (here, full) = (Path::new("."), Path::new("/proc"));
        assert!(need_free(0, &[here, full]).is_ok());
        let why = need_free(1, &[full]).unwrap_err().to_string();
        assert!(why.contains("/proc"), "{why}");
        let least = free_gb(here).unwrap().min(1);
        assert!(need_free(least, &[here]).is_ok());
        assert!(least == 0 || need_free(least, &[here, full]).is_err());
    }
}
