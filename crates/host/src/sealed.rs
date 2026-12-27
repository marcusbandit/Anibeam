//! The home network's listeners, which answer over TLS only (#1811).
//!
//! Anyone on a home network can read and change what crosses it, so there the host speaks
//! TLS 1.3 with its device key as its identity (`anibeam_host_api::tls`), the key the
//! devices it paired with pinned. Each connection's first byte decides: a TLS handshake
//! goes on, and anything else is a client speaking plain HTTP, which hears one refusal
//! that says to update Anibeam there and nothing more. The routes behind it are the same
//! as on the tailnet, and judge each request the same way.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;

use anibeam_host_api::tls::HANDSHAKE;

/// How long a connection may take to send its first byte and finish its handshake.
const GREET_FOR: Duration = Duration::from_secs(10);
/// How many handshakes run at once. Past that a new connection is closed at once, so a
/// device that opens many and sends nothing cannot keep the others out for long.
const GREETING_MAX: usize = 64;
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
}

impl Sealed {
    pub fn new(tcp: TcpListener, config: Arc<ServerConfig>) -> Sealed {
        Sealed {
            tcp,
            acceptor: TlsAcceptor::from(config),
            greeting: JoinSet::new(),
        }
    }
}

impl axum::serve::Listener for Sealed {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            tokio::select! {
                accepted = self.tcp.accept() => match accepted {
                    Ok((tcp, from)) if self.greeting.len() < GREETING_MAX => {
                        self.greeting.spawn(greet(tcp, from, self.acceptor.clone()));
                    }
                    Ok(_) => {}
                    // Out of file handles, most likely: wait rather than spin.
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                },
                Some(done) = self.greeting.join_next(), if !self.greeting.is_empty() => {
                    if let Ok(Some(ready)) = done {
                        return ready;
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
/// handshake failed.
async fn greet(
    tcp: TcpStream,
    from: SocketAddr,
    acceptor: TlsAcceptor,
) -> Option<(TlsStream<TcpStream>, SocketAddr)> {
    let mut first = [0u8; 1];
    let peeked = tokio::time::timeout(GREET_FOR, tcp.peek(&mut first)).await;
    if !matches!(peeked, Ok(Ok(1))) {
        return None;
    }
    if first[0] != HANDSHAKE {
        refuse_plain(tcp).await;
        return None;
    }
    match tokio::time::timeout(GREET_FOR, acceptor.accept(tcp)).await {
        Ok(Ok(tls)) => Some((tls, from)),
        Ok(Err(e)) => {
            tracing::debug!("host: a TLS handshake from {from} failed: {e}");
            None
        }
        Err(_) => None,
    }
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
    let _ = tokio::time::timeout(GREET_FOR, read_head).await;
    let _ = tokio::time::timeout(GREET_FOR, tcp.write_all(plain_refusal().as_bytes())).await;
    let _ = tcp.shutdown().await;
}
