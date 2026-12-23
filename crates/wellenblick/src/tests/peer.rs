//! Whose connection it is.

use crate::peer::{is_same_user, owner};
use std::net::{SocketAddr, TcpListener, TcpStream};

#[test]
fn an_open_connection_is_this_user_s_and_a_closed_one_nobody_s() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
    assert!(is_same_user(c.local_addr().unwrap()));
    assert!(!is_same_user("127.0.0.1:1".parse().unwrap()));
}

#[test]
fn the_user_is_read_from_the_line_of_that_very_end() {
    let list = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
        \x20  0: 0100007F:1F90 0100007F:C350 01 00000000:00000000 00:00000000 00000000  1001        0 1 1 0\n\
        \x20  1: 0100007F:C350 0100007F:1F90 01 00000000:00000000 00:00000000 00000000  1002        0 2 1 0\n\
        \x20  2: broken\n";
    if cfg!(target_endian = "little") {
        let at = |s: &str| owner(list, s.parse::<SocketAddr>().unwrap());
        assert_eq!(at("127.0.0.1:50000"), Some(1002));
        assert_eq!(at("127.0.0.1:8080"), Some(1001));
        assert_eq!(at("127.0.0.2:8080"), None);
        let six = list.replace("0100007F:C350 ", "0000000000000000FFFF00000100007F:C350 ");
        let at = owner(&six, "127.0.0.1:50000".parse().unwrap());
        assert_eq!(at, Some(1002), "through an IPv6 socket");
    }
}
