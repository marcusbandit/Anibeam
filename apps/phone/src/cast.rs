//! The phone as the remote of a linked TV. The core keeps the link and runs the episode on
//! it; here is what shows it: the sheet that picks a TV, the bar over the tabs, the control
//! panel, and the notification that keeps the phone sending while its screen is off. While a
//! link is up, an episode picked anywhere in the app plays on the TV.

use std::cell::RefCell;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anibeam_core::{
    Call, CastDevice, CastItem, CastKind, CastLink, CastPlayState, CloseReason, EventBody, Reply,
    SkipKind,
};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};

use crate::{AppWindow, Band, CastData, PickRow};

/// How long Wi-Fi multicast is held open while the sheet looks for devices.
const LOOK_FOR: Duration = Duration::from_secs(10);
/// How long the bar says why a link ended.
const SAY_FOR: Duration = Duration::from_secs(6);

/// The sheets of the panel, by `CastData.sheet`'s number.
const DEVICES: i32 = 1;
const AUDIO: i32 = 2;
const SUBTITLES: i32 = 3;

#[derive(Default)]
struct State {
    window: Option<slint::Weak<AppWindow>>,
    link: Option<CastLink>,
    devices: Vec<CastDevice>,
    /// The poster on show, by its file.
    poster: Option<String>,
    look: Timer,
    say: Timer,
    /// When the volume was last moved here: the TV's own word on it trails a drag.
    volume_set: Option<Instant>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn data(f: impl FnOnce(&CastData)) {
    let window = STATE.with(|s| s.borrow().window.as_ref().and_then(|w| w.upgrade()));
    if let Some(w) = window {
        f(&w.global::<CastData>());
    }
}

pub fn install(window: &AppWindow) {
    STATE.with(|s| s.borrow_mut().window = Some(window.as_weak()));
    let d = window.global::<CastData>();
    d.on_pick_device(pick_device);
    d.on_open_sheet(open_sheet);
    d.on_close_sheet(|| data(|d| d.set_sheet(0)));
    d.on_pick(pick);
    d.on_toggle_pause(|| {
        let going = |l: &CastLink| {
            use CastPlayState::{Buffering, Connecting, Playing};
            matches!(l.state, Connecting | Buffering | Playing)
        };
        if let Some(call) = with_link(|l| if going(l) { Call::CastPause } else { go_on(l) }) {
            send(call);
        }
    });
    d.on_seek(|to| seek(to as f64));
    d.on_seek_by(|by| seek_by(by as f64));
    d.on_neighbour(neighbour);
    d.on_skip(|| {
        if let Some(end) = with_link(skip_end).flatten() {
            seek(end);
        }
    });
    d.on_set_volume(|level| {
        STATE.with(|s| s.borrow_mut().volume_set = Some(Instant::now()));
        send(Call::CastVolume {
            level: level.into(),
        })
    });
    d.on_toggle_mute(|| {
        if let Some(muted) = with_link(|l| l.muted) {
            send(Call::CastMute { muted: !muted });
        }
    });
    d.on_stop(|| send(Call::CastStop));
    // The core outlives the window, and so does a link made before this one.
    refresh();
}

/// Reads the link from the core, for a window that opens over one.
fn refresh() {
    crate::local::call_off_thread("cast-link", Call::GetCastLink, |answer| {
        if let Ok(Reply::CastLink { link }) = answer {
            show(link, None);
        }
    });
}

pub fn relocalize() {
    let link = STATE.with(|s| s.borrow().link.clone());
    show(link, None);
}

fn with_link<T>(f: impl FnOnce(&CastLink) -> T) -> Option<T> {
    STATE.with(|s| s.borrow().link.as_ref().map(f))
}

/// Whether a TV is linked, so what is picked plays there.
pub fn linked() -> bool {
    STATE.with(|s| s.borrow().link.is_some())
}

/// Sends the TV an order, in turn after those before it; a refusal is said on the bar. A
/// drag on the volume sends only where it stands once the last order is through.
fn send(call: Call) {
    static ORDERS: OnceLock<Sender<Call>> = OnceLock::new();
    let orders = ORDERS.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Call>();
        std::thread::spawn(move || {
            let mut held = None;
            while let Some(call) = held.take().or_else(|| rx.recv().ok()) {
                if matches!(call, Call::CastVolume { .. }) {
                    held = rx.try_recv().ok();
                    if matches!(held, Some(Call::CastVolume { .. })) {
                        continue;
                    }
                }
                let Some(core) = crate::local::core() else {
                    continue;
                };
                if let Err(e) = core.call(call) {
                    let _ = slint::invoke_from_event_loop(move || say(&e.to_string()));
                }
            }
        });
        tx
    });
    let _ = orders.send(call);
}

/// Plays `file` on the linked TV, from where it was left, and opens the panel.
pub fn play(file: u64) {
    data(|d| d.set_open(true));
    send(Call::CastEpisode { file, from: None });
}

/// Play, pressed on what stands still: a paused episode goes on, one that ended starts over
/// and one that failed or was stopped is tried again.
fn go_on(link: &CastLink) -> Call {
    let from = match link.state {
        CastPlayState::Ended => Some(0.0),
        CastPlayState::Failed | CastPlayState::Stopped => None,
        _ => return Call::CastPlay,
    };
    // The one asked for last, which is not the one shown when it did not open.
    match link.asked.or(link.item.as_ref().map(|i| i.file)) {
        Some(file) => Call::CastEpisode { file, from },
        None => Call::CastPlay,
    }
}

fn seek(to: f64) {
    let to = with_link(|l| {
        if l.duration > 0.0 {
            to.clamp(0.0, l.duration)
        } else {
            to.max(0.0)
        }
    });
    if let Some(to) = to {
        // The bar goes there now, not when the TV has said so.
        data(|d| d.set_position(to as f32));
        STATE.with(|s| {
            if let Some(l) = s.borrow_mut().link.as_mut() {
                l.position = to;
            }
        });
        send(Call::CastSeek { to });
    }
}

fn seek_by(by: f64) {
    if let Some(at) = with_link(|l| l.position) {
        seek(at + by);
    }
}

fn neighbour(forward: bool) {
    let file = with_link(|l| {
        l.item
            .as_ref()
            .and_then(|i| if forward { i.next } else { i.prev })
    });
    if let Some(file) = file.flatten() {
        send(Call::CastEpisode { file, from: None });
    }
}

/// Where the opening or the ending the TV is in ends.
fn skip_end(link: &CastLink) -> Option<f64> {
    let item = link.item.as_ref()?;
    let at = link.position;
    let w = item
        .skip_windows
        .iter()
        .find(|w| at >= w.start && at < w.end - 2.0)?;
    Some(w.end)
}

/// Opens the sheet of TVs and looks for them.
pub fn pick_device() {
    open_sheet(DEVICES);
}

fn open_sheet(sheet: i32) {
    if sheet == DEVICES {
        look();
    }
    data(|d| d.set_sheet(sheet));
    fill_sheet();
}

/// Looks around the network, holding Wi-Fi multicast open for that long.
fn look() {
    crate::platform::multicast(true);
    crate::local::call_off_thread("cast-look", Call::CastDevices, |answer| {
        if let Ok(Reply::CastDevices { devices }) = answer {
            found(devices);
        }
    });
    STATE.with(|s| {
        s.borrow().look.start(TimerMode::SingleShot, LOOK_FOR, || {
            crate::platform::multicast(false)
        })
    });
}

fn found(devices: Vec<CastDevice>) {
    STATE.with(|s| s.borrow_mut().devices = devices);
    fill_sheet();
}

/// The rows of the sheet that is up.
fn fill_sheet() {
    data(|d| {
        let (title, rows) = STATE.with(|s| sheet(&s.borrow(), d.get_sheet()));
        d.set_sheet_title(title.into());
        d.set_sheet_rows(ModelRc::new(VecModel::from(rows)));
    });
}

fn sheet(s: &State, sheet: i32) -> (String, Vec<PickRow>) {
    let row = |label: String, active: bool| PickRow {
        label: label.into(),
        active,
    };
    let item = s.link.as_ref().and_then(|l| l.item.as_ref());
    match (sheet, item) {
        (DEVICES, _) => {
            let on = s.link.as_ref().map(|l| l.device.id.as_str());
            let title = if s.devices.is_empty() {
                tr!("player-cast-searching")
            } else {
                tr!("phone-player-cast-to")
            };
            let rows = s.devices.iter().map(|dev| {
                let kind = match dev.kind {
                    CastKind::Chromecast => {
                        dev.model.clone().unwrap_or_else(|| "Chromecast".into())
                    }
                    CastKind::Dlna => tr!("phone-player-cast-tv"),
                };
                row(
                    format!("{}   {kind}", dev.name),
                    on == Some(dev.id.as_str()),
                )
            });
            (title, rows.collect())
        }
        (AUDIO, Some(item)) => (
            tr!("player-audio"),
            item.audio
                .iter()
                .map(|t| row(t.label.clone(), item.audio_on == Some(t.id)))
                .collect(),
        ),
        (SUBTITLES, Some(item)) => {
            let off = row(tr!("common-off"), item.subtitle_on.is_none());
            let tracks = item
                .subtitles
                .iter()
                .map(|t| row(t.label.clone(), item.subtitle_on == Some(t.id)));
            (
                tr!("player-subtitles"),
                std::iter::once(off).chain(tracks).collect(),
            )
        }
        _ => (String::new(), Vec::new()),
    }
}

/// A row of the sheet that is up.
fn pick(i: i32) {
    let i = i.max(0) as usize;
    let mut sheet = 0;
    data(|d| {
        sheet = d.get_sheet();
        d.set_sheet(0);
    });
    let item = |f: fn(&CastItem, usize) -> Option<u64>| {
        with_link(|l| l.item.as_ref().and_then(|item| f(item, i))).flatten()
    };
    match sheet {
        DEVICES => {
            let device = STATE.with(|s| s.borrow().devices.get(i).cloned());
            if let Some(device) = device {
                connect(device);
            }
        }
        AUDIO => {
            if let Some(track) = item(|item, i| item.audio.get(i).map(|t| t.id)) {
                send(Call::CastAudio { track });
            }
        }
        SUBTITLES => {
            let track = match i {
                0 => None,
                _ => item(|item, i| item.subtitles.get(i - 1).map(|t| t.id)),
            };
            if i == 0 || track.is_some() {
                send(Call::CastSubtitles { track });
            }
        }
        _ => {}
    }
}

/// Links `device`, and takes what plays along: the episode in the player here, or the one on
/// the TV linked before.
fn connect(device: CastDevice) {
    let on_tv = with_link(|l| {
        let same = l.device.id == device.id;
        (same, l.item.as_ref().map(|i| (i.file, l.position)))
    });
    let playing = crate::player::on_page();
    let along = match (playing, on_tv) {
        (Some(here), _) => Some(here),
        (None, Some((true, _))) => {
            data(|d| d.set_open(true));
            return;
        }
        (None, Some((false, there))) => there,
        (None, None) => None,
    };
    if playing.is_some() {
        crate::player::close_page(CloseReason::Stopped);
    }
    data(|d| d.set_open(true));
    let connect = Call::CastConnect { device: device.id };
    crate::local::call_off_thread("cast-connect", connect, move |answer| match answer {
        Ok(reply) => {
            if let Reply::CastLink { link } = reply {
                show(link, None);
            }
            if let Some((file, at)) = along {
                send(Call::CastEpisode {
                    file,
                    from: Some(at),
                });
            }
        }
        Err(e) => {
            data(|d| d.set_open(false));
            say(&e.to_string());
        }
    });
}

/// The core's word on the link and the TVs around. Called on the core's event thread.
pub fn core_event(body: &EventBody) {
    match body {
        EventBody::CastLinkChanged { link, error } => {
            keep_sending(link.as_ref());
            let (link, error) = (link.clone(), error.clone());
            let _ = slint::invoke_from_event_loop(move || show(link, error));
        }
        EventBody::CastDevicesChanged { devices } => {
            let devices = devices.clone();
            let _ = slint::invoke_from_event_loop(move || found(devices));
        }
        _ => {}
    }
}

/// Says why a link ended, or an order failed, where the bar is.
fn say(line: &str) {
    data(|d| d.set_notice(line.into()));
    STATE.with(|s| {
        s.borrow().say.start(TimerMode::SingleShot, SAY_FOR, || {
            data(|d| d.set_notice("".into()))
        })
    });
}

/// What the TV is doing, where the buttons and the bar do not show it.
fn line(link: &CastLink) -> String {
    if let Some(e) = &link.error {
        return e.clone();
    }
    match link.state {
        CastPlayState::Connecting => tr!("player-connecting"),
        CastPlayState::Buffering => tr!("phone-player-cast-loading"),
        CastPlayState::Playing | CastPlayState::Paused => String::new(),
        CastPlayState::Ended => tr!("phone-player-cast-finished"),
        CastPlayState::Failed | CastPlayState::Stopped if link.item.is_some() => {
            tr!("phone-player-cast-stopped")
        }
        CastPlayState::Failed | CastPlayState::Stopped => String::new(),
    }
}

/// The line that names the TV.
fn place(link: &CastLink) -> String {
    let device = link.device.name.as_str();
    let over = matches!(link.state, CastPlayState::Ended | CastPlayState::Stopped);
    match link.item {
        Some(_) if link.error.is_some() || over => device.into(),
        Some(_) => tr!("player-cast-playing-on", device = device),
        None => tr!("phone-cast-linked", device = device),
    }
}

/// "S01E04  The title", or what of it there is.
fn episode(item: &CastItem) -> String {
    let title = item.episode_title.as_deref().unwrap_or_default();
    match (item.is_film, item.code.as_str(), title) {
        (true, _, _) => String::new(),
        (_, code, "") => code.into(),
        (_, "", title) => title.into(),
        (_, code, title) => format!("{code}  {title}"),
    }
}

fn show(link: Option<CastLink>, error: Option<String>) {
    let before = STATE.with(|s| std::mem::replace(&mut s.borrow_mut().link, link.clone()));
    if let Some(e) = &error {
        say(e);
    }
    let Some(link) = link else {
        STATE.with(|s| s.borrow_mut().poster = None);
        data(|d| {
            d.set_linked(false);
            d.set_open(false);
            d.set_sheet(0);
            d.set_has_item(false);
            d.set_has_poster(false);
            d.set_poster(Default::default());
        });
        return;
    };
    let busy = matches!(
        link.state,
        CastPlayState::Connecting | CastPlayState::Buffering
    );
    let skip = skip_end(&link).and(link.item.as_ref()).and_then(|item| {
        let w = item
            .skip_windows
            .iter()
            .find(|w| link.position >= w.start && link.position < w.end)?;
        Some(match w.kind {
            SkipKind::Intro => tr!("player-skip-intro"),
            SkipKind::Outro => tr!("player-skip-outro"),
        })
    });
    let dragged = STATE
        .with(|s| s.borrow().volume_set)
        .is_some_and(|at| at.elapsed() < Duration::from_millis(1500));
    data(|d| {
        d.set_linked(true);
        d.set_place(place(&link).into());
        d.set_line(line(&link).into());
        d.set_failed(link.error.is_some());
        d.set_busy(busy);
        d.set_paused(link.state != CastPlayState::Playing && !busy);
        d.set_position(link.position as f32);
        d.set_duration(link.duration as f32);
        d.set_has_volume(link.volume.is_some());
        if !dragged {
            d.set_volume(link.volume.unwrap_or_default() as f32);
        }
        d.set_muted(link.muted);
        d.set_skip_label(skip.unwrap_or_default().into());
        d.set_has_item(link.item.is_some());
        d.set_has_prev(link.item.as_ref().is_some_and(|i| i.prev.is_some()));
        d.set_has_next(link.item.as_ref().is_some_and(|i| i.next.is_some()));
        if let Some(item) = &link.item {
            d.set_title(item.series_title.clone().into());
            d.set_episode(episode(item).into());
            d.set_audio_choice(item.audio.len() > 1);
            d.set_subs_available(!item.subtitles.is_empty());
            d.set_subs_on(item.subtitle_on.is_some());
        }
    });
    show_bands(before.as_ref(), &link);
    show_poster(link.item.as_ref().and_then(|i| i.artwork.clone()));
    let tracks = |l: &CastLink| {
        l.item.as_ref().map(|i| {
            let ids = (i.audio_on, i.subtitle_on);
            (i.session, i.audio.len(), i.subtitles.len(), ids)
        })
    };
    if before.as_ref().map(tracks) != Some(tracks(&link)) {
        fill_sheet();
    }
}

/// The skip windows on the bar, only when they or the length they are drawn against change.
fn show_bands(before: Option<&CastLink>, link: &CastLink) {
    let of = |l: &CastLink| {
        let windows = l.item.as_ref().map(|i| i.skip_windows.clone());
        (windows.unwrap_or_default(), l.duration)
    };
    let (windows, duration) = of(link);
    if before.map(of).as_ref() == Some(&(windows.clone(), duration)) {
        return;
    }
    let bands: Vec<Band> = windows
        .iter()
        .filter(|_| duration > 0.0)
        .map(|w| Band {
            start: (w.start / duration).clamp(0.0, 1.0) as f32,
            end: (w.end / duration).clamp(0.0, 1.0) as f32,
            intro: w.kind == SkipKind::Intro,
        })
        .collect();
    data(|d| d.set_bands(ModelRc::new(VecModel::from(bands))));
}

fn show_poster(path: Option<String>) {
    let same = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let same = s.poster == path;
        s.poster.clone_from(&path);
        same
    });
    if same {
        return;
    }
    data(|d| d.set_has_poster(false));
    let Some(path) = path else { return };
    let asked = path.clone();
    let land = move |poster: Option<crate::posters::Poster>| {
        // Another episode's poster may have been asked for since.
        let current = STATE.with(|s| s.borrow().poster.as_deref() == Some(asked.as_str()));
        if let (true, Some(poster)) = (current, poster) {
            data(|d| {
                d.set_poster(poster.image);
                d.set_has_poster(true);
            });
        }
    };
    match crate::posters::cached(&path) {
        Some(poster) => land(Some(poster)),
        None => crate::posters::load(path, land),
    }
}

/// What the notification and the lock screen show of the link.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Remote {
    /// The notification channel's name and the buttons', in the app's language.
    channel: String,
    words: Words,
    title: String,
    episode: String,
    place: String,
    poster: Option<String>,
    playing: bool,
    busy: bool,
    /// Milliseconds.
    position: i64,
    duration: i64,
    prev: bool,
    next: bool,
    /// 0 to 100, or -1 on a TV whose volume is its own.
    volume: i32,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
struct Words {
    play: String,
    pause: String,
    prev: String,
    next: String,
}

impl Remote {
    fn of(link: &CastLink) -> Remote {
        let item = link.item.as_ref();
        let place = place(link);
        let ms = |secs: f64| (secs * 1000.0) as i64;
        Remote {
            channel: tr!("phone-cast-channel"),
            words: Words {
                play: tr!("common-play"),
                pause: tr!("phone-cast-pause"),
                prev: tr!("phone-cast-previous"),
                next: tr!("phone-cast-next"),
            },
            title: item.map_or_else(|| place.clone(), |i| i.series_title.clone()),
            episode: item.map(episode).unwrap_or_default(),
            place,
            poster: item.and_then(|i| i.artwork.clone()),
            playing: link.state == CastPlayState::Playing,
            busy: item.is_some()
                && matches!(
                    link.state,
                    CastPlayState::Connecting | CastPlayState::Buffering
                ),
            position: ms(link.position),
            duration: ms(link.duration),
            prev: item.is_some_and(|i| i.prev.is_some()),
            next: item.is_some_and(|i| i.next.is_some()),
            volume: link.volume.map_or(-1, |v| (v * 100.0).round() as i32),
        }
    }

    /// Whether Android, which counts the time on by itself while it plays, shows `self`
    /// already from having been told `before` that long ago.
    fn follows(&self, before: &Remote, since: Duration) -> bool {
        let ran = if before.playing {
            since.as_millis() as i64
        } else {
            0
        };
        let expected = before.position + ran;
        let still = Remote {
            position: before.position,
            ..self.clone()
        };
        still == *before && (self.position - expected).abs() < 1500
    }
}

/// Keeps the notification in step with the link. It holds a foreground service, without
/// which Android would stop this phone from sending once its screen is off. It goes by the
/// core and not by the window, which Android may take away while the TV plays on.
fn keep_sending(link: Option<&CastLink>) {
    static TOLD: Mutex<Option<(Remote, Instant)>> = Mutex::new(None);
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    let Some(link) = link else {
        if told.take().is_some() {
            crate::platform::cast_ended();
        }
        return;
    };
    let now = Remote::of(link);
    if let Some((before, at)) = told.as_ref()
        && now.follows(before, at.elapsed())
    {
        return;
    }
    crate::platform::cast_shown(&now);
    *told = Some((now, Instant::now()));
}

/// A button of the notification, the lock screen, a headset or the volume keys. Off the UI
/// thread, since there may be no window.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn pressed(what: &str, value: i64) {
    let Some(core) = crate::local::core() else {
        return;
    };
    let what = what.to_string();
    std::thread::spawn(move || {
        let Ok(Reply::CastLink { link: Some(link) }) = core.call(Call::GetCastLink) else {
            return;
        };
        if let Some(call) = order(&link, &what, value)
            && let Err(e) = core.call(call)
        {
            crate::local::log(&format!("cast: {what} from the notification: {e}"));
        }
    });
}

/// The call a button stands for.
fn order(link: &CastLink, what: &str, value: i64) -> Option<Call> {
    let item = link.item.as_ref();
    let to = |file: Option<u64>| file.map(|file| Call::CastEpisode { file, from: None });
    match what {
        "play" => Some(go_on(link)),
        "pause" => Some(Call::CastPause),
        "next" => to(item?.next),
        "prev" => to(item?.prev),
        "seek" => Some(Call::CastSeek {
            to: value as f64 / 1000.0,
        }),
        "by" => Some(Call::CastSeek {
            to: (link.position + value as f64 / 1000.0).max(0.0),
        }),
        "volume" => Some(Call::CastVolume {
            level: (value as f64 / 100.0).clamp(0.0, 1.0),
        }),
        "stop" => Some(Call::CastStop),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> CastLink {
        CastLink {
            device: CastDevice {
                id: "tv".into(),
                name: "Living room".into(),
                model: None,
                kind: CastKind::Chromecast,
                address: "198.51.100.20".into(),
            },
            connected: true,
            asked: Some(4),
            item: Some(CastItem {
                file: 4,
                session: 1,
                series: 2,
                series_title: "Sample Show".into(),
                episode_title: Some("The start".into()),
                code: "S01E04".into(),
                is_film: false,
                artwork: None,
                prev: Some(3),
                next: None,
                audio: Vec::new(),
                subtitles: Vec::new(),
                audio_on: None,
                subtitle_on: None,
                skip_windows: Vec::new(),
            }),
            state: CastPlayState::Playing,
            position: 60.0,
            duration: 1400.0,
            volume: Some(0.4),
            muted: false,
            error: None,
        }
    }

    #[test]
    fn the_notification_is_told_only_what_it_does_not_show_already() {
        let told = Remote::of(&link());
        let at = |position: f64, state: CastPlayState| {
            Remote::of(&CastLink {
                position,
                state,
                ..link()
            })
        };
        let ten = Duration::from_secs(10);
        // It counts the seconds of a playing episode itself.
        assert!(at(70.4, CastPlayState::Playing).follows(&told, ten));
        assert!(!at(200.0, CastPlayState::Playing).follows(&told, ten));
        assert!(!at(70.0, CastPlayState::Paused).follows(&told, ten));
        // Paused, it stands still.
        let paused = at(60.0, CastPlayState::Paused);
        assert!(at(60.0, CastPlayState::Paused).follows(&paused, ten));
    }

    #[test]
    fn play_starts_over_what_ended_and_tries_again_what_failed() {
        let at = |state: CastPlayState| go_on(&CastLink { state, ..link() });
        assert!(matches!(at(CastPlayState::Paused), Call::CastPlay));
        let ended = at(CastPlayState::Ended);
        assert!(matches!(
            ended,
            Call::CastEpisode {
                file: 4,
                from: Some(0.0)
            }
        ));
        let failed = at(CastPlayState::Failed);
        assert!(matches!(
            failed,
            Call::CastEpisode {
                file: 4,
                from: None
            }
        ));
        // The next one did not open, and it is that one Try again is for.
        let next = go_on(&CastLink {
            state: CastPlayState::Failed,
            asked: Some(5),
            item: None,
            ..link()
        });
        assert!(matches!(next, Call::CastEpisode { file: 5, .. }));
    }

    #[test]
    fn a_button_is_an_order_for_the_episode_on_the_tv() {
        let l = link();
        assert_eq!(
            order(&l, "prev", 0),
            Some(Call::CastEpisode {
                file: 3,
                from: None
            })
        );
        // Nothing comes after it.
        assert_eq!(order(&l, "next", 0), None);
        assert_eq!(order(&l, "by", -90_000), Some(Call::CastSeek { to: 0.0 }));
        assert_eq!(
            order(&l, "volume", 50),
            Some(Call::CastVolume { level: 0.5 })
        );
        assert_eq!(order(&l, "unknown", 0), None);
    }

    #[test]
    fn an_episode_is_named_by_what_it_has() {
        let item = link().item.unwrap();
        assert_eq!(episode(&item), "S01E04  The start");
        let bare = CastItem {
            episode_title: None,
            ..item.clone()
        };
        assert_eq!(episode(&bare), "S01E04");
        let film = CastItem {
            is_film: true,
            ..item
        };
        assert_eq!(episode(&film), "");
    }
}
