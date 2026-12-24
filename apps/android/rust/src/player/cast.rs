//! Casting from the player (#1919): a Chromecast or a DLNA TV plays the episode and the page
//! is its remote. The rules are the Slint app's (`apps/phone/src/player.rs`): the TV's
//! position drives the session as mpv's would, so the ticks and the close go to the core as
//! if it played here, auto-skip and the next pill follow the TV, and the next episode casts
//! to the same device.
//!
//! A file of this phone casts with `CastStart`. A computer's episode casts with
//! `CastStartStream`: the computer converts it and this phone passes it on, since the TV has
//! no way onto the tailnet. While casting, mpv holds the file paused, so its tracks stay
//! known and the phone takes over where the TV stopped.
//!
//! A page that goes while a cast plays leaves it playing: the session stays open with no
//! page, the "Playing on" tile elsewhere is the way back, and the page that opens again for
//! the same file takes it over (`take_over`).
//!
//! Finding devices takes mDNS and SSDP, which the page holds Wi-Fi multicast open for while
//! the sheet looks (`CastLook.kt`). The core's own sockets listen; the lock is the phone's.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anibeam_companion::api as wire;
use anibeam_core::playback::tracks;
use anibeam_core::{
    Call, CastDevice, CastKind, CastPlayState, CastState, CastSubtitle, CloseReason, Core,
    CoreError, Event as CoreEvent, EventBody, EventListener, Reply,
};
use serde::{Deserialize, Serialize};

use super::controls::{self, Control};
use super::mpv::Mpv;
use super::rules::Step;
use super::{NOTICE_FOR, Out, Player, State, TICKET, neighbour, publish, recover, send, state};
use super::{the_mpv, word};

/// The height a computer converts a cast episode at, as the Slint app asks for it.
const HEIGHT: u32 = 1080;
/// A tick goes once a second while the TV plays; its position comes about as often.
const TICK_EVERY: Duration = Duration::from_millis(900);
/// How near a seek's aim the TV's position has to come before it counts as landed.
const AIM_NEAR: f64 = 3.0;
/// How long the TV's positions far from a seek's aim are taken for ones from before it.
const AIM_WAIT: Duration = Duration::from_secs(5);

/// What the page asks of casting, as `{"cast": ...}`.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum CastAsk {
    /// The device sheet opened: the network is looked around, and what turns up shows.
    Look,
    /// The sheet closed.
    Done,
    /// Cast to the device found with this id, from where the episode is.
    To { device: String },
    /// Stop casting: the phone takes over where the TV was.
    Stop,
}

/// A cast this player is the remote for.
#[derive(Clone, Debug)]
pub(super) struct Casting {
    device: CastDevice,
    state: CastPlayState,
    /// The start's own session said it was connecting. What the device said before that
    /// was the session this one replaced, which stopped as it went.
    heard: bool,
    /// The page went and the cast plays on: nothing here takes over when it stops.
    away: bool,
}

/// What the page draws of casting, beside the rest of [`Shown`](super::Shown). Left out
/// when nothing casts and the sheet is shut.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CastShown {
    /// The name of the device that plays the episode; empty while none does.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub device: String,
    /// What the device is doing, in words.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub line: String,
    /// The sheet is open and the devices found so far are in `devices`.
    #[serde(skip_serializing_if = "no")]
    pub looking: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<DeviceRow>,
}

/// One device in the sheet.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    /// "Chromecast", the model it names, or TV.
    pub kind: String,
    /// It plays this episode now.
    #[serde(skip_serializing_if = "no")]
    pub on: bool,
}

/// A cast that starts once `file` has loaded: the next episode a cast goes on to, or a cast
/// asked for before the file had loaded.
#[derive(Clone, Debug)]
struct Carry {
    device: CastDevice,
    file: u64,
    /// The session that set it, whose close leaves the TV playing for it.
    from: u64,
    away: bool,
    /// The TV plays the episode before, so a carry let go stops it.
    playing: bool,
}

/// The devices found on this network, kept across episodes.
static DEVICES: Mutex<Vec<CastDevice>> = Mutex::new(Vec::new());
/// The sheet is open.
static LOOKING: AtomicBool = AtomicBool::new(false);
/// The carry, set as the player moves on while casting and taken when the next file has
/// loaded. A test's is its thread's own, as tests run side by side.
fn with_carry<R>(f: impl FnOnce(&mut Option<Carry>) -> R) -> R {
    #[cfg(test)]
    {
        tests::CARRY.with(|c| f(&mut c.borrow_mut()))
    }
    #[cfg(not(test))]
    {
        static CARRY: Mutex<Option<Carry>> = Mutex::new(None);
        f(&mut recover(&CARRY))
    }
}

/// A carry that never reached its file goes, and the TV it left playing stops.
pub(super) fn dropped() {
    if with_carry(Option::take).is_some_and(|c| c.playing) {
        work(Call::CastStop, |_| {});
    }
}

/// Answers one ask. Nothing here waits on the core: its calls go on a thread of their own.
pub fn ask(core: &Core, ask: CastAsk) -> Result<(), CoreError> {
    hear(core);
    match ask {
        CastAsk::Look => {
            LOOKING.store(true, Ordering::SeqCst);
            republish();
            work(Call::CastDevices, |said| {
                if let Ok(Reply::CastDevices { devices }) = said {
                    *recover(&DEVICES) = devices;
                    republish();
                }
            });
        }
        CastAsk::Done => {
            LOOKING.store(false, Ordering::SeqCst);
            republish();
        }
        CastAsk::To { device } => {
            let found = recover(&DEVICES).iter().find(|d| d.id == device).cloned();
            on_player(|p, m| cast_to(p, m, found));
        }
        CastAsk::Stop => on_player(|p, _| {
            if p.cast.is_some() {
                let session = p.session.session;
                work(Call::CastStop, move |_| {
                    // The stop's own word normally hands the episode back first; a session
                    // the core no longer had says nothing, and is handed back here
                    changed_with(|p| {
                        if p.session.session != session || p.cast.is_none() {
                            return None;
                        }
                        let at = p.rules.position;
                        Some(stopped(p, at, None))
                    });
                });
            }
        }),
    }
    Ok(())
}

/// The sheet's pick: the episode casts to `found` from where it is. A session closed after
/// its end or a refusal records nothing more and could not be taken back, so it casts
/// nothing; a file not loaded yet casts once it has, from where it picks up, with its tracks.
fn cast_to(p: &mut Player, m: Option<&Mpv>, found: Option<CastDevice>) {
    let Some(device) = found else {
        return p.flash(word("core-cast-device-gone", &[]), None, NOTICE_FOR);
    };
    if p.closed || p.error.is_some() {
        return;
    }
    if !p.rules.loaded {
        if let Some(m) = m {
            m.set("pause", "yes");
        }
        let carry = Carry {
            device,
            file: p.session.file,
            from: p.session.session,
            away: false,
            playing: false,
        };
        with_carry(|c| *c = Some(carry));
        return;
    }
    start(p, m, device, None, false);
}

/// Runs `f` on the open episode, then tells the page what changed.
fn on_player(f: impl FnOnce(&mut Player, Option<&Mpv>)) {
    let m = the_mpv();
    let out = {
        let mut st = state();
        if let Some(p) = st.player.as_mut() {
            f(p, m.as_deref());
        }
        publish(&mut st)
    };
    send(out);
}

/// Tells the page what there is now.
fn republish() {
    let out = {
        let mut st = state();
        publish(&mut st)
    };
    send(out);
}

// The hooks the player calls

/// The play button while casting: the TV pauses or plays. False when nothing casts.
pub(super) fn toggle(p: &mut Player) -> bool {
    let Some(c) = &p.cast else { return false };
    let call = if c.state == CastPlayState::Playing {
        Call::CastPause
    } else {
        Call::CastPlay
    };
    refused_says(p, call);
    true
}

/// The sleep timer ran out: a TV that plays pauses. False when nothing casts, and mpv
/// pauses.
pub(super) fn pause(p: &mut Player) -> bool {
    let Some(c) = &p.cast else { return false };
    if c.state == CastPlayState::Playing {
        refused_says(p, Call::CastPause);
    }
    true
}

/// A seek while casting goes to the TV, from where the next jump adds up. False when
/// nothing casts, and mpv seeks.
pub(super) fn seek(p: &mut Player, to: f64) -> bool {
    if p.cast.is_none() {
        return false;
    }
    // The TV's next positions may be from before the seek: the aim holds until one lands
    p.aim = Some(to);
    p.seek_asked = Some(Instant::now());
    p.rules.position = to;
    refused_says(p, Call::CastSeek { to });
    true
}

/// The tracks and the speed while casting: a new audio or subtitle track starts the cast
/// again with it, and the speed and the delays are the TV's own.
pub(super) fn control(p: &mut Player, m: &Mpv, c: Control) {
    let Some(cast) = p.cast.clone() else {
        return controls::ask(p, m, c);
    };
    match c {
        Control::Speed { .. } | Control::Delay { .. } => p.flash(
            word("player-speed-not-while-casting", &[]),
            None,
            NOTICE_FOR,
        ),
        Control::Hold { .. } => {}
        Control::Audio { .. } | Control::Subtitles { .. } => {
            let before = p.session.track_choice.clone();
            controls::ask(p, m, c);
            // The same track again, or one that is not there, changes nothing on the TV
            if p.session.track_choice != before {
                start(p, Some(m), cast.device, None, cast.away);
            }
        }
        // The picture's size and fill are this screen's; the sleep timer runs here
        Control::Mark | Control::SubSize { .. } | Control::Fill { .. } | Control::Sleep { .. } => {
            controls::ask(p, m, c)
        }
    }
}

/// A new file opens: carried from a cast, it stays paused here, since the TV plays it. A
/// carry for another file is let go, and the TV it left playing stops.
pub(super) fn starting(p: &Player, m: &Mpv) {
    let ours = with_carry(|c| c.as_ref().is_some_and(|c| c.file == p.session.file));
    if ours {
        m.set("pause", "yes");
    } else {
        dropped();
    }
}

/// The file loaded: a cast carried to it starts, from where the episode picks up.
pub(super) fn loaded(p: &mut Player, m: &Mpv) {
    let carry = with_carry(|c| {
        if c.as_ref().is_some_and(|c| c.file == p.session.file) {
            c.take()
        } else {
            None
        }
    });
    if let Some(c) = carry {
        let at = p
            .session
            .resume_from
            .filter(|r| *r > 0.0)
            .unwrap_or(p.rules.position);
        start(p, Some(m), c.device, Some(at), c.away);
    }
}

/// The player moves on to `file` while casting: the cast goes on there.
pub(super) fn carry(p: &Player, file: u64) {
    if let Some(c) = &p.cast {
        let carry = Carry {
            device: c.device.clone(),
            file,
            from: p.session.session,
            away: c.away,
            playing: true,
        };
        with_carry(|c| *c = Some(carry));
    }
}

/// The session closes: the cast stops with it, unless it goes on with the next episode,
/// whether this one ended on the TV or was skipped.
pub(super) fn closing(p: &mut Player) {
    if p.cast.take().is_none() {
        return;
    }
    let session = p.session.session;
    let carried = with_carry(|c| c.as_ref().is_some_and(|c| c.from == session));
    if !carried {
        work(Call::CastStop, |_| {});
    }
}

/// The page went. True when a cast plays on without it: the session stays open, and the
/// page that opens again for the file takes it over.
pub(super) fn stays(st: &mut State) -> bool {
    match st.player.as_mut().and_then(|p| p.cast.as_mut()) {
        Some(c) => {
            c.away = true;
            true
        }
        None => false,
    }
}

/// A page opened again for the episode that casts: it is the remote again.
pub(super) fn returned(p: &mut Player) {
    if let Some(c) = p.cast.as_mut() {
        c.away = false;
    }
}

/// What the page draws of casting.
pub(super) fn shown(p: &Player) -> Option<CastShown> {
    let looking = LOOKING.load(Ordering::SeqCst);
    if p.cast.is_none() && !looking {
        return None;
    }
    let devices = if looking {
        recover(&DEVICES).clone()
    } else {
        Vec::new()
    };
    view(p.cast.as_ref(), looking, &devices)
}

// Starting

/// Hands the episode to `device` from `at`, or from where it is, with the tracks chosen
/// here. mpv pauses where it stands.
fn start(p: &mut Player, m: Option<&Mpv>, device: CastDevice, at: Option<f64>, away: bool) {
    let from = at.unwrap_or(p.rules.position).max(0.0);
    let list = m.and_then(|m| m.get("track-list")).unwrap_or_default();
    let pick = tracks::pick(
        &p.tracks,
        &p.session.track_choice,
        &p.session.subtitle_defaults,
    );
    let call = match remote_picks(&p.session.path, &list, pick.aid, pick.sid) {
        Some((audio, burn)) => match stream_url(&p.session.path, audio, burn) {
            Some(url) => Call::CastStartStream {
                device: device.id.clone(),
                url,
                title: p.session.series_title.clone(),
                start: from,
                duration: p.rules.duration,
            },
            None => return,
        },
        None => {
            let (audio_track, subtitle) = local_tracks(&list, pick.aid, pick.sid);
            Call::CastStart {
                device: device.id.clone(),
                file: p.session.file,
                start: from,
                audio_track,
                subtitle,
            }
        }
    };
    if let Some(m) = m {
        m.set("pause", "yes");
    }
    p.cast = Some(Casting {
        device,
        state: CastPlayState::Connecting,
        heard: false,
        away,
    });
    let session = p.session.session;
    work(call, move |said| {
        if let Err(e) = said {
            refused(session, e.to_string());
        }
    });
}

/// The core would not start the cast: the page says why, and the phone has the episode
/// again. A session with no page closes.
fn refused(session: u64, why: String) {
    changed_with(move |p| {
        if p.session.session != session || p.cast.is_none() {
            return None;
        }
        let away = p.cast.as_ref().is_some_and(|c| c.away);
        p.cast = None;
        p.flash(why, None, NOTICE_FOR);
        Some(if away {
            Then::LetGo(CloseReason::Stopped)
        } else {
            Then::Nothing
        })
    });
}

/// Sends `call`, and flashes why when the core refuses it.
fn refused_says(p: &Player, call: Call) {
    let session = p.session.session;
    work(call, move |said| {
        if let Err(e) = said {
            changed_with(move |p| {
                if p.session.session == session {
                    p.flash(e.to_string(), None, NOTICE_FOR);
                }
                None
            });
        }
    });
}

// What the core says

struct Heard;

impl EventListener for Heard {
    fn on_event(&self, event: CoreEvent) {
        match event.body {
            EventBody::CastDevicesChanged { devices } => {
                *recover(&DEVICES) = devices;
                if LOOKING.load(Ordering::SeqCst) {
                    republish();
                }
            }
            EventBody::CastChanged { state } => {
                let mut out = Vec::new();
                let m = the_mpv();
                changed_with(|p| Some(heard(p, m.as_deref(), state, &mut out)));
                send(out);
            }
            _ => {}
        }
    }
}

/// The core is listened to from the first cast ask on. The core says a cast's news on the
/// thread that made it, so nothing here calls the core back on it.
fn hear(core: &Core) {
    static HEARING: OnceLock<Arc<anibeam_core::events::Subscription>> = OnceLock::new();
    HEARING.get_or_init(|| core.subscribe(Arc::new(Heard)));
}

/// What a word from the device leaves to do once the state is let go.
#[derive(Debug, PartialEq)]
enum Then {
    Nothing,
    /// The episode ended on the TV: the next one, cast to it, for this session.
    Next(u64),
    /// The cast stopped with no page to take it over: the session closes.
    LetGo(CloseReason),
}

/// Runs `f` on the open episode, does what it leaves to do, and tells the page.
fn changed_with(f: impl FnOnce(&mut Player) -> Option<Then>) {
    let (out, then) = {
        let mut st = state();
        let then = st.player.as_mut().and_then(f).unwrap_or(Then::Nothing);
        if let Then::LetGo(reason) = &then {
            let_go(&mut st, *reason);
        }
        (publish(&mut st), then)
    };
    send(out);
    if let Then::Next(session) = then {
        let still = state()
            .player
            .as_ref()
            .is_some_and(|p| p.session.session == session);
        if still && let Some(core) = crate::open::opened() {
            let _ = neighbour(core, true);
        }
    }
}

/// The session ends with nothing to show it: closed where it stands, mpv let go.
fn let_go(st: &mut State, reason: CloseReason) {
    TICKET.fetch_add(1, Ordering::SeqCst);
    if let Some(mut p) = st.player.take() {
        p.cast = None;
        p.close(reason);
    }
    // A sleep timer set for it would pause a later, unrelated play
    controls::closed();
    st.opening = None;
    if let Some(m) = the_mpv() {
        m.command(&["stop"]);
    }
}

/// What the device said: its position drives the session, the rules and the page as mpv's
/// would; an end, a failure or a stop hands the episode back to the phone.
fn heard(p: &mut Player, m: Option<&Mpv>, said: CastState, out: &mut Vec<Out>) -> Then {
    let remote = stream_url(&p.session.path, None, None).is_some();
    let file = p.session.file;
    let Some(c) = p.cast.as_mut() else {
        return Then::Nothing;
    };
    // Another device's news, or another episode's; a computer's stream has no number here
    if said.device != c.device.name || (said.file != file && !(remote && said.file == 0)) {
        return Then::Nothing;
    }
    if !c.heard {
        if said.state != CastPlayState::Connecting {
            return Then::Nothing;
        }
        c.heard = true;
    }
    c.state = said.state;
    let away = c.away;
    match said.state {
        CastPlayState::Connecting => Then::Nothing,
        CastPlayState::Playing | CastPlayState::Paused | CastPlayState::Buffering => {
            if said.duration > 0.0 {
                p.rules.duration = said.duration;
            }
            let was = p.paused;
            p.paused = said.state != CastPlayState::Playing;
            p.buffering = said.state == CastPlayState::Buffering;
            // A position far from a seek's aim, soon after it, is from before the seek
            let aim = p.aim.filter(|aim| {
                (said.position - aim).abs() > AIM_NEAR
                    && p.seek_asked.is_some_and(|t| t.elapsed() < AIM_WAIT)
            });
            // Meanwhile the page goes on showing the aim
            if aim.is_none() {
                p.aim = None;
                if p.rules.loaded {
                    for step in p.rules.moved(said.position) {
                        match m {
                            Some(m) => p.apply(m, step),
                            // A test's player has no mpv; a skip goes to the TV all the same
                            None => {
                                if let Step::Skip { to, .. } = step {
                                    seek(p, to);
                                }
                            }
                        }
                    }
                } else {
                    p.rules.position = said.position;
                }
            }
            let due = p.last_tick.is_none_or(|l| l.elapsed() >= TICK_EVERY);
            if was != p.paused || (!p.paused && due) {
                p.tick();
            }
            out.push(Out::At(aim.unwrap_or(said.position), 0.0));
            Then::Nothing
        }
        CastPlayState::Ended => {
            p.rules.position = said.position.max(p.rules.position);
            p.ended = true;
            if p.rules.has_next && !p.rules.next_dismissed {
                return Then::Next(p.session.session);
            }
            p.cast = None;
            p.tick();
            if away {
                return Then::LetGo(CloseReason::Ended);
            }
            p.paused = true;
            p.close(CloseReason::Ended);
            Then::Nothing
        }
        CastPlayState::Failed | CastPlayState::Stopped => {
            stopped_at(p, m, said.position, said.error)
        }
    }
}

fn stopped(p: &mut Player, at: f64, error: Option<String>) -> Then {
    let m = the_mpv();
    stopped_at(p, m.as_deref(), at, error)
}

/// The cast stopped at `at`: the phone takes over there, paused, or with no page the
/// session closes there.
fn stopped_at(p: &mut Player, m: Option<&Mpv>, at: f64, error: Option<String>) -> Then {
    let away = p.cast.take().is_some_and(|c| c.away);
    p.aim = None;
    if let Some(e) = error {
        p.flash(e, None, NOTICE_FOR);
    }
    p.buffering = false;
    let at = at.max(0.0);
    if at > 0.0 {
        p.rules.position = at;
    }
    if away {
        return Then::LetGo(CloseReason::Stopped);
    }
    if let Some(m) = m {
        m.set("pause", "yes");
        if at > 0.0 {
            p.seek(m, at);
        }
    }
    p.paused = true;
    Then::Nothing
}

// The calls

type Said = Result<Reply, CoreError>;

/// One cast call to the core, on one thread in the order made, and what to do with its
/// answer there. A cast's news comes on the thread that made it, so never under the state.
fn work(c: Call, then: impl FnOnce(Said) + Send + 'static) {
    #[cfg(test)]
    {
        let _ = then;
        tests::SENT.with(|s| s.borrow_mut().push(c));
    }
    #[cfg(not(test))]
    {
        use std::sync::mpsc::{Sender, channel};
        type Job = (Call, Box<dyn FnOnce(Said) + Send>);
        static WORK: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
        let tx = WORK.get_or_init(|| {
            let (tx, rx) = channel::<Job>();
            let _ = std::thread::Builder::new()
                .name("player-cast".into())
                .spawn(move || {
                    for (c, then) in rx {
                        let said = match crate::open::opened() {
                            Some(core) => core.call(c),
                            None => Err(CoreError::internal("no core")),
                        };
                        if let Err(e) = &said {
                            crate::log(&format!("player: a cast call was refused: {e}"));
                        }
                        then(said);
                    }
                });
            Mutex::new(tx)
        });
        let _ = recover(tx).send((c, Box::new(then)));
    }
}

// What crosses

/// The cast, the sheet and the devices as the page draws them.
fn view(cast: Option<&Casting>, looking: bool, devices: &[CastDevice]) -> Option<CastShown> {
    if cast.is_none() && !looking {
        return None;
    }
    let on = cast.map(|c| c.device.id.as_str());
    Some(CastShown {
        device: cast.map(|c| c.device.name.clone()).unwrap_or_default(),
        line: cast.map(|c| line(c.state)).unwrap_or_default(),
        looking,
        devices: if looking {
            devices
                .iter()
                .map(|d| DeviceRow {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    kind: kind(d),
                    on: on == Some(d.id.as_str()),
                })
                .collect()
        } else {
            Vec::new()
        },
    })
}

/// What a device is: a Chromecast by the model it names, anything else a TV.
fn kind(d: &CastDevice) -> String {
    match d.kind {
        CastKind::Chromecast => d
            .model
            .clone()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| "Chromecast".into()),
        CastKind::Dlna => word("phone-player-cast-tv", &[]),
    }
}

/// What the device is doing, in the Slint app's words.
fn line(s: CastPlayState) -> String {
    let id = match s {
        CastPlayState::Connecting => "player-connecting",
        CastPlayState::Buffering => "phone-player-cast-loading",
        CastPlayState::Playing => "phone-player-cast-playing",
        CastPlayState::Paused => "phone-player-cast-paused",
        CastPlayState::Ended => "phone-player-cast-finished",
        CastPlayState::Failed | CastPlayState::Stopped => "phone-player-cast-stopped",
    };
    word(id, &[])
}

// The tracks a cast names

/// One entry of mpv's `track-list` JSON, by its id and type.
fn entry(list: &serde_json::Value, id: Option<i64>, kind: &str) -> Option<serde_json::Value> {
    let id = id?;
    list.as_array()?
        .iter()
        .find(|t| t["id"].as_i64() == Some(id) && t["type"] == kind)
        .cloned()
}

/// The Matroska track numbers of the audio and subtitles picked here, from mpv's list: an
/// embedded track's number is its ffmpeg index plus one; a subtitle file beside the episode
/// goes by its path.
pub fn local_tracks(list: &str, aid: Option<i64>, sid: Option<i64>) -> (Option<u64>, CastSubtitle) {
    let list: serde_json::Value = serde_json::from_str(list).unwrap_or_default();
    let audio = entry(&list, aid, "audio")
        .and_then(|t| t["ff-index"].as_u64())
        .map(|i| i + 1);
    let subtitle = match entry(&list, sid, "sub") {
        Some(t) if t["external"].as_bool() == Some(true) => match t["external-filename"].as_str() {
            Some(path) => CastSubtitle::File {
                path: path.to_string(),
            },
            None => CastSubtitle::None,
        },
        Some(t) => t["ff-index"]
            .as_u64()
            .map(|i| CastSubtitle::Track { number: i + 1 })
            .unwrap_or(CastSubtitle::None),
        None => CastSubtitle::None,
    };
    (audio, subtitle)
}

/// For a computer's episode, the audio track and the subtitles to draw in, as indexes into
/// the computer's probe of the file: mpv counts the file's own tracks from 1, and a
/// converted stream's subtitles are the file's tracks one by one. None for a file of this
/// phone.
pub fn remote_picks(
    path: &str,
    list: &str,
    aid: Option<i64>,
    sid: Option<i64>,
) -> Option<(Option<usize>, Option<usize>)> {
    stream_url(path, None, None)?;
    let list: serde_json::Value = serde_json::from_str(list).unwrap_or_default();
    let converted = path.contains("/hls/");
    // A conversion has the one audio track it was asked for, named in its address
    let asked = path
        .split(['?', '&'])
        .find_map(|p| p.strip_prefix("audio=")?.parse().ok());
    let audio = match entry(&list, aid, "audio") {
        _ if converted => asked,
        Some(t) if t["external"].as_bool() != Some(true) => {
            aid.and_then(|a| usize::try_from(a - 1).ok())
        }
        _ => None,
    };
    let burn = entry(&list, sid, "sub").and_then(|t| {
        if t["external"].as_bool() == Some(true) {
            let name = t["external-filename"].as_str()?;
            name.rsplit_once("/subtitles/")
                .and_then(|(_, i)| i.parse().ok())
        } else {
            sid.and_then(|s| usize::try_from(s - 1).ok())
        }
    });
    Some((audio, burn))
}

/// The computer's conversion of the episode a session plays from it, for the TV: the file's
/// address (`{base}/api/v1/files/{n}`, a ticket's base included) with the playlist after it.
/// None for a file of this phone.
pub fn stream_url(path: &str, audio: Option<usize>, burn: Option<usize>) -> Option<String> {
    if !(path.starts_with("http://") || path.starts_with("https://")) {
        return None;
    }
    let head = wire::file_path(0);
    let prefix = head.strip_suffix('0')?;
    let (base, rest) = path.rsplit_once(prefix)?;
    // A conversion's own address names the file before its playlist
    let file: u64 = rest.split('/').next()?.parse().ok()?;
    Some(format!(
        "{base}{}",
        wire::hls_path(file, HEIGHT, audio, burn)
    ))
}

fn no(b: &bool) -> bool {
    !*b
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::cell::RefCell;

    use anibeam_core::{AutoSkip, PlaybackSession, SubtitleDefaults, TrackChoice};

    thread_local! {
        /// The cast calls this thread sent, in order.
        pub(in crate::player) static SENT: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
        /// This thread's carry.
        pub(super) static CARRY: RefCell<Option<Carry>> = const { RefCell::new(None) };
    }

    fn sent() -> Vec<serde_json::Value> {
        SENT.with(|s| {
            s.borrow_mut()
                .drain(..)
                .map(|c| serde_json::to_value(c).unwrap())
                .collect()
        })
    }

    fn session(file: u64, path: &str, next: Option<u64>) -> PlaybackSession {
        PlaybackSession {
            session: 500 + file,
            file,
            path: path.into(),
            series: 3,
            series_title: "Paper Comet".into(),
            episode_title: Some("The Night Ferry".into()),
            code: "S1E04".into(),
            is_extra: false,
            is_last_episode: next.is_none(),
            resume_from: None,
            prev: None,
            next,
            next_is_season: false,
            sidecars: Vec::new(),
            skip_windows: Vec::new(),
            artwork: None,
            subtitle_defaults: SubtitleDefaults::default(),
            track_choice: TrackChoice::default(),
            crop: None,
        }
    }

    fn tv() -> CastDevice {
        CastDevice {
            id: "dlna:http://198.51.100.40:9197/dmr".into(),
            name: "Living Room TV".into(),
            kind: CastKind::Dlna,
            model: None,
            address: "198.51.100.40:9197".into(),
        }
    }

    fn stick() -> CastDevice {
        CastDevice {
            id: "cast:4f2a".into(),
            name: "Bedroom".into(),
            kind: CastKind::Chromecast,
            model: Some("Chromecast Ultra".into()),
            address: "198.51.100.41:8009".into(),
        }
    }

    /// A player loaded at 300 s of a 1400 s episode, its cast on `device` heard connecting.
    fn casting(device: CastDevice, path: &str, next: Option<u64>) -> Player {
        let mut p = Player::new(
            session(41, path, next),
            AutoSkip::default(),
            1.0,
            Instant::now(),
        );
        p.rules.loaded = true;
        p.rules.duration = 1400.0;
        p.rules.position = 300.0;
        start(&mut p, None, device, None, false);
        sent();
        p
    }

    fn said(device: &str, file: u64, state: CastPlayState, position: f64) -> CastState {
        CastState {
            device: device.into(),
            kind: CastKind::Dlna,
            file,
            state,
            position,
            duration: 1400.0,
            error: None,
        }
    }

    /// What the device said, heard by `p`.
    fn tell(p: &mut Player, said: CastState) -> Then {
        heard(p, None, said, &mut Vec::new())
    }

    const MINE: &str = "/storage/emulated/0/Anibeam/Paper Comet/04.mkv";
    const THEIRS: &str = "http://203.0.113.7:8790/t/abc123/api/v1/files/88";

    #[test]
    fn asks_read_as_the_page_writes_them() {
        let read = |s: &str| serde_json::from_str::<CastAsk>(s).unwrap();
        assert_eq!(read(r#""look""#), CastAsk::Look);
        assert_eq!(read(r#""done""#), CastAsk::Done);
        assert_eq!(read(r#""stop""#), CastAsk::Stop);
        assert_eq!(
            read(r#"{"to":{"device":"cast:4f2a"}}"#),
            CastAsk::To {
                device: "cast:4f2a".into()
            }
        );
        let whole: super::super::Ask = serde_json::from_str(r#"{"cast":"look"}"#).unwrap();
        assert!(matches!(whole, super::super::Ask::Cast(CastAsk::Look)));
    }

    #[test]
    fn a_computers_episode_casts_its_conversion_and_a_phones_file_does_not() {
        assert_eq!(stream_url(MINE, None, None), None);
        assert_eq!(
            stream_url(THEIRS, Some(1), None).as_deref(),
            Some("http://203.0.113.7:8790/t/abc123/api/v1/files/88/hls/1080/index.m3u8?audio=1")
        );
        assert_eq!(
            stream_url("http://203.0.113.7:8790/api/v1/files/88", None, Some(2)).as_deref(),
            Some("http://203.0.113.7:8790/api/v1/files/88/hls/1080/index.m3u8?burn=2")
        );
        assert_eq!(
            stream_url("http://203.0.113.7:8790/other/88", None, None),
            None
        );
    }

    const LIST: &str = r#"[
        {"id":1,"type":"video","ff-index":0},
        {"id":1,"type":"audio","ff-index":1,"lang":"jpn"},
        {"id":2,"type":"audio","ff-index":2,"lang":"eng"},
        {"id":1,"type":"sub","ff-index":3,"lang":"eng"},
        {"id":2,"type":"sub","external":true,"external-filename":"/storage/emulated/0/Anibeam/04.en.ass"},
        {"id":3,"type":"sub","external":true,"external-filename":"http://203.0.113.7:8790/api/v1/files/88/subtitles/1"}
    ]"#;

    #[test]
    fn a_phones_file_names_its_matroska_tracks_and_a_file_beside_it() {
        assert_eq!(
            local_tracks(LIST, Some(2), Some(1)),
            (Some(3), CastSubtitle::Track { number: 4 })
        );
        assert_eq!(
            local_tracks(LIST, Some(1), Some(2)),
            (
                Some(2),
                CastSubtitle::File {
                    path: "/storage/emulated/0/Anibeam/04.en.ass".into()
                }
            )
        );
        assert_eq!(
            local_tracks("not json", Some(1), None),
            (None, CastSubtitle::None)
        );
    }

    #[test]
    fn a_computers_episode_names_its_probe_indexes() {
        assert_eq!(remote_picks(MINE, LIST, Some(2), Some(1)), None);
        assert_eq!(
            remote_picks(THEIRS, LIST, Some(2), Some(1)),
            Some((Some(1), Some(0)))
        );
        assert_eq!(
            remote_picks(THEIRS, LIST, Some(1), Some(3)),
            Some((Some(0), Some(1)))
        );
        // A file beside it that the computer has no number for is not drawn in
        assert_eq!(
            remote_picks(THEIRS, LIST, None, Some(2)),
            Some((None, None))
        );
    }

    #[test]
    fn casting_sends_the_slint_apps_calls() {
        let mut p = Player::new(
            session(41, MINE, None),
            AutoSkip::default(),
            1.0,
            Instant::now(),
        );
        p.rules.position = 312.5;
        start(&mut p, None, tv(), None, false);
        let calls = sent();
        assert_eq!(calls.len(), 1);
        let s = &calls[0]["CastStart"];
        assert_eq!(s["device"], "dlna:http://198.51.100.40:9197/dmr");
        assert_eq!(s["file"], 41);
        assert_eq!(s["start"], 312.5);
        assert!(p.cast.is_some());

        let mut p = Player::new(
            session(9, THEIRS, None),
            AutoSkip::default(),
            1.0,
            Instant::now(),
        );
        p.rules.duration = 1400.0;
        start(&mut p, None, stick(), Some(60.0), false);
        let calls = sent();
        let s = &calls[0]["CastStartStream"];
        assert_eq!(s["device"], "cast:4f2a");
        assert_eq!(
            s["url"],
            "http://203.0.113.7:8790/t/abc123/api/v1/files/88/hls/1080/index.m3u8"
        );
        assert_eq!(s["title"], "Paper Comet");
        assert_eq!(s["start"], 60.0);
        assert_eq!(s["duration"], 1400.0);
    }

    #[test]
    fn the_tvs_position_drives_the_session_as_mpvs_would() {
        let mut p = casting(tv(), MINE, None);
        // What the device said before the start reached it was the cast this one replaced
        let old = said("Living Room TV", 41, CastPlayState::Stopped, 120.0);
        assert_eq!(tell(&mut p, old), Then::Nothing);
        assert!(
            p.cast.is_some(),
            "a replaced session's stop is not this one's"
        );
        let tv = "Living Room TV";
        tell(&mut p, said(tv, 41, CastPlayState::Connecting, 300.0));
        let mut out = Vec::new();
        heard(
            &mut p,
            None,
            said(tv, 41, CastPlayState::Playing, 330.0),
            &mut out,
        );
        assert!(!p.paused);
        assert_eq!(p.rules.position, 330.0);
        assert!(matches!(out.last(), Some(Out::At(t, _)) if *t == 330.0));
        tell(&mut p, said(tv, 41, CastPlayState::Paused, 331.0));
        assert!(p.paused);
        // Another device's news, and another episode's, are not this cast's
        tell(&mut p, said("Kitchen", 41, CastPlayState::Playing, 900.0));
        tell(&mut p, said(tv, 42, CastPlayState::Playing, 900.0));
        assert_eq!(p.rules.position, 331.0);
        assert!(p.paused);
    }

    #[test]
    fn the_play_button_and_the_seek_bar_are_the_tvs() {
        let mut p = casting(tv(), MINE, None);
        let name = "Living Room TV";
        tell(&mut p, said(name, 41, CastPlayState::Connecting, 300.0));
        tell(&mut p, said(name, 41, CastPlayState::Playing, 300.0));
        assert!(toggle(&mut p));
        tell(&mut p, said(name, 41, CastPlayState::Paused, 301.0));
        assert!(toggle(&mut p));
        assert!(seek(&mut p, 600.0));
        assert_eq!(p.rules.position, 600.0);
        assert_eq!(
            sent(),
            vec![
                serde_json::json!("CastPause"),
                serde_json::json!("CastPlay"),
                serde_json::json!({"CastSeek": {"to": 600.0}}),
            ]
        );
        let mut idle = Player::new(
            session(41, MINE, None),
            AutoSkip::default(),
            1.0,
            Instant::now(),
        );
        assert!(!toggle(&mut idle));
        assert!(!seek(&mut idle, 10.0));
        assert!(sent().is_empty());
    }

    #[test]
    fn an_end_on_the_tv_goes_on_to_the_next_episode_or_closes_as_ended() {
        let name = "Living Room TV";
        let mut p = casting(tv(), MINE, Some(42));
        p.rules.has_next = true;
        tell(&mut p, said(name, 41, CastPlayState::Connecting, 300.0));
        let then = tell(&mut p, said(name, 41, CastPlayState::Ended, 1400.0));
        assert_eq!(then, Then::Next(p.session.session));
        assert!(p.ended, "the close that follows says it ended");

        let mut p = casting(tv(), MINE, None);
        tell(&mut p, said(name, 41, CastPlayState::Connecting, 300.0));
        let then = tell(&mut p, said(name, 41, CastPlayState::Ended, 1399.0));
        assert_eq!(then, Then::Nothing);
        assert!(p.closed && p.ended && p.cast.is_none());
        assert_eq!(p.rules.position, 1399.0);
        assert!(p.shown().replay);
        // The TV finished it: nothing is stopped
        assert!(sent().is_empty());
    }

    #[test]
    fn a_stop_hands_the_episode_back_where_the_tv_was() {
        let name = "Living Room TV";
        let mut p = casting(tv(), MINE, None);
        tell(&mut p, said(name, 41, CastPlayState::Connecting, 300.0));
        let mut failed = said(name, 41, CastPlayState::Failed, 512.0);
        failed.error = Some("The TV did not answer.".into());
        assert_eq!(tell(&mut p, failed), Then::Nothing);
        assert!(p.cast.is_none() && p.paused && !p.closed);
        assert_eq!(p.rules.position, 512.0);
        assert_eq!(p.notice.as_ref().unwrap().0.line, "The TV did not answer.");

        // With no page, the session closes there instead
        let mut p = casting(tv(), MINE, None);
        p.cast.as_mut().unwrap().away = true;
        tell(&mut p, said(name, 41, CastPlayState::Connecting, 300.0));
        let then = tell(&mut p, said(name, 41, CastPlayState::Stopped, 700.0));
        assert_eq!(then, Then::LetGo(CloseReason::Stopped));
        assert_eq!(p.rules.position, 700.0);
    }

    #[test]
    fn a_computers_stream_is_heard_without_a_file_number() {
        let mut p = casting(stick(), THEIRS, None);
        tell(&mut p, said("Bedroom", 0, CastPlayState::Connecting, 0.0));
        tell(&mut p, said("Bedroom", 0, CastPlayState::Playing, 42.0));
        assert_eq!(p.rules.position, 42.0);
    }

    #[test]
    fn closing_stops_the_cast_unless_it_goes_on_to_the_next_episode() {
        let mut p = casting(tv(), MINE, None);
        p.close(CloseReason::Stopped);
        assert_eq!(sent(), vec![serde_json::json!("CastStop")]);
        assert!(p.cast.is_none());
    }

    #[test]
    fn the_speed_is_the_tvs_and_a_new_track_casts_again() {
        let mut p = casting(tv(), MINE, None);
        let m = Mpv;
        control(&mut p, &m, Control::Speed { to: 1.5 });
        assert_eq!(p.speed, 1.0);
        assert_eq!(p.notice.as_ref().unwrap().0.line, "Not while casting");
        assert!(sent().is_empty());
        control(&mut p, &m, Control::Subtitles { id: None });
        let calls = sent();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert!(calls[0].get("CastStart").is_some());
        // The same pick again leaves the TV playing
        control(&mut p, &m, Control::Subtitles { id: None });
        assert!(sent().is_empty());
    }

    const NEXT: &str = "/storage/emulated/0/Anibeam/Paper Comet/05.mkv";

    /// A player for `file` of the phone, opened and not loaded yet.
    fn opened(file: u64) -> Player {
        Player::new(
            session(file, NEXT, None),
            AutoSkip::default(),
            1.0,
            Instant::now(),
        )
    }

    #[test]
    fn an_end_that_goes_on_stops_nothing_before_the_next_cast() {
        let name = "Living Room TV";
        let mut p = casting(tv(), MINE, Some(42));
        p.rules.has_next = true;
        tell(&mut p, said(name, 41, CastPlayState::Connecting, 300.0));
        assert_eq!(
            tell(&mut p, said(name, 41, CastPlayState::Ended, 1400.0)),
            Then::Next(p.session.session)
        );
        // What neighbour and open do next: the carry, then the close as ended
        carry(&p, 42);
        p.close(CloseReason::Ended);
        assert!(sent().is_empty(), "no stop goes before the next cast");
        let mut next = opened(42);
        starting(&next, &Mpv);
        next.rules.loaded = true;
        loaded(&mut next, &Mpv);
        let calls = sent();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0]["CastStart"]["file"], 42);
        assert_eq!(calls[0]["CastStart"]["device"], tv().id.as_str());
        assert!(next.cast.is_some());
        assert!(with_carry(|c| c.is_none()));
    }

    #[test]
    fn a_carry_that_never_reaches_its_file_stops_the_tv_and_casts_nothing_later() {
        let mut p = casting(tv(), MINE, Some(42));
        carry(&p, 42);
        p.close(CloseReason::Switched);
        assert!(sent().is_empty());
        // The next episode's open failed, was overtaken or lost its page
        dropped();
        assert_eq!(sent(), vec![serde_json::json!("CastStop")]);
        // Later the file plays here, and here only
        let mut later = opened(42);
        starting(&later, &Mpv);
        later.rules.loaded = true;
        loaded(&mut later, &Mpv);
        assert!(sent().is_empty());
        assert!(later.cast.is_none());

        // Another session's carry leaves this one's close a stop
        let mut p = casting(tv(), MINE, None);
        let theirs = Carry {
            device: tv(),
            file: 42,
            from: 999,
            away: false,
            playing: true,
        };
        with_carry(|c| *c = Some(theirs));
        p.close(CloseReason::Switched);
        assert_eq!(sent(), vec![serde_json::json!("CastStop")]);
        // and a file other than the carry's lets it go, stopping the TV it left playing
        starting(&opened(50), &Mpv);
        assert_eq!(sent(), vec![serde_json::json!("CastStop")]);
        assert!(with_carry(|c| c.is_none()));
    }

    #[test]
    fn a_closed_episode_casts_nothing_and_one_still_loading_casts_once_loaded() {
        let mut p = opened(42);
        p.rules.loaded = true;
        p.closed = true;
        cast_to(&mut p, None, Some(stick()));
        p.closed = false;
        p.error = Some("The file could not be read.".into());
        cast_to(&mut p, None, Some(stick()));
        assert!(sent().is_empty());
        assert!(p.cast.is_none());

        // Not loaded yet: it waits for the file and starts where the episode picks up
        let mut p = opened(42);
        p.session.resume_from = Some(612.0);
        cast_to(&mut p, None, Some(stick()));
        assert!(sent().is_empty());
        assert!(p.cast.is_none());
        p.rules.loaded = true;
        loaded(&mut p, &Mpv);
        let calls = sent();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0]["CastStart"]["start"], 612.0);
        assert_eq!(calls[0]["CastStart"]["device"], "cast:4f2a");
        assert!(p.cast.is_some());

        // A device gone from the network says so
        let mut p = opened(42);
        cast_to(&mut p, None, None);
        assert_eq!(
            p.notice.as_ref().unwrap().0.line,
            word("core-cast-device-gone", &[])
        );
        assert!(with_carry(|c| c.is_none()));
    }

    #[test]
    fn quick_jumps_add_up_while_the_tv_catches_up() {
        let name = "Living Room TV";
        let mut p = casting(tv(), MINE, None);
        tell(&mut p, said(name, 41, CastPlayState::Connecting, 300.0));
        tell(&mut p, said(name, 41, CastPlayState::Playing, 300.0));
        assert!(seek(&mut p, 310.0));
        // The TV's report from before the seek moves nothing back
        let mut out = Vec::new();
        heard(
            &mut p,
            None,
            said(name, 41, CastPlayState::Playing, 301.0),
            &mut out,
        );
        assert_eq!(p.rules.position, 310.0);
        assert_eq!(p.aim, Some(310.0));
        assert!(matches!(out.last(), Some(Out::At(t, _)) if *t == 310.0));
        // Once it lands near the aim, the TV drives again
        heard(
            &mut p,
            None,
            said(name, 41, CastPlayState::Playing, 311.0),
            &mut out,
        );
        assert_eq!(p.aim, None);
        assert_eq!(p.rules.position, 311.0);
        assert!(matches!(out.last(), Some(Out::At(t, _)) if *t == 311.0));
        sent();
    }

    #[test]
    fn the_sleep_timer_pauses_the_tv() {
        let mut p = casting(tv(), MINE, None);
        let name = "Living Room TV";
        tell(&mut p, said(name, 41, CastPlayState::Connecting, 300.0));
        tell(&mut p, said(name, 41, CastPlayState::Playing, 300.0));
        assert!(pause(&mut p));
        tell(&mut p, said(name, 41, CastPlayState::Paused, 301.0));
        assert!(pause(&mut p), "paused already, it stays so");
        assert_eq!(sent(), vec![serde_json::json!("CastPause")]);
        p.cast = None;
        assert!(!pause(&mut p));
    }

    #[test]
    fn the_sheet_lists_the_devices_and_marks_the_one_that_plays() {
        assert_eq!(view(None, false, &[tv()]), None);
        let c = Casting {
            device: stick(),
            state: CastPlayState::Playing,
            heard: true,
            away: false,
        };
        let shown = view(Some(&c), true, &[tv(), stick()]).unwrap();
        assert_eq!(shown.device, "Bedroom");
        assert_eq!(shown.line, "Playing");
        assert_eq!(shown.devices.len(), 2);
        assert_eq!(shown.devices[0].kind, "TV");
        assert!(!shown.devices[0].on);
        assert_eq!(shown.devices[1].kind, "Chromecast Ultra");
        assert!(shown.devices[1].on);
        // Shut, the sheet sends no devices
        let json = serde_json::to_string(&view(Some(&c), false, &[tv()]).unwrap()).unwrap();
        assert_eq!(json, r#"{"device":"Bedroom","line":"Playing"}"#);
        let looking = serde_json::to_string(&view(None, true, &[]).unwrap()).unwrap();
        assert_eq!(looking, r#"{"looking":true}"#);
    }
}
