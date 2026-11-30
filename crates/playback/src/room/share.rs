//! The host seeds its own file to a member when the torrent's swarm is gone
//! (#1615).
//!
//! A member's ask carries the addresses it can be reached at: the one the
//! relay saw it connect from, and its own interfaces'. When the host's torrent
//! client no longer holds the torrent, the core kept its `.torrent`
//! (`downloads::kept`), and a scrape of its trackers finds no seeder, the host
//! starts a seed of its own (`downloads::seed`): no DHT, no
//! trackers, and an allowlist of the member's addresses, so nobody else can
//! reach it. The offer then carries the seed's addresses, and the member's
//! client is told to connect there.
//!
//! The seed is one for the room's episode, shared by everyone who asked
//! (#1621): its allowlist is all of them, so the members find each other
//! through it and swap pieces, and the host's upload is spent once rather
//! than once a member. librqbit reads the allowlist only at start, so a member
//! not on it yet restarts the seed on the same port with the longer list; the
//! members already on it reconnect there. It lasts until the host moves to
//! another episode or every member it seeds to has left.

use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use anibeam_downloads::{self as downloads, seed};
use anibeam_releases::stats;
use anibeam_room::proto::MemberId;

use super::Rooms;
use super::media::Offer;

/// The room's seed: which torrent, for which episode, who it lets in, and the
/// members it seeds to.
pub struct Shared {
    pub seed: seed::Seed,
    pub hash: String,
    pub episode_key: String,
    pub allow: Vec<IpAddr>,
    pub members: HashSet<MemberId>,
}

/// One ask at a time decides the seed, so two at once cannot start two.
static SEEDING: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(Default::default);

/// `a` with what `b` adds to it, in order.
pub fn union(a: &[IpAddr], b: &[IpAddr]) -> Vec<IpAddr> {
    let mut out = a.to_vec();
    for ip in b {
        if !out.contains(ip) {
            out.push(*ip);
        }
    }
    out
}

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

/// Seeds the host's file `path` to member `to` through the room's seed,
/// reachable only from the room's members' addresses, `at` among them, when the torrent is the host's to hand on and its swarm is gone. The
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
    let host_seen = rooms.lock().as_ref().and_then(|a| a.seen);
    let allow = admit(at, host_seen, member_seen);
    if allow.is_empty() {
        tracing::info!("room: no address of the member's to seed to");
        return Vec::new();
    }
    let _turn = SEEDING.lock().await;
    let fits = |a: &super::Active| {
        a.serial == serial
            && a.is_host()
            && a.episode
                .as_ref()
                .is_some_and(|e| e.episode_key == offer.episode_key)
    };
    // The room's seed of this episode, when one runs: a member it lets in
    // already is told where it is, and anyone else joins it
    let running = {
        let mut slot = rooms.lock();
        let Some(a) = slot.as_mut().filter(|a| fits(a)) else {
            return Vec::new();
        };
        let mine = a
            .seed
            .as_ref()
            .is_some_and(|s| s.hash == hash && s.episode_key == offer.episode_key);
        if !mine {
            a.seed = None;
        }
        if let Some(s) = a
            .seed
            .as_mut()
            .filter(|s| allow.iter().all(|ip| s.allow.contains(ip)))
        {
            s.members.insert(to);
            let port = s.seed.port();
            return reach(a.seen, port);
        }
        a.seed.take()
    };
    if running.is_none() && swarm_alive(rooms, offer).await {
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
        .join(format!("{serial}-{hash}"));
    // A seed that takes over keeps the port and lets in everyone it did
    let (port, allow, mut members) = match running {
        Some(old) => {
            let kept = (old.seed.port(), union(&old.allow, &allow), old.members);
            old.seed.stop().await;
            kept
        }
        None => (0, allow, HashSet::new()),
    };
    members.insert(to);
    let plan = |port: u16| seed::Plan {
        torrent: torrent.clone(),
        files: files.clone(),
        only: Some(only.clone()),
        need: Some(mine),
        within: CHECK_WAIT,
        allow: allow.clone(),
        peers: Vec::new(),
        dir: dir.clone(),
        port,
    };
    let mut started = seed::start(plan(port)).await;
    if started.is_err() && port != 0 {
        // Someone else took the port meanwhile: the members follow the offer's
        started = seed::start(plan(0)).await;
    }
    let seed = match started {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("room: the room's seed did not start: {e}");
            return Vec::new();
        }
    };
    let port = seed.port();
    let mut slot = rooms.lock();
    // The room moved on while the seed started: nobody waits for it now
    let Some(a) = slot.as_mut().filter(|a| fits(a)) else {
        return Vec::new();
    };
    a.seed = Some(Shared {
        seed,
        hash,
        episode_key: offer.episode_key.clone(),
        allow,
        members,
    });
    tracing::info!("room: seeding the host's file to the room, contained");
    reach(a.seen, port)
}

/// This machine's addresses at the seed's port, for the offer.
fn reach(seen: Option<IpAddr>, port: u16) -> Vec<String> {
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
    fn a_seed_that_takes_over_lets_in_everyone_the_last_one_did() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let first = vec![ip("198.51.100.7"), ip("2001:db8::1")];
        let next = vec![ip("2001:db8::1"), ip("203.0.113.9")];
        assert_eq!(
            union(&first, &next),
            vec![ip("198.51.100.7"), ip("2001:db8::1"), ip("203.0.113.9")]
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
