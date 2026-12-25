//! A stream another machine serves, passed on to a receiver from here. What the receiver
//! asks for goes on to it as it arrives, not once it is whole, and the pieces after the one it
//! is on are fetched before it asks, so a slow or uneven way to the other machine is not felt
//! on the TV. What was fetched is kept for a while: the receiver, a seek back and the read
//! ahead share one copy.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anibeam_foundation::sync::recover;
use bytes::Bytes;
use futures_util::Stream;
use futures_util::stream::unfold;
use tokio::sync::Notify;
use tokio::task::JoinSet;

/// How many seconds of the episode are fetched ahead of the piece last asked for.
const AHEAD: f64 = 45.0;
/// How many bytes are kept, read ahead and behind together.
const KEPT: usize = 48 << 20;
/// Pieces fetched ahead at the same time. One alone leaves the way there idle between them.
const TOGETHER: usize = 2;
/// How often a piece is asked for before it is given up on.
const TRIES: u32 = 3;

/// One piece of a media playlist: its name under the playlist's directory, query
/// included, and the second of the episode it starts at.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub name: String,
    pub start: f64,
}

/// The pieces a media playlist lists, in order. A name that is not a plain relative name
/// with an optional plain query is left out, so a playlist never points this machine
/// anywhere but under its own directory.
pub fn read_pieces(playlist: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut at = 0.0;
    let mut length: Option<f64> = None;
    for line in playlist.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            length = rest.split(',').next().and_then(|v| v.trim().parse().ok());
        } else if !line.is_empty() && !line.starts_with('#') {
            let Some(len) = length.take() else { continue };
            if relative(line) {
                out.push(Piece {
                    name: line.to_string(),
                    start: at,
                });
            }
            at += len;
        }
    }
    out
}

/// The piece holding second `secs`: the last one starting at or before it.
pub fn piece_at(pieces: &[Piece], secs: f64) -> usize {
    pieces
        .iter()
        .rposition(|p| p.start <= secs + 1e-6)
        .unwrap_or(0)
}

/// A name plain enough to pass on: letters, digits, dots, dashes and underscores, and
/// never `.` or `..`, which would climb out of the directory it is joined to.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

/// A plain name, maybe with a query of plain keys and values.
fn relative(entry: &str) -> bool {
    let (name, query) = entry.split_once('?').unwrap_or((entry, ""));
    plain(name)
        && query.split('&').filter(|p| !p.is_empty()).all(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            plain(k) && (v.is_empty() || plain(v))
        })
}

/// The client every fetch from another machine goes through. It follows no redirect, so
/// what a playlist names is all that machine can make this one fetch.
pub(crate) fn client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| anibeam_net::lan_client(Duration::from_secs(60)).unwrap_or_default())
}

/// One thing on its way from the other machine, or here already.
#[derive(Default)]
pub struct Flight {
    got: Mutex<Got>,
    more: Notify,
}

#[derive(Default)]
struct Got {
    /// Set once the other machine began to answer.
    head: Option<Head>,
    chunks: Vec<Bytes>,
    size: usize,
    end: Option<Result<(), String>>,
}

#[derive(Clone, Debug, Default)]
pub struct Head {
    pub mime: Option<String>,
    pub length: Option<u64>,
}

impl Flight {
    /// What `read` makes of it, once it makes something.
    async fn when<T>(&self, read: impl Fn(&Got) -> Option<T>) -> T {
        loop {
            // Made before the look, so what comes in between is not missed.
            let more = self.more.notified();
            if let Some(out) = read(&recover(&self.got)) {
                return out;
            }
            more.await;
        }
    }

    fn change(&self, f: impl FnOnce(&mut Got)) {
        f(&mut recover(&self.got));
        self.more.notify_waiters();
    }

    /// The start of the answer, or why there is none.
    pub async fn head(&self) -> Result<Head, String> {
        self.when(|g| match (&g.head, &g.end) {
            (Some(h), _) => Some(Ok(h.clone())),
            (None, Some(Err(e))) => Some(Err(e.clone())),
            (None, Some(Ok(()))) => Some(Ok(Head::default())),
            (None, None) => None,
        })
        .await
    }

    pub async fn end(&self) -> Result<(), String> {
        self.when(|g| g.end.clone()).await
    }

    /// The whole of it.
    pub async fn whole(&self) -> Result<Bytes, String> {
        self.end().await?;
        Ok(recover(&self.got).chunks.concat().into())
    }

    /// Its bytes from the start, each as soon as it is here.
    pub fn bytes(self: Arc<Self>) -> impl Stream<Item = std::io::Result<Bytes>> + Send + 'static {
        unfold(Some((self, 0)), |at| async move {
            let (flight, i) = at?;
            let next = flight
                .when(|g| match (g.chunks.get(i), &g.end) {
                    (Some(c), _) => Some(Some(Ok(c.clone()))),
                    (None, Some(Ok(()))) => Some(None),
                    (None, Some(Err(e))) => Some(Some(Err(std::io::Error::other(e.clone())))),
                    (None, None) => None,
                })
                .await?;
            let on = next.is_ok().then_some((flight, i + 1));
            Some((next, on))
        })
    }
}

/// Fetches `url` into `flight`. A way that breaks is tried again, and goes on after the bytes
/// already here.
async fn fetch(url: String, flight: Arc<Flight>) {
    let mut tried = 0;
    loop {
        tried += 1;
        let error = match attempt(&url, &flight).await {
            Ok(()) => return flight.change(|g| g.end = Some(Ok(()))),
            Err(e) => e,
        };
        let (reason, again) = error;
        if !again || tried == TRIES {
            tracing::warn!("cast relay: {reason}");
            return flight.change(|g| g.end = Some(Err(reason)));
        }
        tokio::time::sleep(Duration::from_millis(250 * u64::from(tried))).await;
    }
}

/// One try, and with its failure whether another may go better.
async fn attempt(url: &str, flight: &Flight) -> Result<(), (String, bool)> {
    // An address can hold a ticket, so none is logged.
    let broke = |e: reqwest::Error| (e.without_url().to_string(), true);
    let mut answer = client().get(url).send().await.map_err(broke)?;
    let status = answer.status();
    if !status.is_success() {
        let reason = format!("the other machine answered {status}");
        return Err((reason, status.is_server_error()));
    }
    let head = Head {
        mime: answer
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string),
        length: answer.content_length(),
    };
    let mut skip = recover(&flight.got).size;
    flight.change(|g| g.head = Some(head));
    while let Some(mut chunk) = answer.chunk().await.map_err(broke)? {
        let had = skip.min(chunk.len());
        skip -= had;
        let chunk = chunk.split_off(had);
        if !chunk.is_empty() {
            flight.change(|g| {
                g.size += chunk.len();
                g.chunks.push(chunk);
            });
        }
    }
    Ok(())
}

/// A stream another machine serves.
pub struct Relay {
    /// The address of its playlist's directory: every name under the token is fetched
    /// from there.
    dir: String,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// The pieces of the last media playlist that went by, in order.
    pieces: Arc<Vec<Piece>>,
    flights: HashMap<String, Arc<Flight>>,
    /// Least recently asked for first.
    order: VecDeque<String>,
    /// The piece the receiver last asked for, which the read ahead counts from.
    at: usize,
    ahead: usize,
    tasks: JoinSet<()>,
    closed: bool,
}

impl Relay {
    pub fn new(dir: String) -> Arc<Relay> {
        Arc::new(Relay {
            dir,
            inner: Mutex::default(),
        })
    }

    /// The pieces in order, for a TV that takes them as one stream.
    pub fn pieces(&self) -> Arc<Vec<Piece>> {
        recover(&self.inner).pieces.clone()
    }

    /// Stops every fetch. The receiver has gone on to something else.
    pub fn close(&self) {
        let mut inner = recover(&self.inner);
        inner.closed = true;
        inner.tasks.abort_all();
        for flight in inner.flights.values() {
            flight.change(|g| {
                g.end.get_or_insert(Err("the cast ended".into()));
            });
        }
        inner.flights.clear();
        inner.order.clear();
    }

    /// `entry`, a name with its query, on its way: fetched now unless it is here or coming.
    /// None for a name no playlist of the other machine could list.
    pub fn get(self: &Arc<Self>, entry: &str) -> Option<Arc<Flight>> {
        if !relative(entry) {
            return None;
        }
        let mut inner = recover(&self.inner);
        if inner.closed {
            return None;
        }
        inner.order.retain(|e| e != entry);
        inner.order.push_back(entry.to_string());
        let known = inner.flights.get(entry).filter(|f| {
            // One that failed is asked for again.
            !matches!(recover(&f.got).end, Some(Err(_)))
        });
        if let Some(f) = known {
            return Some(f.clone());
        }
        let flight = Arc::new(Flight::default());
        inner.flights.insert(entry.to_string(), flight.clone());
        while inner.tasks.try_join_next().is_some() {}
        inner
            .tasks
            .spawn(fetch(format!("{}{entry}", self.dir), flight.clone()));
        let size = |f: &Arc<Flight>| recover(&f.got).size;
        let mut held: usize = inner.flights.values().map(size).sum();
        while held > KEPT && inner.order.len() > 1 {
            let Some(old) = inner.order.pop_front() else {
                break;
            };
            held -= inner.flights.remove(&old).as_ref().map_or(0, size);
        }
        Some(flight)
    }

    /// A playlist, read whole. A media playlist says which pieces to read ahead.
    pub async fn playlist(self: &Arc<Self>, entry: &str) -> Result<Bytes, String> {
        let flight = self.get(entry).ok_or("not a name this passes on")?;
        let body = flight.whole().await?;
        let pieces = read_pieces(&String::from_utf8_lossy(&body));
        // The subtitles' own playlist lists files too small to be worth it.
        if pieces.first().is_some_and(|p| !p.name.contains(".vtt")) {
            recover(&self.inner).pieces = Arc::new(pieces);
        }
        Ok(body)
    }

    /// The receiver is at `entry`: what comes after it is fetched once it is here.
    pub fn at(self: &Arc<Self>, entry: &str, flight: &Arc<Flight>) {
        let mut inner = recover(&self.inner);
        let Some(i) = inner.pieces.iter().position(|p| p.name == entry) else {
            return;
        };
        inner.at = i;
        while inner.ahead < TOGETHER && !inner.closed {
            inner.ahead += 1;
            let (relay, flight) = (self.clone(), flight.clone());
            inner.tasks.spawn(async move {
                // The piece being waited for has the way there to itself.
                let _ = flight.end().await;
                while let Some(next) = relay.next_ahead() {
                    if next.end().await.is_err() {
                        break;
                    }
                }
                recover(&relay.inner).ahead -= 1;
            });
        }
    }

    /// The first piece in reach that is not here, on its way. None when there is nothing to
    /// read ahead for now.
    fn next_ahead(self: &Arc<Self>) -> Option<Arc<Flight>> {
        let name = {
            let inner = recover(&self.inner);
            let from = inner.pieces.get(inner.at)?.start;
            let coming = &inner.pieces[inner.at + 1..];
            // Room for what is behind, so a read ahead never pushes out what comes next.
            let ahead: usize = coming
                .iter()
                .filter_map(|p| inner.flights.get(&p.name))
                .map(|f| recover(&f.got).size)
                .sum();
            if ahead > KEPT / 2 {
                return None;
            }
            coming
                .iter()
                .take_while(|p| p.start < from + AHEAD)
                .find(|p| !inner.flights.contains_key(&p.name))?
                .name
                .clone()
        };
        self.get(&name)
    }

    /// Every piece from the one holding `from`, one after another as one stream. MPEG-TS
    /// pieces join end to end, and each carries the episode's own times, so a TV reads them
    /// as one file. It seeks by asking again from another point.
    pub fn joined(
        self: &Arc<Self>,
        from: f64,
    ) -> impl Stream<Item = std::io::Result<Bytes>> + Send + 'static {
        use futures_util::StreamExt;
        let pieces = self.pieces();
        let relay = self.clone();
        let names: Vec<String> = pieces[piece_at(&pieces, from).min(pieces.len())..]
            .iter()
            .map(|p| p.name.clone())
            .collect();
        futures_util::stream::iter(names).flat_map(move |name| match relay.get(&name) {
            Some(flight) => {
                relay.at(&name, &flight);
                flight.bytes().boxed()
            }
            None => {
                let gone = std::io::Error::other("the cast ended");
                futures_util::stream::iter([Err(gone)]).boxed()
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_converted_playlist_reads_as_pieces_with_their_starts() {
        let list = anibeam_host_api::hls_playlist(15.0, "?audio=1&burn=0").unwrap();
        let pieces = read_pieces(&list);
        let want = [0.0, 6.0, 12.0].iter().enumerate().map(|(i, start)| Piece {
            name: format!("seg{i}.ts?audio=1&burn=0"),
            start: *start,
        });
        assert_eq!(pieces, want.collect::<Vec<_>>());
        for (secs, i) in [(0.0, 0), (5.9, 0), (6.0, 1), (13.0, 2), (99.0, 2)] {
            assert_eq!(piece_at(&pieces, secs), i);
        }
        assert_eq!(piece_at(&[], 3.0), 0);
    }

    #[test]
    fn a_name_passed_on_never_climbs_out_of_its_directory() {
        assert!(relative("seg0.ts") && relative("index.m3u8?audio=1&burn=0"));
        for name in ["", ".", "..", "a/b", "../x", "%2e%2e", "seg0.ts?x=../y"] {
            assert!(!relative(name), "{name}");
        }
    }

    #[test]
    fn a_playlist_cannot_point_this_machine_anywhere_else() {
        let list = "#EXTM3U\n#EXTINF:6.0,\nhttp://elsewhere/seg0.ts\n#EXTINF:6.0,\n../seg1.ts\n\
                    #EXTINF:6.0,\na/seg2.ts\n#EXTINF:6.0,\nseg3.ts?x=../y\n#EXTINF:6.0,\n..\n\
                    #EXTINF:6.0,\nseg5.ts?burn=0\n#EXT-X-ENDLIST\n";
        // The refused entries still count toward the time, so what is left starts where
        // the playlist says.
        assert_eq!(
            read_pieces(list),
            [Piece {
                name: "seg5.ts?burn=0".into(),
                start: 30.0
            }]
        );
    }

    /// Another machine with six one-second pieces, that breaks off the first answer for the
    /// second one half way. Counts what it is asked.
    async fn other() -> (String, Arc<Mutex<Vec<String>>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = listener.local_addr().unwrap();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = asked.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let log = log.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0; 4096];
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]).to_string();
                    let name = head.split(' ').nth(1).unwrap_or_default()[1..].to_string();
                    let again = {
                        let mut log = log.lock().unwrap();
                        log.push(name.clone());
                        log.iter().filter(|n| **n == name).count() > 1
                    };
                    let body = if name == "media.m3u8" {
                        (0..6)
                            .map(|i| format!("#EXTINF:1.0,\nseg{i}.m4s\n"))
                            .collect()
                    } else {
                        format!("<{name}>")
                    };
                    let cut = name == "seg1.m4s" && !again;
                    let sent = if cut { &body[..3] } else { &body[..] };
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    );
                    let _ = s.write_all(format!("{head}{sent}").as_bytes()).await;
                });
            }
        });
        (format!("http://{at}/"), asked)
    }

    #[tokio::test]
    async fn what_comes_next_is_here_before_it_is_asked_for_and_is_fetched_once() {
        let (dir, asked) = other().await;
        let relay = Relay::new(dir);
        relay.playlist("media.m3u8").await.unwrap();
        let first = relay.get("seg0.m4s").unwrap();
        relay.at("seg0.m4s", &first);
        assert_eq!(first.whole().await.unwrap(), "<seg0.m4s>");
        // Broken off half way, and whole all the same.
        let next = relay.get("seg1.m4s").unwrap();
        assert_eq!(next.whole().await.unwrap(), "<seg1.m4s>");
        for i in 2..6 {
            let name = format!("seg{i}.m4s");
            for _ in 0..200 {
                if recover(&asked).contains(&name) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            relay.get(&name).unwrap().end().await.unwrap();
        }
        let mut asked = recover(&asked).clone();
        asked.sort();
        let mut want = vec!["media.m3u8".to_string(), "seg1.m4s".into()];
        want.extend((0..6).map(|i| format!("seg{i}.m4s")));
        want.sort();
        assert_eq!(asked, want);
        relay.close();
        assert!(relay.get("seg0.m4s").is_none());
    }
}
