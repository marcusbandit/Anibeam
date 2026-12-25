//! The server a receiver fetches from. Each cast gets an unguessable path; under it sit the
//! HLS playlists and segments of a prepared episode, its subtitles, the file itself with
//! Range for receivers that take it as it is, and one progressive MP4 stream from any point
//! for TVs that do not speak HLS. Receivers cannot send headers, so the token is the lock.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anibeam_remux::media::{PLAYLIST, segment_named};
use anibeam_remux::{Answer, Prepared};
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Query, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::serve::ListenerExt;
use bytes::Bytes;
use futures_util::Stream;
use futures_util::stream::unfold;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use super::relay::Relay;
use anibeam_foundation::range::{Range, byte_range};
use anibeam_foundation::sync::recover;

/// What one token serves.
pub struct Served {
    source: Source,
    /// What this machine adds of its own, by name: the pictures, and a playlist.
    added: Mutex<HashMap<String, Answer>>,
}

enum Source {
    /// A file on this machine, and once prepared, its fragments.
    File {
        path: PathBuf,
        mime: String,
        prepared: Option<Arc<Prepared>>,
    },
    /// What another machine serves, passed on.
    Relay { relay: Arc<Relay> },
}

impl Served {
    fn new(source: Source) -> Arc<Served> {
        Arc::new(Served {
            source,
            added: Mutex::default(),
        })
    }

    pub fn file(path: PathBuf, mime: &str, prepared: Option<Arc<Prepared>>) -> Arc<Served> {
        Served::new(Source::File {
            path,
            mime: mime.to_string(),
            prepared,
        })
    }

    pub fn relayed(relay: Arc<Relay>) -> Arc<Served> {
        Served::new(Source::Relay { relay })
    }

    /// Serves `answer` under `name` beside the episode.
    pub fn add(&self, name: &str, answer: Answer) {
        recover(&self.added).insert(name.to_string(), answer);
    }
}

#[derive(Default)]
pub struct Registry {
    entries: Mutex<HashMap<String, Arc<Served>>>,
}

impl Registry {
    pub fn add(&self, token: String, served: Arc<Served>) {
        let old = recover(&self.entries).insert(token, served);
        ended(old);
    }

    pub fn remove(&self, token: &str) {
        let old = recover(&self.entries).remove(token);
        ended(old);
    }

    /// What was added as `name` under `token`.
    pub fn added(&self, token: &str, name: &str) -> Option<Answer> {
        recover(&self.get(token)?.added).get(name).cloned()
    }

    fn get(&self, token: &str) -> Option<Arc<Served>> {
        recover(&self.entries).get(token).cloned()
    }
}

/// What nobody asks for any more stops being fetched.
fn ended(served: Option<Arc<Served>>) {
    if let Some(Source::Relay { relay }) = served.as_deref().map(|s| &s.source) {
        relay.close();
    }
}

/// Binds on every interface, on `port` or any free one, and serves until the runtime ends.
pub async fn serve(registry: Arc<Registry>, port: u16) -> std::io::Result<SocketAddr> {
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    let at = listener.local_addr()?;
    // Small answers, the playlists above all, go out at once.
    let listener = listener.tap_io(|tcp| {
        let _ = tcp.set_nodelay(true);
    });
    let app = Router::new()
        .route("/c/{token}/{name}", get(file).options(preflight))
        .with_state(registry);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            tracing::warn!("cast server ended: {e}");
        }
    });
    Ok(at)
}

fn cors(mut r: Response) -> Response {
    let h = r.headers_mut();
    h.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("*"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, HEAD, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static("Content-Length, Content-Range, Accept-Ranges"),
    );
    r
}

async fn preflight() -> Response {
    cors(StatusCode::NO_CONTENT.into_response())
}

fn answered(a: Answer) -> Response {
    cors(([(header::CONTENT_TYPE, a.mime)], a.body).into_response())
}

fn missing() -> Response {
    cors(StatusCode::NOT_FOUND.into_response())
}

fn refused(status: StatusCode) -> Response {
    cors(status.into_response())
}

/// A body with no length, sent as it comes.
fn streamed(
    mime: &'static str,
    bytes: impl Stream<Item = std::io::Result<Bytes>> + Send + 'static,
) -> Response {
    let headers = [
        (header::CONTENT_TYPE, mime),
        (
            header::HeaderName::from_static("transfermode.dlna.org"),
            "Streaming",
        ),
    ];
    cors((headers, Body::from_stream(bytes)).into_response())
}

async fn file(
    State(reg): State<Arc<Registry>>,
    Path((token, name)): Path<(String, String)>,
    Query(q): Query<HashMap<String, String>>,
    RawQuery(query): RawQuery,
    method: Method,
    headers: HeaderMap,
) -> Response {
    let Some(served) = reg.get(&token) else {
        return missing();
    };
    if let Some(added) = recover(&served.added).get(&name) {
        return answered(added.clone());
    }
    let from = || q.get("t").and_then(|t| t.parse().ok()).unwrap_or(0.0);
    let whole = name.starts_with("file");
    match &served.source {
        Source::Relay { relay } if name == "stream.ts" => {
            streamed("video/mp2t", relay.joined(from()))
        }
        Source::Relay { relay } => {
            let entry = match query {
                Some(q) if !q.is_empty() => format!("{name}?{q}"),
                _ => name,
            };
            passed(relay, &entry).await
        }
        Source::File { path, mime, .. } if whole => ranged(path, mime, &method, &headers).await,
        Source::File {
            prepared: Some(p), ..
        } => match name.as_str() {
            "stream.mp4" => progressive(p.clone(), from()),
            _ => cut(p.clone(), name).await,
        },
        Source::File { prepared: None, .. } => missing(),
    }
}

/// A playlist, a segment or the subtitles of an episode on this machine.
async fn cut(p: Arc<Prepared>, name: String) -> Response {
    let work = p.clone();
    let asked = name.clone();
    let answer = tokio::task::spawn_blocking(move || match asked.as_str() {
        "subs.srt" => work.srt().map(Ok),
        _ => work.answer(&asked),
    });
    match answer.await {
        Ok(Some(Ok(answer))) => {
            if let Some(i) = segment_named(&name) {
                // The next is cut while this one is on its way.
                tokio::task::spawn_blocking(move || p.segment(i + 1).is_ok());
            }
            answered(answer)
        }
        Ok(Some(Err(e))) => {
            tracing::warn!("cast {name}: {e}");
            refused(StatusCode::INTERNAL_SERVER_ERROR)
        }
        _ => missing(),
    }
}

/// A playlist or a piece another machine serves, sent on as it arrives.
async fn passed(relay: &Arc<Relay>, entry: &str) -> Response {
    let list = entry
        .split('?')
        .next()
        .is_some_and(|n| n.ends_with(".m3u8"));
    if list {
        return match relay.playlist(entry).await {
            Ok(body) => answered(Answer {
                mime: PLAYLIST,
                body,
            }),
            Err(_) => refused(StatusCode::BAD_GATEWAY),
        };
    }
    let Some(flight) = relay.get(entry) else {
        return missing();
    };
    relay.at(entry, &flight);
    let Ok(head) = flight.head().await else {
        return refused(StatusCode::BAD_GATEWAY);
    };
    let mut h = HeaderMap::new();
    let mime = head.mime.and_then(|m| HeaderValue::from_str(&m).ok());
    h.insert(
        header::CONTENT_TYPE,
        mime.unwrap_or(HeaderValue::from_static("video/mp2t")),
    );
    if let Some(length) = head.length {
        h.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    }
    cors((h, Body::from_stream(flight.bytes())).into_response())
}

/// The init segment, then every segment from the one holding `from`, as one MP4 stream with
/// no length: a TV seeks it by asking again from another point.
fn progressive(p: Arc<Prepared>, from: f64) -> Response {
    let (tx, rx) = tokio::sync::mpsc::channel(2);
    std::thread::spawn(move || {
        for chunk in p.stream(from) {
            let stop = chunk.is_err();
            let chunk = chunk.map_err(std::io::Error::other);
            if tx.blocking_send(chunk).is_err() || stop {
                return;
            }
        }
    });
    let chunks = unfold(rx, |mut rx| async move { Some((rx.recv().await?, rx)) });
    streamed("video/mp4", chunks)
}

/// The file as it is, honouring one Range, which is how receivers seek it.
async fn ranged(path: &PathBuf, mime: &str, method: &Method, headers: &HeaderMap) -> Response {
    let Ok(mut f) = tokio::fs::File::open(path).await else {
        return missing();
    };
    let len = f.metadata().await.map(|m| m.len()).unwrap_or(0);
    let asked = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    let range = byte_range(asked, len);
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(mime).unwrap_or(HeaderValue::from_static("video/mp4")),
    );
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    // DLNA renderers look for these before they seek by byte.
    h.insert(
        "transferMode.dlna.org",
        HeaderValue::from_static("Streaming"),
    );
    h.insert(
        "contentFeatures.dlna.org",
        HeaderValue::from_static(
            "DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000",
        ),
    );
    let (status, start, count) = match range {
        Range::Part(s, e) => {
            h.insert(
                header::CONTENT_RANGE,
                HeaderValue::from_str(&format!("bytes {s}-{e}/{len}")).unwrap(),
            );
            (StatusCode::PARTIAL_CONTENT, s, e - s + 1)
        }
        Range::Unmet => {
            h.insert(
                header::CONTENT_RANGE,
                HeaderValue::from_str(&format!("bytes */{len}")).unwrap(),
            );
            return cors((StatusCode::RANGE_NOT_SATISFIABLE, h).into_response());
        }
        Range::Whole => (StatusCode::OK, 0, len),
    };
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(count));
    if *method == Method::HEAD {
        return cors((status, h).into_response());
    }
    if f.seek(std::io::SeekFrom::Start(start)).await.is_err() {
        return missing();
    }
    let stream = tokio_util::io::ReaderStream::with_capacity(f.take(count), 256 * 1024);
    cors((status, h, Body::from_stream(stream)).into_response())
}
