//! How much memory the computer has, and how much of it is free.

use crate::space::GB;

/// All of it, in bytes.
#[cfg(target_os = "linux")]
pub fn total() -> Option<u64> {
    line("MemTotal")
}

/// What programs can still get without swapping, in bytes: the kernel's own estimate, which counts what it can drop.
#[cfg(target_os = "linux")]
pub fn available() -> Option<u64> {
    line("MemAvailable")
}

#[cfg(target_os = "linux")]
fn line(name: &str) -> Option<u64> {
    value(&std::fs::read_to_string("/proc/meminfo").ok()?, name)
}

/// The value of a line like `MemTotal:  48893068 kB`.
#[cfg(target_os = "linux")]
fn value(text: &str, name: &str) -> Option<u64> {
    let rest = text
        .lines()
        .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))?;
    let kb: u64 = rest.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kb.checked_mul(1024)
}

#[cfg(target_os = "macos")]
pub fn total() -> Option<u64> {
    let mut bytes = 0u64;
    let mut size = size_of::<u64>();
    let to = (&raw mut bytes).cast();
    let done = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            to,
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (done == 0).then_some(bytes)
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn mach_port_deallocate(
        task: libc::mach_port_t,
        name: libc::mach_port_t,
    ) -> libc::kern_return_t;
}

#[cfg(target_os = "macos")]
#[allow(deprecated)]
pub fn available() -> Option<u64> {
    let (pages, size) = unsafe {
        let mut found: libc::vm_statistics64 = std::mem::zeroed();
        let mut count = libc::HOST_VM_INFO64_COUNT;
        let host = libc::mach_host_self();
        let to = (&raw mut found).cast();
        let done = libc::host_statistics64(host, libc::HOST_VM_INFO64, to, &mut count);
        mach_port_deallocate(libc::mach_task_self(), host);
        if done != libc::KERN_SUCCESS {
            return None;
        }
        let pages = [
            found.free_count,
            found.inactive_count,
            found.purgeable_count,
        ];
        (pages, libc::sysconf(libc::_SC_PAGESIZE))
    };
    let pages: u64 = pages.into_iter().map(u64::from).sum();
    pages.checked_mul(u64::try_from(size).ok()?)
}

/// Bytes for people: `3.4 GB`, `120 MB`.
pub fn shown(bytes: u64) -> String {
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else {
        format!("{} MB", bytes >> 20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "linux")]
    fn meminfo_is_read_in_bytes() {
        let text = "MemTotal:       48893068 kB\nMemFree:  3 kB\nMemAvailable: 7 kB\n";
        assert_eq!(value(text, "MemTotal"), Some(48_893_068 * 1024));
        assert_eq!(value(text, "MemAvailable"), Some(7168));
        assert_eq!(value(text, "Mem"), None);
    }

    #[test]
    fn what_is_free_is_a_part_of_all() {
        let (free, all) = (available().unwrap(), total().unwrap());
        assert!(0 < free && free <= all);
        assert_eq!(
            (shown(GB * 7 / 2), shown(5 << 20)),
            ("3.5 GB".into(), "5 MB".into())
        );
    }
}
