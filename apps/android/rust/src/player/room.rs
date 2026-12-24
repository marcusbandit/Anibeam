//! Watch together in the phone's player (#846, #1919), as the desktop's `room/Room.qml` and
//! its player page do it. Everyone plays their own copy; the core owns the relay, the clock
//! and the sync (`crates/playback/src/room`). What is left for the player:
//!
//! - Each session the player opens is offered to the room. The host's always attaches, which
//!   is how the host's next episode moves the whole room; anyone else's attaches when it is
//!   the room's episode, which the core decides.
//! - What the room says comes back as `RoomApply`, set on mpv directly so nothing goes back.
//!   A paused player sends no ticks of its own, so one tick follows a moment later.
//! - The person's own play, pause and seek go to the room as `RoomCommand`; while detached
//!   the core keeps them to this player.
//! - While the room drives the player its speed is the room's: the speed picker and the held
//!   finger stand down, and the core's small corrections never show as a speed.
//! - Only the host's player auto-skips: a member's skip would move everyone.
//!
//! The page reads the room through `door::ask("room")` as one [`RoomView`] shaped for it, and
//! every room call answers with the view after it, a refusal in words included.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anibeam_core::i18n::{self, Arg};
use anibeam_core::{
    Call, Core, CoreError, EpisodeRef, Event as CoreEvent, EventBody, EventListener, Reply,
    RoomAction, RoomControl, RoomFetch, RoomGate, RoomInfo, RoomMember, RoomMore, RoomReady,
    RoomRoute, SkipKind,
};
use serde::{Deserialize, Serialize};

use super::controls::Control;
use super::mpv::Mpv;
use super::{NOTICE_FOR, Player, act, after, call, recover, state, word};

/// After the room moved a paused player, one tick past the core's correction gap lets it see
/// where this player ended up.
const CHECK: Duration = Duration::from_millis(1200);

// What the player knows of the room

/// The room as the core's events said it, kept so the player's own rules can ask without a
/// round trip to the core.
struct Seen {
    room: Option<RoomInfo>,
    /// The room's episode as this library has it, from `RoomEpisode`: its file, if any.
    episode: Option<(EpisodeRef, Option<u64>)>,
    /// The person's own Detach is on its way, so only a detach the room made says why.
    detaching: bool,
}

static SEEN: Mutex<Seen> = Mutex::new(Seen {
    room: None,
    episode: None,
    detaching: false,
});

/// The newest `RoomApply` that came before its session's file loaded, set once it has.
/// Locked only under the player's lock.
static PENDING: Mutex<Option<(u64, Apply)>> = Mutex::new(None);

/// The core's room events, for the player. Heard from the first room ask on.
struct Heard;

impl EventListener for Heard {
    fn on_event(&self, event: CoreEvent) {
        match event.body {
            EventBody::RoomChanged { room } => changed(room),
            EventBody::RoomEpisode { episode, file, .. } => found(episode, file),
            EventBody::RoomApply {
                session,
                playing,
                seek_to,
                speed,
            } => apply(
                session,
                Apply {
                    playing,
                    seek_to,
                    speed,
                },
            ),
            _ => {}
        }
    }
}

/// Listens to the core's room events from now on. A room only starts through [`ask`], which
/// calls this first.
pub fn hear(core: &Core) {
    static HEARING: OnceLock<Arc<anibeam_core::events::Subscription>> = OnceLock::new();
    HEARING.get_or_init(|| core.subscribe(Arc::new(Heard)));
}

/// Whether two episodes are the same episode of the same show, as the core's `episode::same`
/// has it: the key and every show id.
fn same(a: &EpisodeRef, b: &EpisodeRef) -> bool {
    a.episode_key == b.episode_key
        && a.anilist_id == b.anilist_id
        && a.mal_id == b.mal_id
        && a.tvmaze_id == b.tvmaze_id
}

/// The room changed, or this member left it.
fn changed(room: Option<RoomInfo>) {
    let (was, asked) = {
        let mut seen = recover(&SEEN);
        // The room moved on: what was found for the last episode no longer holds
        let holds = match (
            &seen.episode,
            room.as_ref().and_then(|r| r.episode.as_ref()),
        ) {
            (Some((found, _)), Some(now)) => same(found, now),
            _ => false,
        };
        if !holds {
            seen.episode = None;
        }
        let was = std::mem::replace(&mut seen.room, room.clone());
        (was, seen.detaching)
    };
    act(|p, m| {
        let t = turn(p.session.session, was.as_ref(), room.as_ref(), asked);
        follow(p, m, t);
    });
}

/// What a change of the room means for the player of `session`.
#[derive(Debug, Default, PartialEq)]
struct Turn {
    /// The room drives it from now on.
    taken: bool,
    /// It is a member's, not the host's: it does not auto-skip.
    member: bool,
    /// It moves on its own again: no correction holds it at 1.05 or 0.95.
    freed: bool,
    /// The room detached it, not the person: it says why once.
    why: bool,
}

fn turn(session: u64, was: Option<&RoomInfo>, now: Option<&RoomInfo>, asked: bool) -> Turn {
    let drives = |r: Option<&RoomInfo>| r.is_some_and(|r| r.session == Some(session));
    let detached = |r: Option<&RoomInfo>| drives(r) && r.is_some_and(|r| r.detached);
    let taken = drives(now) && !drives(was);
    let newly_detached = detached(now) && !detached(was);
    Turn {
        taken,
        member: taken && now.is_some_and(|r| !r.host),
        freed: (drives(was) && !drives(now)) || newly_detached,
        why: newly_detached && !asked,
    }
}

fn follow(p: &mut Player, m: &Mpv, turn: Turn) {
    if turn.taken {
        // The room plays at one speed, and the core's corrections are on top of it
        p.speed = 1.0;
        m.set("speed", "1");
        p.rules.roomed = true;
    }
    if turn.member {
        p.rules.disarm(&SkipKind::Intro);
        p.rules.disarm(&SkipKind::Outro);
    }
    if turn.freed {
        m.set("speed", &p.speed.to_string());
        p.rules.roomed = false;
    }
    if turn.why {
        p.flash(word("player-room-host-controls", &[]), None, NOTICE_FOR);
    }
}

/// The room's episode, and this library's copy of it. The player already on it attaches; the
/// page opens it otherwise.
fn found(episode: EpisodeRef, file: Option<u64>) {
    recover(&SEEN).episode = Some((episode, file));
    let Some(file) = file else { return };
    act(|p, _| {
        if p.session.file == file && !p.closed && !drives(p.session.session) {
            call(Call::RoomAttach {
                session: p.session.session,
            });
        }
    });
}

/// Whether the room drives the player of `session`.
fn drives(session: u64) -> bool {
    recover(&SEEN)
        .room
        .as_ref()
        .is_some_and(|r| r.session == Some(session))
}

/// Whether a session the player opened goes to the room: the host's always, anyone else's
/// once the host has picked something, and the core turns away another episode.
fn offers(room: Option<&RoomInfo>) -> bool {
    room.is_some_and(|r| r.host || r.episode.is_some())
}

/// The player opened `p`'s session. Called with the player's lock held: it only sends.
pub(super) fn opened(p: &Player) {
    if offers(recover(&SEEN).room.as_ref()) {
        call(Call::RoomAttach {
            session: p.session.session,
        });
    }
}

// What the room does to the player

#[derive(Clone, Copy, Debug, PartialEq)]
struct Apply {
    playing: bool,
    seek_to: Option<f64>,
    speed: f64,
}

/// Where a seek lands: inside the file, as the player's own seeks do.
fn aim(to: f64, duration: f64) -> f64 {
    let to = if duration > 0.0 {
        to.min(duration - 0.5)
    } else {
        to
    };
    to.max(0.0)
}

fn apply(session: u64, what: Apply) {
    act(|p, m| {
        if p.session.session != session || p.closed {
            return;
        }
        if !p.rules.loaded {
            // Only the newest counts: an older one landing after it would move the player back
            *recover(&PENDING) = Some((session, what));
            return;
        }
        set(p, m, what);
    });
}

/// The player's file loaded: the room's newest word for it is set now. True while the room
/// has the say over where it plays, so the resume point is not offered: its Start over
/// would move the whole room.
pub(super) fn loaded(p: &mut Player, m: &Mpv) -> bool {
    let session = p.session.session;
    let pending = recover(&PENDING)
        .take()
        .filter(|(s, _)| *s == session)
        .map(|(_, what)| what);
    let hush = quiet(session, recover(&SEEN).room.as_ref(), pending.is_some());
    if let Some(what) = pending {
        set(p, m, what);
    }
    hush
}

/// Whether the room has the say over `session`: it drives it, it has spoken for it, or the
/// session goes to it as it opens.
fn quiet(session: u64, room: Option<&RoomInfo>, pending: bool) -> bool {
    pending || room.is_some_and(|r| r.session == Some(session)) || offers(room)
}

fn set(p: &mut Player, m: &Mpv, what: Apply) {
    let session = p.session.session;
    if let Some(to) = what.seek_to {
        let to = aim(to, p.rules.duration);
        p.aim = Some(to);
        m.command(&["seek", &to.to_string(), "absolute"]);
    }
    m.set("pause", if what.playing { "no" } else { "yes" });
    m.set("speed", &what.speed.to_string());
    after(CHECK, move || {
        act(|p, _| {
            if p.session.session == session && p.paused {
                p.tick();
            }
        })
    });
}

// What the person does, for the room

/// The person played or paused the player.
pub(super) fn toggled(p: &Player, paused: bool) {
    let action = if paused {
        RoomAction::Pause
    } else {
        RoomAction::Play
    };
    moved(p, action, p.rules.position);
}

/// The person moved the player to `to`: a seek, a jump, Skip or Undo, or the host's auto-skip.
pub(super) fn seeked(p: &Player, to: f64) {
    moved(p, RoomAction::Seek, to);
}

fn moved(p: &Player, action: RoomAction, position: f64) {
    if p.rules.loaded && drives(p.session.session) {
        call(Call::RoomCommand {
            action,
            position: position.max(0.0),
        });
    }
}

/// While the room drives the player, a speed or a held finger is refused, and says so.
pub(super) fn holds_speed(c: &Control) -> bool {
    if !matches!(c, Control::Speed { .. } | Control::Hold { on: true }) {
        return false;
    }
    let held = playing_session().is_some_and(drives);
    if held {
        act(|p, _| p.flash(word("player-room-speed", &[]), None, NOTICE_FOR));
    }
    held
}

/// The session the player has open and playing, if any.
fn playing_session() -> Option<u64> {
    state()
        .player
        .as_ref()
        .filter(|p| !p.closed && p.error.is_none())
        .map(|p| p.session.session)
}

// What the page asks

/// What the page asks of the room. Every ask answers with the [`RoomView`] after it.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum RoomAsk {
    /// What there is now.
    Read,
    /// Starts a room for the episode the player plays, with `here`, else with nothing picked.
    /// `name` is saved first when the person had none.
    Start {
        #[serde(default)]
        here: bool,
        #[serde(default)]
        name: Option<String>,
    },
    /// Joins a room by its code as typed. `name` is saved first when the person had none.
    Join {
        code: String,
        #[serde(default)]
        name: Option<String>,
    },
    /// The name others in a room see.
    Name {
        name: String,
    },
    Leave,
    Detach,
    Resync,
    /// Only the host plays, pauses and seeks for everyone, or everyone does.
    Control {
        host: bool,
    },
    /// The offset moves by `by` seconds, or goes to `to`.
    Offset {
        #[serde(default)]
        by: Option<f64>,
        #[serde(default)]
        to: Option<f64>,
    },
    /// Get media: the host's copy of the episode, and as much more of the show as `more` says.
    Fetch {
        #[serde(default)]
        more: RoomMore,
    },
    /// More of the show for a member who has the episode, from this phone's own sources.
    More {
        more: RoomMore,
    },
    /// The host's answer to the ready gate: start now, or with `wait` once everyone is ready.
    Gate {
        wait: bool,
    },
    /// The host removes someone for the rest of the room.
    Kick {
        member: u32,
    },
}

/// Answers one ask: does it, then reads the room. Create and Join wait on the relay for up to
/// 20 seconds, so never on the UI thread.
pub fn ask(core: &Core, ask: RoomAsk) -> RoomView {
    hear(core);
    let done = act_on(core, ask);
    let mut v = view(core);
    if let Err(e) = done {
        v.name_wrong = matches!(&e, CoreError::Invalid { field, .. } if field == "room_name");
        v.error = Some(error_text(&e));
    }
    v
}

fn act_on(core: &Core, ask: RoomAsk) -> Result<(), CoreError> {
    let c = match ask {
        RoomAsk::Read => return Ok(()),
        RoomAsk::Start { here, name } => {
            if let Some(name) = name {
                save_name(core, &name)?;
            }
            let session = if here { playing_session() } else { None };
            let room = room_of(core.call(Call::RoomCreate { session })?);
            let hosting = room.as_ref().and_then(|r| r.session);
            changed(room);
            // A new room starts paused at nought: it starts where the host's player is instead
            if let Some(s) = hosting {
                act(|p, _| {
                    if p.session.session == s {
                        let paused = p.paused;
                        toggled(p, paused);
                    }
                });
            }
            return Ok(());
        }
        RoomAsk::Join { code, name } => {
            if let Some(name) = name {
                save_name(core, &name)?;
            }
            Call::RoomJoin { code }
        }
        RoomAsk::Name { name } => return save_name(core, &name),
        RoomAsk::Leave => Call::RoomLeave,
        RoomAsk::Detach => {
            recover(&SEEN).detaching = true;
            let done = core.call(Call::RoomDetach);
            recover(&SEEN).detaching = false;
            changed(room_of(done?));
            return Ok(());
        }
        RoomAsk::Resync => Call::RoomResync,
        RoomAsk::Control { host } => Call::RoomSetControl {
            control: if host {
                RoomControl::Host
            } else {
                RoomControl::Everyone
            },
        },
        RoomAsk::Offset { by, to } => {
            let now = status(core)?.map_or(0.0, |r| r.offset);
            Call::RoomSetOffset {
                offset: next_offset(now, by, to),
            }
        }
        RoomAsk::Fetch { more } => Call::RoomGetMedia { more },
        RoomAsk::More { more } => Call::RoomGetMore { more },
        RoomAsk::Gate { wait } => Call::RoomStart { wait },
        RoomAsk::Kick { member } => Call::RoomKick { member },
    };
    changed(room_of(core.call(c)?));
    Ok(())
}

/// The offset after a nudge or a pick, in hundredths as the desktop keeps it.
fn next_offset(now: f64, by: Option<f64>, to: Option<f64>) -> f64 {
    let next = to.unwrap_or(now + by.unwrap_or(0.0));
    (next * 100.0).round() / 100.0
}

fn room_of(reply: Reply) -> Option<RoomInfo> {
    match reply {
        Reply::Room { room } => room,
        _ => None,
    }
}

fn status(core: &Core) -> Result<Option<RoomInfo>, CoreError> {
    core.call(Call::RoomStatus).map(room_of)
}

fn save_name(core: &Core, name: &str) -> Result<(), CoreError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CoreError::invalid(
            "room_name",
            word("core-room-no-name", &[]),
        ));
    }
    let mut p = match core.call(Call::GetPreferences)? {
        Reply::Preferences { preferences } => preferences,
        _ => return Err(CoreError::internal("not the preferences")),
    };
    if p.room_name == name {
        return Ok(());
    }
    p.room_name = name.to_string();
    core.call(Call::SetPreferences { preferences: p })
        .map(|_| ())
}

/// Every refusal as a sentence that says what to do, as the desktop's `errorText`.
fn error_text(e: &CoreError) -> String {
    let id = match e {
        CoreError::Service { code, .. } => match code.as_str() {
            "not_found" => Some("room-error-not-found"),
            "full" => Some("room-error-full"),
            "unreachable" => Some("room-error-unreachable"),
            "needs_episode" => Some("room-error-needs-episode"),
            "refused" => Some("room-error-refused"),
            "proto" => Some("room-error-proto"),
            "not_in_room" => Some("room-error-not-in-room"),
            "cannot_fetch" => Some("room-error-cannot-fetch"),
            "not_host" => Some("room-error-not-host"),
            _ => None,
        },
        CoreError::Invalid { field, message } => match field.as_str() {
            "code" => Some("room-error-bad-code"),
            "room_relay" => Some("room-error-bad-relay"),
            // No name at all, or one the core will not take
            "room_name" if *message == word("core-room-no-name", &[]) => Some("room-name-empty"),
            "room_name" => Some("room-name-bad"),
            _ => None,
        },
        _ => None,
    };
    id.map_or_else(|| e.to_string(), |id| word(id, &[]))
}

// What the page draws

/// The room as the page draws it, in the player's sheet and on the Watch together page.
#[derive(Debug, Default, Serialize)]
pub struct RoomView {
    /// The name others see, empty until one is saved.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// A name to offer when there is none: a tracker account's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub suggested_name: String,
    /// The player has an episode open that a room can start on.
    #[serde(skip_serializing_if = "no")]
    pub here: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room: Option<InRoom>,
    /// What the last ask could not do, as a sentence that says what to do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The refusal is about the name: the page asks for it again.
    #[serde(skip_serializing_if = "no")]
    pub name_wrong: bool,
}

/// The room this member is in.
#[derive(Debug, Serialize)]
pub struct InRoom {
    pub code: String,
    pub link: String,
    #[serde(skip_serializing_if = "no")]
    pub host: bool,
    /// The connection to the relay is down and being tried again.
    #[serde(skip_serializing_if = "no")]
    pub lost: bool,
    /// What the room watches, or that nothing is picked yet.
    pub watching: String,
    /// This library's copy of the room's episode, to open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<u64>,
    /// The room drives the player open now.
    #[serde(skip_serializing_if = "no")]
    pub driving: bool,
    /// This player moves on its own until Re-sync.
    #[serde(skip_serializing_if = "no")]
    pub detached: bool,
    /// Only the host plays, pauses and seeks for everyone.
    #[serde(skip_serializing_if = "no")]
    pub host_only: bool,
    /// The host's ready gate, while it asks or waits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate: Option<Gate>,
    /// How many are here, once there is more than one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub people: String,
    pub members: Vec<Person>,
    /// Why this member's Get media stopped short.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// This copy's offset from the host's: `+0.5 s`.
    pub offset: String,
    /// The offset the openings suggest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested: Option<Suggested>,
    /// Get media on a series' numbered episode asks how much of the show first.
    #[serde(skip_serializing_if = "no")]
    pub asks_more: bool,
    /// The host's Leave asks first while others are here: the role goes to one of them.
    #[serde(skip_serializing_if = "no")]
    pub leave_asks: bool,
}

/// The host's ready gate: how many have the episode open, and the two answers.
#[derive(Debug, Serialize)]
pub struct Gate {
    pub line: String,
    pub ready: u32,
    pub total: u32,
    /// The host chose to wait: the room starts on its own once everyone is ready.
    #[serde(skip_serializing_if = "no")]
    pub waiting: bool,
}

#[derive(Debug, Serialize)]
pub struct Suggested {
    pub line: String,
    pub offset: f64,
    /// Not the offset there is now: Use it is worth a tap.
    #[serde(skip_serializing_if = "no")]
    pub differs: bool,
}

/// One person in the room, as their row shows them.
#[derive(Debug, Serialize)]
pub struct Person {
    pub id: u32,
    pub name: String,
    pub initial: String,
    /// Their colour, one of seven, new in each room and the same for everyone in it.
    pub hue: u32,
    #[serde(skip_serializing_if = "no")]
    pub host: bool,
    #[serde(skip_serializing_if = "no")]
    pub you: bool,
    /// Where they are with the episode; none before the host picks one, or beside Get episode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    pub look: Look,
    /// While downloading: how far, from 0 to 1, bytes a second, and seconds left.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eta: Option<u64>,
    /// While downloading: how it comes, and from how many peers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peers: Option<String>,
    /// Your own row, lacking the episode: Get episode, or Try again after it failed.
    #[serde(skip_serializing_if = "no")]
    pub offer: bool,
    #[serde(skip_serializing_if = "no")]
    pub retry: bool,
    /// Your own row, with the episode: More episodes.
    #[serde(skip_serializing_if = "no")]
    pub later: bool,
    /// The host may remove them.
    #[serde(skip_serializing_if = "no")]
    pub removable: bool,
}

/// How a person's state looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    Ready,
    /// Opening it, asking the host, searching.
    Busy,
    Missing,
    Downloading,
    Failed,
}

fn no(b: &bool) -> bool {
    !*b
}

/// A line of the catalog whose arguments are numbers, which pick the plural.
fn counted(id: &str, args: &[(&str, f64)]) -> String {
    let args: Vec<(&str, Arg)> = args.iter().map(|(k, v)| (*k, Arg::Num(*v))).collect();
    i18n::tr(id, &args)
}

/// `+0.5 s`, `-1.0 s`, `0.0 s`.
fn signed(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    let sign = if r > 0.0 { "+" } else { "" };
    // -0.0 reads as 0.0
    let r = if r == 0.0 { 0.0 } else { r };
    word("room-panel-seconds", &[("value", format!("{sign}{r:.1}"))])
}

/// An episode number as the show counts it: 3, or 3.5 for a special between.
fn number(n: f64) -> String {
    if n.fract() == 0.0 {
        (n as i64).to_string()
    } else {
        n.to_string()
    }
}

/// The room's start in the ring of seven hues and its step, from its code.
fn hue_seed(code: &str) -> u64 {
    let h = code
        .encode_utf16()
        .fold(7u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c)));
    u64::from(h % 42)
}

fn hue(seed: u64, id: u32) -> u32 {
    ((seed + u64::from(id) * (1 + seed % 6)) % 7) as u32
}

fn initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map_or_else(|| "?".to_string(), |c| c.to_uppercase().collect())
}

/// What the room watches, as one line.
fn watching(e: Option<&EpisodeRef>) -> String {
    let Some(e) = e else {
        return word("room-panel-nothing-picked", &[]);
    };
    let episode = match (&e.episode_title, e.number) {
        (Some(t), _) if !t.is_empty() => t.clone(),
        (_, Some(n)) => word("common-episode-n", &[("n", number(n))]),
        _ => e.episode_key.clone(),
    };
    word(
        "room-panel-watching",
        &[("series", e.series_title.clone()), ("episode", episode)],
    )
}

/// The room as the page draws it. `file` is this library's copy of its episode and `playing`
/// the session the player has open.
fn shape(r: &RoomInfo, file: Option<u64>, playing: Option<u64>) -> InRoom {
    let gate = (r.host && r.gate != RoomGate::Off).then(|| {
        let total = r.members.len() as u32;
        let ready = r
            .members
            .iter()
            .filter(|m| m.ready == RoomReady::Ready)
            .count() as u32;
        let percent = if total > 0 {
            (f64::from(ready) / f64::from(total) * 100.0).round()
        } else {
            0.0
        };
        Gate {
            line: counted(
                "room-gate-ready",
                &[
                    ("ready", f64::from(ready)),
                    ("total", f64::from(total)),
                    ("percent", percent),
                ],
            ),
            ready,
            total,
            waiting: r.gate == RoomGate::Waiting,
        }
    });
    let seed = hue_seed(&r.code);
    let members = r.members.iter().map(|m| person(r, m, seed)).collect();
    let suggested = r.suggested_offset.map(|s| Suggested {
        line: word("room-panel-suggested", &[("offset", signed(s))]),
        offset: s,
        differs: (s - r.offset).abs() > 0.05,
    });
    InRoom {
        code: r.code.clone(),
        link: r.link.clone(),
        host: r.host,
        lost: !r.connected,
        watching: watching(r.episode.as_ref()),
        file,
        driving: r.session.is_some() && r.session == playing,
        detached: r.detached,
        host_only: r.control == RoomControl::Host,
        gate,
        people: if r.members.len() > 1 {
            counted("room-panel-people", &[("count", r.members.len() as f64)])
        } else {
            String::new()
        },
        members,
        failed: r
            .fetch_error
            .as_ref()
            .filter(|_| r.fetch == RoomFetch::Failed)
            .map(|w| w.render()),
        offset: signed(r.offset),
        suggested,
        asks_more: r
            .episode
            .as_ref()
            .is_some_and(|e| !e.film && e.number.is_some()),
        leave_asks: r.host && r.members.len() > 1,
    }
}

/// One row: your own fetch says more than the relay's echo of it.
fn person(r: &RoomInfo, m: &RoomMember, seed: u64) -> Person {
    let you = m.id == r.you;
    let fetch = if you { r.fetch } else { RoomFetch::Idle };
    let offer = you && r.can_fetch;
    let downloading = m.ready == RoomReady::Downloading;
    let (id, look) = match (fetch, m.ready) {
        (RoomFetch::Asking, _) => ("room-panel-asking", Look::Busy),
        (RoomFetch::Searching, _) => ("room-panel-searching", Look::Busy),
        (RoomFetch::Failed, _) if !offer => ("room-panel-failed", Look::Failed),
        (_, RoomReady::Ready) => ("room-panel-ready", Look::Ready),
        (_, RoomReady::Missing) => ("room-panel-missing", Look::Missing),
        (_, RoomReady::Loading) => ("room-panel-opening", Look::Busy),
        (_, RoomReady::Downloading) => ("room-panel-downloading", Look::Downloading),
    };
    let percent = m.progress.unwrap_or(0.0).clamp(0.0, 100.0);
    let state = (!offer && r.episode.is_some()).then(|| {
        if look == Look::Downloading {
            word(
                "room-panel-percent",
                &[("percent", (percent.floor() as u32).to_string())],
            )
        } else {
            word(id, &[])
        }
    });
    let route = m.route.filter(|_| downloading).map(|route| {
        word(
            match route {
                RoomRoute::Swarm => "room-panel-route-swarm",
                RoomRoute::Sources => "room-panel-route-sources",
                RoomRoute::Seed => "room-panel-route-seed",
            },
            &[],
        )
    });
    let peers = m.peers.filter(|_| downloading).map(|count| {
        counted(
            "room-panel-peers",
            &[
                ("count", f64::from(count)),
                ("seeds", f64::from(m.seeds.unwrap_or(0))),
            ],
        )
    });
    Person {
        id: m.id,
        name: m.name.clone(),
        initial: initial(&m.name),
        hue: hue(seed, m.id),
        host: m.host,
        you,
        state,
        look,
        done: downloading.then_some(percent / 100.0),
        speed: m.speed.filter(|s| downloading && *s > 0),
        eta: m.eta.filter(|_| downloading),
        route,
        peers,
        offer,
        retry: offer && fetch == RoomFetch::Failed,
        later: you && r.can_get_more && !offer && !downloading,
        removable: r.host && !you,
    }
}

fn view(core: &Core) -> RoomView {
    let name = match core.call(Call::GetPreferences) {
        Ok(Reply::Preferences { preferences }) => preferences.room_name,
        _ => String::new(),
    };
    let suggested_name = if name.trim().is_empty() {
        suggested_name(core)
    } else {
        String::new()
    };
    let playing = playing_session();
    let room = status(core).ok().flatten().map(|r| {
        let file = {
            let seen = recover(&SEEN);
            match (&seen.episode, r.episode.as_ref()) {
                (Some((found, file)), Some(now)) if same(found, now) => *file,
                _ => None,
            }
        };
        shape(&r, file, playing)
    });
    RoomView {
        name,
        suggested_name,
        here: playing.is_some(),
        room,
        error: None,
        name_wrong: false,
    }
}

/// The tracker account's name, AniList's first, to offer when there is none.
fn suggested_name(core: &Core) -> String {
    let Ok(Reply::Trackers { state }) = core.call(Call::GetTrackers) else {
        return String::new();
    };
    [state.anilist, state.mal]
        .into_iter()
        .filter(|a| a.connected)
        .find_map(|a| a.username.filter(|u| !u.trim().is_empty()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn episode() -> EpisodeRef {
        EpisodeRef {
            anilist_id: Some(101),
            mal_id: None,
            tvmaze_id: None,
            episode_key: "3".into(),
            number: Some(3.0),
            series_title: "Paper Comet".into(),
            episode_title: None,
            duration: Some(1420.0),
            opening_start: Some(62.0),
            film: false,
        }
    }

    fn member(id: u32, name: &str, host: bool, ready: RoomReady) -> RoomMember {
        RoomMember {
            id,
            name: name.into(),
            host,
            ready,
            progress: None,
            eta: None,
            route: None,
            speed: None,
            peers: None,
            seeds: None,
        }
    }

    /// A made-up room: Alex Example hosts it, Sam Example is downloading the episode and
    /// Robin Example lacks it.
    fn room() -> RoomInfo {
        let mut sam = member(2, "Sam Example", false, RoomReady::Downloading);
        sam.progress = Some(42.7);
        sam.eta = Some(300);
        sam.route = Some(RoomRoute::Swarm);
        sam.speed = Some(1_200_000);
        sam.peers = Some(5);
        sam.seeds = Some(2);
        RoomInfo {
            code: "K7QM2X".into(),
            link: "https://rooms.example.com/K7QM2X".into(),
            you: 1,
            host: true,
            members: vec![
                member(1, "Alex Example", true, RoomReady::Ready),
                sam,
                member(3, "robin Example", false, RoomReady::Missing),
            ],
            episode: Some(episode()),
            offset: 0.5,
            suggested_offset: Some(1.0),
            session: Some(9),
            connected: true,
            fetch: RoomFetch::Idle,
            can_fetch: false,
            can_get_more: true,
            gate: RoomGate::Asking,
            fetch_error: None,
            control: RoomControl::Everyone,
            detached: false,
            playing: false,
            position: 0.0,
            position_at_ms: 0,
        }
    }

    #[test]
    fn asks_read_as_the_page_writes_them() {
        let read = |s: &str| serde_json::from_str::<RoomAsk>(s).unwrap();
        assert_eq!(read(r#""read""#), RoomAsk::Read);
        assert_eq!(
            read(r#"{"start":{"here":true,"name":"Alex Example"}}"#),
            RoomAsk::Start {
                here: true,
                name: Some("Alex Example".into())
            }
        );
        assert_eq!(
            read(r#"{"start":{}}"#),
            RoomAsk::Start {
                here: false,
                name: None
            }
        );
        assert_eq!(
            read(r#"{"join":{"code":"k7q-m2x"}}"#),
            RoomAsk::Join {
                code: "k7q-m2x".into(),
                name: None
            }
        );
        assert_eq!(
            read(r#"{"fetch":{"more":{"k":"next","count":3}}}"#),
            RoomAsk::Fetch {
                more: RoomMore::Next { count: 3 }
            }
        );
        assert_eq!(
            read(r#"{"fetch":{}}"#),
            RoomAsk::Fetch {
                more: RoomMore::None
            }
        );
        assert_eq!(
            read(r#"{"more":{"more":{"k":"whole"}}}"#),
            RoomAsk::More {
                more: RoomMore::Whole
            }
        );
        assert_eq!(
            read(r#"{"offset":{"by":-0.5}}"#),
            RoomAsk::Offset {
                by: Some(-0.5),
                to: None
            }
        );
        assert_eq!(
            read(r#"{"gate":{"wait":true}}"#),
            RoomAsk::Gate { wait: true }
        );
        assert_eq!(
            read(r#"{"kick":{"member":2}}"#),
            RoomAsk::Kick { member: 2 }
        );
        assert_eq!(
            read(r#"{"control":{"host":true}}"#),
            RoomAsk::Control { host: true }
        );
        assert_eq!(read(r#""detach""#), RoomAsk::Detach);
        assert!(serde_json::from_str::<RoomAsk>(r#""dance""#).is_err());
    }

    #[test]
    fn a_room_reads_as_the_page_draws_it() {
        let v = shape(&room(), Some(41), Some(9));
        assert_eq!(v.watching, "Paper Comet, Episode 3");
        assert_eq!(v.people, "3 people");
        assert!(v.driving && v.host && !v.lost && v.leave_asks && v.asks_more);
        assert_eq!(v.file, Some(41));
        assert_eq!(v.offset, "+0.5 s");
        let s = v.suggested.as_ref().unwrap();
        assert_eq!(s.line, "The openings suggest +1.0 s");
        assert!(s.differs);
        let gate = v.gate.as_ref().unwrap();
        assert_eq!((gate.ready, gate.total, gate.waiting), (1, 3, false));
        assert_eq!(gate.line, "1 of 3 ready, 33%");

        let [alex, sam, robin] = &v.members[..] else {
            panic!("three people")
        };
        assert!(alex.you && alex.host && !alex.removable && alex.later);
        assert_eq!(alex.state.as_deref(), Some("Ready"));
        assert_eq!(alex.look, Look::Ready);
        assert_eq!(sam.look, Look::Downloading);
        assert_eq!(sam.state.as_deref(), Some("42%"));
        assert!((sam.done.unwrap() - 0.427).abs() < 1e-9);
        assert_eq!((sam.speed, sam.eta), (Some(1_200_000), Some(300)));
        assert_eq!(sam.route.as_deref(), Some("Host's torrent"));
        assert_eq!(sam.peers.as_deref(), Some("5 peers, 2 seeding"));
        assert!(sam.removable && !sam.later);
        assert_eq!(robin.initial, "R");
        assert_eq!(robin.state.as_deref(), Some("Doesn't have it"));
        // Seven hues, the first people never sharing one
        let hues: std::collections::BTreeSet<_> = v.members.iter().map(|p| p.hue).collect();
        assert_eq!(hues.len(), 3);
        assert!(hues.iter().all(|h| *h < 7));

        let json = serde_json::to_value(&v).unwrap();
        assert!(json.get("detached").is_none(), "what is off does not cross");
    }

    #[test]
    fn a_member_lacking_the_episode_is_offered_it() {
        let mut r = room();
        r.you = 3;
        r.host = false;
        r.can_fetch = true;
        r.can_get_more = false;
        r.gate = RoomGate::Asking;
        let v = shape(&r, None, None);
        assert!(v.gate.is_none(), "only the host sees the gate");
        assert!(!v.driving && !v.leave_asks);
        let robin = &v.members[2];
        assert!(robin.offer && !robin.retry && robin.state.is_none());
        assert!(v.members.iter().all(|p| !p.removable));

        r.fetch = RoomFetch::Asking;
        assert_eq!(
            shape(&r, None, None).members[2].state,
            None,
            "Get episode stands in for the state"
        );
        r.can_fetch = false;
        assert_eq!(
            shape(&r, None, None).members[2].state.as_deref(),
            Some("Asking the host")
        );
        r.fetch = RoomFetch::Failed;
        r.can_fetch = true;
        assert!(shape(&r, None, None).members[2].retry);
        r.can_fetch = false;
        assert_eq!(shape(&r, None, None).members[2].look, Look::Failed);
    }

    #[test]
    fn nothing_picked_says_so_and_shows_no_states() {
        let mut r = room();
        r.episode = None;
        r.members.truncate(1);
        r.gate = RoomGate::Off;
        let v = shape(&r, None, None);
        assert_eq!(v.watching, "Nothing selected yet");
        assert!(v.people.is_empty() && !v.leave_asks && !v.asks_more);
        assert!(v.members[0].state.is_none());
    }

    #[test]
    fn an_episode_reads_by_its_title_then_its_number_then_its_key() {
        let mut e = episode();
        e.episode_title = Some("The Long Way Home".into());
        assert_eq!(watching(Some(&e)), "Paper Comet, The Long Way Home");
        e.episode_title = None;
        e.number = Some(7.5);
        assert_eq!(watching(Some(&e)), "Paper Comet, Episode 7.5");
        e.number = None;
        e.episode_key = "Bonus.mkv".into();
        assert_eq!(watching(Some(&e)), "Paper Comet, Bonus.mkv");
    }

    #[test]
    fn offsets_read_signed_and_keep_hundredths() {
        assert_eq!(signed(0.0), "0.0 s");
        assert_eq!(signed(-0.04), "0.0 s");
        assert_eq!(signed(-1.25), "-1.3 s");
        assert_eq!(next_offset(0.5, Some(0.5), None), 1.0);
        assert_eq!(next_offset(0.5, None, Some(-2.344)), -2.34);
        assert_eq!(next_offset(0.1, Some(0.2), None), 0.3);
    }

    #[test]
    fn the_room_takes_and_frees_the_player() {
        let mut r = room();
        // Attached: the room drives session 9 from now on
        let t = turn(9, None, Some(&r), false);
        assert!(t.taken && !t.member && !t.freed && !t.why);
        assert_eq!(turn(9, Some(&r), Some(&r), false), Turn::default());
        // A member's player stops auto-skipping
        r.host = false;
        assert!(turn(9, None, Some(&r), false).member);
        // Another session is none of this player's business
        assert_eq!(turn(4, None, Some(&r), false), Turn::default());
        // Detached by the room says why; by the person's own press it does not
        let mut off = r.clone();
        off.detached = true;
        let t = turn(9, Some(&r), Some(&off), false);
        assert!(t.freed && t.why);
        assert!(!turn(9, Some(&r), Some(&off), true).why);
        // Leaving frees it
        assert!(turn(9, Some(&r), None, false).freed);
    }

    #[test]
    fn a_session_goes_to_the_room_once_there_is_something_to_watch() {
        let mut r = room();
        assert!(!offers(None));
        assert!(offers(Some(&r)));
        r.host = false;
        assert!(offers(Some(&r)));
        r.episode = None;
        assert!(!offers(Some(&r)), "only the host picks the first episode");
        r.host = true;
        assert!(offers(Some(&r)));
    }

    #[test]
    fn the_resume_point_is_not_offered_while_the_room_has_the_say() {
        let mut r = room();
        assert!(!quiet(9, None, false), "alone, Start over is offered");
        assert!(quiet(9, None, true), "a RoomApply waits for the file");
        assert!(quiet(9, Some(&r), false), "the room drives it");
        r.session = None;
        assert!(quiet(9, Some(&r), false), "it goes to the room as it opens");
        r.host = false;
        r.episode = None;
        assert!(
            !quiet(9, Some(&r), false),
            "a member's own episode before the host picks"
        );
    }

    #[test]
    fn in_a_room_the_next_episode_counts_only_in_the_last_seconds() {
        use super::super::rules::{Rules, Step};
        use anibeam_core::{AutoSkip, SkipSource, SkipWindow};
        let outro = SkipWindow {
            kind: SkipKind::Outro,
            start: 1300.0,
            end: 1410.0,
            source: SkipSource::Chapters,
        };
        let mut r = Rules::new(vec![outro], AutoSkip::default(), true);
        r.loaded = true;
        r.duration = 1420.0;
        r.roomed = true;
        r.moved(1405.0);
        assert!(
            r.moved(1410.5).is_empty(),
            "past the outro the room plays on"
        );
        assert!(r.next_visible && !r.next_counting);
        assert_eq!(r.moved(1417.2), vec![Step::StartCount]);
    }

    #[test]
    fn a_room_seek_stays_inside_the_file() {
        assert_eq!(aim(-3.0, 1420.0), 0.0);
        assert_eq!(aim(2000.0, 1420.0), 1419.5);
        assert_eq!(aim(300.0, 0.0), 300.0);
    }

    #[test]
    fn refusals_say_what_to_do() {
        let service = |code: &str| CoreError::Service {
            service: "Watch together".into(),
            code: code.into(),
            message: "made up".into(),
        };
        assert_eq!(
            error_text(&service("full")),
            "That room is full. Rooms take 10 people."
        );
        assert!(error_text(&service("not_found")).starts_with("No room has that code"));
        assert_eq!(
            error_text(&CoreError::invalid("code", "made up")),
            "A room code is 6 letters and digits, like K7QM2X."
        );
        assert_eq!(
            error_text(&CoreError::invalid(
                "room_name",
                word("core-room-no-name", &[])
            )),
            "Type the name others in the room will see."
        );
        assert_eq!(
            error_text(&CoreError::invalid("room_name", "too long")),
            "That name does not work. Use 1 to 32 characters."
        );
        assert!(!error_text(&CoreError::internal("made up")).is_empty());
    }

    fn core() -> (Arc<Core>, std::path::PathBuf) {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("anibeam-room-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (crate::open::core(&dir).unwrap(), dir)
    }

    #[test]
    fn out_of_a_room_the_name_comes_first() {
        let (core, dir) = core();
        let v = ask(&core, RoomAsk::Read);
        assert!(v.room.is_none() && v.name.is_empty() && v.error.is_none());
        // Starting with no name is turned back to the name
        let v = ask(
            &core,
            RoomAsk::Start {
                here: false,
                name: None,
            },
        );
        assert!(v.name_wrong);
        assert_eq!(
            v.error.as_deref(),
            Some("Type the name others in the room will see.")
        );
        let v = ask(
            &core,
            RoomAsk::Name {
                name: "  Alex Example ".into(),
            },
        );
        assert_eq!(v.name, "Alex Example");
        assert!(v.error.is_none());
        // A code that is no code is refused before anything goes out
        let v = ask(
            &core,
            RoomAsk::Join {
                code: "nope".into(),
                name: None,
            },
        );
        assert_eq!(
            v.error.as_deref(),
            Some("A room code is 6 letters and digits, like K7QM2X.")
        );
        assert!(!v.name_wrong);
        // Out of a room, a room call says so; Leave is fine
        let v = ask(&core, RoomAsk::Resync);
        assert!(
            v.error
                .unwrap()
                .starts_with("You are no longer in that room")
        );
        assert!(ask(&core, RoomAsk::Leave).error.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
