//! Which addresses are of the house, and which of them is this computer's own.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

/// Whether a computer with this address can be in the same house: only a private or a
/// link-local one can. Nobody else gets an answer.
pub fn is_home(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(address) => address.is_private() || address.is_link_local(),
        IpAddr::V6(address) => address.is_unique_local() || address.is_unicast_link_local(),
    }
}

/// The address this computer has in the house. `None` when it is in no network, or in one that
/// is no home's.
///
/// The system is asked which address it would send from. Setting out to "connect" over UDP
/// chooses that and sends nothing; the address named is set aside for documentation, belongs to
/// nobody, and so goes by the way that everything outside goes. Of a computer's many addresses
/// (virtual machines and containers have some of their own) it is the one on the router's side.
/// With a VPN that takes all traffic it is the VPN's, which no phone can reach.
pub fn own_address() -> Option<Ipv4Addr> {
    const OUTSIDE: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(OUTSIDE).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(address) if is_home(address.into()) => Some(address),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_that_a_house_can_have_are_of_the_house() {
        for address in [
            "192.168.1.20",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "169.254.7.7",
            "fe80::1",
            "fd12:3456::1",
            "::ffff:192.168.1.20",
        ] {
            assert!(is_home(address.parse().unwrap()), "{address}");
        }
        for address in [
            "8.8.8.8",
            "172.32.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "::1",
            "::",
            "2606:4700::1111",
            "::ffff:8.8.8.8",
            "::ffff:127.0.0.1",
        ] {
            assert!(!is_home(address.parse().unwrap()), "{address}");
        }
    }

    #[test]
    fn whatever_is_named_as_our_own_address_is_of_the_house() {
        assert!(own_address().is_none_or(|address| is_home(address.into())));
    }
}
