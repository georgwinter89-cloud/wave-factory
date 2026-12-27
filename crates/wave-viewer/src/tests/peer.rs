//! Whose connection it is.

use crate::peer::is_same_user;
#[cfg(not(target_os = "macos"))]
use crate::peer::{is_of, owner};
use std::net::{SocketAddr, TcpListener, TcpStream};

fn at(address: &str) -> SocketAddr {
    address.parse().unwrap()
}

#[test]
fn an_open_connection_is_this_user_s_and_a_closed_one_nobody_s() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let own = l.local_addr().unwrap();
    let c = TcpStream::connect(own).unwrap();
    let peer = c.local_addr().unwrap();
    assert!(is_same_user(peer, own));
    assert!(!is_same_user(at("127.0.0.1:1"), own));
    assert!(!is_same_user(peer, at("127.0.0.1:1")), "it leads elsewhere");
}

#[cfg(not(target_os = "macos"))]
const HEAD: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";

/// A line of the kernel's list, with ends as it writes them on a computer whose numbers begin with the lowest byte.
#[cfg(not(target_os = "macos"))]
fn line(from: &str, to: &str, state: &str, user: u32) -> String {
    format!(
        "   0: {from} {to} {state} 00000000:00000000 00:00000000 00000000  {user}        0 1 1 0\n"
    )
}

#[cfg(not(target_os = "macos"))]
const PEER: &str = "0100007F:C350";
#[cfg(not(target_os = "macos"))]
const OWN: &str = "0100007F:1F90";

#[test]
#[cfg(not(target_os = "macos"))]
#[cfg(target_endian = "little")]
fn the_user_is_read_from_the_line_of_that_very_connection() {
    let (peer, own) = (at("127.0.0.1:50000"), at("127.0.0.1:8080"));
    let theirs = line(PEER, OWN, "01", 1002);
    let others = [
        // This server's end of it, and a connection of somebody else from the same port to another program.
        line(OWN, PEER, "01", 1001),
        line(PEER, "0100007F:0050", "01", 1003),
        "   3: broken\n".to_string(),
    ];
    for all in [
        [theirs.clone(), others.concat()].concat(),
        [others.concat(), theirs.clone()].concat(),
    ] {
        let list = format!("{HEAD}{all}");
        assert_eq!(owner(&list, peer, own), Some(1002), "{list}");
        assert_eq!(owner(&list, own, peer), Some(1001));
        assert_eq!(owner(&list, at("127.0.0.2:50000"), own), None);
        // Another user of this computer, root included, is not the one who may save.
        let lists = [String::new(), list];
        let is = |user| is_of(user, &lists, peer, own);
        assert_eq!([1002, 1001, 1003, 0].map(is), [true, false, false, false]);
    }
    let without = format!("{HEAD}{}", others.concat());
    assert_eq!(owner(&without, peer, own), None);
    let six = |end: &str| format!("0000000000000000FFFF0000{end}");
    let list = format!("{HEAD}{}", line(&six(PEER), &six(OWN), "01", 1002));
    assert_eq!(
        owner(&list, peer, own),
        Some(1002),
        "through an IPv6 socket"
    );
    // Once it is closed the kernel says root, whoever had it.
    for state in ["04", "05", "06"] {
        let list = format!("{HEAD}{}", line(PEER, OWN, state, 0));
        assert_eq!(owner(&list, peer, own), None, "{state}");
    }
}

#[test]
#[cfg(target_os = "macos")]
fn a_connection_counts_in_every_form_it_can_take_and_only_while_it_is_open() {
    let six = TcpListener::bind("[::1]:0").unwrap();
    let own = six.local_addr().unwrap();
    let c = TcpStream::connect(own).unwrap();
    let peer = c.local_addr().unwrap();
    assert!(is_same_user(peer, own), "IPv6");
    assert!(!is_same_user(own, peer), "the other way round");

    let four = TcpListener::bind("127.0.0.1:0").unwrap();
    let own = four.local_addr().unwrap();
    let mapped = at(&format!("[::ffff:127.0.0.1]:{}", own.port()));
    let c = TcpStream::connect(mapped).unwrap();
    let peer = c.local_addr().unwrap();
    assert!(is_same_user(peer, own), "IPv4 through an IPv6 socket");
    assert!(is_same_user(at(&format!("127.0.0.1:{}", peer.port())), own));
    assert!(!is_same_user(
        peer,
        at(&format!("127.0.0.1:{}", own.port() ^ 1))
    ));

    let listening = TcpListener::bind("127.0.0.1:0").unwrap();
    let own = listening.local_addr().unwrap();
    let c = TcpStream::connect(own).unwrap();
    let peer = c.local_addr().unwrap();
    assert!(!is_same_user(own, own), "a listener is no connection");
    drop(c);
    assert!(!is_same_user(peer, own), "a closed one is nobody's");
}
