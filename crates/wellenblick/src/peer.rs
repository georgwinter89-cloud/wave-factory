//! Which user a connection on this computer comes from, as the kernel's list of connections has it.

use std::fs;
use std::net::{IpAddr, SocketAddr};
use std::os::unix::fs::MetadataExt;

/// Whether the program at the other end of the connection between `peer` and this server's `own` address belongs to the
/// user of this one. What cannot be told counts as no.
pub fn is_same_user(peer: SocketAddr, own: SocketAddr) -> bool {
    let lists = ["/proc/net/tcp", "/proc/net/tcp6"];
    let mut found = lists
        .iter()
        .filter_map(|list| owner(&fs::read_to_string(list).ok()?, peer, own));
    found.next().is_some_and(|user| Some(user) == me())
}

/// The user this program runs as.
pub fn me() -> Option<u32> {
    Some(fs::metadata("/proc/self").ok()?.uid())
}

/// An open connection. The kernel lists one that was closed as the root user's, whoever had it.
const OPEN: &str = "01";

/// The user of the connection from `peer` to `own`. Both ends count: connections of several users can begin at the same
/// address and port when they lead to different ones.
pub fn owner(list: &str, peer: SocketAddr, own: SocketAddr) -> Option<u32> {
    let (peer, own) = (names(peer), names(own));
    let line = |l: &str| {
        let mut fields = l.split_whitespace().skip(1);
        let (from, to, state) = (fields.next()?, fields.next()?, fields.next()?);
        let is = |names: &[String], name: &str| names.iter().any(|n| n == name);
        // Behind them: the queues, a timer, the repeats, and then the user.
        (is(&peer, from) && is(&own, to) && state == OPEN).then(|| fields.nth(3)?.parse().ok())?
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
