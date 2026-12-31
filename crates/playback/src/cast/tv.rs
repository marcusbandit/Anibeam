//! One TV and what is on it. The way to a Chromecast is opened once and kept, so the next
//! episode starts on it at once; reaching the TV, reading the episode and fetching its first
//! seconds happen at the same time. An episode another machine holds goes as it is there,
//! and only one the TV cannot decode comes converted.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::discover::{self, Found};
use super::relay::{self, Piece, Relay, piece_at};
use super::server::{Registry, Served};
use super::{castv2, dlna};
use crate::Playback;
use anibeam_contract::i18n::tr;
use anibeam_contract::*;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_host_api as wire;
use anibeam_remux::media::{INDEX, PLAYLIST};
use anibeam_remux::mkv::VideoCodec;
use anibeam_remux::vtt::{self, Line};
use anibeam_remux::{Answer, Prepared, Subs, Want};

#[derive(Default)]
pub struct Inner {
    devices: Mutex<Vec<Found>>,
    looking: AtomicBool,
    registry: Arc<Registry>,
    server: tokio::sync::OnceCell<SocketAddr>,
    tv: Mutex<Option<Tv>>,
    session: Mutex<Option<Session>>,
    next: AtomicU64,
    /// The codecs a device turned out not to play, by its id, so the next episode in them
    /// comes converted from the start.
    refused: Mutex<HashMap<String, HashSet<String>>>,
    pub(super) link: Mutex<Option<super::link::Linked>>,
    /// Held while the link puts an episode on the TV or takes one off, one at a time.
    pub(super) showing: Mutex<()>,
    /// A DLNA TV being told to stop, which the next episode waits for.
    stopping: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

/// The TV this machine is linked to.
struct Tv {
    no: u64,
    found: Found,
    to: To,
}

enum To {
    Cast(castv2::Controller),
    Dlna(Arc<dlna::Client>),
}

/// An episode to play.
pub struct Ask {
    pub file: u64,
    pub source: Source,
    pub about: About,
    pub start: f64,
    pub duration: f64,
    /// It shows its picture and waits.
    pub paused: bool,
}

pub enum Source {
    /// A file on this machine.
    Here {
        path: PathBuf,
        /// A Matroska track number, the first when none is named.
        audio: Option<u64>,
        subtitle: Option<Subs>,
    },
    /// An episode on another machine.
    There {
        /// The address its pieces come from as they are in the file, with the chosen tracks
        /// in the query. None from a machine that only converts.
        original: Option<String>,
        /// The playlist of the same episode converted.
        converted: String,
    },
}

/// What the TV shows about an episode.
#[derive(Clone, Debug, Default)]
pub struct About {
    pub title: String,
    pub series: Option<String>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    /// A file on this machine, or an address.
    pub poster: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Hls,
    Direct,
    /// The fragments as one stream from the keyframe at `offset` seconds. Some TVs count
    /// their position from the stream's start, some read the media's own times.
    Progressive {
        offset: f64,
    },
}

struct Session {
    id: u64,
    token: String,
    /// The TV it plays on ([`Tv::no`]).
    tv: u64,
    device: Found,
    state: CastState,
    /// The TV has been handed the episode, so it takes orders.
    started: bool,
    /// The start still running, and what reads a DLNA TV's position.
    tasks: Vec<tokio::task::AbortHandle>,
    mode: Mode,
    base: String,
    about: castv2::About,
    subtitle: Option<usize>,
    /// Its subtitles go beside the video.
    words: bool,
    prepared: Option<Arc<Prepared>>,
    /// The pieces of a stream another machine converts, when a TV takes them as one
    /// progressive stream from here.
    pieces: Option<Arc<Vec<Piece>>>,
    /// HEVC to a Chromecast whose model is not known to decode it: a refusal says so.
    hevc_doubt: bool,
    /// The conversion to go on with when the TV cannot play the original, and the codecs
    /// that would then be the reason.
    instead: Option<(String, String)>,
    /// Whether it is to stand still, by what it was asked for, the last order and the TV.
    paused: bool,
}

pub fn inner(playback: &Playback) -> Arc<Inner> {
    playback.cast.inner.clone()
}

fn devices(inner: &Inner) -> Vec<CastDevice> {
    recover(&inner.devices)
        .iter()
        .map(|f| f.device.clone())
        .collect()
}

fn found(playback: &Playback, f: Found) {
    let inner = inner(playback);
    let list = {
        let mut d = recover(&inner.devices);
        match d.iter_mut().find(|x| x.device.id == f.device.id) {
            Some(x) if *x == f => return,
            Some(x) => *x = f,
            None => d.push(f),
        }
        d.iter().map(|x| x.device.clone()).collect::<Vec<_>>()
    };
    playback.services.bus.debug(
        Stage::Playback,
        "cast devices",
        EventBody::CastDevicesChanged { devices: list },
    );
}

/// The devices found so far. Asking looks around the network for a few seconds more, once at
/// a time.
pub fn look(playback: &Arc<Playback>) -> Vec<CastDevice> {
    let inner = inner(playback);
    if !inner.looking.swap(true, Ordering::AcqRel) {
        let cast = playback.clone();
        let chromecasts = playback.services.handle.spawn_blocking(move || {
            for f in discover::dev().chromecasts {
                found(&cast, f);
            }
            if let Err(e) = discover::chromecasts(Duration::from_secs(6), |f| found(&cast, f)) {
                tracing::warn!("cast: {e}");
            }
        });
        let dlna = playback.clone();
        let inner = inner.clone();
        playback.services.handle.spawn(async move {
            let report = |f| found(&dlna, f);
            let extra = discover::dev().renderers;
            if !extra.is_empty() {
                discover::describe(extra, &report).await;
            }
            if let Err(e) = discover::renderers(Duration::from_secs(4), report).await {
                tracing::warn!("cast: {e}");
            }
            let _ = chromecasts.await;
            inner.looking.store(false, Ordering::Release);
        });
    }
    devices(&inner)
}

/// The device `id` among those found.
pub fn find_device(inner: &Inner, id: &str) -> Result<Found, CoreError> {
    recover(&inner.devices)
        .iter()
        .find(|f| f.device.id == id)
        .cloned()
        .ok_or_else(|| CoreError::invalid("device", tr("core-cast-device-gone", &[])))
}

/// A file's extension, lowercased.
fn extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
}

fn mime(path: &Path) -> &'static str {
    match extension(path).as_deref() {
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("ts") | Some("m2ts") => "video/mp2t",
        Some("avi") => "video/x-msvideo",
        Some("ogm") => "video/ogg",
        _ => "video/mp4",
    }
}

pub fn is_matroska(path: &Path) -> bool {
    matches!(extension(path).as_deref(), Some("mkv") | Some("webm"))
}

fn emit(services: &Services, state: &CastState, moved_only: bool) {
    let body = EventBody::CastChanged {
        state: state.clone(),
    };
    if moved_only {
        services.bus.debug(Stage::Playback, "cast position", body);
    } else {
        let device = &state.device;
        let (said, what) = match state.state {
            CastPlayState::Connecting => (
                Some(anibeam_contract::words!(
                    "core-cast-connecting",
                    device = device
                )),
                format!("Casting to {device}"),
            ),
            CastPlayState::Playing => (None, format!("Playing on {device}")),
            CastPlayState::Paused => (None, format!("Paused on {device}")),
            CastPlayState::Buffering => (None, format!("Buffering on {device}")),
            CastPlayState::Ended => (
                Some(anibeam_contract::words!("core-cast-ended", device = device)),
                format!("Finished on {device}"),
            ),
            CastPlayState::Stopped => (
                Some(anibeam_contract::words!(
                    "core-cast-stopped",
                    device = device
                )),
                format!("Stopped casting to {device}"),
            ),
            CastPlayState::Failed => (
                Some(anibeam_contract::words!(
                    "core-cast-failed",
                    device = device
                )),
                format!(
                    "Casting to {device} failed: {}",
                    state.error.as_deref().unwrap_or_default()
                ),
            ),
        };
        // A failure is a problem the person can act on; the rest is news
        let level = if state.state == CastPlayState::Failed {
            Level::Warn
        } else {
            Level::Info
        };
        services
            .bus
            .emit_said(level, Stage::Playback, said, what, None, body);
    }
}

/// Changes the session `id`'s state, if it is still the session, and says so.
fn update(playback: &Arc<Playback>, id: u64, f: impl FnOnce(&mut Session)) {
    let inner = inner(playback);
    let out = {
        let mut s = recover(&inner.session);
        let Some(session) = s.as_mut().filter(|s| s.id == id) else {
            return;
        };
        let before = session.state.clone();
        f(session);
        let after = session.state.clone();
        match after.state {
            _ if after.state == before.state => {}
            CastPlayState::Playing => session.paused = false,
            CastPlayState::Paused => session.paused = true,
            _ => {}
        }
        (after != before).then(|| {
            let moved_only = after.state == before.state
                && after.error == before.error
                && after.duration == before.duration;
            (after, moved_only)
        })
    };
    if let Some((state, moved_only)) = out {
        emit(&playback.services, &state, moved_only);
        super::link::moved(playback, id, &state);
    }
}

fn no_control() -> String {
    tr("core-cast-no-control", &[])
}

fn not_handed(e: impl std::fmt::Display) -> String {
    tr("core-cast-not-handed", &[("error", e.to_string().into())])
}

fn nothing() -> CoreError {
    CoreError::invalid("cast", tr("core-cast-nothing", &[]))
}

fn fail(playback: &Arc<Playback>, id: u64, error: String) {
    update(playback, id, |s| {
        s.state.state = CastPlayState::Failed;
        s.state.error = Some(error);
    });
}

async fn server(inner: &Inner) -> Result<SocketAddr, String> {
    let reg = inner.registry.clone();
    inner
        .server
        .get_or_try_init(|| async move {
            super::server::serve(reg, discover::dev().port.unwrap_or(0)).await
        })
        .await
        .copied()
        .map_err(|e| tr("core-cast-serve-failed", &[("error", e.to_string().into())]))
}

/// Where `found` fetches the cast `token` from: this machine's server, started first if
/// need be, at its address on the route to the device.
async fn base(inner: &Inner, found: &Found, token: &str) -> Result<String, String> {
    let port = server(inner).await?.port();
    let ip =
        discover::local_ip_for(found.addr.ip()).ok_or_else(|| tr("core-cast-no-route", &[]))?;
    let host = discover::dev()
        .advertise
        .unwrap_or_else(|| format!("{ip}:{port}"));
    Ok(format!("http://{host}/c/{token}"))
}

/// Links to `found`, unless this machine is already, and answers the link's number. A
/// Chromecast is reached and its media receiver opened from here on; another TV is let go of.
pub fn connect(playback: &Arc<Playback>, found: &Found) -> Result<u64, String> {
    let inner = inner(playback);
    let mut tv = recover(&inner.tv);
    if let Some(tv) = tv.as_ref().filter(|t| t.found.device.id == found.device.id) {
        return Ok(tv.no);
    }
    let no = inner.next.fetch_add(1, Ordering::Relaxed) + 1;
    let to = match found.device.kind {
        CastKind::Chromecast => {
            let heard = playback.clone();
            let handle = &playback.services.handle;
            To::Cast(castv2::start(handle, found.addr, move |h| {
                on_heard(&heard, no, h)
            }))
        }
        CastKind::Dlna => To::Dlna(Arc::new(dlna::Client::new(
            found.control.clone().ok_or_else(no_control)?,
        ))),
    };
    let old = tv.replace(Tv {
        no,
        found: found.clone(),
        to,
    });
    drop(tv);
    if let Some(old) = old {
        let_go(playback, old);
    }
    Ok(no)
}

/// Dropping a Chromecast's controller takes the media receiver off the TV, and a DLNA TV is
/// told to stop.
fn let_go(playback: &Playback, tv: Tv) {
    if let To::Dlna(client) = tv.to {
        playback.services.handle.spawn(async move {
            let _ = client.stop().await;
        });
    }
}

/// Sends `command` to the Chromecast `no`, if it is still the one linked.
fn order(inner: &Inner, no: u64, command: castv2::Command) {
    if let Some(Tv {
        to: To::Cast(c), ..
    }) = recover(&inner.tv).as_ref().filter(|t| t.no == no)
    {
        c.send(command);
    }
}

/// The TV's volume, on a device that says it has one.
pub fn volume(playback: &Playback, command: castv2::Command) -> Result<(), CoreError> {
    let inner = inner(playback);
    match recover(&inner.tv).as_ref().map(|t| &t.to) {
        Some(To::Cast(c)) => {
            c.send(command);
            Ok(())
        }
        Some(To::Dlna(_)) => Ok(()),
        None => Err(nothing()),
    }
}

/// Plays `ask` on `found` in place of whatever this machine plays anywhere: the state it
/// starts in, and the number [`super::link::moved`] names it by.
pub fn play(
    playback: &Arc<Playback>,
    found: Found,
    ask: Ask,
) -> Result<(u64, CastState), CoreError> {
    let inner = inner(playback);
    let tv = connect(playback, &found).map_err(|e| CoreError::invalid("device", e))?;
    let id = inner.next.fetch_add(1, Ordering::Relaxed) + 1;
    let token = format!("{:032x}", rand::random::<u128>());
    let state = CastState {
        device: found.device.name.clone(),
        kind: found.device.kind,
        file: ask.file,
        state: CastPlayState::Connecting,
        position: ask.start,
        duration: ask.duration,
        error: None,
    };
    // Swapped in under one lock, so a start that races another still retires the
    // session it replaces.
    let old = recover(&inner.session).replace(Session {
        id,
        token: token.clone(),
        tv,
        device: found.clone(),
        state: state.clone(),
        started: false,
        tasks: Vec::new(),
        mode: Mode::Hls,
        base: String::new(),
        about: castv2::About::default(),
        subtitle: None,
        words: false,
        prepared: None,
        pieces: None,
        hevc_doubt: false,
        instead: None,
        paused: ask.paused,
    });
    if let Some(old) = old {
        retire(playback, old);
    }
    emit(&playback.services, &state, false);
    let arc = playback.clone();
    spawn(playback, id, async move {
        begin(&arc, id, tv, found, token, ask).await
    });
    Ok((id, state))
}

/// Runs `f` for the session `id`, which fails with what it answers and takes it along when it
/// ends.
fn spawn(
    playback: &Arc<Playback>,
    id: u64,
    f: impl std::future::Future<Output = Result<(), String>> + Send + 'static,
) {
    let arc = playback.clone();
    let task = playback
        .services
        .handle
        .spawn(async move {
            if let Err(e) = f.await {
                fail(&arc, id, e);
            }
        })
        .abort_handle();
    match recover(&inner(playback).session)
        .as_mut()
        .filter(|s| s.id == id)
    {
        Some(s) => {
            s.tasks.retain(|t| !t.is_finished());
            s.tasks.push(task);
        }
        None => task.abort(),
    }
}

/// A session that is no longer the one casting: its files come off the server and the shells
/// hear it stopped.
fn retire(playback: &Playback, session: Session) {
    for task in &session.tasks {
        task.abort();
    }
    inner(playback).registry.remove(&session.token);
    let mut state = session.state;
    if !matches!(state.state, CastPlayState::Ended | CastPlayState::Failed) {
        state.state = CastPlayState::Stopped;
        emit(&playback.services, &state, false);
    }
}

/// Ends the cast and the link.
pub fn stop(playback: &Playback) {
    let inner = inner(playback);
    let session = recover(&inner.session).take();
    if let Some(session) = session {
        retire(playback, session);
    }
    let tv = recover(&inner.tv).take();
    if let Some(tv) = tv {
        let_go(playback, tv);
    }
}

/// Whether what is on stands still, or will once it has loaded.
pub fn is_paused(playback: &Playback) -> bool {
    recover(&inner(playback).session)
        .as_ref()
        .is_some_and(|s| s.paused)
}

/// Takes what is on off the TV, and stays linked.
pub fn clear(playback: &Playback) {
    let inner = inner(playback);
    let session = recover(&inner.session).take();
    let Some(session) = session else { return };
    let dlna = match recover(&inner.tv).as_ref().filter(|t| t.no == session.tv) {
        Some(Tv {
            to: To::Cast(c), ..
        }) => {
            c.send(castv2::Command::Clear);
            None
        }
        Some(Tv {
            to: To::Dlna(c), ..
        }) => Some(c.clone()),
        None => None,
    };
    retire(playback, session);
    if let Some(client) = dlna {
        let stopping = playback.services.handle.spawn(async move {
            let _ = client.stop().await;
        });
        recover(&inner.stopping).replace(stopping);
    }
}

pub fn is_linked(playback: &Playback) -> bool {
    recover(&inner(playback).tv).is_some()
}

/// Whether the TV was given the subtitles beside a video it plays, so it can switch them
/// itself.
pub fn has_words(playback: &Playback) -> bool {
    recover(&inner(playback).session)
        .as_ref()
        .is_some_and(|s| s.started && s.words && s.state.state != CastPlayState::Failed)
}

pub fn state(playback: &Playback) -> Option<CastState> {
    recover(&inner(playback).session)
        .as_ref()
        .map(|s| s.state.clone())
}

/// What the person's own remote does to what plays.
#[derive(Clone, Copy, Debug)]
pub enum Move {
    Play,
    Pause,
    Seek(f64),
    /// The subtitles by their order in the playlist.
    Subtitle(Option<usize>),
}

/// Refused before the TV was handed anything: a move it never hears must not leave its mark
/// on the session.
pub fn act(playback: &Arc<Playback>, act: Move) -> Result<(), CoreError> {
    let inner = inner(playback);
    let (id, no, mode, stream) = {
        let mut s = recover(&inner.session);
        let s = s.as_mut().ok_or_else(nothing)?;
        if !s.started {
            return Err(CoreError::invalid(
                "cast",
                tr("core-cast-still-starting", &[]),
            ));
        }
        match act {
            Move::Subtitle(which) => s.subtitle = which,
            Move::Play => s.paused = false,
            Move::Pause => s.paused = true,
            Move::Seek(_) => {}
        }
        let stream = (
            s.base.clone(),
            s.about.title.clone(),
            s.prepared.clone(),
            s.pieces.clone(),
        );
        (s.id, s.tv, s.mode, stream)
    };
    // Said now: a paused TV answers with the place it was sent to, which is then no news.
    if let Move::Seek(to) = act {
        update(playback, id, |s| s.state.position = to);
    }
    let client = match recover(&inner.tv).as_ref().filter(|t| t.no == no) {
        Some(Tv {
            to: To::Cast(c), ..
        }) => {
            c.send(match act {
                Move::Play => castv2::Command::Play,
                Move::Pause => castv2::Command::Pause,
                Move::Seek(to) => castv2::Command::Seek(to),
                Move::Subtitle(which) => castv2::Command::Subtitle(which),
            });
            return Ok(());
        }
        Some(Tv {
            to: To::Dlna(client),
            ..
        }) => client.clone(),
        None => return Err(nothing()),
    };
    let arc = playback.clone();
    spawn(playback, id, async move {
        let to = match act {
            Move::Play => return client.play().await,
            Move::Pause => return client.pause().await,
            Move::Subtitle(_) => return Ok(()),
            Move::Seek(to) if !matches!(mode, Mode::Progressive { .. }) => {
                return client.seek(to).await;
            }
            Move::Seek(to) => to,
        };
        // A stream with no length seeks by starting again from the new point.
        let (base, title, prepared, pieces) = stream;
        let (name, kind, offset) = match (&pieces, prepared) {
            (Some(pieces), _) => (
                "stream.ts",
                "video/mp2t",
                pieces.get(piece_at(pieces, to)).map_or(to, |p| p.start),
            ),
            (None, Some(p)) => ("stream.mp4", "video/mp4", p.stream_start(to)),
            (None, None) => ("stream.mp4", "video/mp4", to),
        };
        let url = format!("{base}/{name}?t={to:.3}");
        update(&arc, id, |s| s.mode = Mode::Progressive { offset });
        client
            .set_uri(&url, &dlna::didl(&url, kind, &title, None))
            .await?;
        client.play().await
    });
    Ok(())
}

/// Hands the session `id` what its start made. False when it is gone, and the start goes no
/// further.
fn set(inner: &Inner, id: u64, f: impl FnOnce(&mut Session)) -> bool {
    match recover(&inner.session).as_mut().filter(|s| s.id == id) {
        Some(s) => {
            f(s);
            true
        }
        None => false,
    }
}

async fn begin(
    playback: &Arc<Playback>,
    id: u64,
    tv: u64,
    found: Found,
    token: String,
    ask: Ask,
) -> Result<(), String> {
    let inner = inner(playback);
    let stopping = recover(&inner.stopping).take();
    if let Some(stopping) = stopping {
        let _ = stopping.await;
    }
    let base = base(&inner, &found, &token).await?;
    let poster = picture(ask.about.poster.as_deref()).await;
    let about = castv2::About {
        title: ask.about.title,
        series: ask.about.series,
        season: ask.about.season,
        episode: ask.about.episode,
        picture: match &poster {
            Some(Picture::Served(_)) => Some(format!("{base}/poster")),
            Some(Picture::At(url)) => Some(url.clone()),
            None => None,
        },
    };
    set(&inner, id, |s| {
        s.base = base.clone();
        s.about = about.clone();
    });
    let start = Start {
        playback,
        inner: &inner,
        id,
        tv,
        found: &found,
        token: &token,
        base: &base,
        about,
        poster: match poster {
            Some(Picture::Served(a)) => Some(a),
            _ => None,
        },
        start: ask.start,
        duration: ask.duration,
        paused: ask.paused,
    };
    match (ask.source, found.device.kind) {
        (
            Source::Here {
                path,
                audio,
                subtitle,
            },
            CastKind::Chromecast,
        ) => start.here(path, audio, subtitle).await,
        (
            Source::Here {
                path,
                audio,
                subtitle,
            },
            CastKind::Dlna,
        ) => start.here_dlna(path, audio, subtitle).await,
        (
            Source::There {
                original,
                converted,
            },
            CastKind::Chromecast,
        ) => start.there(original, converted).await,
        (Source::There { converted, .. }, CastKind::Dlna) => start.there_dlna(converted).await,
    }
}

enum Picture {
    Served(Answer),
    /// The TV fetches it itself.
    At(String),
}

async fn picture(at: Option<&str>) -> Option<Picture> {
    let at = at?;
    if at.starts_with("http://") || at.starts_with("https://") {
        return Some(Picture::At(at.to_string()));
    }
    let body = tokio::fs::read(at).await.ok()?;
    let mime = match body.get(..4)? {
        [0x89, b'P', b'N', b'G'] => "image/png",
        b"RIFF" => "image/webp",
        _ => "image/jpeg",
    };
    Some(Picture::Served(Answer {
        mime,
        body: body.into(),
    }))
}

/// The lines to serve beside a video that goes to the TV as it is.
async fn beside(subtitle: Option<Subs>) -> Option<Vec<Line>> {
    let Some(Subs::File(path)) = subtitle else {
        return None;
    };
    let read = tokio::task::spawn_blocking(move || vtt::read(&path));
    read.await.ok()?
}

/// Another machine's playlist: its directory and its name with the query.
fn split_playlist(url: &str) -> Option<(String, String)> {
    let (path, query) = match url.split_once('?') {
        Some((path, query)) if !query.is_empty() => (path, Some(query)),
        Some((path, _)) => (path, None),
        None => (url, None),
    };
    let (dir, name) = path.rsplit_once('/')?;
    let entry = query.map_or(name.to_string(), |q| format!("{name}?{q}"));
    Some((format!("{dir}/"), entry))
}

/// The playlist a master playlist leads to, and the codecs it names.
fn variant(master: &str) -> Option<(String, String)> {
    let mut lines = master.lines();
    let info = lines.find_map(|l| l.strip_prefix("#EXT-X-STREAM-INF:"))?;
    let codecs = info
        .split_once("CODECS=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map_or(String::new(), |(c, _)| c.to_string());
    Some((lines.next()?.trim().to_string(), codecs))
}

/// The playlist [`named`] makes, under the session's token.
const NAMED: &str = "converted.m3u8";

/// A playlist that says what is in the converted one at `entry`. A receiver not told reads
/// the first piece to find out, and the encoder would start at the episode's beginning for it.
fn named(entry: &str) -> Answer {
    let list = format!(
        "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=8000000,CODECS=\"avc1.640028,mp4a.40.2\",\
         CLOSED-CAPTIONS=NONE\n{entry}\n"
    );
    Answer {
        mime: PLAYLIST,
        body: list.into(),
    }
}

/// The start of one session.
struct Start<'a> {
    playback: &'a Arc<Playback>,
    inner: &'a Inner,
    id: u64,
    tv: u64,
    found: &'a Found,
    token: &'a str,
    base: &'a str,
    about: castv2::About,
    poster: Option<Answer>,
    start: f64,
    duration: f64,
    paused: bool,
}

impl Start<'_> {
    fn serve(&self, served: Arc<Served>) -> Arc<Served> {
        if let Some(poster) = &self.poster {
            served.add("poster", poster.clone());
        }
        self.inner
            .registry
            .add(self.token.to_string(), served.clone());
        served
    }

    /// Hands the Chromecast `name` under this session's token.
    fn load(
        &self,
        name: &str,
        content_type: &str,
        hls_fmp4: bool,
        captions: Option<String>,
        subtitle: Option<usize>,
    ) {
        let mode = if content_type == PLAYLIST {
            Mode::Hls
        } else {
            Mode::Direct
        };
        let mut start = self.start;
        let mut duration = self.duration;
        // A conversion that takes over goes on from where the original was.
        let there = set(self.inner, self.id, |s| {
            s.mode = mode;
            s.started = true;
            s.subtitle = subtitle;
            s.words = hls_fmp4 || captions.is_some();
            start = s.state.position;
            if s.state.duration > 0.0 {
                duration = s.state.duration;
            }
        });
        if !there {
            return self.inner.registry.remove(self.token);
        }
        let load = castv2::Load {
            tag: self.id,
            url: format!("{}/{name}", self.base),
            content_type: content_type.to_string(),
            hls_fmp4,
            start,
            duration,
            about: self.about.clone(),
            captions,
            subtitle,
            paused: self.paused,
        };
        order(self.inner, self.tv, castv2::Command::Load(Box::new(load)));
    }

    async fn prepare(&self, path: &Path, want: Want) -> Result<Arc<Prepared>, String> {
        let path = path.to_path_buf();
        tokio::task::spawn_blocking(move || Prepared::new(&path, want))
            .await
            .map_err(|e| e.to_string())?
            .map(Arc::new)
    }

    fn duration(&self, prepared: &Prepared) {
        let duration = prepared.duration_ms() as f64 / 1000.0;
        update(self.playback, self.id, |s| s.state.duration = duration);
    }

    async fn here(
        &self,
        path: PathBuf,
        audio: Option<u64>,
        subtitle: Option<Subs>,
    ) -> Result<(), String> {
        if !is_matroska(&path) {
            let served = self.serve(Served::file(path.clone(), mime(&path), None));
            let captions = beside(subtitle).await.map(|lines| {
                served.add("subs.vtt", Answer::vtt(&lines));
                format!("{}/subs.vtt", self.base)
            });
            let on = captions.as_ref().map(|_| 0);
            self.load("file", mime(&path), false, captions, on);
            return Ok(());
        }
        let want = Want {
            audio,
            subtitle,
            query: String::new(),
        };
        let p = self.prepare(&path, want).await?;
        // Cut before the TV asks, which is after it opened its player.
        let first = p.clone();
        let at = p.segment_at((self.start * 1000.0) as u64);
        tokio::task::spawn_blocking(move || first.segment(at).is_ok());
        let hevc_doubt = p
            .probe
            .video
            .as_ref()
            .is_some_and(|v| matches!(v.codec, VideoCodec::Hevc { .. }))
            && !discover::decodes_hevc(self.found.device.model.as_deref());
        self.serve(Served::file(path.clone(), mime(&path), Some(p.clone())));
        self.duration(&p);
        set(self.inner, self.id, |s| {
            s.prepared = Some(p.clone());
            s.hevc_doubt = hevc_doubt;
        });
        self.load(INDEX, PLAYLIST, true, None, p.subtitle());
        Ok(())
    }

    /// An episode on another machine, as it is there when the TV may play it so.
    async fn there(&self, original: Option<String>, converted: String) -> Result<(), String> {
        if let Some(url) = original {
            match self.pass(&url, Some(&converted)).await {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(e) => tracing::info!("cast: no original from the other machine: {e}"),
            }
        }
        self.pass(&converted, None).await.map(|_| ())
    }

    /// Passes the playlist at `url` on to the Chromecast. False when this TV is known not to
    /// play it and `instead` has it converted.
    async fn pass(&self, url: &str, instead: Option<&str>) -> Result<bool, String> {
        let (dir, entry) =
            split_playlist(url).ok_or_else(|| tr("core-cast-not-a-playlist", &[]))?;
        let relay = Relay::new(dir.clone());
        let served = self.serve(Served::relayed(relay.clone()));
        // The picture it goes on from, on the whole screen until there is a video to show.
        let still = async {
            let answer = relay::client()
                .get(format!("{dir}{}?t={:.3}", wire::CAST_STILL, self.start))
                .timeout(Duration::from_secs(10))
                .send()
                .await
                .ok()?
                .error_for_status()
                .ok()?;
            let body = answer.bytes().await.ok()?;
            served.add(
                "still",
                Answer {
                    mime: "image/jpeg",
                    body,
                },
            );
            order(
                self.inner,
                self.tv,
                castv2::Command::Show(format!("{}/still", self.base)),
            );
            Some(())
        };
        let video = async {
            let list = relay.playlist(&entry).await?;
            let (media, codecs) = match variant(&String::from_utf8_lossy(&list)) {
                Some((media, codecs)) => {
                    relay.playlist(&media).await?;
                    (Some(media), codecs)
                }
                None => (None, String::new()),
            };
            let pieces = relay.pieces();
            let first = pieces
                .get(piece_at(&pieces, self.start))
                .ok_or_else(|| tr("core-cast-empty-playlist", &[]))?;
            Ok::<_, String>((media.is_some(), codecs, first.name.clone()))
        };
        tokio::pin!(still);
        tokio::pin!(video);
        let mut shown = None;
        let (fmp4, codecs, first) = loop {
            tokio::select! {
                got = &mut video => break got?,
                got = &mut still, if shown.is_none() => shown = Some(got.is_some()),
            }
        };
        if instead.is_some()
            && recover(&self.inner.refused)
                .get(&self.found.device.id)
                .is_some_and(|r| r.contains(&codecs))
        {
            return Ok(false);
        }
        // With the still up, the video loads once its first seconds are here, so the TV is
        // not black for as long as they take. Without one, its own loading screen says more.
        if let Some(flight) = relay.get(&first) {
            relay.at(&first, &flight);
            while shown != Some(false) {
                tokio::select! {
                    _ = flight.end() => break,
                    got = &mut still, if shown.is_none() => shown = Some(got.is_some()),
                }
            }
        }
        set(self.inner, self.id, |s| {
            s.instead = instead.map(|url| (url.to_string(), codecs));
        });
        // Which subtitles are on is in the playlist, where one that is says so.
        let list = relay.playlist(&entry).await?;
        let subtitle = String::from_utf8_lossy(&list)
            .lines()
            .filter(|l| l.starts_with("#EXT-X-MEDIA:TYPE=SUBTITLES"))
            .position(|l| l.contains(",DEFAULT=YES"));
        if fmp4 {
            self.load(&entry, PLAYLIST, true, None, subtitle);
        } else {
            served.add(NAMED, named(&entry));
            self.load(NAMED, PLAYLIST, false, None, None);
        }
        Ok(true)
    }

    fn dlna(&self) -> Result<Arc<dlna::Client>, String> {
        match recover(&self.inner.tv).as_ref().filter(|t| t.no == self.tv) {
            Some(Tv {
                to: To::Dlna(c), ..
            }) => Ok(c.clone()),
            _ => Err(no_control()),
        }
    }

    /// The TV took the episode: from here its position is read once a second.
    fn dlna_started(&self, mode: Mode, client: Arc<dlna::Client>) {
        set(self.inner, self.id, |s| {
            s.mode = mode;
            s.started = true;
        });
        let (playback, id) = (self.playback.clone(), self.id);
        let paused = self.paused;
        spawn(self.playback, self.id, async move {
            poll_dlna(playback, id, client, paused).await
        });
    }

    async fn here_dlna(
        &self,
        path: PathBuf,
        audio: Option<u64>,
        subtitle: Option<Subs>,
    ) -> Result<(), String> {
        let mkv = is_matroska(&path);
        let title = &self.about.title;
        let want = Want {
            audio,
            subtitle: subtitle.clone(),
            query: String::new(),
        };
        let mut prepared = None;
        if mkv && subtitle.is_some() {
            let p = self.prepare(&path, want.clone()).await?;
            self.duration(&p);
            prepared = Some(p);
        }
        let served = self.serve(Served::file(path.clone(), mime(&path), prepared.clone()));
        let words = match &prepared {
            Some(p) => p.subtitle().is_some(),
            None => beside(subtitle)
                .await
                .map(|lines| served.add("subs.srt", Answer::srt(&lines)))
                .is_some(),
        };
        let srt = words.then(|| format!("{}/subs.srt", self.base));
        let client = self.dlna()?;
        let direct = format!("{}/file", self.base);
        let meta = dlna::didl(&direct, mime(&path), title, srt.as_deref());
        let mode = match client.set_uri(&direct, &meta).await {
            Ok(()) => {
                client.play().await?;
                if self.start > 2.0 {
                    // Some TVs take a seek only once playing; a refusal still plays from the start.
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                    let _ = client.seek(self.start).await;
                }
                Mode::Direct
            }
            // The TV would not take the file as it is; the fragments as one MP4 it may.
            Err(first) if mkv => {
                let p = match prepared {
                    Some(p) => p,
                    None => self.prepare(&path, want).await?,
                };
                self.serve(Served::file(path.clone(), mime(&path), Some(p.clone())));
                let url = format!("{}/stream.mp4?t={:.3}", self.base, self.start);
                let meta = dlna::didl(&url, "video/mp4", title, srt.as_deref());
                client.set_uri(&url, &meta).await.map_err(|e| {
                    tr(
                        "core-cast-refused-both",
                        &[("error", e.into()), ("first", first.into())],
                    )
                })?;
                client.play().await?;
                let offset = p.stream_start(self.start);
                // A seek restarts the stream at a keyframe it reads from here
                set(self.inner, self.id, |s| s.prepared = Some(p));
                Mode::Progressive { offset }
            }
            Err(first) => return Err(first),
        };
        self.dlna_started(mode, client);
        Ok(())
    }

    /// A stream another machine converts, on a TV over DLNA. Such a TV reads no HLS, so it
    /// gets the pieces from the one holding the start as one MPEG-TS stream, each fetched as
    /// the TV reads. A seek starts that stream again ([`act`]).
    async fn there_dlna(&self, converted: String) -> Result<(), String> {
        let (dir, entry) =
            split_playlist(&converted).ok_or_else(|| tr("core-cast-not-a-playlist", &[]))?;
        let relay = Relay::new(dir);
        self.serve(Served::relayed(relay.clone()));
        relay.playlist(&entry).await.map_err(not_handed)?;
        let pieces = relay.pieces();
        let offset = pieces
            .get(piece_at(&pieces, self.start))
            .ok_or_else(|| tr("core-cast-empty-playlist", &[]))?
            .start;
        set(self.inner, self.id, |s| s.pieces = Some(pieces));
        let url = format!("{}/stream.ts?t={:.3}", self.base, self.start);
        let client = self.dlna()?;
        client
            .set_uri(
                &url,
                &dlna::didl(&url, "video/mp2t", &self.about.title, None),
            )
            .await?;
        client.play().await?;
        self.dlna_started(Mode::Progressive { offset }, client);
        Ok(())
    }
}

fn on_heard(playback: &Arc<Playback>, no: u64, heard: castv2::Heard) {
    use castv2::Heard;
    let inner = inner(playback);
    if recover(&inner.tv).as_ref().is_none_or(|t| t.no != no) {
        return;
    }
    match heard {
        Heard::Ready => super::link::ready(playback),
        Heard::Volume(v) => super::link::volume(playback, v),
        Heard::Media { tag, status } => on_cast_status(playback, tag, status),
        Heard::Gone { error } => {
            recover(&inner.tv).take();
            let on = recover(&inner.session).as_ref().map(|s| s.id);
            if let Some(id) = on {
                update(playback, id, |s| {
                    if matches!(s.state.state, CastPlayState::Ended | CastPlayState::Failed) {
                        return;
                    }
                    s.state.state = match &error {
                        Some(_) => CastPlayState::Failed,
                        None => CastPlayState::Stopped,
                    };
                    s.state.error = error.clone();
                });
            }
            super::link::gone(playback, error);
        }
    }
}

fn on_cast_status(playback: &Arc<Playback>, id: u64, st: castv2::Status) {
    let failed = st.player == "IDLE" && st.idle_reason.as_deref() == Some("ERROR");
    if failed && take_converted(playback, id) {
        return;
    }
    update(playback, id, |s| {
        let next = match (st.player.as_str(), st.idle_reason.as_deref()) {
            ("PLAYING", _) => CastPlayState::Playing,
            ("PAUSED", _) => CastPlayState::Paused,
            ("BUFFERING", _) | ("LOADING", _) => CastPlayState::Buffering,
            ("IDLE", Some("FINISHED")) => CastPlayState::Ended,
            ("IDLE", Some("ERROR")) => CastPlayState::Failed,
            ("IDLE", Some(_)) => CastPlayState::Stopped,
            _ => s.state.state,
        };
        if next == CastPlayState::Failed {
            let mut e = st
                .error
                .clone()
                .unwrap_or_else(|| tr("core-cast-chromecast-stopped", &[]));
            if s.hevc_doubt {
                e = tr("core-cast-hevc", &[("error", e.into())]);
            }
            s.state.error = Some(e);
        }
        if next == CastPlayState::Playing {
            // It plays, so nothing that goes wrong later is the codec's doing.
            s.instead = None;
        }
        s.state.state = next;
        if matches!(
            next,
            CastPlayState::Playing | CastPlayState::Paused | CastPlayState::Buffering
        ) && st.position > 0.0
        {
            s.state.position = st.position;
        }
        if let Some(d) = st.duration.filter(|d| *d > 0.0) {
            s.state.duration = d;
        }
    });
}

/// The TV could not play what the other machine has: goes on with it converted, if it can be,
/// and remembers that for this TV.
fn take_converted(playback: &Arc<Playback>, id: u64) -> bool {
    let inner = inner(playback);
    let taken = recover(&inner.session)
        .as_mut()
        .filter(|s| s.id == id)
        .and_then(|s| {
            let (url, codecs) = s.instead.take()?;
            Some((
                url,
                codecs,
                s.tv,
                s.device.clone(),
                s.token.clone(),
                s.base.clone(),
                s.about.clone(),
                s.paused,
            ))
        });
    let Some((url, codecs, tv, found, token, base, about, paused)) = taken else {
        return false;
    };
    tracing::info!("cast: this TV did not play {codecs}, going on with it converted");
    recover(&inner.refused)
        .entry(found.device.id.clone())
        .or_default()
        .insert(codecs);
    let poster = inner.registry.added(&token, "poster");
    let arc = playback.clone();
    spawn(playback, id, async move {
        let inner = self::inner(&arc);
        let (start, duration) = recover(&inner.session)
            .as_ref()
            .map_or((0.0, 0.0), |s| (s.state.position, s.state.duration));
        let start = Start {
            playback: &arc,
            inner: &inner,
            id,
            tv,
            found: &found,
            token: &token,
            base: &base,
            about,
            poster,
            start,
            duration,
            paused,
        };
        start.pass(&url, None).await.map(|_| ())
    });
    true
}

async fn poll_dlna(
    playback: Arc<Playback>,
    id: u64,
    client: Arc<dlna::Client>,
    mut hold: bool,
) -> Result<(), String> {
    let mut seen_playing = false;
    let mut misses = 0;
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let (state, at, duration) = match client.status().await {
            Ok(got) => got,
            Err(e) => {
                misses += 1;
                if misses >= 5 {
                    return Err(e);
                }
                continue;
            }
        };
        misses = 0;
        // One that is to stand still plays first, since a TV takes no pause before that.
        hold = hold && is_paused(&playback);
        if hold && state == "PLAYING" {
            hold = client.pause().await.is_err();
            seen_playing = true;
            continue;
        }
        let mut finished = false;
        update(&playback, id, |s| {
            let offset = match s.mode {
                Mode::Progressive { offset } => offset,
                _ => 0.0,
            };
            s.state.state = match state.as_str() {
                "PLAYING" => {
                    seen_playing = true;
                    CastPlayState::Playing
                }
                "PAUSED_PLAYBACK" => CastPlayState::Paused,
                "TRANSITIONING" => CastPlayState::Buffering,
                // Stopped after it played: the end, or someone pressed stop on the TV.
                "STOPPED" | "NO_MEDIA_PRESENT" if seen_playing => {
                    finished = true;
                    let near_end =
                        s.state.duration > 0.0 && s.state.position > s.state.duration - 30.0;
                    if near_end {
                        CastPlayState::Ended
                    } else {
                        CastPlayState::Stopped
                    }
                }
                _ => s.state.state,
            };
            if let Some(at) = at.filter(|a| *a > 0.0) {
                s.state.position = if offset > 0.0 && at + 1.0 >= offset {
                    at
                } else {
                    offset + at
                };
            }
            if let Some(d) = duration
                && s.state.duration <= 0.0
                && matches!(s.mode, Mode::Direct)
            {
                s.state.duration = d;
            }
        });
        if finished {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_playlist_address_splits_into_where_it_is_and_what_it_is_called() {
        let split = |u| split_playlist(u).unwrap();
        assert_eq!(
            split("http://198.51.100.7:8790/api/v1/files/7/hls/1080/index.m3u8?audio=0"),
            (
                "http://198.51.100.7:8790/api/v1/files/7/hls/1080/".into(),
                "index.m3u8?audio=0".into()
            )
        );
        assert_eq!(split("http://a/b/c.m3u8?").1, "c.m3u8");
        assert_eq!(split_playlist("nothing"), None);
    }

    #[test]
    fn a_master_playlist_leads_to_its_media_and_its_codecs() {
        let master = "#EXTM3U\n#EXT-X-MEDIA:TYPE=SUBTITLES,URI=\"sub0.m3u8\"\n\
                      #EXT-X-STREAM-INF:BANDWIDTH=1,CODECS=\"hvc1.2.4.L120.90,ec-3\"\nmedia.m3u8?audio=1\n";
        assert_eq!(
            variant(master),
            Some(("media.m3u8?audio=1".into(), "hvc1.2.4.L120.90,ec-3".into()))
        );
        assert_eq!(variant("#EXTM3U\n#EXTINF:6.0,\nseg0.ts\n"), None);
    }
}
