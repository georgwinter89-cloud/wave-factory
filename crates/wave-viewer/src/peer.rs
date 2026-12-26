//! Which user a connection on this computer comes from, as the kernel's list of connections has it.

#[cfg(not(target_os = "macos"))]
use std::fs;
#[cfg(not(target_os = "macos"))]
use std::net::IpAddr;
use std::net::SocketAddr;

/// Whether the program at the other end of the connection between `peer` and this server's `own` address belongs to the
/// user of this one. What cannot be told counts as no.
#[cfg(not(target_os = "macos"))]
pub fn is_same_user(peer: SocketAddr, own: SocketAddr) -> bool {
    let lists = ["/proc/net/tcp", "/proc/net/tcp6"];
    let lists = lists.map(|list| fs::read_to_string(list).unwrap_or_default());
    is_of(wave_factory::user(), &lists, peer, own)
}

/// Whether these lists of the kernel have the connection as that user's.
#[cfg(not(target_os = "macos"))]
pub fn is_of(user: u32, lists: &[String], peer: SocketAddr, own: SocketAddr) -> bool {
    let mut found = lists.iter().filter_map(|list| owner(list, peer, own));
    found.next() == Some(user)
}

/// An open connection. The kernel lists one that was closed as the root user's, whoever had it.
#[cfg(not(target_os = "macos"))]
const OPEN: &str = "01";

/// The user of the connection from `peer` to `own`. Both ends count: connections of several users can begin at the same
/// address and port when they lead to different ones.
#[cfg(not(target_os = "macos"))]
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
#[cfg(not(target_os = "macos"))]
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

#[cfg(target_os = "macos")]
pub use libproc::is_same_user;

#[cfg(target_os = "macos")]
mod libproc {
    use super::SocketAddr;
    use std::mem::{offset_of, size_of, zeroed};
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    const PROC_UID_ONLY: u32 = 4;
    const PROC_PIDFDSOCKETINFO: libc::c_int = 3;
    const SOCKINFO_TCP: i32 = 2;
    const TCPS_ESTABLISHED: i32 = 4;
    const INI_IPV4: u8 = 1;
    const INI_IPV6: u8 = 2;

    #[repr(C)]
    struct InSockInfo {
        foreign_port: i32,
        local_port: i32,
        generation: u64,
        flags: u32,
        flow: u32,
        version_flags: u8,
        time_to_live: u8,
        reserved: u32,
        foreign_address: [u8; 16],
        local_address: [u8; 16],
        versions: [u8; 16],
    }

    #[repr(C)]
    struct TcpSockInfo {
        ends: InSockInfo,
        state: i32,
        rest: [u8; 36],
    }

    #[repr(C)]
    struct SocketFdInfo {
        file: [u8; 24],
        socket: [u8; 232],
        kind: i32,
        reserved: u32,
        tcp: TcpSockInfo,
        other_kinds: [u8; 408],
    }

    const _: () = {
        assert!(size_of::<InSockInfo>() == 80);
        assert!(size_of::<TcpSockInfo>() == 120);
        assert!(size_of::<SocketFdInfo>() == 792);
        assert!(offset_of!(SocketFdInfo, kind) == 256);
        assert!(offset_of!(SocketFdInfo, tcp) == 264);
        assert!(offset_of!(TcpSockInfo, state) == 80);
        assert!(offset_of!(InSockInfo, local_port) == 4);
        assert!(offset_of!(InSockInfo, version_flags) == 24);
        assert!(offset_of!(InSockInfo, foreign_address) == 32);
        assert!(offset_of!(InSockInfo, local_address) == 48);
    };

    pub fn is_same_user(peer: SocketAddr, own: SocketAddr) -> bool {
        let wanted = (
            peer.ip().to_canonical(),
            peer.port(),
            own.ip().to_canonical(),
            own.port(),
        );
        programs_of(wave_factory::user())
            .into_iter()
            .any(|program| {
                let files = open_files(program);
                let sockets = files
                    .iter()
                    .filter(|f| f.proc_fdtype == libc::PROX_FDTYPE_SOCKET as u32);
                sockets
                    .filter_map(|f| established(program, f.proc_fd))
                    .any(|found| found == wanted)
            })
    }

    fn programs_of(user: u32) -> Vec<i32> {
        let size = unsafe { libc::proc_listpids(PROC_UID_ONLY, user, std::ptr::null_mut(), 0) };
        let room = usize::try_from(size).unwrap_or(0) / size_of::<i32>() + 64;
        let mut pids = vec![0i32; room];
        let bytes = (room * size_of::<i32>()) as libc::c_int;
        let got =
            unsafe { libc::proc_listpids(PROC_UID_ONLY, user, pids.as_mut_ptr().cast(), bytes) };
        pids.truncate(usize::try_from(got).unwrap_or(0) / size_of::<i32>());
        pids.retain(|pid| *pid > 0);
        pids
    }

    fn open_files(program: i32) -> Vec<libc::proc_fdinfo> {
        let one = size_of::<libc::proc_fdinfo>();
        let size = unsafe {
            libc::proc_pidinfo(program, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0)
        };
        let room = usize::try_from(size).unwrap_or(0) / one + 32;
        let mut list: Vec<libc::proc_fdinfo> = Vec::with_capacity(room);
        let bytes = (room * one) as libc::c_int;
        let got = unsafe {
            libc::proc_pidinfo(
                program,
                libc::PROC_PIDLISTFDS,
                0,
                list.as_mut_ptr().cast(),
                bytes,
            )
        };
        unsafe { list.set_len(usize::try_from(got).unwrap_or(0) / one) };
        list
    }

    fn established(program: i32, file: i32) -> Option<(IpAddr, u16, IpAddr, u16)> {
        let size = size_of::<SocketFdInfo>() as libc::c_int;
        let info: SocketFdInfo = unsafe {
            let mut info: SocketFdInfo = zeroed();
            let got = libc::proc_pidfdinfo(
                program,
                file,
                PROC_PIDFDSOCKETINFO,
                (&raw mut info).cast(),
                size,
            );
            if got != size {
                return None;
            }
            info
        };
        let ends = &info.tcp.ends;
        if info.kind != SOCKINFO_TCP || info.tcp.state != TCPS_ESTABLISHED {
            return None;
        }
        let address = |bytes: &[u8; 16]| match ends.version_flags {
            v if v & INI_IPV4 != 0 => {
                let v4: [u8; 4] = bytes[12..].try_into().ok()?;
                Some(IpAddr::from(Ipv4Addr::from(v4)))
            }
            v if v & INI_IPV6 != 0 => Some(IpAddr::from(Ipv6Addr::from(*bytes)).to_canonical()),
            _ => None,
        };
        let port = |raw: i32| u16::from_be(raw as u16);
        Some((
            address(&ends.local_address)?,
            port(ends.local_port),
            address(&ends.foreign_address)?,
            port(ends.foreign_port),
        ))
    }
}
