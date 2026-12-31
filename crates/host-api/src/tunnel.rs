//! A door on this device's loopback to a host off the tailnet (#1811).
//!
//! Off the tailnet a host answers over TLS pinned to its key ([`crate::tls`]). A video
//! player cannot pin a key, and neither can the HTTP client a phone has always used, so
//! both talk plain HTTP to a [`Tunnel`] on `127.0.0.1`, which carries every connection
//! on to the host over a pinned TLS connection of its own. Nothing is read or changed on
//! the way: the bytes go through as they are, so a player's range requests, a ticket and a
//! proof reach the host exactly as sent, and only this device can reach the door.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio_rustls::TlsConnector;

use crate::tls::{self, Failure, Pin, Seen};

/// How long a connection to the host may take unless told otherwise.
const CONNECT: Duration = Duration::from_secs(4);

/// One door to one host, open until dropped.
pub struct Tunnel {
    local: SocketAddr,
    to: SocketAddr,
    seen: Arc<Seen>,
    connect_ms: Arc<AtomicU64>,
    closed: Arc<AtomicBool>,
    stop: watch::Sender<bool>,
    /// Drops the listener as a phone's OS may, without a word ([`Tunnel::lose_listener`]).
    lose: Arc<tokio::sync::Notify>,
}

impl Tunnel {
    /// A door to the host at `to`, which must show the key `pin` allows.
    pub fn open(to: SocketAddr, pin: Pin) -> std::io::Result<Tunnel> {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let local = listener.local_addr()?;
        let seen = Arc::new(Seen::default());
        let config = tls::client_config(pin, seen.clone());
        let (stop, stopped) = watch::channel(false);
        let connect_ms = Arc::new(AtomicU64::new(CONNECT.as_millis() as u64));
        let closed = Arc::new(AtomicBool::new(false));
        let door = Door {
            to,
            connector: TlsConnector::from(config),
            seen: seen.clone(),
            connect_ms: connect_ms.clone(),
        };
        let shut = closed.clone();
        let lose = Arc::new(tokio::sync::Notify::new());
        let lost = lose.clone();
        runtime()?.spawn(async move {
            match TcpListener::from_std(listener) {
                Ok(listener) => {
                    if door.serve(listener, stopped, lost).await == Served::Lost {
                        return;
                    }
                }
                Err(e) => door
                    .seen
                    .failed(Some(Failure::Unreachable(e.kind(), e.to_string()))),
            }
            shut.store(true, Ordering::SeqCst);
        });
        Ok(Tunnel {
            local,
            to,
            seen,
            connect_ms,
            closed,
            stop,
            lose,
        })
    }

    /// `http://127.0.0.1:<port>`: what every path to the host goes after.
    pub fn base(&self) -> String {
        format!("http://{}", self.local)
    }

    /// The host's own address.
    pub fn to(&self) -> SocketAddr {
        self.to
    }

    /// The key the host showed, and why a connection failed.
    pub fn seen(&self) -> &Seen {
        &self.seen
    }

    /// Whether the door still takes connections, as far as it knows. One whose listener
    /// died, as a phone's OS may make it while the app sleeps, never does again: open
    /// another. A listener the OS took without a word shows only as a connection to
    /// [`Tunnel::base`] refused; close the door then.
    pub fn is_open(&self) -> bool {
        !self.closed.load(Ordering::SeqCst)
    }

    /// Closes the door now, and every connection still going through it.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        let _ = self.stop.send(true);
    }

    /// Whether the door takes a connection now. One that is refused closes it. Each
    /// connection goes on to the host, so this is for handing the door to a player, not
    /// for every request.
    pub fn answers(&self) -> bool {
        if !self.is_open() {
            return false;
        }
        match std::net::TcpStream::connect_timeout(&self.local, Duration::from_millis(500)) {
            Ok(_) => true,
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                self.close();
                false
            }
            // Slow for a moment, which a refusal never is: still there.
            Err(_) => true,
        }
    }

    /// Drops the listener and says nothing, as a phone's OS may while the app sleeps: the
    /// door still counts as open, and every connection to it is refused. For tests.
    #[doc(hidden)]
    pub fn lose_listener(&self) {
        self.lose.notify_one();
    }

    /// How long each later connection to the host may take.
    pub fn set_connect(&self, connect: Duration) {
        let ms = u64::try_from(connect.as_millis())
            .unwrap_or(u64::MAX)
            .max(1);
        self.connect_ms.store(ms, Ordering::Relaxed);
    }
}

impl Drop for Tunnel {
    /// Closes the door and every connection still going through it.
    fn drop(&mut self) {
        self.close();
    }
}

/// What every connection through one tunnel needs.
#[derive(Clone)]
struct Door {
    to: SocketAddr,
    connector: TlsConnector,
    seen: Arc<Seen>,
    connect_ms: Arc<AtomicU64>,
}

/// How a door's listener stopped.
#[derive(PartialEq)]
enum Served {
    /// Closed, or failed in a way the door knows of.
    Ended,
    /// Taken without a word ([`Tunnel::lose_listener`]).
    Lost,
}

impl Door {
    async fn serve(
        self,
        listener: TcpListener,
        mut stopped: watch::Receiver<bool>,
        lost: Arc<tokio::sync::Notify>,
    ) -> Served {
        loop {
            tokio::select! {
                _ = stopped.changed() => return Served::Ended,
                _ = lost.notified() => return Served::Lost,
                accepted = listener.accept() => match accepted {
                    Ok((local, _)) => {
                        tokio::spawn(self.clone().carry(local, stopped.clone()));
                    }
                    // Out of file handles or memory for a moment: wait rather than spin.
                    Err(e) if passing(&e) => tokio::time::sleep(Duration::from_millis(50)).await,
                    // The listener itself is gone, which retrying never mends.
                    Err(_) => return Served::Ended,
                },
            }
        }
    }

    /// Carries one connection on to the host, once a handshake with the right key took.
    /// One that does not take closes the local side unanswered, and says why in
    /// [`Seen::failure`]. The connection and the handshake together get the connect time,
    /// so a host that takes the connection and stays silent is given up on as soon as
    /// one that does not answer at all.
    async fn carry(self, mut local: TcpStream, mut stopped: watch::Receiver<bool>) {
        let connect = Duration::from_millis(self.connect_ms.load(Ordering::Relaxed));
        let sealed = async {
            let tcp = TcpStream::connect(self.to).await?;
            let _ = tcp.set_nodelay(true);
            self.connector
                .connect(tls::server_name(self.to.ip()), tcp)
                .await
        };
        let timed = async {
            tokio::time::timeout(connect, sealed)
                .await
                .unwrap_or_else(|_| Err(std::io::Error::from(std::io::ErrorKind::TimedOut)))
        };
        let reached = tokio::select! {
            reached = timed => reached,
            _ = stopped.changed() => return,
        };
        let mut remote = match reached {
            Ok(remote) => {
                self.seen.failed(None);
                remote
            }
            Err(e) => {
                self.seen.failed(Some(tls::failure_of(&e)));
                return;
            }
        };
        let _ = local.set_nodelay(true);
        tokio::select! {
            _ = tokio::io::copy_bidirectional(&mut local, &mut remote) => {}
            _ = stopped.changed() => {}
        }
    }
}

/// Whether an accept that failed with `error` can work next time: out of file handles
/// or memory for a moment, or one connection that went before it was taken.
fn passing(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::*;
    if matches!(
        error.kind(),
        ConnectionAborted | ConnectionReset | Interrupted | WouldBlock | OutOfMemory
    ) {
        return true;
    }
    // EMFILE and ENFILE everywhere, ENOMEM, and ENOBUFS on Linux and Android, then on
    // Apple's systems.
    matches!(error.raw_os_error(), Some(23 | 24 | 12 | 105 | 55))
}

/// The few threads every tunnel runs on, started with the first.
fn runtime() -> std::io::Result<&'static tokio::runtime::Runtime> {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if let Some(rt) = RUNTIME.get() {
        return Ok(rt);
    }
    // One thread makes it, so none is ever made twice and dropped.
    let _making = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(rt) = RUNTIME.get() {
        return Ok(rt);
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("anibeam-tunnel")
        .enable_io()
        .enable_time()
        .build()?;
    Ok(RUNTIME.get_or_init(|| rt))
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};

    use super::*;
    use crate::proof::DeviceKey;

    /// A server on loopback that answers each connection's request with `answer`, over
    /// TLS as `key` when there is one, else in plain HTTP.
    fn server(key: Option<DeviceKey>, answer: &'static str) -> SocketAddr {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        l.set_nonblocking(true).unwrap();
        let acceptor =
            key.map(|k| tokio_rustls::TlsAcceptor::from(tls::server_config(&k).unwrap()));
        runtime().unwrap().spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let l = TcpListener::from_std(l).unwrap();
            loop {
                let (tcp, _) = l.accept().await.unwrap();
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                        answer.len()
                    );
                    match acceptor {
                        Some(acceptor) => {
                            let Ok(mut tls) = acceptor.accept(tcp).await else { return };
                            let _ = tls.read(&mut buf).await;
                            let _ = tls.write_all(reply.as_bytes()).await;
                            let _ = tls.shutdown().await;
                        }
                        None => {
                            let mut tcp = tcp;
                            let _ = tcp.read(&mut buf).await;
                            let _ = tcp.write_all(reply.as_bytes()).await;
                        }
                    }
                });
            }
        });
        at
    }

    /// What a plain HTTP request to the door brings back.
    fn ask(door: &Tunnel) -> String {
        let mut s =
            std::net::TcpStream::connect(door.base().trim_start_matches("http://")).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(b"GET / HTTP/1.1\r\nhost: x\r\n\r\n").unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn the_door_reaches_the_host_with_the_key_it_expects_and_no_other() {
        let host = DeviceKey::from_seed([9; 32]);
        let at = server(Some(host.clone()), "hello");
        let door = Tunnel::open(at, Pin::Key(host.public())).unwrap();
        assert!(ask(&door).ends_with("hello"));
        assert_eq!(door.seen().key(), Some(host.public()));
        assert_eq!(door.seen().failure(), None);

        let other = DeviceKey::from_seed([3; 32]).public();
        let door = Tunnel::open(at, Pin::Key(other)).unwrap();
        assert_eq!(ask(&door), "", "nothing came back");
        assert_eq!(door.seen().failure(), Some(Failure::OtherKey));
        assert_eq!(door.seen().key(), None);
    }

    #[test]
    fn a_learning_door_keeps_the_first_key_it_was_shown() {
        let host = DeviceKey::from_seed([9; 32]);
        let at = server(Some(host.clone()), "hello");
        let door = Tunnel::open(at, Pin::Learn).unwrap();
        assert!(ask(&door).ends_with("hello"));
        assert_eq!(door.seen().key(), Some(host.public()));
        assert!(ask(&door).ends_with("hello"), "the same key again");
    }

    #[test]
    fn a_host_that_answers_in_plain_http_is_never_used() {
        let at = server(None, "plain");
        let door = Tunnel::open(at, Pin::Learn).unwrap();
        assert_eq!(ask(&door), "", "nothing of the plain answer came through");
        assert_eq!(door.seen().failure(), Some(Failure::Plain));
    }

    #[test]
    fn a_host_that_takes_the_connection_and_stays_silent_is_given_up_on_in_time() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = silent.local_addr().unwrap();
        let door = Tunnel::open(at, Pin::Learn).unwrap();
        door.set_connect(Duration::from_millis(300));
        let started = std::time::Instant::now();
        assert_eq!(ask(&door), "");
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "{:?}",
            started.elapsed()
        );
        assert!(matches!(
            door.seen().failure(),
            Some(Failure::Unreachable(std::io::ErrorKind::TimedOut, _))
        ));
        drop(silent);
    }

    #[test]
    fn a_closed_door_says_so() {
        let host = DeviceKey::from_seed([9; 32]);
        let at = server(Some(host.clone()), "hello");
        let door = Tunnel::open(at, Pin::Key(host.public())).unwrap();
        assert!(door.is_open());
        door.close();
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while door.is_open() && std::time::Instant::now() < until {
            std::thread::yield_now();
        }
        assert!(!door.is_open());
    }

    #[test]
    fn only_a_passing_accept_error_is_tried_again() {
        use std::io::{Error, ErrorKind};
        assert!(
            passing(&Error::from_raw_os_error(24)),
            "out of file handles"
        );
        assert!(passing(&Error::from(ErrorKind::ConnectionAborted)));
        assert!(
            !passing(&Error::from(ErrorKind::InvalidInput)),
            "a dead listener"
        );
        assert!(!passing(&Error::from_raw_os_error(9)), "a closed socket");
    }

    #[test]
    fn nothing_listening_says_so() {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = free.local_addr().unwrap();
        drop(free);
        let door = Tunnel::open(at, Pin::Learn).unwrap();
        assert_eq!(ask(&door), "");
        assert!(matches!(
            door.seen().failure(),
            Some(Failure::Unreachable(
                std::io::ErrorKind::ConnectionRefused,
                _
            ))
        ));
    }
}
