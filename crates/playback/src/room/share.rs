//! The host seeds its own file to a member when the torrent's swarm is gone
//! (#1615).
//!
//! A member's ask carries the addresses it can be reached at: the one the
//! relay saw it connect from, and its own interfaces'. When the host's torrent
//! client no longer holds the torrent, the core kept its `.torrent`
//! (`downloads::kept`), and a scrape of its trackers finds no seeder, the host
//! starts a seed of its own for that member (`downloads::seed`): no DHT, no
//! trackers, and an allowlist of the member's addresses, so nobody else can
//! reach it. The offer then carries the seed's addresses, and the member's
//! client is told to connect there.
//!
//! A seed lasts as long as the room, or until the host moves to another
//! episode, the member leaves, or the same member asks again.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anibeam_downloads::{self as downloads, seed};
use anibeam_releases::stats;
use anibeam_room::proto::MemberId;

use super::Rooms;
use super::media::Offer;

/// The most addresses one side hands the other.
pub const MAX_ADDRESSES: usize = 8;

/// How long the trackers have to say whether anyone still seeds.
const SCRAPE_WAIT: Duration = Duration::from_secs(8);

/// How long the seed may take to read the episode through. With the scrape it
/// stays well inside the member's wait for an answer (`media::ASK_WAIT`).
const CHECK_WAIT: Duration = Duration::from_secs(30);

/// Whether another machine could reach this address: never loopback, link
/// local, multicast or unspecified.
fn reachable(ip: &IpAddr) -> bool {
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    match ip {
        IpAddr::V4(v4) => !v4.is_link_local() && !v4.is_broadcast(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) != 0xfe80,
    }
}

/// The addresses this machine can be reached at: the one the relay saw first,
/// then its interfaces' own, each once.
pub fn addresses(seen: Option<IpAddr>) -> Vec<IpAddr> {
    let mut out: Vec<IpAddr> = Vec::new();
    for ip in seen
        .into_iter()
        .chain(anibeam_foundation::machine::local_addresses())
    {
        let ip = ip.to_canonical();
        if reachable(&ip) && !out.contains(&ip) {
            out.push(ip);
        }
    }
    out.truncate(MAX_ADDRESSES);
    out
}

/// The addresses another member sent, as addresses another machine could
/// reach: anything else goes.
pub fn ips_of(list: &[String]) -> Vec<IpAddr> {
    let mut out: Vec<IpAddr> = Vec::new();
    for ip in list.iter().filter_map(|s| s.trim().parse::<IpAddr>().ok()) {
        let ip = ip.to_canonical();
        if reachable(&ip) && !out.contains(&ip) {
            out.push(ip);
        }
    }
    out.truncate(MAX_ADDRESSES);
    out
}

/// The seed's addresses another member sent, as socket addresses: anything
/// else goes, a port of 0 too.
pub fn peers_of(list: &[String]) -> Vec<SocketAddr> {
    let mut out: Vec<SocketAddr> = Vec::new();
    for at in list
        .iter()
        .filter_map(|s| s.trim().parse::<SocketAddr>().ok())
    {
        let ip = at.ip().to_canonical();
        let at = SocketAddr::new(ip, at.port());
        if at.port() != 0 && !ip.is_unspecified() && !ip.is_multicast() && !out.contains(&at) {
            out.push(at);
        }
    }
    out.truncate(MAX_ADDRESSES);
    out
}

/// Whether an address is one of a private network: a LAN's, a carrier's shared
/// range, or an IPv6 unique local one. The same one names another machine on
/// every other network.
fn private(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private() || (v4.octets()[0] == 100 && (v4.octets()[1] & 0xc0) == 64)
        }
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

/// Who the seed lets in, of the addresses the member sent. A public address
/// always; a private one only when the relay saw the member at the address
/// it saw the host at, so the two share a network and the address means that
/// machine there.
pub fn admit(at: &[IpAddr], host_seen: Option<IpAddr>, member_seen: Option<IpAddr>) -> Vec<IpAddr> {
    let together = host_seen.is_some() && host_seen == member_seen;
    at.iter()
        .copied()
        .filter(|ip| together || !private(ip))
        .collect()
}

/// Whether a tracker of the offered torrent still counts a seeder. A torrent
/// with no tracker, or trackers that do not answer, counts as gone.
async fn swarm_alive(rooms: &Arc<Rooms>, offer: &Offer) -> bool {
    let Some(magnet) = &offer.magnet else {
        return false;
    };
    let release = super::media::release(&offer.name, magnet);
    let scraped = stats::enrich(rooms.services.http.as_ref(), vec![release], SCRAPE_WAIT).await;
    scraped
        .first()
        .and_then(|r| r.seeders)
        .is_some_and(|n| n > 0)
}

/// The library files that came from the torrent `hash`.
fn library_files(rooms: &Rooms, hash: &str) -> Vec<PathBuf> {
    let hash = hash.to_ascii_lowercase();
    rooms
        .services
        .store
        .read(move |c| {
            let mut stmt =
                c.prepare("SELECT path FROM file_origins WHERE lower(info_hash) = ?1")?;
            let paths = stmt
                .query_map([hash], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(paths)
        })
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

/// Starts a seed of the host's file `path` for member `to`, reachable only from
/// `at`, when the torrent is the host's to hand on and its swarm is gone. The
/// caller has made sure the host's client does not hold the torrent: then it
/// seeds it already, the way the person set it to. The
/// seed's addresses for the offer; none when no seed runs.
pub async fn seed_for(
    rooms: &Arc<Rooms>,
    serial: u64,
    to: MemberId,
    path: &str,
    offer: &Offer,
    at: &[IpAddr],
    member_seen: Option<IpAddr>,
) -> Vec<String> {
    let Some(hash) = offer.hash.clone() else {
        return Vec::new();
    };
    if at.is_empty() || offer.magnet.is_none() {
        return Vec::new();
    }
    if downloads::kept::known_private(&rooms.services.paths, &hash) {
        return Vec::new();
    }
    let Some(torrent) = downloads::kept::read(&rooms.services, &hash) else {
        return Vec::new();
    };
    if swarm_alive(rooms, offer).await {
        tracing::info!("room: the host's torrent still has seeders; no seed of its own");
        return Vec::new();
    }
    let have = library_files(rooms, &hash);
    let Some(files) = seed::files_of(&torrent, &have) else {
        return Vec::new();
    };
    let Some(mine) = files.iter().position(|f| {
        f.as_ref()
            .is_some_and(|p| p.as_path() == std::path::Path::new(path))
    }) else {
        tracing::info!("room: the host's file is not in its kept torrent; no seed");
        return Vec::new();
    };
    // The episode, and the files beside it whose pieces it shares at its ends
    let only: Vec<usize> = [mine.checked_sub(1), Some(mine), Some(mine + 1)]
        .into_iter()
        .flatten()
        .filter(|i| files.get(*i).is_some_and(|f| f.is_some()))
        .collect();
    let dir = PathBuf::from(&rooms.services.paths.cache_dir)
        .join("room-seeds")
        .join(format!("{serial}-{}", to.0));
    let host_seen = rooms.lock().as_ref().and_then(|a| a.seen);
    let allow = admit(at, host_seen, member_seen);
    if allow.is_empty() {
        tracing::info!("room: no address of the member's to seed to");
        return Vec::new();
    }
    let started = seed::start(seed::Plan {
        torrent,
        files,
        only: Some(only),
        need: Some(mine),
        within: CHECK_WAIT,
        allow,
        peers: Vec::new(),
        dir,
    })
    .await;
    let seed = match started {
        Ok(s) => Arc::new(s),
        Err(e) => {
            tracing::warn!("room: the seed for a member did not start: {e}");
            return Vec::new();
        }
    };
    let port = seed.port();
    let seen = {
        let mut slot = rooms.lock();
        // The room moved on while the seed started: nobody waits for it now
        let same = |a: &&mut super::Active| {
            a.serial == serial
                && a.is_host()
                && a.episode
                    .as_ref()
                    .is_some_and(|e| e.episode_key == offer.episode_key)
        };
        let Some(a) = slot.as_mut().filter(same) else {
            return Vec::new();
        };
        a.seeds.insert(to, seed);
        a.seen
    };
    tracing::info!("room: seeding the host's file to a member, contained");
    addresses(seen)
        .into_iter()
        .map(|ip| SocketAddr::new(ip, port).to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_another_machine_can_reach_go() {
        assert!(reachable(&"198.51.100.5".parse().unwrap()));
        assert!(reachable(&"2001:db8::1".parse().unwrap()));
        assert!(!reachable(&"127.0.0.1".parse().unwrap()));
        assert!(!reachable(&"::1".parse().unwrap()));
        assert!(!reachable(&"169.254.3.4".parse().unwrap()));
        assert!(!reachable(&"fe80::1".parse().unwrap()));
    }

    #[test]
    fn a_private_address_is_let_in_only_from_the_host_s_own_network() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let at = vec![
            ip("198.51.100.7"),
            ip("fd00::6"),
            ip("fd00::5"),
            ip("fdab:1::7"),
        ];
        // Seen elsewhere: the member's public address alone
        assert_eq!(
            admit(&at, Some(ip("203.0.113.9")), Some(ip("198.51.100.7"))),
            vec![ip("198.51.100.7")]
        );
        assert_eq!(admit(&at, None, None), vec![ip("198.51.100.7")]);
        // Behind the same public address: its LAN addresses too
        assert_eq!(
            admit(&at, Some(ip("198.51.100.7")), Some(ip("198.51.100.7"))),
            at
        );
    }

    #[test]
    fn what_a_member_sends_is_read_as_addresses_or_dropped() {
        let ips = ips_of(&[
            "198.51.100.7".into(),
            "::ffff:198.51.100.7".into(),
            "not an address".into(),
            "0.0.0.0".into(),
            "127.0.0.1".into(),
            "fe80::1".into(),
        ]);
        assert_eq!(ips, vec!["198.51.100.7".parse::<IpAddr>().unwrap()]);
        let peers = peers_of(&[
            "198.51.100.7:6881".into(),
            "[2001:db8::1]:6881".into(),
            "198.51.100.7:0".into(),
            "198.51.100.7".into(),
        ]);
        assert_eq!(
            peers,
            vec![
                "198.51.100.7:6881".parse::<SocketAddr>().unwrap(),
                "[2001:db8::1]:6881".parse().unwrap()
            ]
        );
        let many: Vec<String> = (1..=20).map(|i| format!("198.51.100.{i}")).collect();
        assert_eq!(ips_of(&many).len(), MAX_ADDRESSES);
    }
}
