//! Tickets for the file routes (#558). A video player cannot sign each range
//! request it makes, so a paired device off the tailnet asks for a ticket to
//! one file with a signed request and plays it under `/t/<token>/`. A ticket
//! works only from the address that asked, answers as the profile the device
//! was answered as, opens that file's routes and nothing else, and lapses once
//! unused for `IDLE`. Unpairing the device ends its tickets with it.
//!
//! Tickets live in memory only: a restart ends them, and the device asks again.
//! Every step takes the time, so each rule is tested without a server.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anibeam_foundation::sync::recover;

use super::trust::canonical;

/// How long a ticket lasts unused. A paused episode longer than this needs a
/// new one, which the phone asks for when it opens the episode again.
pub const IDLE: Duration = Duration::from_secs(3600);
/// More tickets than this and the one unused longest goes, so a device that
/// asks over and over cannot grow the list without end.
const MOST: usize = 256;
struct Ticket {
    ip: IpAddr,
    profile: u64,
    /// The one file whose routes it opens.
    file: u64,
    /// The paired device's key, so unpairing it ends the ticket.
    key: String,
    used: Instant,
}

#[derive(Default)]
pub struct Tickets {
    all: Mutex<HashMap<String, Ticket>>,
}

impl Tickets {
    /// Keeps `token` for `file`, for the device with `key`, asking from `ip`,
    /// answered as `profile`. Lapsed tickets go first.
    pub fn issue(
        &self,
        token: String,
        ip: IpAddr,
        profile: u64,
        file: u64,
        key: &str,
        now: Instant,
    ) {
        let mut all = recover(&self.all);
        all.retain(|_, t| now.saturating_duration_since(t.used) < IDLE);
        while all.len() >= MOST {
            let Some(oldest) = all
                .iter()
                .min_by_key(|(_, t)| t.used)
                .map(|(token, _)| token.clone())
            else {
                break;
            };
            all.remove(&oldest);
        }
        all.insert(
            token,
            Ticket {
                ip: canonical(ip),
                profile,
                file,
                key: key.to_string(),
                used: now,
            },
        );
    }

    /// The profile a request for `path` with `token` from `ip` is answered
    /// as, when the ticket is good there now, opens `path`, and `paired` still
    /// holds its device's key. Using it keeps it alive for another `IDLE`.
    pub fn check(
        &self,
        token: &str,
        ip: IpAddr,
        path: &str,
        now: Instant,
        paired: impl Fn(&str) -> bool,
    ) -> Option<u64> {
        let mut all = recover(&self.all);
        let ticket = all.get_mut(token)?;
        if now.saturating_duration_since(ticket.used) >= IDLE || !paired(&ticket.key) {
            all.remove(token);
            return None;
        }
        if ticket.ip != canonical(ip) || !opens(path, ticket.file) {
            return None;
        }
        ticket.used = now;
        Some(ticket.profile)
    }

    /// Ends every ticket of the device with `key`.
    pub fn forget(&self, key: &str) {
        recover(&self.all).retain(|_, t| !t.key.eq_ignore_ascii_case(key));
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        recover(&self.all).len()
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

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    const PHONE: &str = "aa11";
    /// The route of file 7, the one every ticket here is for.
    const FILE: &str = "/api/v1/files/7";

    fn paired(key: &str) -> bool {
        key == PHONE
    }

    #[test]
    fn a_ticket_works_only_from_the_address_that_asked() {
        let t = Tickets::default();
        let now = Instant::now();
        t.issue("tok".into(), ip("192.168.1.20"), 1, 7, PHONE, now);
        assert_eq!(
            t.check("tok", ip("192.168.1.20"), FILE, now, paired),
            Some(1)
        );
        assert_eq!(
            t.check("tok", ip("::ffff:192.168.1.20"), FILE, now, paired),
            Some(1),
            "the same address mapped into IPv6"
        );
        assert_eq!(t.check("tok", ip("192.168.1.21"), FILE, now, paired), None);
        assert_eq!(t.check("tok", ip("100.64.0.2"), FILE, now, paired), None);
        // Tried from elsewhere, it still works where it was asked for.
        assert_eq!(
            t.check("tok", ip("192.168.1.20"), FILE, now, paired),
            Some(1)
        );
        assert_eq!(
            t.check("other", ip("192.168.1.20"), FILE, now, paired),
            None
        );
        assert_eq!(t.check("", ip("192.168.1.20"), FILE, now, paired), None);
    }

    #[test]
    fn a_ticket_answers_as_the_profile_it_was_given() {
        let t = Tickets::default();
        let now = Instant::now();
        t.issue("owner".into(), ip("192.168.1.20"), 1, 7, PHONE, now);
        t.issue("guest".into(), ip("192.168.1.20"), 4, 7, PHONE, now);
        assert_eq!(
            t.check("owner", ip("192.168.1.20"), FILE, now, paired),
            Some(1)
        );
        assert_eq!(
            t.check("guest", ip("192.168.1.20"), FILE, now, paired),
            Some(4)
        );
    }

    #[test]
    fn a_ticket_lapses_once_unused_for_the_idle_time_and_use_keeps_it() {
        let t = Tickets::default();
        let start = Instant::now();
        t.issue("tok".into(), ip("192.168.1.20"), 1, 7, PHONE, start);
        let almost = start + IDLE - Duration::from_secs(1);
        assert_eq!(
            t.check("tok", ip("192.168.1.20"), FILE, almost, paired),
            Some(1)
        );
        // Used just now, so it lasts another IDLE from here.
        let later = almost + IDLE - Duration::from_secs(1);
        assert_eq!(
            t.check("tok", ip("192.168.1.20"), FILE, later, paired),
            Some(1)
        );
        let lapsed = later + IDLE;
        assert_eq!(
            t.check("tok", ip("192.168.1.20"), FILE, lapsed, paired),
            None
        );
        assert_eq!(t.len(), 0, "a lapsed ticket is gone");
        // Lapsed tickets go when a new one is made, too.
        t.issue("a".into(), ip("192.168.1.20"), 1, 7, PHONE, start);
        t.issue("b".into(), ip("192.168.1.20"), 1, 7, PHONE, start + IDLE);
        assert_eq!(t.len(), 1);
    }

    #[test]
    fn unpairing_ends_a_devices_tickets() {
        let t = Tickets::default();
        let now = Instant::now();
        t.issue("tok".into(), ip("192.168.1.20"), 1, 7, PHONE, now);
        t.issue("tab".into(), ip("192.168.1.30"), 1, 7, "bb22", now);
        assert_eq!(
            t.check("tok", ip("192.168.1.20"), FILE, now, |_| false),
            None
        );
        assert_eq!(t.len(), 1);
        t.forget("BB22");
        assert_eq!(t.len(), 0);
    }

    #[test]
    fn the_list_keeps_the_newest_when_full() {
        let t = Tickets::default();
        let start = Instant::now();
        for n in 0..MOST + 5 {
            let at = start + Duration::from_millis(n as u64);
            t.issue(format!("t{n}"), ip("192.168.1.20"), 1, 7, PHONE, at);
        }
        assert_eq!(t.len(), MOST);
        let now = start + Duration::from_secs(1);
        assert_eq!(t.check("t0", ip("192.168.1.20"), FILE, now, paired), None);
        let newest = format!("t{}", MOST + 4);
        assert_eq!(
            t.check(&newest, ip("192.168.1.20"), FILE, now, paired),
            Some(1)
        );
    }

    #[test]
    fn a_ticket_opens_its_own_files_routes_and_nothing_else() {
        for path in [
            "/api/v1/files/7",
            "/api/v1/files/7/probe",
            "/api/v1/files/7/sidecars/0",
            "/api/v1/files/7/subtitles/1",
            "/api/v1/files/7/hls/720/index.m3u8",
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
        t.issue("tok".into(), ip("192.168.1.20"), 1, 7, PHONE, now);
        let phone = ip("192.168.1.20");
        assert_eq!(
            t.check("tok", phone, "/api/v1/files/7/probe", now, paired),
            Some(1)
        );
        assert_eq!(t.check("tok", phone, "/api/v1/files/8", now, paired), None);
        assert_eq!(t.check("tok", phone, "/api/v1/files/70", now, paired), None);
        assert_eq!(t.check("tok", phone, "/api/v1/snapshot", now, paired), None);
        // Refused for another file, it still opens its own.
        assert_eq!(t.check("tok", phone, FILE, now, paired), Some(1));
    }
}
