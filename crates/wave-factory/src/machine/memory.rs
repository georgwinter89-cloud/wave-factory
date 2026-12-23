//! How much memory the computer has, and how much of it is free.

pub const GB: u64 = 1 << 30;

/// All of it, in bytes.
pub fn total() -> Option<u64> {
    line("MemTotal")
}

/// What programs can still get without swapping, in bytes: the kernel's own estimate, which counts what it can drop.
pub fn available() -> Option<u64> {
    line("MemAvailable")
}

fn line(name: &str) -> Option<u64> {
    value(&std::fs::read_to_string("/proc/meminfo").ok()?, name)
}

/// The value of a line like `MemTotal:  48893068 kB`.
fn value(text: &str, name: &str) -> Option<u64> {
    let rest = text
        .lines()
        .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))?;
    let kb: u64 = rest.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kb.checked_mul(1024)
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
    fn meminfo_is_read_in_bytes() {
        let text = "MemTotal:       48893068 kB\nMemFree:  3 kB\nMemAvailable: 7 kB\n";
        assert_eq!(value(text, "MemTotal"), Some(48_893_068 * 1024));
        assert_eq!(value(text, "MemAvailable"), Some(7168));
        assert_eq!(value(text, "Mem"), None);
        assert!(available().unwrap() <= total().unwrap());
        assert_eq!(
            (shown(GB * 7 / 2), shown(5 << 20)),
            ("3.5 GB".into(), "5 MB".into())
        );
    }
}
