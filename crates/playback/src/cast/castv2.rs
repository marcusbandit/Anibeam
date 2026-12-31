//! Google Cast's sender protocol, the part a remote needs: TLS to port 8009, length-prefixed
//! protobuf frames carrying JSON, the Default Media Receiver launched on the device, then
//! LOAD, PLAY, PAUSE, SEEK and the media status read back once a second. One task owns the
//! connection, so there is never a reply raced for by two readers. The link outlives what
//! plays on it: the next episode loads on the same connection, and one that breaks is made
//! again while the TV plays on.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anibeam_contract::i18n::tr;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

const NS_CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const NS_HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const NS_RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const NS_MEDIA: &str = "urn:x-cast:com.google.cast.media";
const DEFAULT_MEDIA_RECEIVER: &str = "CC1AD845";
const SENDER: &str = "sender-anibeam";

/// One frame: the protobuf CastMessage with a string payload.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub source: String,
    pub destination: String,
    pub namespace: String,
    pub payload: String,
}

fn varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn field_str(out: &mut Vec<u8>, field: u64, s: &str) {
    varint(out, (field << 3) | 2);
    varint(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

pub fn encode(m: &Message) -> Vec<u8> {
    let mut body = Vec::new();
    varint(&mut body, 1 << 3); // protocol_version
    varint(&mut body, 0); // CASTV2_1_0
    field_str(&mut body, 2, &m.source);
    field_str(&mut body, 3, &m.destination);
    field_str(&mut body, 4, &m.namespace);
    varint(&mut body, 5 << 3); // payload_type
    varint(&mut body, 0); // STRING
    field_str(&mut body, 6, &m.payload);
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(&body);
    out
}

fn read_varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *b.get(*i)?;
        *i += 1;
        v |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// A frame's body, without the length prefix. Binary payloads (device auth) are ignored.
pub fn decode(body: &[u8]) -> Option<Message> {
    let mut m = Message {
        source: String::new(),
        destination: String::new(),
        namespace: String::new(),
        payload: String::new(),
    };
    let mut i = 0;
    while i < body.len() {
        let key = read_varint(body, &mut i)?;
        match key & 7 {
            0 => {
                read_varint(body, &mut i)?;
            }
            2 => {
                let len = read_varint(body, &mut i)? as usize;
                let bytes = body.get(i..i + len)?;
                i += len;
                let s = || String::from_utf8_lossy(bytes).into_owned();
                match key >> 3 {
                    2 => m.source = s(),
                    3 => m.destination = s(),
                    4 => m.namespace = s(),
                    6 => m.payload = s(),
                    _ => {}
                }
            }
            _ => return None,
        }
    }
    Some(m)
}

/// Chromecasts present a certificate of their own making; the network is the trust here,
/// the same as every Cast sender.
#[derive(Debug)]
struct AnyCert(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for AnyCert {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

type Tls = tokio_rustls::client::TlsStream<TcpStream>;

/// How long the device gets to answer a connection.
const CONNECT: Duration = Duration::from_secs(5);

async fn connect(addr: SocketAddr) -> io::Result<Tls> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCert(provider)))
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::IpAddress(addr.ip().into());
    let secured = async {
        let tcp = TcpStream::connect(addr).await?;
        tcp.set_nodelay(true)?;
        tokio_rustls::TlsConnector::from(Arc::new(config))
            .connect(name, tcp)
            .await
    };
    tokio::time::timeout(CONNECT, secured)
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
}

/// What the TV says about what it plays: its own overlay shows these when someone pauses or
/// seeks with its remote.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub title: String,
    /// The show of an episode. None for a film, or when only a title is known.
    pub series: Option<String>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    /// The address of a picture.
    pub picture: Option<String>,
}

/// What to play: the media URL, its type and where to start. HLS carries its subtitles in
/// the playlist; a plain file has them beside it.
#[derive(Clone, Debug)]
pub struct Load {
    /// Handed back with every status of this media, so one that was replaced is told apart.
    pub tag: u64,
    pub url: String,
    pub content_type: String,
    pub hls_fmp4: bool,
    pub start: f64,
    pub duration: f64,
    pub about: About,
    /// The address of a WebVTT file beside a plain file: the one subtitle the TV has of it.
    pub captions: Option<String>,
    /// Which of the subtitles to show, by their order in the playlist.
    pub subtitle: Option<usize>,
    pub paused: bool,
}

/// The receiver's state, as its media status said.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    /// PLAYING, PAUSED, BUFFERING, LOADING or IDLE.
    pub player: String,
    pub position: f64,
    pub duration: Option<f64>,
    /// FINISHED, CANCELLED, INTERRUPTED or ERROR once IDLE.
    pub idle_reason: Option<String>,
    pub error: Option<String>,
}

/// The TV's own volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    /// 0 to 1.
    pub level: f64,
    pub muted: bool,
    /// The device leaves its volume to whatever it is plugged into.
    pub fixed: bool,
}

/// What the device says.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The media receiver is up, and nothing plays on it yet.
    Ready,
    /// The media loaded with `tag` is now like this.
    Media {
        tag: u64,
        status: Status,
    },
    Volume(Volume),
    /// The link is over: someone else took the TV, it was switched off, or `error`.
    Gone {
        error: Option<String>,
    },
}

#[derive(Debug)]
pub enum Command {
    Load(Box<Load>),
    /// A picture on the whole screen, until the next load.
    Show(String),
    Play,
    Pause,
    Seek(f64),
    /// The subtitles to show, by their order in the playlist.
    Subtitle(Option<usize>),
    Volume(f64),
    Mute(bool),
    /// Take what is on the screen off it, and stay linked.
    Clear,
    Stop,
    /// Let go of the device and leave its media receiver playing.
    Leave,
}

/// The remote's end of a link. Dropping it takes the media receiver off the TV.
pub struct Controller {
    tx: UnboundedSender<Command>,
}

impl Controller {
    pub fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }

    /// Lets go of the device without stopping what it plays.
    pub fn leave(self) {
        self.send(Command::Leave);
    }
}

/// Connects and launches the media receiver, then does what it is told and reports what the
/// device says to `heard`, until the controller is dropped or the device ends the link.
pub fn start(
    handle: &tokio::runtime::Handle,
    addr: SocketAddr,
    heard: impl Fn(Heard) + Send + Sync + 'static,
) -> Controller {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    handle.spawn(async move {
        let mut link = Link::new(addr, rx, &heard);
        if let Some(error) = link.run().await {
            heard(Heard::Gone { error });
        }
    });
    Controller { tx }
}

/// The frames in and out of one connection.
struct Wire {
    read: ReadHalf<Tls>,
    write: WriteHalf<Tls>,
    buf: Vec<u8>,
    request: u64,
}

/// No Cast frame comes near this.
const FRAME_MOST: usize = 1 << 20;

impl Wire {
    async fn open(addr: SocketAddr) -> io::Result<Wire> {
        let (read, write) = tokio::io::split(connect(addr).await?);
        let mut wire = Wire {
            read,
            write,
            buf: Vec::new(),
            request: 0,
        };
        wire.send("receiver-0", NS_CONNECTION, json!({"type": "CONNECT"}))
            .await?;
        Ok(wire)
    }

    async fn send(&mut self, to: &str, namespace: &str, payload: Value) -> io::Result<()> {
        let m = Message {
            source: SENDER.into(),
            destination: to.into(),
            namespace: namespace.into(),
            payload: payload.to_string(),
        };
        self.write.write_all(&encode(&m)).await?;
        self.write.flush().await
    }

    /// Sends a request under an id of its own, which is what it returns.
    async fn ask(&mut self, to: &str, namespace: &str, mut payload: Value) -> io::Result<u64> {
        self.request += 1;
        payload["requestId"] = json!(self.request);
        self.send(to, namespace, payload).await?;
        Ok(self.request)
    }

    /// The next whole frame. Dropped while it waits, it loses nothing.
    async fn next(&mut self) -> io::Result<Message> {
        loop {
            if let Some(head) = self.buf.first_chunk::<4>() {
                let len = u32::from_be_bytes(*head) as usize;
                if len > FRAME_MOST {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "a frame too large to be Cast",
                    ));
                }
                if self.buf.len() >= 4 + len {
                    let body: Vec<u8> = self.buf.drain(..4 + len).skip(4).collect();
                    match decode(&body) {
                        Some(m) => return Ok(m),
                        None => continue,
                    }
                }
            }
            if self.read.read_buf(&mut self.buf).await? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
    }
}

/// How long the device may take to open the media receiver.
const LAUNCH: Duration = Duration::from_secs(20);
/// How long a stop waits for the device to say which session its LAUNCH opened.
const LAUNCH_WAIT: Duration = Duration::from_secs(10);
const PING: Duration = Duration::from_secs(5);
/// A device this quiet, pings unanswered, is not there.
const QUIET: Duration = Duration::from_secs(16);
/// How long a connection that broke is tried again. The TV plays on meanwhile.
const REJOIN: Duration = Duration::from_secs(40);

/// The media receiver as the device opened it.
#[derive(Clone, Debug)]
struct App {
    transport: String,
    session: String,
}

/// What was last loaded, and the device's number for it once it says.
struct Loaded {
    /// None for a picture.
    tag: Option<u64>,
    request: u64,
    media: Option<i64>,
    /// The TV's ids of the playlist's subtitles, in order.
    texts: Vec<i64>,
    /// The subtitles wanted, and those the TV was last told to show.
    subtitle: Option<usize>,
    told: Option<usize>,
    /// Cleared before the device had a number for it: it goes once it has.
    unwanted: bool,
    /// Orders the TV has not had yet, the last of each.
    seek: Option<f64>,
    paused: Option<bool>,
}

struct Link<'a> {
    addr: SocketAddr,
    rx: UnboundedReceiver<Command>,
    heard: &'a (dyn Fn(Heard) + Send + Sync),
    app: Option<App>,
    /// A load or a picture that waits for the media receiver to come up. The last one wins.
    waiting: Option<Command>,
    loaded: Option<Loaded>,
    volume: Option<Volume>,
    /// What the volume is to be, until the TV has been told.
    level: Option<f64>,
    muted: Option<bool>,
    /// Told to stop before the device said what to stop.
    stopping: Option<Instant>,
}

/// Why a connection was left.
enum End {
    /// Done with the device, or it with us.
    Over {
        error: Option<String>,
    },
    /// Told to end, so nobody waits to hear.
    Asked,
    Broke(io::Error),
}

/// What broke, without the page rustls sends its developers to.
fn why(e: &io::Error) -> String {
    let said = e.to_string();
    said.split(": http").next().unwrap_or(&said).to_string()
}

impl From<io::Error> for End {
    fn from(e: io::Error) -> End {
        End::Broke(e)
    }
}

impl<'a> Link<'a> {
    fn new(
        addr: SocketAddr,
        rx: UnboundedReceiver<Command>,
        heard: &'a (dyn Fn(Heard) + Send + Sync),
    ) -> Link<'a> {
        Link {
            addr,
            rx,
            heard,
            app: None,
            waiting: None,
            loaded: None,
            volume: None,
            level: None,
            muted: None,
            stopping: None,
        }
    }

    /// Runs the link to its end: what to report, or None when it was told to end.
    async fn run(&mut self) -> Option<Option<String>> {
        let mut broke: Option<(Instant, io::Error)> = None;
        loop {
            let end = match Wire::open(self.addr).await {
                Ok(mut wire) => {
                    let since = Instant::now();
                    let end = self.connected(&mut wire).await;
                    if since.elapsed() > QUIET {
                        broke = None;
                    }
                    end
                }
                Err(e) => End::Broke(e),
            };
            let error = match end {
                End::Asked => return None,
                End::Over { error } => return Some(error),
                End::Broke(e) => e,
            };
            // Before the media receiver was ever up there is nothing to go back to.
            if self.app.is_none() {
                return Some(Some(tr(
                    "core-cast-chromecast-unreachable",
                    &[("error", why(&error).into())],
                )));
            }
            tracing::info!("cast: the connection broke ({error}), joining again");
            let (since, first) = broke.get_or_insert((Instant::now(), error));
            if self.stopping.is_some_and(|s| s.elapsed() > LAUNCH_WAIT) {
                return None;
            }
            if since.elapsed() > REJOIN {
                return Some(Some(tr(
                    "core-cast-chromecast-broke",
                    &[("error", why(first).into())],
                )));
            }
            let wait = tokio::time::sleep(Duration::from_secs(1));
            tokio::pin!(wait);
            loop {
                tokio::select! {
                    () = &mut wait => break,
                    cmd = self.rx.recv(), if self.stopping.is_none() => match cmd {
                        None | Some(Command::Stop) => {
                            self.stopping = Some(Instant::now());
                        }
                        Some(Command::Leave) => return None,
                        Some(cmd) => self.take(cmd),
                    }
                }
            }
        }
    }

    async fn connected(&mut self, wire: &mut Wire) -> End {
        match self.converse(wire).await {
            Ok(()) => End::Asked,
            Err(end) => end,
        }
    }

    /// Everything said on one connection.
    async fn converse(&mut self, wire: &mut Wire) -> Result<(), End> {
        // Joining what is there already, or opening it.
        let rejoining = self.app.is_some();
        let ask = if rejoining {
            json!({"type": "GET_STATUS"})
        } else {
            json!({"type": "LAUNCH", "appId": DEFAULT_MEDIA_RECEIVER})
        };
        wire.ask("receiver-0", NS_RECEIVER, ask).await?;
        let opened = Instant::now();
        let mut joined = false;
        let mut last = Instant::now();
        let mut ping = tokio::time::interval(PING);
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            if joined && let Some(app) = self.app.clone() {
                if self.stopping.is_some() {
                    return self.stop(wire, &app).await;
                }
                self.clear(wire, &app).await?;
                if let Some(cmd) = self.waiting.take() {
                    self.load(wire, &app, cmd).await?;
                }
                self.orders(wire, &app).await?;
            }
            tokio::select! {
                cmd = self.rx.recv(), if self.stopping.is_none() => match cmd {
                    Some(Command::Leave) => {
                        let _ = wire.send("receiver-0", NS_CONNECTION, json!({"type": "CLOSE"})).await;
                        return Ok(());
                    }
                    None | Some(Command::Stop) => self.stopping = Some(Instant::now()),
                    Some(cmd) => self.take(cmd),
                },
                m = wire.next() => {
                    last = Instant::now();
                    self.hear(wire, m?, &mut joined).await?;
                }
                _ = ping.tick() => {
                    if last.elapsed() > QUIET {
                        return Err(io::Error::from(io::ErrorKind::TimedOut).into());
                    }
                    wire.send("receiver-0", NS_HEARTBEAT, json!({"type": "PING"})).await?;
                }
                _ = tick.tick() => {
                    if !joined && opened.elapsed() > LAUNCH {
                        let error = Some(tr("core-cast-chromecast-no-player", &[]));
                        return Err(End::Over { error });
                    }
                    if self.stopping.is_some_and(|s| s.elapsed() > LAUNCH_WAIT) {
                        return Ok(());
                    }
                    // After a break the receiver is not spoken to until it is joined again.
                    if joined && let (Some(app), Some(ms)) = (&self.app, self.media()) {
                        wire.ask(
                            &app.transport,
                            NS_MEDIA,
                            json!({"type": "GET_STATUS", "mediaSessionId": ms}),
                        )
                        .await?;
                    }
                }
            }
        }
    }

    fn media(&self) -> Option<i64> {
        self.loaded.as_ref().and_then(|l| l.media)
    }

    /// Takes the media receiver off the TV so it goes back to its own screen.
    async fn stop(&mut self, wire: &mut Wire, app: &App) -> Result<(), End> {
        wire.ask(
            "receiver-0",
            NS_RECEIVER,
            json!({"type": "STOP", "sessionId": app.session}),
        )
        .await?;
        let _ = wire
            .send("receiver-0", NS_CONNECTION, json!({"type": "CLOSE"}))
            .await;
        let _ = wire.write.shutdown().await;
        Ok(())
    }

    async fn load(&mut self, wire: &mut Wire, app: &App, cmd: Command) -> io::Result<()> {
        // The TV numbers a playlist's subtitles itself, and is told which to show after.
        let mut texts = Vec::new();
        let (media, start, paused, tag, subtitle) = match &cmd {
            Command::Load(l) => {
                texts.extend(l.captions.as_ref().map(|_| CAPTIONS));
                (media_info(l), l.start, l.paused, Some(l.tag), l.subtitle)
            }
            Command::Show(url) => {
                let media =
                    json!({"contentId": url, "contentType": "image/jpeg", "streamType": "NONE"});
                (media, 0.0, false, None, None)
            }
            _ => return Ok(()),
        };
        let mut order = json!({
            "type": "LOAD", "sessionId": app.session, "media": media,
            "autoplay": !paused, "currentTime": start,
        });
        let shown = subtitle.filter(|i| *i < texts.len());
        if let Some(i) = shown {
            order["activeTrackIds"] = json!([texts[i]]);
        }
        let request = wire.ask(&app.transport, NS_MEDIA, order).await?;
        self.loaded = Some(Loaded {
            tag,
            request,
            media: None,
            texts,
            subtitle,
            told: shown,
            unwanted: false,
            seek: None,
            paused: None,
        });
        Ok(())
    }

    /// Keeps an order until the TV can have it: [`Link::orders`] sends it. One for an episode
    /// that is still to be loaded goes along with it.
    fn take(&mut self, cmd: Command) {
        match cmd {
            Command::Load(_) | Command::Show(_) => return self.waiting = Some(cmd),
            Command::Clear => return self.unwanted(),
            Command::Volume(level) => return self.level = Some(level.clamp(0.0, 1.0)),
            Command::Mute(muted) => return self.muted = Some(muted),
            _ => {}
        }
        if let Some(Command::Load(next)) = &mut self.waiting {
            match cmd {
                Command::Play => next.paused = false,
                Command::Pause => next.paused = true,
                Command::Seek(to) => next.start = to,
                Command::Subtitle(which) => next.subtitle = which,
                _ => {}
            }
        } else if let Some(l) = &mut self.loaded {
            match cmd {
                Command::Play => l.paused = Some(false),
                Command::Pause => l.paused = Some(true),
                Command::Seek(to) => l.seek = Some(to),
                Command::Subtitle(which) => l.subtitle = which,
                _ => {}
            }
        }
    }

    /// Sends what [`Link::take`] kept, as far as the TV can take it by now.
    async fn orders(&mut self, wire: &mut Wire, app: &App) -> io::Result<()> {
        if let Some(level) = self.level {
            set_volume(wire, json!({"level": level})).await?;
            self.level = None;
        }
        if let Some(muted) = self.muted {
            set_volume(wire, json!({"muted": muted})).await?;
            self.muted = None;
        }
        let Some(l) = self.loaded.as_mut().filter(|l| !l.unwanted) else {
            return Ok(());
        };
        let Some(ms) = l.media else {
            return Ok(());
        };
        if let Some(to) = l.seek {
            let seek = json!({"type": "SEEK", "mediaSessionId": ms, "currentTime": to});
            wire.ask(&app.transport, NS_MEDIA, seek).await?;
            l.seek = None;
        }
        if let Some(paused) = l.paused {
            let kind = if paused { "PAUSE" } else { "PLAY" };
            let order = json!({"type": kind, "mediaSessionId": ms});
            wire.ask(&app.transport, NS_MEDIA, order).await?;
            l.paused = None;
        }
        self.subtitles(wire).await
    }

    fn unwanted(&mut self) {
        self.waiting = None;
        if let Some(l) = &mut self.loaded {
            l.tag = None;
            l.unwanted = true;
        }
    }

    /// Ends the media nobody wants any more, once the TV has a number for it.
    async fn clear(&mut self, wire: &mut Wire, app: &App) -> io::Result<()> {
        let unwanted = self.loaded.as_ref().filter(|l| l.unwanted);
        let Some(ms) = unwanted.and_then(|l| l.media) else {
            return Ok(());
        };
        let stop = json!({"type": "STOP", "mediaSessionId": ms});
        wire.ask(&app.transport, NS_MEDIA, stop).await?;
        self.loaded = None;
        Ok(())
    }

    /// Tells the TV which subtitles to show, once it has listed them.
    async fn subtitles(&mut self, wire: &mut Wire) -> io::Result<()> {
        let (Some(app), Some(l)) = (&self.app, &mut self.loaded) else {
            return Ok(());
        };
        let Some(ms) = l
            .media
            .filter(|_| !l.texts.is_empty() && l.told != l.subtitle)
        else {
            return Ok(());
        };
        let id = l.subtitle.and_then(|i| l.texts.get(i));
        wire.ask(
            &app.transport,
            NS_MEDIA,
            json!({
                "type": "EDIT_TRACKS_INFO", "mediaSessionId": ms,
                "activeTrackIds": id.into_iter().collect::<Vec<_>>(),
            }),
        )
        .await?;
        l.told = l.subtitle;
        Ok(())
    }

    async fn hear(&mut self, wire: &mut Wire, m: Message, joined: &mut bool) -> Result<(), End> {
        let Ok(p) = serde_json::from_str::<Value>(&m.payload) else {
            return Ok(());
        };
        let kind = p["type"].as_str().unwrap_or_default();
        match (m.namespace.as_str(), kind) {
            (NS_HEARTBEAT, "PING") => {
                wire.send(&m.source, NS_HEARTBEAT, json!({"type": "PONG"}))
                    .await?;
            }
            (NS_RECEIVER, "RECEIVER_STATUS") => {
                self.volume_heard(&p["status"]["volume"]);
                let app = running(&p);
                match (app, *joined) {
                    // After a break, only what this link opened is its own.
                    (Some(app), false)
                        if self.app.as_ref().is_none_or(|a| a.session == app.session) =>
                    {
                        wire.send(&app.transport, NS_CONNECTION, json!({"type": "CONNECT"}))
                            .await?;
                        let asked = wire
                            .ask(&app.transport, NS_MEDIA, json!({"type": "GET_STATUS"}))
                            .await?;
                        // The answer to a load that the break swallowed is this one's.
                        if let Some(l) = self.loaded.as_mut().filter(|l| l.media.is_none()) {
                            l.request = asked;
                        }
                        *joined = true;
                        if self.app.replace(app).is_none() {
                            (self.heard)(Heard::Ready);
                        }
                    }
                    // Someone else took the TV, or it was switched off.
                    (None, _) if self.app.is_some() => return Err(End::Over { error: None }),
                    (Some(_), false) => return Err(End::Over { error: None }),
                    _ => {}
                }
            }
            (NS_RECEIVER, "LAUNCH_ERROR") => {
                let reason = match p["reason"].as_str() {
                    Some(reason) => reason.to_string(),
                    None => tr("core-cast-no-reason", &[]),
                };
                return Err(End::Over {
                    error: Some(tr(
                        "core-cast-chromecast-refused-player",
                        &[("reason", reason.into())],
                    )),
                });
            }
            (NS_MEDIA, "LOAD_FAILED" | "INVALID_REQUEST" | "LOAD_CANCELLED") => {
                tracing::warn!("cast: {}", m.payload);
                // Only what is loaded now: one that another load pushed out fails too.
                let failed = self
                    .loaded
                    .as_ref()
                    .filter(|l| p["requestId"].as_u64() == Some(l.request))
                    .and_then(|l| l.tag);
                if let Some(tag) = failed {
                    let error = tr("core-cast-chromecast-cannot-play", &[("kind", kind.into())]);
                    self.loaded = None;
                    (self.heard)(Heard::Media {
                        tag,
                        status: Status::failed(error),
                    });
                }
            }
            (NS_MEDIA, "MEDIA_STATUS") => {
                for s in p["status"].as_array().into_iter().flatten() {
                    self.media_heard(wire, s, p["requestId"].as_u64()).await?;
                }
            }
            (NS_CONNECTION, "CLOSE")
                if self.app.as_ref().is_some_and(|a| a.transport == m.source) =>
            {
                return Err(End::Over { error: None });
            }
            _ => {}
        }
        Ok(())
    }

    fn volume_heard(&mut self, v: &Value) {
        let Some(level) = v["level"].as_f64() else {
            return;
        };
        let now = Volume {
            level,
            muted: v["muted"].as_bool().unwrap_or(false),
            fixed: v["controlType"] == "fixed",
        };
        if self.volume.replace(now) != Some(now) {
            (self.heard)(Heard::Volume(now));
        }
    }

    async fn media_heard(
        &mut self,
        wire: &mut Wire,
        s: &Value,
        request: Option<u64>,
    ) -> io::Result<()> {
        let (Some(l), Some(ms)) = (&mut self.loaded, s["mediaSessionId"].as_i64()) else {
            return Ok(());
        };
        match l.media {
            Some(known) if known == ms => {}
            // What was replaced still says how it ended.
            Some(_) => return Ok(()),
            None if request == Some(l.request) => l.media = Some(ms),
            None => return Ok(()),
        }
        if l.unwanted {
            return Ok(());
        }
        if let Some(tracks) = s["media"]["tracks"].as_array() {
            l.texts = tracks
                .iter()
                .filter(|t| t["type"] == "TEXT")
                .filter_map(|t| t["trackId"].as_i64())
                .collect();
        }
        let status = parse_status(s);
        if let Some(tag) = l.tag {
            if status.player == "IDLE" && status.idle_reason.is_some() {
                self.loaded = None;
            }
            (self.heard)(Heard::Media { tag, status });
        }
        self.subtitles(wire).await
    }
}

async fn set_volume(wire: &mut Wire, volume: Value) -> io::Result<u64> {
    let order = json!({"type": "SET_VOLUME", "volume": volume});
    wire.ask("receiver-0", NS_RECEIVER, order).await
}

/// The media receiver among what the device says it runs.
fn running(p: &Value) -> Option<App> {
    let app = p["status"]["applications"]
        .as_array()?
        .iter()
        .find(|x| x["appId"] == DEFAULT_MEDIA_RECEIVER)?;
    Some(App {
        transport: app["transportId"].as_str()?.to_string(),
        session: app["sessionId"].as_str()?.to_string(),
    })
}

/// The number of [`Load::captions`] among the media's tracks.
const CAPTIONS: i64 = 1;

fn media_info(load: &Load) -> Value {
    let about = &load.about;
    let mut meta = json!({"title": about.title});
    if about.series.is_some() || about.episode.is_some() {
        meta["metadataType"] = json!(2);
        if let Some(series) = &about.series {
            meta["seriesTitle"] = json!(series);
        }
        if let Some(n) = about.season {
            meta["season"] = json!(n);
        }
        if let Some(n) = about.episode {
            meta["episode"] = json!(n);
        }
    } else {
        meta["metadataType"] = json!(1);
    }
    if let Some(url) = &about.picture {
        meta["images"] = json!([{"url": url}]);
    }
    let mut media = json!({
        "contentId": load.url,
        "contentUrl": load.url,
        "contentType": load.content_type,
        "streamType": "BUFFERED",
        "metadata": meta,
        // White with a black edge and no box, as subtitles look in the player.
        "textTrackStyle": {
            "foregroundColor": "#FFFFFFFF", "backgroundColor": "#00000000",
            "edgeType": "OUTLINE", "edgeColor": "#000000FF",
            "windowType": "NONE", "fontGenericFamily": "SANS_SERIF", "fontScale": 1.0,
        },
    });
    if load.duration > 0.0 {
        media["duration"] = json!(load.duration);
    }
    if let Some(url) = &load.captions {
        // A subtitle track has to name a language: "und" is one nobody knows.
        media["tracks"] = json!([{
            "trackId": CAPTIONS, "type": "TEXT", "subtype": "SUBTITLES", "language": "und",
            "trackContentId": url, "trackContentType": "text/vtt",
        }]);
    }
    if load.hls_fmp4 {
        media["hlsSegmentFormat"] = json!("fmp4");
        media["hlsVideoSegmentFormat"] = json!("fmp4");
    }
    media
}

impl Status {
    fn failed(error: String) -> Status {
        Status {
            player: "IDLE".into(),
            position: 0.0,
            duration: None,
            idle_reason: Some("ERROR".into()),
            error: Some(error),
        }
    }
}

pub fn parse_status(s: &Value) -> Status {
    let player = s["playerState"].as_str().unwrap_or("IDLE").to_string();
    let idle_reason = if player == "IDLE" {
        s["idleReason"].as_str().map(str::to_string)
    } else {
        None
    };
    let error =
        (idle_reason.as_deref() == Some("ERROR")).then(|| tr("core-cast-chromecast-error", &[]));
    Status {
        position: s["currentTime"].as_f64().unwrap_or(0.0),
        duration: s["media"]["duration"].as_f64(),
        player,
        idle_reason,
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_status_reads_position_and_end() {
        let s = json!({"mediaSessionId": 3, "playerState": "PLAYING", "currentTime": 61.5, "media": {"duration": 1420.0}});
        assert_eq!(
            parse_status(&s),
            Status {
                player: "PLAYING".into(),
                position: 61.5,
                duration: Some(1420.0),
                idle_reason: None,
                error: None
            }
        );
        let done = json!({"playerState": "IDLE", "idleReason": "FINISHED", "currentTime": 0});
        assert_eq!(parse_status(&done).idle_reason.as_deref(), Some("FINISHED"));
    }

    fn load(about: About) -> Load {
        Load {
            tag: 1,
            url: "http://198.51.100.2:8000/c/x/index.m3u8".into(),
            content_type: "application/x-mpegurl".into(),
            hls_fmp4: true,
            start: 0.0,
            duration: 1420.0,
            about,
            captions: None,
            subtitle: None,
            paused: false,
        }
    }

    #[test]
    fn the_tv_is_told_the_show_and_the_episode_or_the_film() {
        let m = media_info(&load(About {
            title: "The Beginning".into(),
            series: Some("Sample Show".into()),
            season: Some(1),
            episode: Some(2),
            picture: Some("http://198.51.100.2:8000/c/x/poster.jpg".into()),
        }));
        assert_eq!(m["hlsSegmentFormat"], "fmp4");
        assert_eq!(
            m["metadata"],
            json!({
                "metadataType": 2, "title": "The Beginning", "seriesTitle": "Sample Show",
                "season": 1, "episode": 2,
                "images": [{"url": "http://198.51.100.2:8000/c/x/poster.jpg"}],
            })
        );
        let film = media_info(&load(About {
            title: "Sample Film".into(),
            ..About::default()
        }));
        assert_eq!(
            film["metadata"],
            json!({"metadataType": 1, "title": "Sample Film"})
        );
    }

    #[test]
    fn subtitles_beside_a_file_are_a_track_of_it() {
        let at = "http://198.51.100.2:8000/c/x/subs.vtt";
        let m = media_info(&Load {
            captions: Some(at.into()),
            ..load(About::default())
        });
        assert_eq!(m["tracks"][0]["trackContentId"], at);
        assert_eq!(m["tracks"][0]["trackId"], CAPTIONS);
        assert!(media_info(&load(About::default()))["tracks"].is_null());
    }

    #[test]
    fn an_order_before_the_tv_can_take_it_is_kept() {
        let (_tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let heard = |_: Heard| {};
        let mut link = Link::new("198.51.100.2:8009".parse().unwrap(), rx, &heard);
        link.take(Command::Load(Box::new(load(About::default()))));
        link.take(Command::Seek(90.0));
        link.take(Command::Pause);
        link.take(Command::Volume(0.4));
        let Some(Command::Load(next)) = link.waiting.take() else {
            panic!("nothing waits");
        };
        assert_eq!((next.start, next.paused), (90.0, true));
        assert_eq!(link.level, Some(0.4));

        // Handed over, but not numbered by the TV yet.
        link.loaded = Some(Loaded {
            tag: Some(1),
            request: 1,
            media: None,
            texts: Vec::new(),
            subtitle: None,
            told: None,
            unwanted: false,
            seek: None,
            paused: None,
        });
        link.take(Command::Pause);
        link.take(Command::Play);
        link.take(Command::Seek(120.0));
        let l = link.loaded.as_ref().unwrap();
        assert_eq!((l.seek, l.paused), (Some(120.0), Some(false)));
    }
}
