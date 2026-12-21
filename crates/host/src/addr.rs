//! Where the host listens: the addresses Tailscale gave this machine, picked
//! out of everything its interfaces hold, and with "Share on home network"
//! on its private LAN addresses too (#558), and the URLs they make.

use std::net::{IpAddr, SocketAddr};

use anibeam_foundation::machine::LocalAddress;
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
/// in 10/8, 172.16/12 or 192.168/16, IPv6 in the unique-local fc00::/7.
/// Tailscale's own IPv6 prefix sits inside fc00::/7, so it is taken out by
/// name.
pub fn is_home(ip: &IpAddr) -> bool {
    let private = match ip {
        IpAddr::V4(v4) => v4.is_private(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00,
    };
    private && !is_tailscale(ip)
}

/// The starts of the names a machine gives its virtual interfaces: container
/// and VM bridges, tunnels and VPNs. Their private addresses reach other
/// software on this machine, or another network, never the home network
/// itself, so the host does not listen there.
const VIRTUAL: &[&str] = &[
    "docker",
    "veth",
    "virbr",
    "vboxnet",
    "vmnet",
    "tun",
    "tap",
    "wg",
    "zt",
    "tailscale",
    "utun",
    "lxcbr",
    "lxdbr",
    "podman",
    "cni",
    "flannel",
    "cali",
    "incusbr",
    "vnic",
    "nordlynx",
    "proton",
    "mullvad",
    "nebula",
    "ppp",
    "ipsec",
];

/// The Hyper-V switches Windows makes for itself, for WSL, containers and its
/// default VM network. Any other `vEthernet (...)` can be an external switch,
/// and then it is what holds this machine's own address on the home network.
const INTERNAL_SWITCHES: &[&str] = &[
    "vethernet (wsl",
    "vethernet (default switch",
    "vethernet (nat",
    "vethernet (docker",
    "vethernet (hns",
];

/// Whether `interface` names a virtual adapter rather than the machine's own
/// way onto the home network, as far as the name can tell. A VirtualBox or VPN
/// adapter on Windows carries a plain friendly name such as `Ethernet 2`, which
/// says nothing, so it is taken as real there. A Docker network is `br-` and
/// twelve hex digits, while a router's own LAN is `br-lan`, and macOS numbers
/// the bridges it makes for VMs from 100. An empty name, from a platform that gives none, is
/// taken as real too, as before names were read.
pub fn is_virtual(interface: &str) -> bool {
    let name = interface.trim().to_ascii_lowercase();
    let docker_network = name
        .strip_prefix("br-")
        .is_some_and(|id| id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit()));
    let vm_bridge = name
        .strip_prefix("bridge")
        .and_then(|n| n.parse::<u32>().ok())
        .is_some_and(|n| n >= 100);
    docker_network
        || vm_bridge
        || INTERNAL_SWITCHES.iter().any(|v| name.starts_with(v))
        // Windows' `vEthernet` is not Linux's `veth`.
        || (!name.starts_with("vethernet") && VIRTUAL.iter().any(|v| name.starts_with(v)))
}

/// The home network addresses among `all`, on real interfaces only: IPv4
/// first, each once, in order.
pub fn pick_home(all: &[LocalAddress]) -> Vec<IpAddr> {
    let mut mine: Vec<IpAddr> = all
        .iter()
        .filter(|a| is_home(&a.ip) && !is_virtual(&a.interface))
        .map(|a| a.ip)
        .collect();
    mine.sort_by_key(|ip| (ip.is_ipv6(), *ip));
    mine.dedup();
    mine
}

/// The sockets to listen on: the override when there is one
/// (`ANIBEAM_HOST_BIND`, an `ip:port`), else each Tailscale address on the
/// default port. Empty when Tailscale is not up. Err is the override's own
/// text when it is not an address.
pub fn wanted(bind_override: Option<&str>, all: &[IpAddr]) -> Result<Vec<SocketAddr>, String> {
    let all: Vec<LocalAddress> = all
        .iter()
        .map(|&ip| LocalAddress {
            interface: String::new(),
            ip,
        })
        .collect();
    wanted_on(bind_override, &all, false)
}

/// [`wanted`], and with `home` set each home network address on a real
/// interface after the Tailscale ones. The override still replaces them all.
pub fn wanted_on(
    bind_override: Option<&str>,
    all: &[LocalAddress],
    home: bool,
) -> Result<Vec<SocketAddr>, String> {
    match bind_override.map(str::trim).filter(|s| !s.is_empty()) {
        Some(text) => text.parse::<SocketAddr>().map(|a| vec![a]).map_err(|_| {
            anibeam_contract::i18n::tr("core-host-not-an-address", &[("text", text.into())])
        }),
        None => {
            let ips: Vec<IpAddr> = all.iter().map(|a| a.ip).collect();
            let mut ips = pick(&ips);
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

/// What to change when the host listens on `have` and now wants `wanted`:
/// the addresses to bind, then the ones to stop. Everything in both keeps
/// its listener, so a tailnet phone mid episode is never cut off by the home
/// network switch or a new home address.
pub fn changes(have: &[SocketAddr], wanted: &[SocketAddr]) -> (Vec<SocketAddr>, Vec<SocketAddr>) {
    let bind = wanted
        .iter()
        .filter(|w| !have.contains(w))
        .copied()
        .collect();
    let stop = have
        .iter()
        .filter(|h| !wanted.contains(h))
        .copied()
        .collect();
    (bind, stop)
}

/// The IPv4 address this machine reaches the rest of the world from, which is
/// the one on its home router's network. A UDP socket that is only connected
/// sends nothing, it just makes the system pick a route. None without one.
pub fn way_out() -> Option<IpAddr> {
    let socket = std::net::UdpSocket::bind((std::net::Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // An address set aside for documentation: any outside one picks the same route.
    socket
        .connect((std::net::Ipv4Addr::new(192, 0, 2, 1), 9))
        .ok()?;
    Some(socket.local_addr().ok()?.ip())
}

/// `bound` as the status lists it: home network addresses first, then
/// anything else, then the tailnet ones, IPv4 last in each. The settings page
/// and the setup read the last URL as the address to give a phone, so without a
/// MagicDNS name that is the tailnet's IPv4 one, the one a person can type.
/// Without Tailscale it is the home IPv4 one on the way out (`way_out`), before
/// one of a VM adapter that a phone cannot reach.
pub fn in_order(bound: &[SocketAddr], way_out: Option<IpAddr>) -> Vec<SocketAddr> {
    let mut out = bound.to_vec();
    out.sort_by_key(|a| {
        let ip = a.ip();
        let group = if is_tailscale(&ip) {
            2
        } else if is_home(&ip) {
            0
        } else {
            1
        };
        (group, a.is_ipv4(), Some(ip) == way_out)
    });
    out
}

/// The status URLs for `bound`, in [`in_order`], and last the MagicDNS name
/// on a tailnet address's port. The name is left out while no tailnet
/// address is bound, as it would lead nowhere.
pub fn urls(bound: &[SocketAddr], way_out: Option<IpAddr>, name: Option<&str>) -> Vec<String> {
    let bound = in_order(bound, way_out);
    let mut urls: Vec<String> = bound.iter().map(url).collect();
    if let Some(name) = name
        && let Some(tailnet) = bound.iter().find(|a| is_tailscale(&a.ip()))
    {
        urls.push(name_url(name, tailnet.port()));
    }
    urls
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
            on("eth0", ip("192.168.1.20")),
            on("lo", ip("127.0.0.1")),
            on("eth0", ip("fd12::5")),
            on("tailscale0", ip("100.64.0.1")),
            on("tailscale0", tailscale_v6(5)),
            on("wlan0", ip("10.0.0.2")),
            on("wlan0", ip("192.168.1.20")),
            on("eth0", ip("fe80::1")),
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
            wanted_on(None, &[on("eth0", ip("192.168.1.20"))], true).unwrap(),
            vec![at("192.168.1.20")]
        );
        // The override still replaces everything.
        assert_eq!(
            wanted_on(Some("127.0.0.1:0"), &all, true).unwrap(),
            vec!["127.0.0.1:0".parse().unwrap()]
        );
    }

    fn on(interface: &str, ip: IpAddr) -> LocalAddress {
        LocalAddress {
            interface: interface.to_string(),
            ip,
        }
    }

    #[test]
    fn bridges_tunnels_and_vm_adapters_are_not_the_home_network() {
        for name in [
            "docker0",
            "br-1a2b3c4d5e6f",
            "veth12ab34",
            "virbr0",
            "vboxnet0",
            "vmnet8",
            "tun0",
            "tap0",
            "wg0",
            "zt5u4abcde",
            "tailscale0",
            "utun3",
            "lxcbr0",
            "podman0",
            "cni0",
            "vEthernet (WSL)",
            "vEthernet (Default Switch)",
            "vEthernet (nat)",
            "incusbr0",
            "vnic0",
            "bridge100",
            "nordlynx",
        ] {
            assert!(is_virtual(name), "{name}");
        }
        for name in [
            "eth0",
            "enp3s0",
            "wlan0",
            "wlp2s0",
            "en0",
            "Ethernet",
            "Wi-Fi",
            "",
            // A bridge the machine itself is on the network through.
            "br0",
            "br-lan",
            "bridge0",
            "vEthernet (External)",
        ] {
            assert!(!is_virtual(name), "{name}");
        }
        let all = [
            on("docker0", ip("172.17.0.1")),
            on("virbr0", ip("192.168.1.1")),
            on("vboxnet0", ip("192.168.1.2")),
            on("wg0", ip("10.0.0.9")),
            on("vEthernet (WSL)", ip("172.17.0.5")),
            on("enp3s0", ip("192.168.1.20")),
            on("Wi-Fi", ip("10.0.0.2")),
            // A platform that names nothing keeps every private address.
            on("", ip("10.0.2.15")),
        ];
        assert_eq!(
            pick_home(&all),
            vec![ip("10.0.0.2"), ip("10.0.2.15"), ip("192.168.1.20")]
        );
        // Tailscale's own interface still counts for the tailnet.
        let tailnet = [
            on("tailscale0", ip("100.64.0.1")),
            on("docker0", ip("172.17.0.1")),
        ];
        assert_eq!(
            wanted_on(None, &tailnet, true).unwrap(),
            vec![SocketAddr::new(ip("100.64.0.1"), DEFAULT_PORT)]
        );
    }

    fn sock(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    #[test]
    fn a_change_binds_only_what_is_new_and_stops_only_what_left() {
        let tailnet = sock("100.64.0.1:8790");
        let home = sock("192.168.1.20:8790");
        let moved = sock("192.168.1.30:8790");
        // Home sharing on: the tailnet listener stays.
        assert_eq!(changes(&[tailnet], &[tailnet, home]), (vec![home], vec![]));
        // And off again.
        assert_eq!(changes(&[tailnet, home], &[tailnet]), (vec![], vec![home]));
        // The home address moved.
        assert_eq!(
            changes(&[tailnet, home], &[tailnet, moved]),
            (vec![moved], vec![home])
        );
        // Nothing changed: nothing to do.
        assert_eq!(
            changes(&[tailnet, home], &[tailnet, home]),
            (vec![], vec![])
        );
        // An address that did not take last time is not had, so it is tried again.
        assert_eq!(changes(&[tailnet], &[tailnet, home]).0, vec![home]);
        assert_eq!(changes(&[], &[tailnet]), (vec![tailnet], vec![]));
    }

    #[test]
    fn the_status_lists_home_addresses_first_and_the_tailnet_name_last() {
        let tailnet = sock("100.64.0.1:8790");
        let tailnet6 = SocketAddr::new(tailscale_v6(1), 8790);
        let home = sock("192.168.1.20:8790");
        let name = Some("desk.example-tailnet.ts.net.");
        let six = url(&tailnet6);
        assert_eq!(
            urls(&[tailnet, home, tailnet6], None, name),
            vec![
                "http://192.168.1.20:8790",
                six.as_str(),
                "http://100.64.0.1:8790",
                "http://desk.example-tailnet.ts.net:8790",
            ]
        );
        assert_eq!(
            urls(&[home, tailnet, tailnet6], Some(home.ip()), None)
                .last()
                .unwrap(),
            "http://100.64.0.1:8790",
            "without a name the last is the tailnet's IPv4 address"
        );
        // The name rides on a tailnet address's port, wherever that sits.
        let odd = sock("100.64.0.1:9000");
        assert_eq!(
            urls(&[home, odd], None, name).last().unwrap(),
            "http://desk.example-tailnet.ts.net:9000"
        );
        // No tailnet address bound: the name leads nowhere and is left out.
        assert_eq!(urls(&[home], None, name), vec!["http://192.168.1.20:8790"]);
        assert_eq!(
            urls(&[sock("127.0.0.1:8790")], None, None),
            vec!["http://127.0.0.1:8790"]
        );
    }

    #[test]
    fn without_tailscale_the_last_address_is_the_one_a_phone_at_home_can_type() {
        let home = sock("10.0.0.2:8790");
        let home6 = sock("[fd12:3456:789a::5]:8790");
        let vm = sock("192.168.1.20:8790");
        let last = |way_out: Option<IpAddr>| urls(&[home, vm, home6], way_out, None).pop().unwrap();
        assert_eq!(last(Some(home.ip())), "http://10.0.0.2:8790");
        assert_eq!(last(Some(vm.ip())), "http://192.168.1.20:8790");
        // The way out may be a VPN's, or there is none: still never the IPv6 one.
        for other in [None, Some(ip("100.64.0.1"))] {
            assert!(!last(other).contains('['));
        }
        assert_eq!(
            urls(&[home, home6], None, None).pop().unwrap(),
            "http://10.0.0.2:8790"
        );
    }
}
