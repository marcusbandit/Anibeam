//! The pace of every endpoint fetch: a gap between requests to one host, the larger of the
//! core's `FLOOR` and the gap a definition's `rate` asks for, on top of everything the core
//! already does (`net::front`'s gate). It can only slow requests down. The slots are kept per
//! host for the whole process, so two endpoints on one site, two searches in a row and a feed
//! read again after its search share one budget.
//!
//! Endpoints are not in `net::limiter`: that budgets a fixed set of metadata providers known
//! at build time, where an endpoint is any host a person's repo or their own hand supplies.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use anibeam_foundation::sync::recover;
use anibeam_net::{BoxFuture, Http, HttpError, HttpRequest, HttpResponse};

/// The least gap between two requests to one endpoint host, whatever its definition says
/// or when it has none: `net::front`'s gap, which keeps a front's edge answering (#135). A
/// person's own server (localhost, a home-network address) has no floor, only its rate.
pub const FLOOR: Duration = anibeam_net::front::GAP;

/// A host on this machine or the home network, a person's own Jackett or Prowlarr.
fn is_own_host(host: &str) -> bool {
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    match host.trim_matches(['[', ']']).parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(std::net::IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unique_local(),
        Err(_) => false,
    }
}

/// Host to the earliest moment its next request may start.
static NEXT: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

/// Host to the requests waiting for it, first come first: each takes its slot in turn.
static WAITING: LazyLock<Mutex<HashMap<String, VecDeque<u64>>>> = LazyLock::new(Default::default);
static TICKETS: AtomicU64 = AtomicU64::new(0);

/// A place in a host's line, given up when the request is dropped.
struct Ticket {
    host: String,
    id: u64,
}

impl Ticket {
    fn take(host: &str) -> Ticket {
        let id = TICKETS.fetch_add(1, Ordering::Relaxed);
        recover(&WAITING)
            .entry(host.to_string())
            .or_default()
            .push_back(id);
        Ticket {
            host: host.to_string(),
            id,
        }
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        let mut waiting = recover(&WAITING);
        if let Some(line) = waiting.get_mut(&self.host) {
            line.retain(|id| *id != self.id);
            if line.is_empty() {
                waiting.remove(&self.host);
            }
        }
    }
}

/// How often one behind in a host's line looks again once the slot is free.
const BEHIND: Duration = Duration::from_millis(5);

pub struct Paced {
    inner: Arc<dyn Http>,
    gaps: HashMap<String, Duration>,
}

impl Paced {
    pub fn new(inner: Arc<dyn Http>, gaps: Vec<(String, Duration)>) -> Paced {
        let mut map: HashMap<String, Duration> = HashMap::new();
        for (host, gap) in gaps {
            // Two definitions on one host: the slower one sets the pace.
            let slot = map.entry(host).or_default();
            *slot = (*slot).max(gap);
        }
        Paced { inner, gaps: map }
    }

    /// A request to `url`'s host that went out another way (anirss's own search) takes its
    /// slot here too, so the next one through this client waits its gap after it.
    pub fn passed(&self, url: &str) {
        self.book(&super::index::host_of(url), Instant::now());
    }

    /// Waits for a slot on `url`'s host and takes it, for a request about to go out another
    /// way (anirss's own search).
    ///
    /// Requests to one host take their slots in the order they asked. The slot is taken once
    /// the wait is over, so a request dropped while it waits leaves none behind, and its place
    /// in the line goes with it.
    pub async fn turn(&self, url: &str) {
        let host = super::index::host_of(url);
        // A host with no gap, a person's own indexer, never makes anyone wait, so its
        // requests go out together rather than through the line.
        if self.gap(&host).is_zero() {
            return;
        }
        let ticket = Ticket::take(&host);
        while let Err(wait) = self.take(&ticket, Instant::now()) {
            tokio::time::sleep(wait).await;
        }
    }

    /// Takes the slot of `ticket`'s host at `now` when it is first in line, or says how long
    /// to wait before looking again.
    fn take(&self, ticket: &Ticket, now: Instant) -> Result<(), Duration> {
        let host = ticket.host.as_str();
        let mut waiting = recover(&WAITING);
        let first = waiting
            .get(host)
            .and_then(|line| line.front())
            .is_none_or(|id| *id == ticket.id);
        let mut next = recover(&NEXT);
        let free = next.get(host).copied().filter(|free| *free > now);
        if !first {
            return Err(free.map_or(BEHIND, |free| (free - now).max(BEHIND)));
        }
        match free {
            Some(free) => Err(free - now),
            None => {
                next.insert(host.to_string(), now + self.gap(host));
                if let Some(line) = waiting.get_mut(host) {
                    line.retain(|id| *id != ticket.id);
                }
                Ok(())
            }
        }
    }

    fn gap(&self, host: &str) -> Duration {
        let floor = if is_own_host(host) {
            Duration::ZERO
        } else {
            FLOOR
        };
        self.gaps.get(host).copied().unwrap_or_default().max(floor)
    }

    /// How long a request to `host` at `now` waits, and books its slot.
    fn book(&self, host: &str, now: Instant) -> Duration {
        let gap = self.gap(host);
        let mut next = recover(&NEXT);
        let start = next.get(host).copied().unwrap_or(now).max(now);
        next.insert(host.to_string(), start + gap);
        start - now
    }
}

impl Http for Paced {
    fn send(&self, req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
        Box::pin(async move {
            self.turn(&req.url).await;
            self.inner.send_endpoint(req).await
        })
    }

    fn set_fronts(&self, fronts: Vec<(String, String)>) {
        self.inner.set_fronts(fronts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_net::FakeHttp;

    /// Says which door a request came in by.
    #[derive(Default)]
    struct Doors(std::sync::Mutex<Vec<&'static str>>);

    impl Http for Doors {
        fn send(&self, _req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
            self.0.lock().unwrap().push("send");
            Box::pin(async {
                Err(HttpError {
                    message: "none".into(),
                })
            })
        }

        fn send_endpoint(
            &self,
            _req: HttpRequest,
        ) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
            self.0.lock().unwrap().push("endpoint");
            Box::pin(async {
                Err(HttpError {
                    message: "none".into(),
                })
            })
        }
    }

    #[tokio::test]
    async fn an_endpoint_request_goes_out_as_one_so_only_it_can_be_fronted() {
        let doors = Arc::new(Doors::default());
        let paced = Paced::new(doors.clone(), Vec::new());
        let _ = paced.send(HttpRequest::get("http://localhost:1/x")).await;
        assert_eq!(*doors.0.lock().unwrap(), ["endpoint"]);
    }

    #[tokio::test]
    async fn waiters_on_one_host_go_out_in_the_order_they_came() {
        let host = "127.0.0.9";
        let gap = Duration::from_millis(200);
        let p = Arc::new(Paced::new(FakeHttp::new(), vec![(host.into(), gap)]));
        let order = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut waiters = Vec::new();
        for i in 0..5 {
            let (p, order) = (p.clone(), order.clone());
            waiters.push(tokio::spawn(async move {
                p.turn("http://127.0.0.9/order").await;
                order.lock().unwrap().push(i);
            }));
            tokio::task::yield_now().await;
        }
        for w in waiters {
            w.await.unwrap();
        }
        assert_eq!(*order.lock().unwrap(), [0, 1, 2, 3, 4]);
    }

    #[tokio::test]
    async fn a_waiter_dropped_from_the_line_holds_up_nobody() {
        let host = "127.0.0.10";
        let gap = Duration::from_millis(200);
        let p = Arc::new(Paced::new(FakeHttp::new(), vec![(host.into(), gap)]));
        p.turn("http://127.0.0.10/a").await;
        let dropped = tokio::time::timeout(Duration::from_millis(5), p.turn("http://127.0.0.10/b"));
        assert!(dropped.await.is_err());
        let started = Instant::now();
        p.turn("http://127.0.0.10/c").await;
        // Held up by the dropped waiter, c would go out a whole gap later.
        assert!(started.elapsed() < gap * 3 / 2);
    }

    #[tokio::test]
    async fn requests_to_an_own_host_go_out_together() {
        let p = Paced::new(FakeHttp::new(), Vec::new());
        let started = Instant::now();
        for i in 0..20 {
            p.turn(&format!("http://127.0.0.11/{i}")).await;
        }
        assert!(started.elapsed() < BEHIND * 4);
    }

    #[test]
    fn a_paced_host_books_one_slot_after_another() {
        let host = "pace-test-a.example";
        let p = Paced::new(FakeHttp::new(), vec![(host.into(), Duration::from_secs(2))]);
        let now = Instant::now();
        assert_eq!(p.book(host, now), Duration::ZERO);
        assert_eq!(p.book(host, now), Duration::from_secs(2));
        assert_eq!(p.book(host, now), Duration::from_secs(4));
        assert_eq!(p.book("pace-test-other.example", now), Duration::ZERO);
    }

    #[test]
    fn a_host_with_no_rate_still_waits_the_floor() {
        let host = "pace-test-c.example";
        let p = Paced::new(FakeHttp::new(), Vec::new());
        let now = Instant::now();
        assert_eq!(p.book(host, now), Duration::ZERO);
        assert_eq!(p.book(host, now), FLOOR);
        assert_eq!(p.book(host, now + FLOOR * 3), Duration::ZERO);
    }

    #[test]
    fn a_persons_own_server_waits_only_its_rate() {
        let p = Paced::new(
            FakeHttp::new(),
            vec![("192.168.1.10".into(), Duration::from_secs(2))],
        );
        let now = Instant::now();
        for host in ["localhost", "127.0.0.1", "10.0.0.5", "[::1]"] {
            p.book(host, now);
            assert_eq!(p.book(host, now), Duration::ZERO, "{host}");
        }
        p.book("192.168.1.10", now);
        assert_eq!(p.book("192.168.1.10", now), Duration::from_secs(2));
        assert!(!is_own_host("8.8.8.8") && !is_own_host("tracker.example"));
    }

    #[test]
    fn a_rate_faster_than_the_floor_is_held_to_it_and_a_slower_one_wins() {
        let (fast, slow) = ("pace-test-d.example", "pace-test-e.example");
        let p = Paced::new(
            FakeHttp::new(),
            vec![(fast.into(), FLOOR / 4), (slow.into(), FLOOR * 6)],
        );
        let now = Instant::now();
        p.book(fast, now);
        assert_eq!(p.book(fast, now), FLOOR);
        p.book(slow, now);
        assert_eq!(p.book(slow, now), FLOOR * 6);
    }

    #[test]
    fn a_request_that_went_out_another_way_holds_back_the_next() {
        let url = "https://pace-test-f.example/?page=rss&q=x";
        let p = Paced::new(FakeHttp::new(), Vec::new());
        p.passed(url);
        let wait = p.book("pace-test-f.example", Instant::now());
        assert!(wait > Duration::ZERO && wait <= FLOOR, "{wait:?}");
    }

    #[test]
    fn the_slower_of_two_rates_on_one_host_wins() {
        let host = "pace-test-b.example";
        let p = Paced::new(
            FakeHttp::new(),
            vec![
                (host.into(), Duration::from_secs(1)),
                (host.into(), Duration::from_secs(3)),
            ],
        );
        let now = Instant::now();
        p.book(host, now);
        assert_eq!(p.book(host, now), Duration::from_secs(3));
    }

    #[test]
    fn a_request_that_never_goes_out_leaves_no_slot_behind() {
        let host = "pace-test-unsent.example";
        let p = Paced::new(FakeHttp::new(), vec![(host.into(), Duration::from_secs(2))]);
        let now = Instant::now();
        assert_eq!(p.take(&Ticket::take(host), now), Ok(()));
        // Each waits, then is dropped with its place in the line
        for _ in 0..8 {
            assert_eq!(
                p.take(&Ticket::take(host), now),
                Err(Duration::from_secs(2))
            );
        }
        let last = Ticket::take(host);
        assert_eq!(p.take(&last, now + Duration::from_secs(2)), Ok(()));
    }
}
