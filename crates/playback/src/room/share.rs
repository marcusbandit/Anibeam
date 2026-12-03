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

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anibeam_downloads::{self as downloads, seed};
use anibeam_releases::stats;
use anibeam_room::proto::MemberId;

use super::Rooms;
use super::media::Offer;

/// The room's seed: which torrent, for which episode, the addresses it was
/// started to let in, and each member it seeds to with that member's own. A
/// member who leaves goes from `members` at once; their addresses leave the
/// allowlist at the next start.
pub struct Shared {
    pub seed: seed::Seed,
    pub hash: String,
    pub episode_key: String,
    pub allow: Vec<IpAddr>,
    pub members: HashMap<MemberId, Vec<IpAddr>>,
}

/// Numbers each seed's folder, so one stopping never clears the next one's.
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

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

/// Why the host runs no seed of its own for an ask (#1637), as its log says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSeed {
    /// The offer names no public torrent: nothing to seed.
    NoTorrent,
    /// The torrent is a private tracker's, never handed on.
    Private,
    /// No copy of the torrent was kept to seed from.
    NotKept,
    /// The member sent no address the seed could let in.
    NoAddress,
    /// A tracker still counts this many seeders.
    Seeders(u64),
    /// The host's file is not in its kept torrent.
    NotInTorrent,
    /// The seed did not start, or the room moved on while it did.
    NotStarted,
}

impl std::fmt::Display for NoSeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoSeed::NoTorrent => write!(f, "no public torrent to seed"),
            NoSeed::Private => write!(f, "the torrent is private"),
            NoSeed::NotKept => write!(f, "no copy of its torrent was kept"),
            NoSeed::NoAddress => write!(f, "no address of the member's to seed to"),
            NoSeed::Seeders(1) => write!(f, "the swarm has 1 seeder, no private seed"),
            NoSeed::Seeders(n) => write!(f, "the swarm has {n} seeders, no private seed"),
            NoSeed::NotInTorrent => write!(f, "the host's file is not in its kept torrent"),
            NoSeed::NotStarted => write!(f, "the seed did not start"),
        }
    }
}

/// How many seeders a tracker of the offered torrent still counts. A torrent
/// with no tracker, or trackers that do not answer, counts as none.
async fn seeders(rooms: &Arc<Rooms>, offer: &Offer) -> u64 {
    let Some(magnet) = &offer.magnet else {
        return 0;
    };
    let release = super::media::release(&offer.name, magnet);
    let scraped = stats::enrich(rooms.services.http.as_ref(), vec![release], SCRAPE_WAIT).await;
    scraped
        .first()
        .and_then(|r| r.seeders)
        .and_then(|n| u64::try_from(n).ok())
        .unwrap_or(0)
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
/// seed's addresses for the offer; why none runs when it does not.
pub async fn seed_for(
    rooms: &Arc<Rooms>,
    serial: u64,
    to: MemberId,
    path: &str,
    offer: &Offer,
    at: &[IpAddr],
    member_seen: Option<IpAddr>,
) -> Result<Vec<String>, NoSeed> {
    let Some(hash) = offer.hash.clone() else {
        return Err(NoSeed::NoTorrent);
    };
    if offer.magnet.is_none() {
        return Err(NoSeed::NoTorrent);
    }
    if at.is_empty() {
        return Err(NoSeed::NoAddress);
    }
    if downloads::kept::known_private(&rooms.services.paths, &hash) {
        return Err(NoSeed::Private);
    }
    let Some(torrent) = downloads::kept::read(&rooms.services, &hash) else {
        return Err(NoSeed::NotKept);
    };
    let host_seen = rooms.lock().as_ref().and_then(|a| a.seen);
    let allow = admit(at, host_seen, member_seen);
    if allow.is_empty() {
        return Err(NoSeed::NoAddress);
    }
    let fits = |a: &super::Active| {
        a.serial == serial
            && a.is_host()
            && a.episode
                .as_ref()
                .is_some_and(|e| e.episode_key == offer.episode_key)
    };
    let ours = |s: &Shared| s.hash == hash && s.episode_key == offer.episode_key;
    // The scrape runs outside the room's turn: only a first seed needs it, and
    // other asks should not wait on a tracker
    let running = rooms
        .lock()
        .as_ref()
        .is_some_and(|a| a.seed.as_ref().is_some_and(ours));
    if !running {
        let n = seeders(rooms, offer).await;
        if n > 0 {
            return Err(NoSeed::Seeders(n));
        }
    }
    let have = library_files(rooms, &hash);
    let Some(files) = seed::files_of(&torrent, &have) else {
        return Err(NoSeed::NotInTorrent);
    };
    let Some(mine) = files.iter().position(|f| {
        f.as_ref()
            .is_some_and(|p| p.as_path() == std::path::Path::new(path))
    }) else {
        return Err(NoSeed::NotInTorrent);
    };
    // The episode, and the files beside it whose pieces it shares at its ends
    let only: Vec<usize> = [mine.checked_sub(1), Some(mine), Some(mine + 1)]
        .into_iter()
        .flatten()
        .filter(|i| files.get(*i).is_some_and(|f| f.is_some()))
        .collect();
    let plan = |allow: Vec<IpAddr>, port: u16| seed::Plan {
        torrent: torrent.clone(),
        files: files.clone(),
        only: Some(only.clone()),
        need: Some(mine),
        within: CHECK_WAIT,
        allow,
        peers: Vec::new(),
        dir: PathBuf::from(&rooms.services.paths.cache_dir)
            .join("room-seeds")
            .join(format!(
                "{serial}-{}",
                NEXT_DIR.fetch_add(1, Ordering::Relaxed)
            )),
        port,
    };

    // One ask at a time decides the room's seed, so two at once cannot start two
    let _turn = rooms.seeding.lock().await;
    let old = {
        let mut slot = rooms.lock();
        let Some(a) = slot.as_mut().filter(|a| fits(a)) else {
            return Err(NoSeed::NotStarted);
        };
        if !a.seed.as_ref().is_some_and(ours) {
            a.seed = None;
        }
        // Let in already: told where the seed is
        if let Some(s) = a
            .seed
            .as_mut()
            .filter(|s| allow.iter().all(|ip| s.allow.contains(ip)))
        {
            s.members.insert(to, allow.clone());
            return Ok(reach(a.seen, s.seed.port()));
        }
        a.seed.take()
    };
    let started = match old {
        // Not let in yet: the seed starts again on its port, so the members on it
        // find it where it was, with everyone still here and this member
        Some(mut old) => {
            let port = old.seed.port();
            let before = old.allow.clone();
            let mut members = std::mem::take(&mut old.members);
            members.insert(to, allow.clone());
            let wanted = members
                .values()
                .fold(Vec::new(), |acc, ips| union(&acc, ips));
            old.seed.stop().await;
            match seed::start(plan(wanted.clone(), port)).await {
                Ok(seed) => Some((seed, wanted, members)),
                Err(e) => {
                    // The members on it keep their seed; this one is not let in
                    tracing::warn!("room: the room's seed did not take a new member: {e}");
                    members.remove(&to);
                    match seed::start(plan(before.clone(), port)).await {
                        Ok(seed) => {
                            let mut slot = rooms.lock();
                            if let Some(a) = slot.as_mut().filter(|a| fits(a)) {
                                a.seed = Some(Shared {
                                    seed,
                                    hash: hash.clone(),
                                    episode_key: offer.episode_key.clone(),
                                    allow: before,
                                    members,
                                });
                            }
                        }
                        Err(e) => tracing::warn!("room: the room's seed did not start again: {e}"),
                    }
                    return Err(NoSeed::NotStarted);
                }
            }
        }
        None => match seed::start(plan(allow.clone(), 0)).await {
            Ok(seed) => Some((seed, allow.clone(), HashMap::from([(to, allow.clone())]))),
            Err(e) => {
                tracing::warn!("room: the room's seed did not start: {e}");
                None
            }
        },
    };
    let Some((seed, allow, members)) = started else {
        return Err(NoSeed::NotStarted);
    };
    let port = seed.port();
    let mut slot = rooms.lock();
    // The room moved on while the seed started: nobody waits for it now
    let Some(a) = slot.as_mut().filter(|a| fits(a)) else {
        return Err(NoSeed::NotStarted);
    };
    a.seed = Some(Shared {
        seed,
        hash,
        episode_key: offer.episode_key.clone(),
        allow,
        members,
    });
    Ok(reach(a.seen, port))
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
