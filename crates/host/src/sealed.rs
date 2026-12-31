//! The home network's listeners, which answer over TLS only (#1811).
//!
//! Anyone on a home network can read and change what crosses it, so there the host speaks
//! TLS 1.3 with its device key as its identity (`anibeam_host_api::tls`), the key the
//! devices it paired with pinned. Each connection's first byte decides: a TLS handshake
//! goes on, and anything else is a client speaking plain HTTP, which hears one refusal
//! that says to update Anibeam there and nothing more. The routes behind it are the same
//! as on the tailnet, and judge each request the same way.

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::{AbortHandle, Id, JoinSet};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;

use anibeam_host_api::tls::HANDSHAKE;

/// How long a connection may take to send its first byte and finish its handshake, or to
/// send its plain request and hear the refusal.
const GREET_FOR: Duration = Duration::from_secs(10);
/// How many handshakes run at once. Past that the oldest one still waiting is dropped,
/// so a flood of silent connections cannot keep a quick one out.
const GREETING_MAX: usize = 64;
/// How many of those one device ([`source`]) may have waiting. Past that its own oldest
/// is dropped, so it can neither take every slot nor be refused a new one.
const GREETING_PER_SOURCE: usize = 8;
/// The most of a plain request read before its refusal is sent.
const PLAIN_MAX: usize = 16 * 1024;

pub use tokio_rustls::rustls::ServerConfig;

/// One connection out of [`Sealed`].
pub type Io = TlsStream<TcpStream>;

/// A TCP listener whose connections come out of a finished TLS handshake.
pub struct Sealed {
    tcp: TcpListener,
    acceptor: TlsAcceptor,
    greeting: JoinSet<Option<(TlsStream<TcpStream>, SocketAddr)>>,
    /// Each waiting handshake, to drop it when its slot goes to a newer one.
    handles: HashMap<Id, AbortHandle>,
    slots: Slots<Id>,
}

impl Sealed {
    pub fn new(tcp: TcpListener, config: Arc<ServerConfig>) -> Sealed {
        Sealed {
            tcp,
            acceptor: TlsAcceptor::from(config),
            greeting: JoinSet::new(),
            handles: HashMap::new(),
            slots: Slots::new(GREETING_PER_SOURCE, GREETING_MAX),
        }
    }

    /// Starts the handshake of `tcp`, dropping what its slot takes from older ones.
    fn greet(&mut self, tcp: TcpStream, from: SocketAddr) {
        let source = source(from.ip(), tcp.local_addr().ok().map(|a| a.ip()));
        let handle = self.greeting.spawn(greet(tcp, from, self.acceptor.clone()));
        for dropped in self.slots.admit(source, handle.id()) {
            if let Some(old) = self.handles.remove(&dropped) {
                old.abort();
            }
        }
        self.handles.insert(handle.id(), handle);
    }

    /// Counts the handshake `id` as no longer waiting.
    fn done(&mut self, id: Id) {
        self.handles.remove(&id);
        self.slots.done(id);
    }
}

/// Who a connection from `ip` to `local` counts as. An IPv4 address is itself. An IPv6
/// address on the listener's own /64 is itself too, as every device on the home network
/// shares that prefix; from anywhere else it is its /64, which one device can fill with
/// as many addresses as it likes.
fn source(ip: IpAddr, local: Option<IpAddr>) -> IpAddr {
    let prefix = |v6: std::net::Ipv6Addr| {
        let mut s = v6.segments();
        s[4..].fill(0);
        s
    };
    match (ip.to_canonical(), local.map(|l| l.to_canonical())) {
        (IpAddr::V6(v6), Some(IpAddr::V6(here))) if prefix(v6) == prefix(here) => IpAddr::V6(v6),
        (IpAddr::V6(v6), _) => IpAddr::V6(prefix(v6).into()),
        (v4, _) => v4,
    }
}

/// The handshakes waiting, by whose they are and in the order they came. A new one always
/// gets a slot: when its device has its share it takes that device's oldest, and when
/// every slot is taken it takes the oldest of all, so no device keeps another out.
struct Slots<K> {
    per_source: usize,
    max: usize,
    /// Whose each waiting one is.
    of: HashMap<K, IpAddr>,
    /// Each device's waiting ones, its oldest first.
    by_source: HashMap<IpAddr, VecDeque<K>>,
    /// All of them, the oldest first.
    order: VecDeque<K>,
}

impl<K: Copy + Eq + std::hash::Hash> Slots<K> {
    fn new(per_source: usize, max: usize) -> Slots<K> {
        Slots {
            per_source,
            max,
            of: HashMap::new(),
            by_source: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    /// Gives `key` from `source` a slot, and says which older ones lost theirs.
    fn admit(&mut self, source: IpAddr, key: K) -> Vec<K> {
        let mut dropped = Vec::new();
        let own = self.by_source.get(&source).map_or(0, VecDeque::len);
        if own >= self.per_source
            && let Some(oldest) = self.by_source.get(&source).and_then(|q| q.front().copied())
        {
            self.done(oldest);
            dropped.push(oldest);
        }
        if self.order.len() >= self.max
            && let Some(oldest) = self.order.front().copied()
        {
            self.done(oldest);
            dropped.push(oldest);
        }
        self.of.insert(key, source);
        self.by_source.entry(source).or_default().push_back(key);
        self.order.push_back(key);
        dropped
    }

    /// Frees the slot of `key`.
    fn done(&mut self, key: K) {
        let Some(source) = self.of.remove(&key) else {
            return;
        };
        if let Some(q) = self.by_source.get_mut(&source) {
            q.retain(|k| *k != key);
            if q.is_empty() {
                self.by_source.remove(&source);
            }
        }
        self.order.retain(|k| *k != key);
    }
}

impl axum::serve::Listener for Sealed {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            tokio::select! {
                accepted = self.tcp.accept() => match accepted {
                    Ok((tcp, from)) => self.greet(tcp, from),
                    // Out of file handles, most likely: wait rather than spin.
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                },
                Some(done) = self.greeting.join_next_with_id(), if !self.greeting.is_empty() => {
                    match done {
                        Ok((id, ready)) => {
                            self.done(id);
                            if let Some(ready) = ready {
                                return ready;
                            }
                        }
                        Err(e) => self.done(e.id()),
                    }
                }
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.tcp.local_addr()
    }
}

/// The TLS connection `tcp` asks for, or None once a plain request was refused or the
/// handshake failed. All of it gets [`GREET_FOR`].
async fn greet(
    tcp: TcpStream,
    from: SocketAddr,
    acceptor: TlsAcceptor,
) -> Option<(TlsStream<TcpStream>, SocketAddr)> {
    let greeted = async {
        let mut first = [0u8; 1];
        if !matches!(tcp.peek(&mut first).await, Ok(1)) {
            return None;
        }
        if first[0] != HANDSHAKE {
            refuse_plain(tcp).await;
            return None;
        }
        match acceptor.accept(tcp).await {
            Ok(tls) => Some((tls, from)),
            Err(e) => {
                tracing::debug!("host: a TLS handshake from {from} failed: {e}");
                None
            }
        }
    };
    tokio::time::timeout(GREET_FOR, greeted)
        .await
        .ok()
        .flatten()
}

/// What a client that spoke plain HTTP here is told, in the shape every refusal has, so an
/// Anibeam from before this shows the sentence.
pub fn plain_refusal() -> String {
    let why = anibeam_contract::i18n::tr("core-host-update-for-home", &[]);
    let body = serde_json::json!({ "error": why }).to_string();
    format!(
        "HTTP/1.1 403 Forbidden\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Reads the plain request's head, answers it with [`plain_refusal`] and closes. Its head
/// is read first, as closing on unread bytes can drop the answer on the way.
async fn refuse_plain(mut tcp: TcpStream) {
    let read_head = async {
        let mut head = Vec::new();
        let mut buf = [0u8; 2048];
        while head.len() < PLAIN_MAX && !head.windows(4).any(|w| w == b"\r\n\r\n") {
            match tcp.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => head.extend_from_slice(&buf[..n]),
            }
        }
    };
    read_head.await;
    let _ = tcp.write_all(plain_refusal().as_bytes()).await;
    let _ = tcp.shutdown().await;
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use anibeam_host_api::proof::DeviceKey;
    use anibeam_host_api::tls::{self, Pin, Seen};
    use tokio_rustls::TlsConnector;

    use super::*;

    /// A sealed listener as `key` on loopback that hands each finished connection on.
    async fn listening(key: &DeviceKey) -> SocketAddr {
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = tcp.local_addr().unwrap();
        let mut sealed = Sealed::new(tcp, tls::server_config(key).unwrap());
        tokio::spawn(async move {
            use axum::serve::Listener;
            let mut kept = Vec::new();
            loop {
                kept.push(sealed.accept().await);
            }
        });
        at
    }

    /// A connection that says nothing.
    async fn silent(to: SocketAddr) -> TcpStream {
        TcpStream::connect(to).await.unwrap()
    }

    async fn handshake(key: &DeviceKey, to: SocketAddr) -> std::io::Result<()> {
        let config = tls::client_config(Pin::Key(key.public()), Arc::new(Seen::default()));
        let tcp = TcpStream::connect(to).await?;
        let connector = TlsConnector::from(config);
        tokio::time::timeout(
            Duration::from_secs(3),
            connector.connect(tls::server_name(to.ip()), tcp),
        )
        .await
        .map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))??;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_device_holding_handshakes_open_still_gets_in_itself() {
        let key = DeviceKey::from_seed([5; 32]);
        let at = listening(&key).await;
        // One address opens more than its share, and more than every slot there is, and
        // says nothing. Its next connection takes its own oldest slot, never a refusal.
        let mut held = Vec::new();
        for _ in 0..GREETING_MAX + 6 {
            held.push(silent(at).await);
        }
        let started = Instant::now();
        handshake(&key, at)
            .await
            .expect("a new connection still gets in");
        assert!(started.elapsed() < Duration::from_secs(3));
        drop(held);
    }

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn a_device_counts_by_its_address_on_this_64_and_by_its_64_elsewhere() {
        let here = Some(ip("2001:db8:1:2::10"));
        // Two devices on the listener's own /64 are two devices.
        let a = ip("2001:db8:1:2:aaaa::1");
        let b = ip("2001:db8:1:2:bbbb::9");
        assert_ne!(source(a, here), source(b, here));
        assert_eq!(source(a, here), a);
        // From another /64, its addresses are one.
        let c = ip("2001:db8:7:7:aaaa::1");
        let d = ip("2001:db8:7:7:bbbb::9");
        assert_eq!(source(c, here), source(d, here));
        assert_eq!(source(c, here), ip("2001:db8:7:7::"));
        // A listener with no IPv6 of its own counts every IPv6 by its /64.
        assert_eq!(source(a, Some(ip("198.51.100.1"))), source(b, None));
        let v4 = ip("198.51.100.7");
        assert_eq!(source(v4, here), v4);
        assert_eq!(source(ip("::ffff:198.51.100.7"), here), v4);
    }

    #[test]
    fn a_device_at_its_share_drops_its_own_oldest_and_keeps_no_other_out() {
        let here = Some(ip("fd00:1:2:3::1"));
        let mut slots = Slots::new(GREETING_PER_SOURCE, GREETING_MAX);
        let mut next = 0u32;
        let mut admit = |slots: &mut Slots<u32>, from: &str| {
            next += 1;
            (next, slots.admit(source(ip(from), here), next))
        };
        // A device on the home network holds its share, and its next takes its own oldest.
        let mut first = None;
        for _ in 0..GREETING_PER_SOURCE {
            let (key, dropped) = admit(&mut slots, "fd00:1:2:3::aa");
            first.get_or_insert(key);
            assert!(dropped.is_empty());
        }
        let (_, dropped) = admit(&mut slots, "fd00:1:2:3::aa");
        assert_eq!(dropped, first.into_iter().collect::<Vec<_>>());
        // Another device on the same /64 is not counted with it.
        let (_, dropped) = admit(&mut slots, "fd00:1:2:3::bb");
        assert!(dropped.is_empty());
        // Every slot taken by many addresses: a new one takes the oldest of all.
        for n in 0..GREETING_MAX {
            admit(&mut slots, &format!("fd00:1:2:3::1:{n:x}"));
        }
        assert_eq!(slots.order.len(), GREETING_MAX);
        let oldest = slots.order[0];
        let (key, dropped) = admit(&mut slots, "fd00:1:2:3::cc");
        assert_eq!(dropped, [oldest]);
        assert_eq!(slots.order.back(), Some(&key));
        assert_eq!(slots.order.len(), GREETING_MAX);
        // A finished one frees its slot everywhere.
        slots.done(key);
        assert!(!slots.of.contains_key(&key));
        assert!(!slots.by_source.contains_key(&ip("fd00:1:2:3::cc")));
    }
}
