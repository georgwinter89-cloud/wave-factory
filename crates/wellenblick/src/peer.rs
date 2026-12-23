//! Which user a connection on this computer comes from, as the kernel's list of connections has it.

use std::fs;
use std::net::{IpAddr, SocketAddr};
use std::os::unix::fs::MetadataExt;

/// Whether the program at the other end belongs to the user of this one. What cannot be told counts as no.
pub fn is_same_user(peer: SocketAddr) -> bool {
    let lists = ["/proc/net/tcp", "/proc/net/tcp6"];
    let mut found = lists
        .iter()
        .filter_map(|list| owner(&fs::read_to_string(list).ok()?, peer));
    found.next().is_some_and(|user| Some(user) == me())
}

/// The user this program runs as.
pub fn me() -> Option<u32> {
    Some(fs::metadata("/proc/self").ok()?.uid())
}

/// The user of the connection whose own end is `at`.
pub fn owner(list: &str, at: SocketAddr) -> Option<u32> {
    let names = names(at);
    let line = |l: &str| {
        let mut fields = l.split_whitespace();
        let own = fields.nth(1)?;
        // Behind it: the other end, the state, the queues, a timer, the repeats, and then the user.
        names
            .iter()
            .any(|n| n == own)
            .then(|| fields.nth(5)?.parse().ok())?
    };
    list.lines().skip(1).find_map(line)
}

/// An address the way the kernel writes it, in numbers of this computer's byte order. A program can use an IPv4 address
/// through an IPv6 socket.
fn names(at: SocketAddr) -> Vec<String> {
    let port = at.port();
    let hex = |bytes: &[u8]| -> String {
        let words = bytes.as_chunks::<4>().0.iter();
        words
            .map(|b| format!("{:08X}", u32::from_ne_bytes(*b)))
            .collect()
    };
    match at.ip() {
        IpAddr::V4(ip) => vec![
            format!("{}:{port:04X}", hex(&ip.octets())),
            format!("{}:{port:04X}", hex(&ip.to_ipv6_mapped().octets())),
        ],
        IpAddr::V6(ip) => vec![format!("{}:{port:04X}", hex(&ip.octets()))],
    }
}
