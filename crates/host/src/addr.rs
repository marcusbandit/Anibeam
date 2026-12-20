//! Where the host listens: the addresses Tailscale gave this machine, picked
//! out of everything its interfaces hold, and with "Share on home network"
//! on its private LAN addresses too (#558), and the URLs they make.

use std::net::{IpAddr, SocketAddr};

use anibeam_host_api::DEFAULT_PORT;

/// The addresses Tailscale hands out: IPv4 in the carrier-grade NAT block
/// 100.64.0.0/10, IPv6 in the unique-local prefix fd7a:115c:a1e0::/48.
pub fn is_tailscale(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            a == 100 && (64..=127).contains(&b)
        }
        IpAddr::V6(v6) => v6.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
    }
}

/// The Tailscale addresses among `all`: IPv4 first, each once, in order.
/// Pure, so the choice is tested without a network.
pub fn pick(all: &[IpAddr]) -> Vec<IpAddr> {
    let mut mine: Vec<IpAddr> = all.iter().copied().filter(is_tailscale).collect();
    mine.sort_by_key(|ip| (ip.is_ipv6(), *ip));
    mine.dedup();
    mine
}

/// A private address of the home network that Tailscale does not own: IPv4
/// in 10/8, 172.16/12 or 192.168/16, IPv6 in the unique-local fc00::/7. Tailscale's own IPv6 prefix sits inside fc00::/7, so it is taken
/// out by name.
pub fn is_home(ip: &IpAddr) -> bool {
    let private = match ip {
        IpAddr::V4(v4) => v4.is_private(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00,
    };
    private && !is_tailscale(ip)
}

/// The home network addresses among `all`: IPv4 first, each once, in order.
pub fn pick_home(all: &[IpAddr]) -> Vec<IpAddr> {
    let mut mine: Vec<IpAddr> = all.iter().copied().filter(is_home).collect();
    mine.sort_by_key(|ip| (ip.is_ipv6(), *ip));
    mine.dedup();
    mine
}

/// The sockets to listen on: the override when there is one
/// (`ANIBEAM_HOST_BIND`, an `ip:port`), else each Tailscale address on the
/// default port. Empty when Tailscale is not up. Err is the override's own
/// text when it is not an address.
pub fn wanted(bind_override: Option<&str>, all: &[IpAddr]) -> Result<Vec<SocketAddr>, String> {
    wanted_on(bind_override, all, false)
}

/// [`wanted`], and with `home` set each home network address after the
/// Tailscale ones. The override still replaces them all.
pub fn wanted_on(
    bind_override: Option<&str>,
    all: &[IpAddr],
    home: bool,
) -> Result<Vec<SocketAddr>, String> {
    match bind_override.map(str::trim).filter(|s| !s.is_empty()) {
        Some(text) => text.parse::<SocketAddr>().map(|a| vec![a]).map_err(|_| {
            anibeam_contract::i18n::tr("core-host-not-an-address", &[("text", text.into())])
        }),
        None => {
            let mut ips = pick(all);
            if home {
                ips.extend(pick_home(all));
            }
            Ok(ips
                .into_iter()
                .map(|ip| SocketAddr::new(ip, DEFAULT_PORT))
                .collect())
        }
    }
}

/// `http://100.64.0.1:8790`, an IPv6 address in brackets.
pub fn url(addr: &SocketAddr) -> String {
    format!("http://{addr}")
}

/// `http://desk.example-tailnet.ts.net:8790`.
pub fn name_url(dns_name: &str, port: u16) -> String {
    format!("http://{}:{port}", dns_name.trim_end_matches('.'))
}

/// The address as a person reads it in "Serving on ...": the port only when
/// it is not the usual one.
pub fn shown(addr: &SocketAddr) -> String {
    if addr.port() == DEFAULT_PORT {
        addr.ip().to_string()
    } else {
        addr.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn only_the_tailscale_blocks_count_and_nothing_next_to_them() {
        assert!(is_tailscale(&ip("100.64.0.0")));
        assert!(is_tailscale(&ip("100.64.0.1")));
        assert!(is_tailscale(&ip("100.127.255.255")));
        assert!(!is_tailscale(&ip("100.63.255.255")));
        assert!(!is_tailscale(&ip("100.128.0.0")));
        assert!(!is_tailscale(&ip("101.65.0.1")));
        assert!(!is_tailscale(&ip("192.168.1.20")));
        assert!(!is_tailscale(&ip("127.0.0.1")));
        // IPv6: exactly the /48, nothing beside it.
        assert!(is_tailscale(&ip("fd7a:115c:a1e0::1")));
        assert!(is_tailscale(&ip("fd7a:115c:a1e0:ab12:1234::5")));
        assert!(!is_tailscale(&ip("fd7a:115c:a1e1::1")));
        assert!(!is_tailscale(&ip("fd7a:115d:a1e0::1")));
        assert!(!is_tailscale(&ip("fe80::1")));
        assert!(!is_tailscale(&ip("::1")));
    }

    #[test]
    fn pick_keeps_only_tailscale_addresses_ipv4_first_each_once() {
        let all = [
            ip("127.0.0.1"),
            ip("fd7a:115c:a1e0::5"),
            ip("192.168.1.20"),
            ip("100.64.0.1"),
            ip("fe80::1"),
            ip("100.64.0.1"),
            ip("100.64.0.7"),
        ];
        assert_eq!(
            pick(&all),
            vec![ip("100.64.0.1"), ip("100.64.0.7"), ip("fd7a:115c:a1e0::5")]
        );
        assert!(pick(&[ip("10.0.0.2"), ip("::1")]).is_empty());
        assert!(pick(&[]).is_empty());
    }

    #[test]
    fn wanted_listens_on_the_default_port_or_where_it_is_told() {
        let all = [ip("100.64.0.1"), ip("192.168.1.20")];
        assert_eq!(
            wanted(None, &all).unwrap(),
            vec!["100.64.0.1:8790".parse().unwrap()]
        );
        assert_eq!(wanted(Some(""), &all).unwrap().len(), 1);
        assert!(wanted(None, &[ip("10.0.0.2")]).unwrap().is_empty());
        // The override ignores the interfaces altogether.
        assert_eq!(
            wanted(Some(" 127.0.0.1:0 "), &[]).unwrap(),
            vec!["127.0.0.1:0".parse().unwrap()]
        );
        assert_eq!(
            wanted(Some("0.0.0.0:8790"), &all).unwrap(),
            vec!["0.0.0.0:8790".parse().unwrap()]
        );
        assert!(wanted(Some("not an address"), &all).is_err());
    }

    /// An IPv4 address from its octets, so the edges of each range are written as numbers.
    fn v4(o: [u8; 4]) -> IpAddr {
        IpAddr::from(o)
    }

    /// An address in Tailscale's IPv6 prefix.
    fn tailscale_v6(last: u16) -> IpAddr {
        IpAddr::from(std::net::Ipv6Addr::new(
            0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, last,
        ))
    }

    #[test]
    fn the_home_network_is_the_private_ranges_and_nothing_tailscale_owns() {
        for home in [
            v4([10, 0, 0, 1]),
            v4([10, 255, 255, 255]),
            v4([172, 16, 0, 1]),
            v4([172, 31, 255, 255]),
            v4([192, 168, 1, 10]),
            v4([192, 168, 255, 255]),
            ip("fc00::1"),
            ip("fd12:3456:789a::1"),
            ip("fdff:ffff::1"),
        ] {
            assert!(is_home(&home), "{home}");
        }
        for not in [
            // Tailscale's own, both of them, though its IPv6 prefix is unique-local.
            ip("100.64.0.1"),
            tailscale_v6(1),
            // Right beside the private ranges.
            v4([172, 15, 255, 255]),
            v4([172, 32, 0, 1]),
            v4([192, 167, 255, 255]),
            v4([192, 169, 0, 1]),
            v4([11, 0, 0, 1]),
            ip("fbff::1"),
            ip("fe00::1"),
            // Loopback, link-local and the public internet.
            ip("127.0.0.1"),
            ip("::1"),
            ip("169.254.1.1"),
            ip("fe80::1"),
            ip("198.51.100.7"),
            ip("2001:db8::1"),
        ] {
            assert!(!is_home(&not), "{not}");
        }
    }

    #[test]
    fn the_home_network_is_listened_on_only_when_asked_and_after_the_tailnet() {
        let all = [
            ip("192.168.1.20"),
            ip("127.0.0.1"),
            ip("fd12::5"),
            ip("100.64.0.1"),
            tailscale_v6(5),
            ip("10.0.0.2"),
            ip("192.168.1.20"),
            ip("fe80::1"),
        ];
        assert_eq!(
            pick_home(&all),
            vec![ip("10.0.0.2"), ip("192.168.1.20"), ip("fd12::5")]
        );
        let at = |s: &str| -> SocketAddr { SocketAddr::new(ip(s), DEFAULT_PORT) };
        assert_eq!(
            wanted_on(None, &all, false).unwrap(),
            vec![
                at("100.64.0.1"),
                SocketAddr::new(tailscale_v6(5), DEFAULT_PORT)
            ]
        );
        assert_eq!(
            wanted_on(None, &all, true).unwrap(),
            vec![
                at("100.64.0.1"),
                SocketAddr::new(tailscale_v6(5), DEFAULT_PORT),
                at("10.0.0.2"),
                at("192.168.1.20"),
                at("fd12::5"),
            ]
        );
        // Without Tailscale, the home network alone.
        assert_eq!(
            wanted_on(None, &[ip("192.168.1.20")], true).unwrap(),
            vec![at("192.168.1.20")]
        );
        // The override still replaces everything.
        assert_eq!(
            wanted_on(Some("127.0.0.1:0"), &all, true).unwrap(),
            vec!["127.0.0.1:0".parse().unwrap()]
        );
    }
}
