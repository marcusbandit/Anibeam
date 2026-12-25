//! Tickets for the file routes (#558). A video player cannot sign each range
//! request it makes, so a paired device off the tailnet asks for a ticket to
//! one file with a signed request and plays it under `/t/<token>/`. A ticket
//! works only from the address that asked, answers as the profile the device
//! was answered as, opens that file's routes and nothing else, lapses once
//! unused for `IDLE` with the episode closed, and never outlives `LASTS`. It is good only while the
//! device stays paired and switched on.
//!
//! The token itself says all of that, under a MAC only this machine's key can
//! make, so the headless service and the window that takes over from it read
//! each other's tickets and an episode plays on across the two. Only when a
//! ticket was last used is kept in memory, so one that lapsed unused can work
//! again after such a change, up to `LASTS`. Every step takes the time, so
//! each rule is tested without a server.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam_foundation::sync::recover;
use anibeam_host_api::proof;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use super::addr;
use super::trust::canonical;

/// How long a ticket lasts unused once its episode is closed. A paused one
/// keeps its session open here, and its ticket with it: a converted episode
/// comes in short pieces, so nothing else shows that it is still wanted.
pub const IDLE: Duration = Duration::from_secs(3600);
/// How long a ticket lasts however much it is used, in seconds.
pub const LASTS: i64 = 24 * 3600;
/// More uses than this remembered at once and the one unused longest goes, so
/// a device that asks over and over cannot grow the list without end.
const MOST: usize = 1024;

const SALT: usize = 16;
const CLAIMS: usize = 8 + 8 + 8 + 32 + 16 + SALT;
const MAC: usize = 32;

/// What a token says.
struct Claims {
    file: u64,
    profile: u64,
    /// When it was made, Unix seconds.
    made: i64,
    /// The paired device's public key.
    key: [u8; 32],
    /// Where it was asked from ([`place`]).
    place: [u8; 16],
}

impl Claims {
    fn bytes(&self, salt: [u8; SALT]) -> Vec<u8> {
        let mut out = Vec::with_capacity(CLAIMS + MAC);
        out.extend(self.file.to_be_bytes());
        out.extend(self.profile.to_be_bytes());
        out.extend(self.made.to_be_bytes());
        out.extend(self.key);
        out.extend(self.place);
        out.extend(salt);
        out
    }

    fn read(bytes: &[u8]) -> Option<Claims> {
        let (file, rest) = bytes.split_first_chunk::<8>()?;
        let (profile, rest) = rest.split_first_chunk::<8>()?;
        let (made, rest) = rest.split_first_chunk::<8>()?;
        let (key, rest) = rest.split_first_chunk::<32>()?;
        let (place, _) = rest.split_first_chunk::<16>()?;
        Some(Claims {
            file: u64::from_be_bytes(*file),
            profile: u64::from_be_bytes(*profile),
            made: i64::from_be_bytes(*made),
            key: *key,
            place: *place,
        })
    }
}

/// The address a ticket is bound to. A home IPv6 address counts as its /64:
/// phones change the rest of it by themselves, in the middle of an episode.
fn place(ip: IpAddr) -> [u8; 16] {
    let ip = canonical(ip);
    match ip {
        IpAddr::V4(v4) => v4.to_ipv6_mapped().octets(),
        IpAddr::V6(v6) if addr::is_home(&ip) => {
            let [a, b, c, d, ..] = v6.segments();
            Ipv6Addr::new(a, b, c, d, 0, 0, 0, 0).octets()
        }
        IpAddr::V6(v6) => v6.octets(),
    }
}

/// The MAC over a token's claims, under a key of its own made from this
/// machine's device key.
fn mac(seed: &[u8; 32], claims: &[u8]) -> Hmac<Sha256> {
    let secret = Sha256::new()
        .chain_update(b"anibeam ticket secret v1\n")
        .chain_update(seed)
        .finalize();
    let mut mac =
        <Hmac<Sha256> as KeyInit>::new_from_slice(&secret).expect("HMAC takes a key of any length");
    mac.update(claims);
    mac
}

/// How a ticket was used here.
struct Use {
    /// Answers under it still being sent.
    open: usize,
    used: Instant,
    made: i64,
}

type Uses = Arc<Mutex<HashMap<String, Use>>>;

/// A ticket's answer being sent. The ticket does not lapse while this is
/// held, however long the player reads one answer, and `IDLE` counts from its
/// end.
pub struct InUse {
    token: String,
    uses: Uses,
}

impl Drop for InUse {
    fn drop(&mut self) {
        if let Some(u) = recover(&self.uses).get_mut(&self.token) {
            u.open = u.open.saturating_sub(1);
            u.used = u.used.max(Instant::now());
        }
    }
}

#[derive(Default)]
pub struct Tickets {
    uses: Uses,
}

/// What a ticket is made for.
pub struct Asked<'a> {
    pub file: u64,
    pub profile: u64,
    /// The paired device's public key, in hex.
    pub key: &'a str,
    pub ip: IpAddr,
}

impl Tickets {
    /// A token for what was `asked`, under the device key with `seed`. None
    /// when the device's key is not one.
    pub fn issue(
        &self,
        seed: &[u8; 32],
        asked: &Asked,
        salt: [u8; SALT],
        now: Instant,
        now_secs: i64,
    ) -> Option<String> {
        let claims = Claims {
            file: asked.file,
            profile: asked.profile,
            made: now_secs,
            key: proof::unhex(asked.key)?,
            place: place(asked.ip),
        }
        .bytes(salt);
        let code = mac(seed, &claims).finalize().into_bytes();
        let token = format!("{}{}", proof::hex(&claims), proof::hex(&code));
        self.note(&token, now_secs, now, now_secs);
        Some(token)
    }

    /// Starts remembering `token`'s use, and lets go of what no longer
    /// matters: tickets past `LASTS`, and the longest unused when full.
    fn note(&self, token: &str, made: i64, now: Instant, now_secs: i64) {
        let mut uses = recover(&self.uses);
        uses.retain(|_, u| u.open > 0 || now_secs.saturating_sub(u.made) < LASTS);
        while uses.len() >= MOST {
            let Some(oldest) = uses
                .iter()
                .filter(|(_, u)| u.open == 0)
                .min_by_key(|(_, u)| u.used)
                .map(|(token, _)| token.clone())
            else {
                break;
            };
            uses.remove(&oldest);
        }
        uses.entry(token.to_string()).or_insert(Use {
            open: 0,
            used: now,
            made,
        });
    }

    /// The profile a request for `path` with `token` from `ip` is answered
    /// as, when the ticket is good there now, opens `path`, and `may` still
    /// lets its device in. `is_open` says whether the profile still has the file
    /// open, asked only about a ticket long unused. Beside the profile comes the
    /// device's key, and what to keep until the answer is sent.
    #[allow(clippy::too_many_arguments)]
    pub fn check(
        &self,
        seed: &[u8; 32],
        token: &str,
        ip: IpAddr,
        path: &str,
        now: Instant,
        now_secs: i64,
        may: impl Fn(&str) -> bool,
        is_open: impl Fn(u64, u64) -> bool,
    ) -> Option<(u64, String, InUse)> {
        // One spelling per token, or each would lapse on its own.
        let token = token.to_ascii_lowercase();
        let bytes = proof::unhex::<{ CLAIMS + MAC }>(&token)?;
        let (claimed, code) = bytes.split_at(CLAIMS);
        mac(seed, claimed).verify_slice(code).ok()?;
        let ticket = Claims::read(claimed)?;
        // A clock set back a little is no reason to stop an episode.
        let age = now_secs.saturating_sub(ticket.made);
        if !(-proof::FRESH_FOR..LASTS).contains(&age)
            || ticket.place != place(ip)
            || !opens(path, ticket.file)
            || !may(&proof::hex(&ticket.key))
        {
            return None;
        }
        if !recover(&self.uses).contains_key(&token) {
            self.note(&token, ticket.made, now, now_secs);
        }
        let mut uses = recover(&self.uses);
        let u = uses.get_mut(&token)?;
        if u.open == 0
            && now.saturating_duration_since(u.used) >= IDLE
            && !is_open(ticket.profile, ticket.file)
        {
            return None;
        }
        u.open += 1;
        u.used = u.used.max(now);
        drop(uses);
        Some((
            ticket.profile,
            proof::hex(&ticket.key),
            InUse {
                token,
                uses: self.uses.clone(),
            },
        ))
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        recover(&self.uses).len()
    }
}

/// Whether a ticket to `file` opens `path`: that file's own route or one
/// under it, with no step out of it.
pub fn opens(path: &str, file: u64) -> bool {
    let own = anibeam_host_api::file_path(file);
    let under = path
        .strip_prefix(own.as_str())
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    under && !path.split('/').any(|part| part == ".." || part == ".")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: [u8; 32] = [9; 32];
    const NOW: i64 = 1_800_000_000;
    /// The route of file 7, the one every ticket here is for.
    const FILE: &str = "/api/v1/files/7";
    const PHONE: &str = "192.168.1.20";

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn key() -> String {
        "aa".repeat(32)
    }

    fn issue(t: &Tickets, from: &str, profile: u64, salt: u8, now: Instant) -> String {
        let key = key();
        let asked = Asked {
            file: 7,
            profile,
            key: &key,
            ip: ip(from),
        };
        t.issue(&SEED, &asked, [salt; SALT], now, NOW).unwrap()
    }

    /// The profile `token` is answered as, its answer sent at once.
    fn check(t: &Tickets, token: &str, from: &str, path: &str, now: Instant) -> Option<u64> {
        t.check(
            &SEED,
            token,
            ip(from),
            path,
            now,
            NOW,
            |k| k == key(),
            |_, _| false,
        )
        .map(|(profile, ..)| profile)
    }

    #[test]
    fn a_ticket_works_only_from_the_address_that_asked() {
        let t = Tickets::default();
        let now = Instant::now();
        let tok = issue(&t, PHONE, 1, 1, now);
        assert_eq!(check(&t, &tok, PHONE, FILE, now), Some(1));
        assert_eq!(
            check(&t, &tok, "::ffff:192.168.1.20", FILE, now),
            Some(1),
            "the same address mapped into IPv6"
        );
        assert_eq!(check(&t, &tok, "192.168.1.21", FILE, now), None);
        assert_eq!(check(&t, &tok, "100.64.0.2", FILE, now), None);
        // Tried from elsewhere, it still works where it was asked for.
        assert_eq!(check(&t, &tok, PHONE, FILE, now), Some(1));
        assert_eq!(check(&t, "", PHONE, FILE, now), None);
    }

    #[test]
    fn a_home_ipv6_address_may_change_within_its_network() {
        let t = Tickets::default();
        let now = Instant::now();
        let tok = issue(&t, "fd12:3456:789a:1::5", 1, 1, now);
        assert_eq!(
            check(&t, &tok, "fd12:3456:789a:1:ab::9", FILE, now),
            Some(1)
        );
        assert_eq!(check(&t, &tok, "fd12:3456:789a:2::5", FILE, now), None);
        // A tailnet or public address is one device's own.
        let tailnet = |n: u16| Ipv6Addr::new(0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, n).to_string();
        let tok = issue(&t, &tailnet(5), 1, 2, now);
        assert_eq!(check(&t, &tok, &tailnet(6), FILE, now), None);
        let tok = issue(&t, "2001:db8::5", 1, 3, now);
        assert_eq!(check(&t, &tok, "2001:db8::6", FILE, now), None);
    }

    #[test]
    fn a_changed_or_foreign_token_opens_nothing() {
        let t = Tickets::default();
        let now = Instant::now();
        let tok = issue(&t, PHONE, 4, 1, now);
        // Every byte is under the MAC: the file, the profile, all of it.
        for at in (0..tok.len()).step_by(2) {
            let mut bad = tok.clone();
            let flipped = if &tok[at..=at] == "0" { "1" } else { "0" };
            bad.replace_range(at..=at, flipped);
            assert_eq!(check(&t, &bad, PHONE, FILE, now), None, "at {at}");
        }
        // Another machine's key does not read it.
        let other = t.check(
            &[8; 32],
            &tok,
            ip(PHONE),
            FILE,
            now,
            NOW,
            |_| true,
            |_, _| false,
        );
        assert!(other.is_none());
        assert_eq!(check(&t, &tok, PHONE, FILE, now), Some(4));
    }

    #[test]
    fn a_ticket_lapses_once_unused_for_the_idle_time_and_use_keeps_it() {
        let t = Tickets::default();
        let start = Instant::now();
        let tok = issue(&t, PHONE, 1, 1, start);
        let almost = start + IDLE - Duration::from_secs(1);
        assert_eq!(check(&t, &tok, PHONE, FILE, almost), Some(1));
        // Used just now, so it lasts another IDLE from here.
        let later = almost + IDLE - Duration::from_secs(1);
        assert_eq!(check(&t, &tok, PHONE, FILE, later), Some(1));
        let lapsed = later + IDLE;
        assert_eq!(check(&t, &tok, PHONE, FILE, lapsed), None);
        assert_eq!(check(&t, &tok, PHONE, FILE, lapsed), None, "and stays so");
    }

    #[test]
    fn one_long_answer_keeps_its_ticket() {
        let t = Tickets::default();
        let start = Instant::now();
        let tok = issue(&t, PHONE, 1, 1, start);
        let playing = t
            .check(
                &SEED,
                &tok,
                ip(PHONE),
                FILE,
                start,
                NOW,
                |_| true,
                |_, _| false,
            )
            .unwrap();
        // The player reads the film as one request and seeks only near its end.
        let end = start + IDLE * 2;
        assert_eq!(check(&t, &tok, PHONE, FILE, end), Some(1));
        drop(playing);
        assert_eq!(check(&t, &tok, PHONE, FILE, end + IDLE), None);
    }

    #[test]
    fn a_ticket_waits_for_an_episode_left_paused_but_not_past_its_day() {
        let t = Tickets::default();
        let start = Instant::now();
        let tok = issue(&t, PHONE, 4, 1, start);
        let long = start + IDLE * 5;
        let at = |secs: i64, open: bool| {
            let is_open = |profile, file| open && (profile, file) == (4, 7);
            t.check(
                &SEED,
                &tok,
                ip(PHONE),
                FILE,
                long,
                NOW + secs,
                |_| true,
                is_open,
            )
            .is_some()
        };
        assert!(!at(0, false), "closed, it lapsed long ago");
        assert!(!at(LASTS, true));
        assert!(at(0, true));
        assert!(at(0, false), "and it is in use again");
    }

    #[test]
    fn a_ticket_ends_after_a_day_however_much_it_is_used() {
        let t = Tickets::default();
        let now = Instant::now();
        let tok = issue(&t, PHONE, 1, 1, now);
        let at = |secs: i64| {
            t.check(
                &SEED,
                &tok,
                ip(PHONE),
                FILE,
                now,
                NOW + secs,
                |_| true,
                |_, _| false,
            )
            .is_some()
        };
        assert!(at(LASTS - 1));
        assert!(!at(LASTS));
        assert!(at(-10), "the clock was set back a little");
        assert!(!at(-3600));
    }

    #[test]
    fn the_next_core_reads_the_last_ones_tickets() {
        let service = Tickets::default();
        let now = Instant::now();
        let tok = issue(&service, PHONE, 4, 1, now);
        let window = Tickets::default();
        assert_eq!(check(&window, &tok, PHONE, FILE, now), Some(4));
        let lapsed = now + IDLE + Duration::from_secs(60);
        assert_eq!(check(&window, &tok, PHONE, FILE, lapsed), None);
    }

    #[test]
    fn a_device_no_longer_let_in_has_no_tickets() {
        let t = Tickets::default();
        let now = Instant::now();
        let tok = issue(&t, PHONE, 1, 1, now);
        let refused = t.check(
            &SEED,
            &tok,
            ip(PHONE),
            FILE,
            now,
            NOW,
            |_| false,
            |_, _| false,
        );
        assert!(refused.is_none());
    }

    #[test]
    fn the_list_of_uses_stays_short() {
        let t = Tickets::default();
        let start = Instant::now();
        let key = key();
        for n in 0..MOST + 5 {
            let mut salt = [0; SALT];
            salt[..8].copy_from_slice(&(n as u64).to_be_bytes());
            let asked = Asked {
                file: 7,
                profile: 1,
                key: &key,
                ip: ip(PHONE),
            };
            let at = start + Duration::from_millis(n as u64);
            t.issue(&SEED, &asked, salt, at, NOW).unwrap();
        }
        assert_eq!(t.len(), MOST);
        // Uses of tickets past their day go with the next one made.
        let asked = Asked {
            file: 7,
            profile: 1,
            key: &key,
            ip: ip(PHONE),
        };
        t.issue(&SEED, &asked, [1; SALT], start, NOW + LASTS)
            .unwrap();
        assert_eq!(t.len(), 1);
    }

    #[test]
    fn a_ticket_opens_its_own_files_routes_and_nothing_else() {
        for path in [
            "/api/v1/files/7",
            "/api/v1/files/7/probe",
            "/api/v1/files/7/sidecars/0",
            "/api/v1/files/7/subtitles/1",
            "/api/v1/files/7/hls/720/index.m3u8",
            "/api/v1/files/7/cast/index.m3u8",
            "/api/v1/files/7/hls/720/seg3.ts",
        ] {
            assert!(opens(path, 7), "{path}");
        }
        for path in [
            // Another file, including ones whose id starts the same.
            "/api/v1/files/8",
            "/api/v1/files/70",
            "/api/v1/files/77/probe",
            "/api/v1/files/8/hls/720/index.m3u8",
            "/api/v1/hello",
            "/api/v1/snapshot",
            "/api/v1/call",
            "/api/v1/tickets",
            "/api/v1/posters/3",
            "/api/v1/sessions/1/skip",
            "/api/v1/files",
            "/api/v1/files/",
            "/api/v1/files/7/../8",
            "/api/v1/files/7/../../snapshot",
            "/api/v1/files/7/./probe",
            "/",
            "",
        ] {
            assert!(!opens(path, 7), "{path}");
        }
    }

    #[test]
    fn a_ticket_refuses_another_files_routes() {
        let t = Tickets::default();
        let now = Instant::now();
        let tok = issue(&t, PHONE, 1, 1, now);
        let at = |path: &str| check(&t, &tok, PHONE, path, now);
        assert_eq!(at("/api/v1/files/7/probe"), Some(1));
        for path in ["/api/v1/files/8", "/api/v1/files/70", "/api/v1/snapshot"] {
            assert_eq!(at(path), None, "{path}");
        }
        // Refused for another file, it still opens its own.
        assert_eq!(at(FILE), Some(1));
    }
}
