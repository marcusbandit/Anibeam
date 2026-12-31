//! The link to a TV (#1977). Once linked, this machine is the TV's remote whatever page is
//! open: an episode asked for plays there, and the core does what a player would around it.
//! It opens the playback session, picks the tracks the series or the languages ask for,
//! keeps the place, skips what the settings say to skip and goes on to the next episode.
//! What the TV itself does is in `tv`.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::castv2;
use super::tv::{self, About, Ask, Move, Source};
use crate::Playback;
use crate::tracks::{self, Track};
use anibeam_contract::*;
use anibeam_foundation::prefs;
use anibeam_foundation::sync::recover;
use anibeam_host_api as wire;
use anibeam_remux::Subs;
use anibeam_remux::mkv::{self, AudioCodec, SubCodec};

pub struct Linked {
    device: CastDevice,
    connected: bool,
    volume: Option<castv2::Volume>,
    on: Option<On>,
    /// The last episode asked for, so one still opening when another is gives way. See
    /// `next_turn`.
    turn: u64,
    asked: Option<u64>,
    /// The episode asked for could not be opened.
    error: Option<String>,
    opening: bool,
    /// Hears the skip windows the core finds for the session.
    _listening: anibeam_foundation::events::Listening,
}

/// The episode on the TV.
struct On {
    /// What `tv` calls this showing of it.
    showing: u64,
    session: PlaybackSession,
    /// Closed already: the episode ended and nothing came after it.
    closed: bool,
    /// The session knows how long the episode is. A file this machine does not read itself
    /// leaves that to the TV.
    measured: bool,
    state: CastState,
    file: File,
    /// The tracks asked of the TV, and the ones it last played. See `settle`.
    on_tv: Picks,
    played: Picks,
    /// Picks still on their way to the TV, which until then speaks of the tracks before.
    moving: u32,
    auto_skip: AutoSkip,
    /// The start of each window skipped. Someone who seeks back into one wants to see it.
    skipped: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Picks {
    audio: Option<i64>,
    subtitle: Option<i64>,
}

/// What the file holds, however it was read.
#[derive(Clone, Debug, Default)]
struct File {
    tracks: Vec<Track>,
    /// The subtitles that are pictures, which a TV shows only drawn into a conversion.
    pictures: Vec<i64>,
    /// The audio tracks a TV is not given.
    unheard: Vec<i64>,
    /// Beside the episode: a subtitle's id, and its path.
    beside: Vec<(i64, String)>,
    duration: f64,
    chapters: Vec<Chapter>,
}

/// Ids of subtitle files beside the episode, past any track number.
const BESIDE: i64 = 10_000;

/// A turn no link had before, so an episode still opening for a link that is over never
/// takes the place of one on the link after it.
fn next_turn() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

fn nothing_linked() -> CoreError {
    CoreError::invalid("cast", anibeam_contract::i18n::tr("core-cast-nothing", &[]))
}

fn view(l: &Linked) -> CastLink {
    let of = |kind: &str, file: &File| -> Vec<CastTrack> {
        file.tracks
            .iter()
            .filter(|t| t.kind == kind)
            .zip(1..)
            .map(|(t, place)| CastTrack {
                id: t.id as u64,
                // A file beside the episode has no number of its own to be named by.
                label: tracks::label(&Track {
                    id: if t.id < BESIDE { t.id } else { place },
                    ..t.clone()
                }),
            })
            .collect()
    };
    let state = l.on.as_ref().map(|on| &on.state);
    CastLink {
        device: l.device.clone(),
        connected: l.connected,
        asked: l.asked,
        item: l.on.as_ref().map(|on| {
            let s = &on.session;
            CastItem {
                file: s.file,
                session: s.session,
                series: s.series,
                series_title: s.series_title.clone(),
                episode_title: s.episode_title.clone(),
                code: s.code.clone(),
                is_film: s.is_film,
                is_last_episode: s.is_last_episode,
                artwork: s.artwork.clone(),
                prev: s.prev,
                next: s.next,
                audio: of("audio", &on.file),
                subtitles: of("sub", &on.file),
                audio_on: on.on_tv.audio.map(|i| i as u64),
                subtitle_on: on.on_tv.subtitle.map(|i| i as u64),
                skip_windows: s.skip_windows.clone(),
            }
        }),
        state: match (state, &l.error) {
            (_, Some(_)) => CastPlayState::Failed,
            _ if l.opening => CastPlayState::Connecting,
            (Some(s), None) => s.state,
            (None, None) if l.connected => CastPlayState::Stopped,
            (None, None) => CastPlayState::Connecting,
        },
        position: state.map_or(0.0, |s| s.position),
        duration: state.map_or(0.0, |s| s.duration),
        volume: l.volume.filter(|v| !v.fixed).map(|v| v.level),
        muted: l.volume.is_some_and(|v| v.muted),
        error: l
            .error
            .clone()
            .or_else(|| state.and_then(|s| s.error.clone())),
    }
}

/// Changes the link, if there is one, and says so.
fn change<T>(playback: &Playback, f: impl FnOnce(&mut Linked) -> T) -> Option<T> {
    let inner = tv::inner(playback);
    let (out, link) = {
        let mut l = recover(&inner.link);
        let l = l.as_mut()?;
        let before = view(l);
        let out = f(l);
        let after = view(l);
        (out, (after != before).then_some(after))
    };
    if let Some(link) = link {
        tell(playback, Some(link), None);
    }
    Some(out)
}

fn tell(playback: &Playback, link: Option<CastLink>, error: Option<String>) {
    playback.services.bus.debug(
        Stage::Playback,
        "cast link",
        EventBody::CastLinkChanged { link, error },
    );
}

pub fn get(playback: &Playback) -> Option<CastLink> {
    recover(&tv::inner(playback).link).as_ref().map(view)
}

fn reply(playback: &Playback) -> Reply {
    Reply::CastLink {
        link: get(playback),
    }
}

/// Runs `call` as the player would, off whatever thread this is.
fn later(playback: &Arc<Playback>, call: Call) {
    let arc = playback.clone();
    playback.services.handle.spawn_blocking(move || {
        if let Some(front) = arc.front.get()
            && let Err(e) = front.call(call)
        {
            tracing::debug!("cast session: {e}");
        }
    });
}

/// Closes the session of the episode that was on.
fn close(playback: &Arc<Playback>, on: Option<On>, reason: CloseReason) {
    if let Some(mut on) = on.filter(|on| !on.closed) {
        // Picked, and left before the TV came to play it.
        if let Some(kept) = picked(&mut on) {
            later(playback, kept);
        }
        later(
            playback,
            Call::ClosePlayback {
                session: on.session.session,
                position: on.state.position,
                reason,
            },
        );
    }
}

struct SkipWindows(std::sync::Weak<Playback>);

impl EventListener for SkipWindows {
    fn on_event(&self, event: Event) {
        if let EventBody::SkipWindowsReady { session, windows } = event.body
            && let Some(playback) = self.0.upgrade()
        {
            // Off the bus's own thread, which may hold what this needs.
            let arc = playback.clone();
            playback.services.handle.spawn(async move {
                change(&arc, |l| {
                    if let Some(on) = l.on.as_mut().filter(|o| o.session.session == session) {
                        on.session.skip_windows = windows;
                    }
                });
            });
        }
    }
}

pub fn connect(playback: &Arc<Playback>, device: &str) -> Result<Reply, CoreError> {
    let inner = tv::inner(playback);
    let found = tv::find_device(&inner, device)?;
    if recover(&inner.link)
        .as_ref()
        .is_some_and(|l| l.device.id == found.device.id)
    {
        return Ok(reply(playback));
    }
    end(playback);
    let link = Linked {
        device: found.device.clone(),
        // A DLNA TV has nothing to open first.
        connected: found.device.kind == CastKind::Dlna,
        volume: None,
        on: None,
        turn: next_turn(),
        asked: None,
        error: None,
        opening: false,
        _listening: anibeam_foundation::events::Listening::new(
            playback.services.bus.clone(),
            Arc::new(SkipWindows(Arc::downgrade(playback))),
        ),
    };
    let shown = view(&link);
    recover(&inner.link).replace(link);
    tell(playback, Some(shown), None);
    if let Err(e) = tv::connect(playback, &found) {
        end(playback);
        return Err(CoreError::invalid("device", e));
    }
    Ok(reply(playback))
}

/// Ends the link and what plays on it.
pub fn end(playback: &Arc<Playback>) {
    let link = recover(&tv::inner(playback).link).take();
    if let Some(link) = link {
        close(playback, link.on, CloseReason::Stopped);
        tell(playback, None, None);
    }
    tv::stop(playback);
}

/// A shell that runs the session itself takes the TV over: the link stays only on that TV.
pub fn hand_over(playback: &Arc<Playback>, device: &str) {
    let inner = tv::inner(playback);
    let same = recover(&inner.link)
        .as_ref()
        .is_some_and(|l| l.device.id == device);
    let on = if same {
        change(playback, |l| {
            l.turn = next_turn();
            l.opening = false;
            l.on.take()
        })
        .flatten()
    } else {
        let link = recover(&inner.link).take();
        if link.is_some() {
            tell(playback, None, None);
        }
        link.and_then(|l| l.on)
    };
    close(playback, on, CloseReason::Switched);
}

/// The TV is there and takes an episode.
pub fn ready(playback: &Arc<Playback>) {
    change(playback, |l| l.connected = true);
}

pub fn volume(playback: &Arc<Playback>, volume: castv2::Volume) {
    change(playback, |l| l.volume = Some(volume));
}

/// The TV ended the link.
pub fn gone(playback: &Arc<Playback>, error: Option<String>) {
    let link = recover(&tv::inner(playback).link).take();
    if let Some(link) = link {
        close(playback, link.on, CloseReason::Stopped);
        tell(playback, None, error);
    }
}

/// The TV says how `showing` goes.
pub fn moved(playback: &Arc<Playback>, showing: u64, state: &CastState) {
    enum Then {
        Tick(Call),
        Skip(Call, f64),
        Ended(Call, Option<u64>),
        Nothing,
    }
    let then = change(playback, |l| {
        let Some(on) = l.on.as_mut().filter(|o| o.showing == showing) else {
            return Then::Nothing;
        };
        on.state = state.clone();
        settle(playback, on);
        if !on.measured && state.duration > 0.0 {
            on.measured = true;
            on.file.duration = state.duration;
            later(playback, chapters(on));
        }
        match state.state {
            CastPlayState::Playing | CastPlayState::Paused => {
                let tick = Call::Tick {
                    session: on.session.session,
                    position: state.position,
                    paused: state.state == CastPlayState::Paused,
                };
                match to_skip(on, state) {
                    Some(end) => Then::Skip(tick, end),
                    None => Then::Tick(tick),
                }
            }
            CastPlayState::Ended if !on.closed => {
                on.closed = true;
                let done = Call::ClosePlayback {
                    session: on.session.session,
                    position: state.position,
                    reason: CloseReason::Ended,
                };
                Then::Ended(done, on.session.next)
            }
            _ => Then::Nothing,
        }
    });
    match then {
        Some(Then::Tick(call)) => later(playback, call),
        Some(Then::Skip(call, end)) => {
            later(playback, call);
            let _ = tv::act(playback, Move::Seek(end));
        }
        Some(Then::Ended(call, next)) => {
            later(playback, call);
            if let Some(next) = next {
                let _ = episode(playback, next, None);
            }
        }
        Some(Then::Nothing) | None => {}
    }
}

/// Tells the session how long its episode is, which its skip windows and its watched mark
/// go by.
fn chapters(on: &On) -> Call {
    Call::ReportChapters {
        session: on.session.session,
        chapters: on.file.chapters.clone(),
        duration: on.file.duration,
    }
}

/// Where to go on from when the TV is in an opening or an ending the settings skip.
fn to_skip(on: &mut On, state: &CastState) -> Option<f64> {
    if state.state != CastPlayState::Playing {
        return None;
    }
    let window = on.session.skip_windows.iter().find(|w| {
        let wanted = match w.kind {
            SkipKind::Intro => on.auto_skip.intro,
            SkipKind::Outro => on.auto_skip.outro,
        };
        // Less than a couple of seconds left is not worth a seek.
        wanted && state.position >= w.start && state.position < w.end - 2.0
    })?;
    if on.skipped.contains(&window.start) {
        return None;
    }
    on.skipped.push(window.start);
    Some(window.end)
}

/// `CastEpisode`: answers at once, and opens the episode behind it.
pub fn episode(playback: &Arc<Playback>, file: u64, from: Option<f64>) -> Result<Reply, CoreError> {
    let (turn, old) = change(playback, |l| {
        l.turn = next_turn();
        l.asked = Some(file);
        l.opening = true;
        l.error = None;
        // The old one stays in view until the new one is known.
        let old = l.on.as_mut().map(|on| {
            (
                on.session.session,
                on.state.position,
                std::mem::replace(&mut on.closed, true),
                picked(on),
            )
        });
        (l.turn, old)
    })
    .ok_or_else(nothing_linked)?;
    let arc = playback.clone();
    playback.services.handle.spawn_blocking(move || {
        // Closed first: the resume point of an episode started over is then right, and the
        // tracks picked for the last one are the next one's.
        if let (Some(front), Some((session, position, closed, kept))) = (arc.front.get(), old) {
            if let Some(kept) = kept {
                let _ = front.call(kept);
            }
            if !closed {
                let _ = front.call(Call::ClosePlayback {
                    session,
                    position,
                    reason: CloseReason::Switched,
                });
            }
        }
        if let Err(e) = open(&arc, turn, file, from) {
            let inner = tv::inner(&arc);
            let _one = recover(&inner.showing);
            let failed = change(&arc, |l| {
                (l.turn == turn).then(|| {
                    l.opening = false;
                    l.error = Some(e.to_string());
                    l.on.take()
                })
            });
            // Nobody keeps the place of the one still on the TV, so it goes with it.
            if let Some(Some(on)) = failed {
                close(&arc, on, CloseReason::Switched);
                tv::clear(&arc);
            }
        }
    });
    Ok(reply(playback))
}

fn open(
    playback: &Arc<Playback>,
    turn: u64,
    file: u64,
    from: Option<f64>,
) -> Result<(), CoreError> {
    let front = playback
        .front
        .get()
        .ok_or_else(|| CoreError::internal("no core to open the episode"))?;
    let session = match front.call(Call::OpenPlayback { file })? {
        Reply::Playback { session } => *session,
        _ => return Err(CoreError::internal("the playback reply was not one")),
    };
    let id = session.session;
    let abandon = |position: f64| {
        let _ = front.call(Call::ClosePlayback {
            session: id,
            position,
            reason: CloseReason::Switched,
        });
    };
    let read = match read_file(playback, &session) {
        Ok(read) => read,
        Err(e) => {
            abandon(session.resume_from.unwrap_or(0.0));
            return Err(e);
        }
    };
    let pick = pick(&read, &session);
    let picks = Picks {
        audio: pick.aid,
        subtitle: pick.sid,
    };
    let start = from.or(session.resume_from).unwrap_or(0.0);
    let auto_skip = playback
        .services
        .store
        .read(prefs::load_settings)
        .map(|s| s.auto_skip)
        .unwrap_or_default();
    let on = On {
        showing: 0,
        closed: false,
        measured: read.duration > 0.0,
        state: CastState {
            device: String::new(),
            kind: CastKind::Chromecast,
            file,
            state: CastPlayState::Connecting,
            position: start,
            duration: read.duration,
            error: None,
        },
        session,
        file: read,
        on_tv: picks,
        played: picks,
        moving: 0,
        auto_skip,
        skipped: Vec::new(),
    };
    let chapters = on.measured.then(|| chapters(&on));
    // Held until the TV has it, so one that fails meanwhile finds this one there to clear.
    let inner = tv::inner(playback);
    let one = recover(&inner.showing);
    let taken = change(playback, |l| {
        if l.turn != turn {
            return false;
        }
        l.on = Some(on);
        l.opening = false;
        true
    });
    if taken != Some(true) {
        drop(one);
        abandon(start);
        return Ok(());
    }
    show(playback, start, false)?;
    drop(one);
    if let Some(call) = chapters
        && let Err(e) = front.call(call)
    {
        tracing::warn!("cast: no skip windows for this episode: {e}");
    }
    Ok(())
}

/// Puts the episode of the link on the TV from `start`, with the tracks it has picked.
fn show(playback: &Arc<Playback>, start: f64, paused: bool) -> Result<(), CoreError> {
    let inner = tv::inner(playback);
    let (device, ask) = {
        let l = recover(&inner.link);
        let l = l.as_ref().ok_or_else(nothing_linked)?;
        let on = l.on.as_ref().ok_or_else(nothing_linked)?;
        (l.device.id.clone(), ask(on, start, paused))
    };
    let found = tv::find_device(&inner, &device)?;
    // Held through the start, so what the TV first says finds the showing it is about.
    let (showing, state) = tv::play(playback, found, ask)?;
    change(playback, |l| {
        if let Some(on) = &mut l.on {
            on.showing = showing;
            on.state = tv::state(playback).unwrap_or(state);
        }
    });
    Ok(())
}

fn ask(on: &On, start: f64, paused: bool) -> Ask {
    let s = &on.session;
    let (season, episode) = numbers(&s.code);
    let about = if s.is_film || s.is_extra {
        About {
            title: s
                .episode_title
                .clone()
                .filter(|_| s.is_extra)
                .unwrap_or_else(|| s.series_title.clone()),
            poster: s.artwork.clone(),
            ..About::default()
        }
    } else {
        // Without a title of its own the TV still says which episode it is, under the show's.
        let (title, series) = match &s.episode_title {
            Some(title) => (title.clone(), Some(s.series_title.clone())),
            None => (s.series_title.clone(), None),
        };
        About {
            title,
            series,
            season,
            episode,
            poster: s.artwork.clone(),
        }
    };
    Ask {
        file: s.file,
        source: source(on),
        about,
        start,
        duration: on.file.duration,
        paused,
    }
}

/// The season and the episode an episode code names: "S02E05", "EP 5".
fn numbers(code: &str) -> (Option<u32>, Option<u32>) {
    let after = |mark: char| {
        let (_, rest) = code.split_once(mark)?;
        let digits: String = rest
            .trim_start_matches(['P', ' '])
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    };
    (after('S'), after('E'))
}

fn is_there(path: &str) -> bool {
    path.starts_with("http://") || path.starts_with("https://")
}

fn source(on: &On) -> Source {
    let s = &on.session;
    if !is_there(&s.path) {
        let beside = |id: i64| on.file.beside.iter().find(|(b, _)| *b == id);
        return Source::Here {
            path: s.path.clone().into(),
            audio: on.on_tv.audio.map(|a| a as u64),
            subtitle: on.on_tv.subtitle.map(|id| match beside(id) {
                Some((_, path)) => Subs::File(path.into()),
                None => Subs::Track(id as u64),
            }),
        };
    }
    // Another computer names a track by its place among its kind.
    let place = |kind: &str, id: Option<i64>| {
        on.file
            .tracks
            .iter()
            .filter(|t| t.kind == kind)
            .position(|t| Some(t.id) == id)
    };
    let (audio, subtitle) = (
        place("audio", on.on_tv.audio),
        place("sub", on.on_tv.subtitle),
    );
    // The routes are named after a file; the file's own address is all but that.
    let at = |path: String| {
        let own = wire::file_path(0);
        format!("{}{}", s.path, &path[own.len()..])
    };
    let picture = on
        .on_tv
        .subtitle
        .is_some_and(|id| on.file.pictures.contains(&id));
    Source::There {
        original: (!picture).then(|| at(wire::cast_path(0, audio, subtitle))),
        converted: at(wire::hls_path(0, 1080, audio, subtitle)),
    }
}

fn read_file(playback: &Playback, session: &PlaybackSession) -> Result<File, CoreError> {
    if is_there(&session.path) {
        let url = format!("{}/probe", session.path);
        let probe = playback.services.handle.block_on(async {
            let get = super::relay::client()
                .get(url)
                .timeout(Duration::from_secs(20))
                .send();
            get.await?.error_for_status()?.json::<wire::Probe>().await
        });
        let probe = probe.map_err(|e| {
            CoreError::internal(anibeam_contract::i18n::tr(
                "core-cast-not-handed",
                &[("error", e.without_url().to_string().into())],
            ))
        })?;
        return Ok(from_probe(&probe));
    }
    let path = Path::new(&session.path);
    let matroska = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mkv") || e.eq_ignore_ascii_case("webm"));
    let mut file = if matroska {
        let mkv = mkv::open(path).map_err(|message| CoreError::Io {
            path: None,
            message,
        })?;
        from_matroska(&mkv)
    } else {
        // It goes to the TV as it is, with whatever the TV makes of its own tracks.
        File::default()
    };
    for (i, side) in session.sidecars.iter().enumerate() {
        let text = Path::new(&side.path)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| ["ass", "ssa", "srt"].contains(&e.to_ascii_lowercase().as_str()));
        if text && std::fs::File::open(&side.path).is_ok() {
            let id = BESIDE + i as i64;
            file.tracks.push(Track {
                id,
                kind: "sub".into(),
                lang: side.language.clone(),
                title: side.title.clone(),
                default: false,
                forced: false,
                external: true,
            });
            file.beside.push((id, side.path.clone()));
        }
    }
    Ok(file)
}

fn from_matroska(mkv: &mkv::Mkv) -> File {
    let probe = mkv::probe(mkv);
    let track = |kind: &str, number: u64, tag: &mkv::Tag| Track {
        id: number as i64,
        kind: kind.into(),
        lang: tag.language.clone(),
        title: tag.name.clone(),
        default: tag.default,
        forced: tag.forced,
        external: false,
    };
    let audio = probe.audio.iter().map(|a| track("audio", a.number, &a.tag));
    // Pictures cannot be drawn into what goes as it is.
    let subs = probe
        .subs
        .iter()
        .filter(|s| !matches!(s.codec, SubCodec::Other(_)))
        .map(|s| track("sub", s.number, &s.tag));
    let unheard = probe
        .audio
        .iter()
        .filter(|a| matches!(a.codec, AudioCodec::Other(_)))
        .map(|a| a.number as i64)
        .collect();
    File {
        tracks: audio.chain(subs).collect(),
        unheard,
        duration: probe.duration_ms as f64 / 1000.0,
        chapters: mkv::chapters(mkv)
            .into_iter()
            .map(|(title, start)| Chapter { title, start })
            .collect(),
        ..File::default()
    }
}

fn from_probe(probe: &wire::Probe) -> File {
    let mut file = File {
        duration: probe.duration,
        chapters: probe
            .chapters
            .iter()
            .map(|c| Chapter {
                title: c.title.clone(),
                start: c.start,
            })
            .collect(),
        ..File::default()
    };
    let lists = [("audio", &probe.audio), ("sub", &probe.subtitles)];
    for (kind, list) in lists {
        for t in list {
            let id = file.tracks.len() as i64 + 1;
            // ffmpeg's own names for the text formats a TV is given as they are.
            let text = matches!(t.codec.as_str(), "ass" | "ssa" | "subrip" | "srt" | "text");
            if kind == "sub" && !text {
                file.pictures.push(id);
            }
            let heard = ["aac", "ac3", "eac3", "mp3", "opus", "flac"];
            if kind == "audio" && !heard.contains(&t.codec.as_str()) {
                file.unheard.push(id);
            }
            file.tracks.push(Track {
                id,
                kind: kind.into(),
                lang: t.language.clone(),
                title: t.title.clone(),
                default: t.default,
                forced: false,
                external: false,
            });
        }
    }
    file
}

/// The tracks a player would start with, but one the TV takes as it is where another speaks
/// the same language: words over pictures, which leave the video alone, and audio it can be
/// given over audio it cannot.
fn pick(file: &File, session: &PlaybackSession) -> tracks::Pick {
    let choose =
        |list: &[Track]| tracks::pick(list, &session.track_choice, &session.subtitle_defaults);
    let first = choose(&file.tracks);
    let plain: Vec<Track> = file
        .tracks
        .iter()
        .filter(|t| !file.pictures.contains(&t.id) && !file.unheard.contains(&t.id))
        .cloned()
        .collect();
    let other = choose(&plain);
    let lang = |id: Option<i64>| {
        let t = file.tracks.iter().find(|t| Some(t.id) == id)?;
        t.lang.clone()
    };
    let better = |first: Option<i64>, other: Option<i64>, not: &[i64]| {
        let same = match (lang(first), lang(other)) {
            (Some(a), Some(b)) => tracks::same_lang(&a, &b),
            _ => false,
        };
        match first {
            Some(id) if same && not.contains(&id) => other,
            _ => first,
        }
    };
    tracks::Pick {
        aid: better(first.aid, other.aid, &file.unheard),
        sid: better(first.sid, other.sid, &file.pictures),
    }
}

/// Changes a track on the TV. `settle` keeps it for the series once it plays there.
fn choose(playback: &Arc<Playback>, audio: bool, id: Option<i64>) -> Result<Reply, CoreError> {
    let kind = if audio { "audio" } else { "sub" };
    let done = change(playback, |l| {
        let on = l.on.as_mut()?;
        if let Some(id) = id {
            let mut tracks = on.file.tracks.iter();
            tracks.find(|t| t.kind == kind && t.id == id)?;
        }
        let failed = on.state.state == CastPlayState::Failed;
        let slot = if audio {
            &mut on.on_tv.audio
        } else {
            &mut on.on_tv.subtitle
        };
        // One that failed is worth asking for again.
        let same = *slot == id && !failed;
        let before = std::mem::replace(slot, id);
        // Words the TV already has beside the video are switched there; anything else is
        // another stream.
        let words = |id: &i64| !on.file.pictures.contains(id) && *id < BESIDE;
        let place = id.map(|id| {
            on.file
                .tracks
                .iter()
                .filter(|t| t.kind == "sub" && words(&t.id))
                .position(|t| t.id == id)
        });
        let beside = match place {
            _ if audio || failed => None,
            Some(None) => None,
            Some(Some(i)) => Some(Some(i)),
            None => Some(None),
        };
        let session = on.session.session;
        on.moving += u32::from(!same);
        Some((same, before, session, beside, on.state.position))
    })
    .flatten();
    let (same, before, session, beside, position) = done.ok_or_else(nothing_linked)?;
    if same {
        return Ok(reply(playback));
    }
    let moved = match beside {
        Some(place) if tv::has_words(playback) => tv::act(playback, Move::Subtitle(place)),
        _ => {
            let inner = tv::inner(playback);
            let _one = recover(&inner.showing);
            show(playback, position, tv::is_paused(playback))
        }
    };
    change(playback, |l| {
        let on = l.on.as_mut();
        let Some(on) = on.filter(|on| on.session.session == session) else {
            return;
        };
        on.moving -= 1;
        if moved.is_ok() {
            settle(playback, on);
            return;
        }
        // It never left this machine, so the TV has what it had, unless another was picked
        // meanwhile.
        let slot = if audio {
            &mut on.on_tv.audio
        } else {
            &mut on.on_tv.subtitle
        };
        if *slot == id {
            *slot = before;
        }
    });
    moved?;
    Ok(reply(playback))
}

/// Once the TV plays the tracks asked of it, the ones picked are kept for the series. When it
/// failed on them, the ones it played last are back.
fn settle(playback: &Arc<Playback>, on: &mut On) {
    if on.moving > 0 || on.on_tv == on.played {
        return;
    }
    match on.state.state {
        CastPlayState::Playing | CastPlayState::Paused => {}
        CastPlayState::Failed => {
            on.on_tv = on.played;
            return;
        }
        _ => return,
    }
    if let Some(kept) = picked(on) {
        later(playback, kept);
    }
}

/// The tracks picked that are not kept for the series yet, kept from here on.
fn picked(on: &mut On) -> Option<Call> {
    if on.on_tv == on.played {
        return None;
    }
    let of = |id: i64| {
        let t = on.file.tracks.iter().find(|t| t.id == id)?;
        Some(tracks::track_ref(&on.file.tracks, t))
    };
    let choice = &mut on.session.track_choice;
    if on.on_tv.audio != on.played.audio {
        choice.audio = on.on_tv.audio.and_then(of);
    }
    if on.on_tv.subtitle != on.played.subtitle {
        choice.subtitle = Some(match on.on_tv.subtitle.and_then(of) {
            Some(track) => SubtitleChoice::Track { track },
            None => SubtitleChoice::Off,
        });
    }
    let kept = Call::SetTrackChoice {
        series: on.session.series,
        audio: choice.audio.clone(),
        subtitle: choice.subtitle.clone(),
    };
    on.played = on.on_tv;
    Some(kept)
}

/// The link's own calls.
pub fn call(playback: &Arc<Playback>, call: Call) -> Result<Reply, CoreError> {
    match call {
        Call::CastConnect { device } => connect(playback, &device),
        Call::CastEpisode { file, from } => episode(playback, file, from),
        Call::CastAudio { track } => choose(playback, true, Some(track as i64)),
        Call::CastSubtitles { track } => choose(playback, false, track.map(|t| t as i64)),
        Call::CastVolume { level } => {
            tv::volume(playback, castv2::Command::Volume(level))?;
            Ok(Reply::Ok)
        }
        Call::CastMute { muted } => {
            tv::volume(playback, castv2::Command::Mute(muted))?;
            Ok(Reply::Ok)
        }
        Call::GetCastLink => Ok(reply(playback)),
        _ => Err(CoreError::internal("not a cast call")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_episode_code_gives_its_numbers() {
        assert_eq!(numbers("S02E05"), (Some(2), Some(5)));
        assert_eq!(numbers("EP 12"), (None, Some(12)));
        assert_eq!(numbers("EP 5.5"), (None, Some(5)));
        assert_eq!(numbers("NCOP 1"), (None, None));
    }

    #[test]
    fn pictures_give_way_to_words_in_the_same_language_only() {
        let sub = |codec: &str, language: &str| wire::Track {
            codec: codec.into(),
            language: Some(language.into()),
            ..wire::Track::default()
        };
        let session = |languages: &[&str]| PlaybackSession {
            subtitle_defaults: SubtitleDefaults {
                subtitle_languages: languages.iter().map(|l| l.to_string()).collect(),
                ..SubtitleDefaults::default()
            },
            ..empty()
        };
        let file = from_probe(&wire::Probe {
            subtitles: vec![
                sub("hdmv_pgs_subtitle", "eng"),
                sub("subrip", "eng"),
                sub("hdmv_pgs_subtitle", "dan"),
            ],
            ..wire::Probe::default()
        });
        assert_eq!(pick(&file, &session(&["en"])).sid, Some(2));
        assert_eq!(pick(&file, &session(&["da"])).sid, Some(3));
    }

    #[test]
    fn audio_the_tv_is_not_given_gives_way_in_the_same_language_only() {
        let audio = |id: i64, language: &str| Track {
            id,
            kind: "audio".into(),
            lang: Some(language.into()),
            title: None,
            default: id == 1,
            forced: false,
            external: false,
        };
        let mut file = File {
            tracks: vec![audio(1, "jpn"), audio(2, "eng"), audio(3, "ja")],
            unheard: vec![1],
            ..File::default()
        };
        assert_eq!(pick(&file, &empty()).aid, Some(3));
        file.tracks.pop();
        assert_eq!(pick(&file, &empty()).aid, Some(1));

        // The same for an episode on another computer.
        let there = |codec: &str, default: bool| wire::Track {
            codec: codec.into(),
            language: Some("jpn".into()),
            default,
            ..wire::Track::default()
        };
        let file = from_probe(&wire::Probe {
            audio: vec![there("truehd", true), there("aac", false)],
            ..wire::Probe::default()
        });
        assert_eq!(pick(&file, &empty()).aid, Some(2));
    }

    fn empty() -> PlaybackSession {
        PlaybackSession {
            session: 1,
            file: 1,
            path: "http://198.51.100.7:8790/api/v1/files/7".into(),
            series: 1,
            series_title: "Sample Show".into(),
            episode_title: None,
            code: "S01E02".into(),
            is_extra: false,
            is_film: false,
            is_last_episode: false,
            resume_from: None,
            prev: None,
            next: None,
            next_is_season: false,
            sidecars: Vec::new(),
            skip_windows: Vec::new(),
            artwork: None,
            subtitle_defaults: SubtitleDefaults::default(),
            track_choice: TrackChoice::default(),
            crop: None,
        }
    }

    fn on(file: File, audio: Option<i64>, subtitle: Option<i64>) -> On {
        On {
            showing: 1,
            session: empty(),
            closed: false,
            measured: true,
            state: CastState {
                device: "TV".into(),
                kind: CastKind::Chromecast,
                file: 1,
                state: CastPlayState::Playing,
                position: 0.0,
                duration: 0.0,
                error: None,
            },
            file,
            on_tv: Picks { audio, subtitle },
            played: Picks { audio, subtitle },
            moving: 0,
            auto_skip: AutoSkip {
                intro: true,
                outro: false,
            },
            skipped: Vec::new(),
        }
    }

    #[test]
    fn an_episode_elsewhere_is_asked_for_as_it_is_unless_pictures_must_be_drawn_in() {
        let track = |codec: &str| wire::Track {
            codec: codec.into(),
            ..wire::Track::default()
        };
        let file = from_probe(&wire::Probe {
            audio: vec![track("aac"), track("eac3")],
            subtitles: vec![track("ass"), track("hdmv_pgs_subtitle")],
            ..wire::Probe::default()
        });
        let asked = |subtitle| match source(&on(file.clone(), Some(2), Some(subtitle))) {
            Source::There {
                original,
                converted,
            } => (original, converted),
            Source::Here { .. } => panic!("not here"),
        };
        let at = "http://198.51.100.7:8790/api/v1/files/7";
        assert_eq!(
            asked(3),
            (
                Some(format!("{at}/cast/index.m3u8?audio=1&subs=0")),
                format!("{at}/hls/1080/index.m3u8?audio=1&burn=0")
            )
        );
        assert_eq!(
            asked(4),
            (None, format!("{at}/hls/1080/index.m3u8?audio=1&burn=1"))
        );
    }

    #[test]
    fn an_opening_is_skipped_once_and_only_where_the_settings_say() {
        let mut on = on(File::default(), None, None);
        let window = |kind, start: f64| SkipWindow {
            kind,
            start,
            end: start + 90.0,
            source: SkipSource::Chapters,
        };
        on.session.skip_windows = vec![
            window(SkipKind::Intro, 60.0),
            window(SkipKind::Outro, 1300.0),
        ];
        let mut at = |position: f64| {
            let state = CastState {
                position,
                ..on.state.clone()
            };
            to_skip(&mut on, &state)
        };
        assert_eq!(at(59.0), None);
        assert_eq!(at(60.4), Some(150.0));
        assert_eq!(at(70.0), None);
        assert_eq!(at(1301.0), None);
    }
}
