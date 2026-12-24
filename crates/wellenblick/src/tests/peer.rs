//! Whose connection it is.

use crate::peer::{is_of, is_same_user, owner};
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

const HEAD: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";

/// A line of the kernel's list, with ends as it writes them on a computer whose numbers begin with the lowest byte.
fn line(from: &str, to: &str, state: &str, user: u32) -> String {
    format!(
        "   0: {from} {to} {state} 00000000:00000000 00:00000000 00000000  {user}        0 1 1 0\n"
    )
}

const PEER: &str = "0100007F:C350";
const OWN: &str = "0100007F:1F90";

#[test]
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
