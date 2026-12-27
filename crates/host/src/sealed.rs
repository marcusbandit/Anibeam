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
/// How many of those may come from one device ([`source`]). Past that its new
/// connections are closed at once, and every other device still gets in.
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
    /// Whose each waiting handshake is.
    from: HashMap<Id, IpAddr>,
    /// How many handshakes each device has waiting.
    waiting: HashMap<IpAddr, usize>,
    /// The handshakes in the order they came, the oldest first.
    order: VecDeque<AbortHandle>,
}

impl Sealed {
    pub fn new(tcp: TcpListener, config: Arc<ServerConfig>) -> Sealed {
        Sealed {
            tcp,
            acceptor: TlsAcceptor::from(config),
            greeting: JoinSet::new(),
            from: HashMap::new(),
            waiting: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    /// Starts the handshake of `tcp`, unless its device has its share waiting already.
    fn greet(&mut self, tcp: TcpStream, from: SocketAddr) {
        let source = source(from.ip());
        let waiting = self.waiting.get(&source).copied().unwrap_or(0);
        if waiting >= GREETING_PER_SOURCE {
            return;
        }
        if self.greeting.len() >= GREETING_MAX {
            while let Some(oldest) = self.order.pop_front() {
                if !oldest.is_finished() {
                    oldest.abort();
                    break;
                }
            }
        }
        *self.waiting.entry(source).or_default() += 1;
        let handle = self.greeting.spawn(greet(tcp, from, self.acceptor.clone()));
        self.from.insert(handle.id(), source);
        self.order.push_back(handle);
        if self.order.len() > GREETING_MAX * 2 {
            self.order.retain(|h| !h.is_finished());
        }
    }

    /// Counts the handshake `id` as no longer waiting.
    fn done(&mut self, id: Id) {
        let Some(source) = self.from.remove(&id) else {
            return;
        };
        if let Some(n) = self.waiting.get_mut(&source) {
            *n -= 1;
            if *n == 0 {
                self.waiting.remove(&source);
            }
        }
    }
}

/// Who a connection from `ip` counts as: the address, or for IPv6 its /64, which one
/// device can fill with as many addresses as it likes.
fn source(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            let mut s = v6.segments();
            s[4..].fill(0);
            IpAddr::V6(s.into())
        }
        v4 => v4,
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
    use tokio::net::TcpSocket;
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

    /// A connection from `ip`, which says nothing.
    async fn silent(ip: &str, to: SocketAddr) -> TcpStream {
        let socket = TcpSocket::new_v4().unwrap();
        socket.bind(format!("{ip}:0").parse().unwrap()).unwrap();
        socket.connect(to).await.unwrap()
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
    async fn one_device_holding_handshakes_open_keeps_no_other_out() {
        let key = DeviceKey::from_seed([5; 32]);
        let at = listening(&key).await;
        // One device opens more than every slot there is and says nothing.
        let mut held = Vec::new();
        for _ in 0..GREETING_MAX + 6 {
            held.push(silent("127.0.0.2", at).await);
        }
        let started = Instant::now();
        handshake(&key, at)
            .await
            .expect("another device still gets in");
        assert!(started.elapsed() < Duration::from_secs(3));
        drop(held);
    }

    #[test]
    fn a_device_counts_by_its_address_or_its_ipv6_64() {
        let a: IpAddr = "2001:db8:1:2:aaaa::1".parse().unwrap();
        let b: IpAddr = "2001:db8:1:2:bbbb::9".parse().unwrap();
        assert_eq!(source(a), source(b));
        let v4: IpAddr = "198.51.100.7".parse().unwrap();
        assert_eq!(source(v4), v4);
        let mapped: IpAddr = "::ffff:198.51.100.7".parse().unwrap();
        assert_eq!(source(mapped), v4);
    }
}
