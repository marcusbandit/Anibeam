//! The player: one episode at a time in libmpv, drawn straight into the page's Surface.
//!
//! The rules are the desktop's and the Slint app's: the core opens a session and keeps the
//! history (a tick once a second while playing and on every pause and seek, a close with its
//! reason), the track pick and the owned options come from the core, the skip windows come
//! with the session and again when AniSkip answers, auto-skip fires once per kind and Undo
//! disarms it, and the next pill rises at the credits and counts five seconds before the
//! next episode. Kotlin draws what [`Shown`] says and asks through `door::ask("player")`;
//! it restates no rule.
//!
//! One mpv core serves the process, made at the first episode and kept: the next episode
//! loads into the same core and the same Surface, so moving on never blanks the picture. An
//! episode a computer holds plays from there; the core's session names its address
//! (`crates/host/src/libraries.rs`), and its calls find their way there by themselves.

mod controls;
mod fonts;
#[cfg(target_os = "android")]
mod jni;
pub mod mpv;
mod questions;
mod rules;
mod shown;
mod stream;

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use anibeam_core::i18n::{self, Arg};
use anibeam_core::playback::{options, tracks};
use anibeam_core::{
    AutoSkip, Call, Chapter, CloseReason, Core, CoreError, Event as CoreEvent, EventBody,
    EventListener, PlaybackSession, Reply, SkipKind,
};
use serde::Deserialize;

use mpv::{Event, Mpv, Value};
use rules::{Rules, Step};
pub use shown::{NextUp, Notice, Shown, clock};

/// The next episode's countdown.
pub const COUNT: Duration = Duration::from_secs(5);
/// How long a notice stays, and the one that says where the episode picked up.
const NOTICE_FOR: Duration = Duration::from_secs(4);
const RESUMED_FOR: Duration = Duration::from_secs(6);
/// How often the position crosses to the page while it plays.
const AT_EVERY: Duration = Duration::from_millis(250);
/// The file waits this long for a Surface, then plays on sound until one comes.
const PICTURE_WAIT: Duration = Duration::from_millis(1500);
/// mpv's own outputs, the newest first.
const VO: &str = "gpu-next,gpu";

/// What the page asks of the player.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// Plays a file of the library, the phone's own or a computer's, for the page numbered
    /// `page`. The episode already playing for another page is handed over, not reopened.
    Open {
        file: u64,
        #[serde(default)]
        page: u64,
    },
    /// The page numbered `page` went: its session closes where it stands. A page that went
    /// after the next one opened closes nothing.
    Close {
        #[serde(default)]
        page: u64,
    },
    Toggle,
    Seek {
        to: f64,
    },
    Jump {
        by: f64,
    },
    /// The Skip chip: past the window the position is in.
    Skip,
    /// The notice's way back.
    Undo,
    Next,
    Prev,
    /// The next pill's Stay.
    Stay,
    Replay,
    /// The rewatch question's button (#1915).
    Rewatch,
    /// A score from the rating prompt, or none to take one away.
    Rate {
        series: u64,
        score: Option<f64>,
    },
    /// The rating prompt's Not now.
    NotNow,
    /// The score sheet opened from the rating prompt, or closed: the prompt waits for it.
    Rating {
        open: bool,
    },
    /// The tracks and the speed (`controls.rs`).
    Control(controls::Control),
}

/// Where the page hears the player: [`Shown`] as JSON, and the position.
pub trait Sink: Send + Sync {
    fn shown(&self, json: &[u8]);
    fn at(&self, position: f64, cached: f64);
}

/// Answers one ask. Open blocks while the core opens the session, which for a computer's
/// episode is a round trip to it, so never on the UI thread.
pub fn ask(core: &Core, ask: Ask) -> Result<(), CoreError> {
    match ask {
        Ask::Open { file, page } => {
            if take_over(file, page) {
                return Ok(());
            }
            open(core, file, 1.0, Some(page))
        }
        Ask::Close { page } => {
            close_page(page);
            Ok(())
        }
        Ask::Next => neighbour(core, true),
        Ask::Prev => neighbour(core, false),
        Ask::Replay => {
            let file = state().player.as_ref().map(|p| (p.session.file, p.speed));
            match file {
                Some((file, speed)) => open(core, file, speed, None),
                None => Ok(()),
            }
        }
        // A list or a score may be a round trip to a computer: the asks after these do not
        // wait on it
        Ask::Rewatch => beside(core, questions::start_rewatch),
        Ask::Rate { series, score } => {
            beside(core, move |core| questions::rate(core, series, score))
        }
        // A next episode held behind the rating prompt stays held
        Ask::Stay => {
            change(|st| {
                st.held = None;
                if let Some(p) = st.player.as_mut() {
                    p.rules.stay();
                }
            });
            Ok(())
        }
        Ask::NotNow => beside(core, questions::not_now),
        Ask::Rating { open } => {
            questions::picking(open);
            Ok(())
        }
        other => {
            act(|p, m| match other {
                // While a broken stream waits, the wish waits with it
                Ask::Toggle if p.mend.is_some() => {
                    if let Some(mend) = p.mend.as_mut() {
                        mend.pause = !mend.pause;
                        p.paused = mend.pause;
                    }
                }
                Ask::Toggle => {
                    let paused = !p.paused;
                    m.set("pause", if paused { "yes" } else { "no" });
                }
                Ask::Seek { to } => p.seek(m, to),
                Ask::Jump { by } => {
                    // From where the last seek is going, so quick taps add up
                    let from = p.aim.unwrap_or(p.rules.position);
                    p.seek(m, (from + by).max(0.0));
                }
                Ask::Skip => {
                    if let Some(w) = p.rules.current().cloned() {
                        p.seek(m, w.end + 1.0);
                    }
                }
                Ask::Undo => p.undo(m),
                Ask::Control(c) => controls::ask(p, m, c),
                _ => {}
            });
            Ok(())
        }
    }
}

/// Runs `f` on a thread of its own with the app's core, or here with a test's.
fn beside(core: &Core, f: impl FnOnce(&Core) + Send + 'static) -> Result<(), CoreError> {
    match crate::open::opened() {
        Some(core) => {
            let _ = std::thread::Builder::new()
                .name("player-ask".into())
                .spawn(move || f(core));
        }
        None => f(core),
    }
    Ok(())
}

/// The page listens from now on, and hears at once what there is to show.
pub fn listen(sink: Arc<dyn Sink>) {
    *recover(&SINK) = Some(sink);
    let out = {
        let mut st = state();
        st.last.clear();
        publish(&mut st)
    };
    send(out);
}

// What there is

struct State {
    player: Option<Player>,
    /// Asked for and not open yet.
    opening: Option<u64>,
    /// Asked for and refused, with why.
    failed: Option<(u64, String)>,
    /// The page the episode plays for.
    page: u64,
    /// The last [`Shown`] sent, so the same is not sent twice.
    last: Vec<u8>,
    /// The series the rewatch question was asked for, while its episodes follow on.
    run: Option<u64>,
    /// The rating prompt, up until it is answered, over whatever episode is on by then.
    rate: Option<questions::Rate>,
    /// The session whose next episode waits behind the rating prompt.
    held: Option<u64>,
    /// The series a score went out for from here, until its trackers answer.
    scoring: Option<u64>,
    /// The series of the episode before the one opening, so the rating prompt still knows
    /// which show is on while the next one opens.
    was: Option<u64>,
    /// The last episode of a series played here, until its mark lands, which can be once the
    /// next season is on: its series, title and number.
    finale: Option<(u64, String, u32)>,
    /// The score sheet is open over the rating prompt.
    picking: bool,
    /// Moves on with each start of the prompt's time to go.
    rate_gen: u64,
}

static STATE: Mutex<State> = Mutex::new(State {
    player: None,
    opening: None,
    failed: None,
    page: 0,
    last: Vec::new(),
    run: None,
    rate: None,
    held: None,
    scoring: None,
    was: None,
    finale: None,
    picking: false,
    rate_gen: 0,
});
static SINK: Mutex<Option<Arc<dyn Sink>>> = Mutex::new(None);
/// The process's mpv once one started. A start that failed is tried again at the next open.
static MPV: OnceLock<Arc<Mpv>> = OnceLock::new();
/// Moves on with every open and close, so a session that opens after the page moved on is
/// let go instead of played.
static TICKET: AtomicU64 = AtomicU64::new(0);

fn recover<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn state() -> MutexGuard<'static, State> {
    recover(&STATE)
}

fn the_mpv() -> Option<Arc<Mpv>> {
    MPV.get().cloned()
}

/// One line of the catalog.
pub(crate) fn word(id: &str, args: &[(&str, String)]) -> String {
    let args: Vec<(&str, Arg)> = args
        .iter()
        .map(|(k, v)| (*k, Arg::from(v.as_str())))
        .collect();
    i18n::tr(id, &args)
}

enum Out {
    Shown(Vec<u8>),
    At(f64, f64),
}

fn send(out: Vec<Out>) {
    if out.is_empty() {
        return;
    }
    let Some(sink) = recover(&SINK).clone() else {
        return;
    };
    for o in out {
        match o {
            Out::Shown(bytes) => sink.shown(&bytes),
            Out::At(position, cached) => sink.at(position, cached),
        }
    }
}

/// [`Shown`] for what there is now, when it is not what was sent last.
fn publish(st: &mut State) -> Vec<Out> {
    let shown = match (&st.player, st.opening, &st.failed) {
        (_, Some(file), _) => Shown {
            file,
            waiting: true,
            ..Shown::default()
        },
        (_, _, Some((file, why))) => Shown {
            file: *file,
            error: Some(why.clone()),
            ..Shown::default()
        },
        (Some(p), _, _) => p.shown(),
        (None, None, None) => Shown::default(),
    };
    let mut shown = shown;
    shown.rate = questions::rate_shown(st);
    if shown.rate.is_some() {
        // The rating comes first: the rewatch waits, and so does the next episode
        shown.rewatch = None;
        if let Some(n) = shown.next_up.as_mut() {
            n.counting = false;
        }
    }
    let bytes = serde_json::to_vec(&shown).unwrap_or_default();
    if bytes == st.last {
        return Vec::new();
    }
    st.last = bytes.clone();
    vec![Out::Shown(bytes)]
}

/// Runs `f` on the state, then tells the page what changed.
fn change<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let (out, sent) = {
        let mut st = state();
        let out = f(&mut st);
        (out, publish(&mut st))
    };
    send(sent);
    out
}

/// Runs `f` on the open episode and its mpv, then tells the page what changed.
fn act(f: impl FnOnce(&mut Player, &Mpv)) {
    let Some(m) = the_mpv() else { return };
    let out = {
        let mut st = state();
        if let Some(p) = st.player.as_mut() {
            f(p, &m);
        }
        publish(&mut st)
    };
    send(out);
}

/// Runs `f` after `wait`, on a thread of its own.
fn after(wait: Duration, f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new()
        .name("player-timer".into())
        .spawn(move || {
            std::thread::sleep(wait);
            f();
        });
}

// The core's side

/// One call to the core, not waited for. Every call goes through one thread in the order it
/// was made, so a tick never lands after its session's close.
fn call(c: Call) {
    static CALLS: OnceLock<Mutex<Sender<Call>>> = OnceLock::new();
    let tx = CALLS.get_or_init(|| {
        let (tx, rx) = channel::<Call>();
        let _ = std::thread::Builder::new()
            .name("player-calls".into())
            .spawn(move || {
                for c in rx {
                    let Some(core) = crate::open::opened() else {
                        continue;
                    };
                    if let Err(e) = core.call(c) {
                        crate::log(&format!("player: a call was refused: {e}"));
                    }
                }
            });
        Mutex::new(tx)
    });
    let _ = recover(tx).send(c);
}

/// AniSkip's windows, which come a while after the session opened, and a black bar scan
/// that finishes while the episode plays.
struct Heard;

impl EventListener for Heard {
    fn on_event(&self, event: CoreEvent) {
        match event.body {
            EventBody::SkipWindowsReady { session, windows } => act(|p, _| {
                if p.session.session == session {
                    p.rules.windows = windows;
                }
            }),
            EventBody::PictureCropReady { session, crop } => act(|p, m| {
                if p.session.session == session {
                    controls::cropped(p, m, crop);
                }
            }),
            EventBody::Marked {
                series,
                episode,
                outcomes,
            } => questions::marked(series, episode, &outcomes),
            EventBody::Scored {
                series,
                score,
                outcomes,
            } => questions::scored(series, score, &outcomes),
            _ => {}
        }
    }
}

fn hear(core: &Core) {
    static HEARING: OnceLock<Arc<anibeam_core::events::Subscription>> = OnceLock::new();
    HEARING.get_or_init(|| core.subscribe(Arc::new(Heard)));
}

fn auto_skip(core: &Core) -> AutoSkip {
    match core.call(Call::GetSettings) {
        Ok(Reply::Settings { settings }) => settings.auto_skip,
        _ => AutoSkip::default(),
    }
}

// Opening and closing

/// The episode `file` already plays, as after a trip through picture in picture or a page
/// opened again before the last one closed: it goes on for `page` instead of starting over.
fn take_over(file: u64, page: u64) -> bool {
    let out = {
        let mut st = state();
        let playing = st
            .player
            .as_ref()
            .is_some_and(|p| p.session.file == file && !p.closed && p.error.is_none());
        if !playing || st.opening.is_some() {
            return false;
        }
        st.page = page;
        st.last.clear();
        publish(&mut st)
    };
    send(out);
    true
}

/// Opens `file` behind the ask: the ask answers at once, so a Back right after it is not held
/// up while the core opens the session, and the open that finds it was overtaken lets go.
/// `page` is the page it opens for; None keeps the one there is, as the next episode does.
fn open(core: &Core, file: u64, speed: f64, page: Option<u64>) -> Result<(), CoreError> {
    let ticket = TICKET.fetch_add(1, Ordering::SeqCst) + 1;
    let asked = Instant::now();
    hear(core);
    // The page shows the wait at once, and the episode before stops where it stands
    let out = {
        let mut st = state();
        if let Some(mut p) = st.player.take() {
            st.was = Some(p.session.series);
            let reason = if p.ended {
                CloseReason::Ended
            } else {
                CloseReason::Switched
            };
            p.close(reason);
            // Its picture stays until the next one's first frame; its sound stops now
            if let Some(m) = the_mpv() {
                m.set("pause", "yes");
            }
        }
        if let Some(page) = page {
            st.page = page;
            // An episode a page opened starts a new run for the rewatch question
            st.run = None;
        }
        st.opening = Some(file);
        st.failed = None;
        publish(&mut st)
    };
    send(out);
    match crate::open::opened() {
        Some(core) => {
            let core = core.clone();
            let _ = std::thread::Builder::new()
                .name("player-open".into())
                .spawn(move || opening(&core, ticket, file, speed, asked));
            Ok(())
        }
        // A test's own core
        None => opening(core, ticket, file, speed, asked),
    }
}

fn opening(
    core: &Core,
    ticket: u64,
    file: u64,
    speed: f64,
    asked: Instant,
) -> Result<(), CoreError> {
    // mpv starts beside the session, which may be a round trip to a computer
    let (opened, started) = std::thread::scope(|s| {
        let started = s.spawn(|| start_mpv(core));
        let opened = core.call(Call::OpenPlayback { file });
        (
            opened,
            started
                .join()
                .unwrap_or_else(|_| Err("mpv panicked".into())),
        )
    });
    let session = match opened {
        Ok(Reply::Playback { session }) => *session,
        Ok(_) => return fail(ticket, file, CoreError::internal("not a playback reply")),
        Err(e) => return fail(ticket, file, e),
    };
    let mpv = match started {
        Ok(m) => m,
        Err(why) => {
            call(closing(&session, 0.0, CloseReason::Stopped));
            return fail(ticket, file, CoreError::internal(why));
        }
    };
    crate::log(&format!(
        "player: session {} open after {} ms",
        session.session,
        asked.elapsed().as_millis()
    ));
    let auto = auto_skip(core);
    let out = {
        let mut st = state();
        if TICKET.load(Ordering::SeqCst) != ticket {
            // Gone back, or asked for another, while this one opened
            call(closing(&session, 0.0, CloseReason::Stopped));
            return Ok(());
        }
        st.opening = None;
        let p = st.player.insert(Player::new(session, auto, speed, asked));
        p.start(&mpv);
        let read = (p.session.session, p.session.series, p.session.file);
        let extra = p.session.is_extra;
        (publish(&mut st), read, extra)
    };
    let (out, (session, series, file), extra) = out;
    send(out);
    if !extra {
        let _ = beside(core, move |core| {
            questions::read(core, session, series, file)
        });
    }
    // With no Surface yet the file waits a moment for one, then plays on sound
    after(PICTURE_WAIT, move || {
        act(|p, m| {
            if !p.requested && TICKET.load(Ordering::SeqCst) == ticket {
                crate::log("player: no Surface yet, playing without a picture");
                p.load(m);
            }
        })
    });
    Ok(())
}

fn fail(ticket: u64, file: u64, e: CoreError) -> Result<(), CoreError> {
    crate::log(&format!("player: {file} did not open: {e}"));
    let out = {
        let mut st = state();
        if TICKET.load(Ordering::SeqCst) != ticket {
            return Ok(());
        }
        st.opening = None;
        st.failed = Some((file, e.to_string()));
        publish(&mut st)
    };
    // Nothing of the episode before plays on behind the refusal
    if let Some(m) = the_mpv() {
        m.command(&["stop"]);
    }
    send(out);
    Ok(())
}

fn closing(s: &PlaybackSession, position: f64, reason: CloseReason) -> Call {
    Call::ClosePlayback {
        session: s.session,
        position,
        reason,
    }
}

/// The page went: the session closes where it stands, and mpv lets the file go but stays,
/// warm, for the next one. A page that went after another opened leaves that one be.
fn close_page(page: u64) {
    let out = {
        let mut st = state();
        if page != st.page {
            return;
        }
        TICKET.fetch_add(1, Ordering::SeqCst);
        if let Some(mut p) = st.player.take() {
            let reason = if p.ended {
                CloseReason::Ended
            } else {
                CloseReason::Stopped
            };
            p.close(reason);
        }
        controls::closed();
        st.opening = None;
        st.failed = None;
        st.run = None;
        st.rate = None;
        st.held = None;
        st.scoring = None;
        st.finale = None;
        st.picking = false;
        publish(&mut st)
    };
    if let Some(m) = the_mpv() {
        m.command(&["stop"]);
    }
    send(out);
}

/// A TV took over (`views::cast`): the episode stops here and its session closes where it
/// stands, before the TV opens its own, so the TV's resume point is the one kept. Answers the
/// file to send along and where it was, None for a place the TV should take from the
/// session; nothing when no episode was on or it had ended.
pub fn hand_over(core: &Core) -> Option<(u64, Option<f64>)> {
    let (along, close, out) = {
        let mut st = state();
        TICKET.fetch_add(1, Ordering::SeqCst);
        let opening = st.opening.take();
        st.failed = None;
        let mut close = None;
        let along = match st.player.take() {
            Some(mut p) => {
                let at = p.rules.position;
                if !p.closed {
                    p.closed = true;
                    p.count_gen += 1;
                    let reason = if p.ended {
                        CloseReason::Ended
                    } else {
                        CloseReason::Switched
                    };
                    close = Some(closing(&p.session, at, reason));
                }
                (!p.ended && p.error.is_none()).then_some((p.session.file, Some(at)))
            }
            None => opening.map(|file| (file, None)),
        };
        controls::closed();
        (along, close, publish(&mut st))
    };
    if let Some(m) = the_mpv() {
        m.command(&["stop"]);
    }
    send(out);
    // Waited for, unlike the player's own calls: the TV's open comes right after
    if let Some(c) = close
        && let Err(e) = core.call(c)
    {
        crate::log(&format!("player: the close before a cast was refused: {e}"));
    }
    along
}

/// The countdown ran out in `session`: the next episode opens, unless the rating prompt is up,
/// which holds it until it is answered.
fn go_next(session: u64, still: impl FnOnce(&Player) -> bool) {
    let go = {
        let mut st = state();
        let on = st
            .player
            .as_ref()
            .is_some_and(|p| p.session.session == session && still(p));
        if on && st.rate.is_some() {
            st.held = Some(session);
        }
        on && st.rate.is_none()
    };
    if go && let Some(core) = crate::open::opened() {
        let _ = neighbour(core, true);
    }
}

/// The next or the previous episode, at the speed this one plays at.
fn neighbour(core: &Core, forward: bool) -> Result<(), CoreError> {
    let target = state().player.as_ref().and_then(|p| {
        let to = if forward {
            p.session.next
        } else {
            p.session.prev
        };
        to.filter(|_| !p.session.is_extra).map(|f| (f, p.speed))
    });
    match target {
        Some((file, speed)) => open(core, file, speed, None),
        None => Ok(()),
    }
}

// mpv

fn start_mpv(core: &Core) -> Result<Arc<Mpv>, String> {
    static STARTING: Mutex<()> = Mutex::new(());
    if let Some(m) = the_mpv() {
        return Ok(m);
    }
    let _one = recover(&STARTING);
    if let Some(m) = the_mpv() {
        return Ok(m);
    }
    let t = Instant::now();
    let paths = &core.services().paths;
    let config = fonts::prepare(Path::new(&paths.config_dir), Path::new(&paths.cache_dir));
    let cache = Path::new(&paths.cache_dir).join("mpv");
    let _ = std::fs::create_dir_all(&cache);
    let m = Mpv::new(
        &boot_options(&config, &cache),
        &log_level(),
        Box::new(on_mpv),
    )?;
    let m = MPV.get_or_init(|| m).clone();
    // After the cell is set, so a Surface that came meanwhile is shown here or by its attach
    surface::apply(&m);
    crate::log(&format!("player: mpv up in {} ms", t.elapsed().as_millis()));
    Ok(m)
}

/// The options set before mpv starts. The picture goes to the page's Surface once there is
/// one (`vo` changes then), decoding is MediaCodec straight into it with a copy back as the
/// fallback and software after that, and sound goes to AudioTrack. The scripts mpv carries
/// never load: none is wanted, and each costs a start. Anibeam's owned options and the
/// subtitle table follow at each load.
///
/// mpv reads `mpv.conf` from the config folder, so options can be tried on a debug build
/// without a rebuild: `adb shell run-as <app> sh -c 'cat > files/core/config/mpv/mpv.conf'`.
///
/// `sub-font-size` is the size of a plain subtitle, which libass draws in Liberation Sans
/// (`fonts.rs`); 32 draws it as large as the Slint app did.
fn boot_options(config: &Path, cache: &Path) -> Vec<(&'static str, String)> {
    let hwdec = if emulator() {
        // The emulator's MediaCodec decoder streaks the picture; software is clean there
        "no"
    } else {
        "mediacodec,mediacodec-copy"
    };
    [
        ("config", "yes"),
        ("config-dir", &config.to_string_lossy()),
        ("load-scripts", "no"),
        ("osc", "no"),
        ("ytdl", "no"),
        ("load-stats-overlay", "no"),
        ("load-console", "no"),
        ("load-auto-profiles", "no"),
        ("load-select", "no"),
        ("load-commands", "no"),
        ("load-positioning", "no"),
        ("input-default-bindings", "no"),
        ("input-vo-keyboard", "no"),
        ("vo", "null"),
        ("gpu-context", "android"),
        ("opengl-es", "yes"),
        ("hwdec", hwdec),
        ("hwdec-codecs", "h264,hevc,mpeg4,mpeg2video,vp8,vp9,av1"),
        ("gpu-shader-cache-dir", &cache.to_string_lossy()),
        ("ao", "audiotrack,opensles"),
        ("sub-font-size", "32"),
        ("idle", "yes"),
        ("force-window", "no"),
        ("terminal", "no"),
    ]
    .into_iter()
    .map(|(k, v)| (k, v.to_string()))
    .chain(stream::boot_options(cache))
    .collect()
}

/// Set by a debug build only, before the first episode, so `debug.anibeam.mpv` reaches mpv.
static DEBUG_BUILD: AtomicBool = AtomicBool::new(false);

// The JNI call is Android's own
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn debug_build() {
    DEBUG_BUILD.store(true, Ordering::SeqCst);
}

/// How much of mpv's own log goes to the app's: warnings, or in a debug build what
/// `adb shell setprop debug.anibeam.mpv v` asks for, read when mpv starts.
fn log_level() -> String {
    #[cfg(target_os = "android")]
    if DEBUG_BUILD.load(Ordering::SeqCst)
        && let Some(level) = jni::prop(c"debug.anibeam.mpv").filter(|l| !l.trim().is_empty())
    {
        return level;
    }
    "warn".into()
}

/// Whether this is the Android emulator rather than a phone.
fn emulator() -> bool {
    #[cfg(target_os = "android")]
    {
        jni::emulator()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

fn on_mpv(event: Event) {
    let Some(m) = the_mpv() else { return };
    let out = {
        let mut st = state();
        let mut out = Vec::new();
        if let Some(p) = st.player.as_mut() {
            p.on(&m, event, &mut out);
        }
        out.extend(publish(&mut st));
        out
    };
    send(out);
}

/// The page's Surface, which mpv draws into while there is one.
pub mod surface {
    use super::*;

    struct Held {
        /// A JNI global reference to the Surface, as mpv's `wid` takes it, or 0.
        wid: i64,
        size: Option<(i32, i32)>,
        /// mpv draws into it.
        shown: bool,
    }

    static HELD: Mutex<Held> = Mutex::new(Held {
        wid: 0,
        size: None,
        shown: false,
    });

    /// The page has a Surface: mpv draws into it from now on, and a file waiting for it
    /// loads. This comes on Android's main thread and bringing an output up is slow, so it
    /// happens on a thread of its own; an mpv not up yet shows it as it starts.
    pub fn attach(wid: i64, width: i32, height: i32) {
        {
            let mut held = recover(&HELD);
            held.wid = wid;
            held.size = Some((width, height));
            held.shown = false;
        }
        let _ = std::thread::Builder::new()
            .name("player-surface".into())
            .spawn(move || {
                let Some(m) = the_mpv() else { return };
                {
                    let mut held = recover(&HELD);
                    // Gone again, or another came, before this ran
                    if held.wid != wid {
                        return;
                    }
                    if !held.shown {
                        show(&m, &mut held);
                    }
                }
                act(|p, m| {
                    if !p.requested {
                        p.load(m);
                    }
                });
            });
    }

    pub fn resize(width: i32, height: i32) {
        let mut held = recover(&HELD);
        held.size = Some((width, height));
        if let Some(m) = the_mpv() {
            m.set("android-surface-size", &format!("{width}x{height}"));
        }
    }

    /// The Surface is going. mpv lets go of it before this returns, since Android takes it
    /// away once it does; the sound plays on.
    pub fn detach() {
        let mut held = recover(&HELD);
        if let Some(m) = the_mpv() {
            m.set_now("vo", "null");
            m.set_now("force-window", "no");
            m.set_wid(0);
        }
        held.wid = 0;
        held.size = None;
        held.shown = false;
    }

    /// What there is of a Surface, for an mpv that starts after it came.
    pub(super) fn apply(m: &Mpv) {
        let mut held = recover(&HELD);
        if held.wid != 0 && !held.shown {
            show(m, &mut held);
        }
    }

    /// mpv draws into a Surface, so a file can load.
    pub(super) fn attached() -> bool {
        recover(&HELD).shown
    }

    fn show(m: &Mpv, held: &mut Held) {
        m.set_wid(held.wid);
        if let Some((w, h)) = held.size {
            m.set_now("android-surface-size", &format!("{w}x{h}"));
        }
        m.set_now("force-window", "yes");
        m.set_now("vo", VO);
        held.shown = true;
    }
}

// One episode

/// What a notice's Undo takes back.
#[derive(Clone, Copy, Debug)]
enum Undo {
    StartOver,
    Skip { to: f64, kind: SkipKind },
}

struct Player {
    session: PlaybackSession,
    rules: Rules,
    tracks: Vec<tracks::Track>,
    /// `loadfile` went to mpv.
    requested: bool,
    paused: bool,
    seeking: bool,
    buffering: bool,
    ended: bool,
    /// The session is closed: nothing more goes to the core.
    closed: bool,
    cached: f64,
    chapters: Vec<f64>,
    error: Option<String>,
    notice: Option<(Notice, Option<Undo>)>,
    notice_gen: u64,
    count_gen: u64,
    last_tick: Option<Instant>,
    last_at: Option<Instant>,
    /// When the episode was asked for and when the last seek was, to time what follows.
    asked: Instant,
    seek_asked: Option<Instant>,
    /// Where the last seek is going, until mpv gets there.
    aim: Option<f64>,
    framed: bool,
    speed: f64,
    held: controls::Held,
    /// A computer's stream that broke before the end, being opened again, and where the
    /// last one broke and how often in a row it broke there: a file that keeps running out
    /// at one place has its end there.
    mend: Option<stream::Mend>,
    broke_at: Option<(f64, u32)>,
    /// The episode's number in its series, once the series was read.
    number: Option<f64>,
    /// The rewatch question while it is up.
    rewatch: Option<questions::Rewatch>,
}

impl Player {
    fn new(session: PlaybackSession, auto: AutoSkip, speed: f64, asked: Instant) -> Player {
        let has_next = session.next.is_some() && !session.is_extra;
        let rules = Rules::new(session.skip_windows.clone(), auto, has_next);
        Player {
            session,
            rules,
            tracks: Vec::new(),
            requested: false,
            paused: false,
            seeking: false,
            buffering: false,
            ended: false,
            closed: false,
            cached: 0.0,
            chapters: Vec::new(),
            error: None,
            notice: None,
            notice_gen: 0,
            count_gen: 0,
            last_tick: None,
            last_at: None,
            asked,
            seek_asked: None,
            aim: None,
            framed: false,
            speed,
            held: controls::Held::default(),
            mend: None,
            broke_at: None,
            number: None,
            rewatch: None,
        }
    }

    fn shown(&self) -> Shown {
        let s = &self.session;
        let episode = s
            .episode_title
            .clone()
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| s.code.clone());
        let next_up = self.rules.next_visible.then(|| NextUp {
            label: word(
                if s.next_is_season {
                    "player-next-season"
                } else {
                    "player-next"
                },
                &[],
            ),
            counting: self.rules.next_counting,
        });
        let skip = self.rules.current().map(|w| {
            word(
                match w.kind {
                    SkipKind::Intro => "player-skip-intro",
                    SkipKind::Outro => "player-skip-outro",
                },
                &[],
            )
        });
        Shown {
            file: s.file,
            waiting: !self.rules.loaded && self.error.is_none(),
            title: s.series_title.clone(),
            episode,
            duration: self.rules.duration,
            paused: self.paused,
            buffering: self.buffering,
            replay: self.ended && !self.rules.next_counting,
            error: self.error.clone(),
            prev: s.prev.is_some() && !s.is_extra,
            next: self.rules.has_next,
            next_up,
            skip,
            bands: self
                .rules
                .windows
                .iter()
                .map(|w| [w.start, w.end])
                .collect(),
            chapters: self.chapters.clone(),
            notice: self.notice.as_ref().map(|(n, _)| n.clone()),
            rewatch: questions::rewatch_shown(self),
            rate: None,
            controls: controls::shown(self),
        }
    }

    /// The owned options, the subtitle table, the speed and the resume point, which seeks
    /// before the first frame through `start`. The file follows once there is a Surface.
    fn start(&mut self, m: &Mpv) {
        for (k, v) in options::owned_options() {
            // The output is the Surface's to set
            if k != "vo" {
                m.set(k, &v);
            }
        }
        for (k, v) in options::subtitle_options(&self.session.subtitle_defaults) {
            m.set(k, &v);
        }
        m.set("volume", "100");
        m.set("speed", &self.speed.to_string());
        controls::start(self, m);
        let start = self
            .session
            .resume_from
            .map(|r| r.to_string())
            .unwrap_or_else(|| "none".into());
        m.set("start", &start);
        // The resume point opens on the keyframe at or before it, not the exact frame: an
        // exact one decodes every frame since that keyframe, up to seconds of them, before
        // the first shows. Seeks are exact again from the first frame on.
        m.set("hr-seek", "no");
        if surface::attached() {
            self.load(m);
        }
    }

    fn load(&mut self, m: &Mpv) {
        self.requested = true;
        crate::log(&format!(
            "player: loading after {} ms",
            self.asked.elapsed().as_millis()
        ));
        stream::loading(m);
        m.command(&["loadfile", &self.session.path]);
    }

    fn on(&mut self, m: &Mpv, event: Event, out: &mut Vec<Out>) {
        if !self.requested {
            return;
        }
        match event {
            Event::FileLoaded => self.loaded(m),
            // A computer's stream that broke tries again for a while before the page says so
            Event::EndFile { error: Some(e) } if self.mend.is_some() || self.broke() => {
                self.mend(m, Some(e));
            }
            // A file that would not open, or a stream that broke mid-episode: the page says
            // why and offers it again, and the session keeps the place it got to
            Event::EndFile { error: Some(e) } => {
                self.error = Some(word("player-file-failed", &[("why", e)]));
                self.close(CloseReason::Stopped);
            }
            Event::EndFile { .. } => {}
            Event::Restarted => {
                self.aim = None;
                if let Some(at) = self.seek_asked.take() {
                    crate::log(&format!(
                        "player: seek to picture in {} ms",
                        at.elapsed().as_millis()
                    ));
                }
                if !self.framed && self.rules.loaded {
                    self.framed = true;
                    m.set("hr-seek", "default");
                    crate::log(&format!(
                        "player: first frame after {} ms",
                        self.asked.elapsed().as_millis()
                    ));
                }
            }
            Event::Property(name, value) => self.observed(m, name, value, out),
        }
    }

    fn loaded(&mut self, m: &Mpv) {
        // A file of an episode before, loaded late, is not this one
        if m.get("path").is_some_and(|p| p != self.session.path) {
            return;
        }
        self.rules.loaded = true;
        questions::arm(self);
        let mended = self.mend.take();
        if let Some(mend) = &mended {
            self.buffering = false;
            crate::log(&format!(
                "player: stream back after {} ms, try {}",
                mend.since().elapsed().as_millis(),
                mend.tries()
            ));
        } else {
            crate::log(&format!(
                "player: file open after {} ms",
                self.asked.elapsed().as_millis()
            ));
        }
        m.set("start", "none");
        stream::opened(m, &self.session.path);
        self.rules.duration = m
            .get("duration")
            .and_then(|d| d.parse().ok())
            .unwrap_or(0.0);
        let chapters = m
            .get("chapter-list")
            .map(|j| chapters(&j))
            .unwrap_or_default();
        self.chapters = chapters.iter().map(|c| c.start).collect();
        self.held.chaptered(&chapters);
        if mended.is_none() && self.rules.duration > 0.0 {
            call(Call::ReportChapters {
                session: self.session.session,
                chapters,
                duration: self.rules.duration,
            });
        }
        // The pick is made before the first frame, from what the file holds. A stream that
        // opened again keeps what the viewer had instead.
        let keep = mended.map(|b| b.keep);
        match &keep {
            Some(keep) => keep.iter().for_each(|(k, v)| m.set(k, v)),
            None => self.pick(m),
        }
        // Every sidecar the core found beside the file; mpv adds none of its own. For a
        // computer's episode each is a fetch, so they are added off the lock, and the pick
        // is made again once they are in.
        if !self.session.sidecars.is_empty()
            && let Some(mpv) = the_mpv()
        {
            let (sidecars, session) = (self.session.sidecars.clone(), self.session.session);
            let keep = keep.clone();
            let _ = std::thread::Builder::new()
                .name("player-sidecars".into())
                .spawn(move || {
                    for s in &sidecars {
                        // Moved on meanwhile: the next episode's file is not this one's
                        let here = state()
                            .player
                            .as_ref()
                            .is_some_and(|p| p.session.session == session);
                        if !here {
                            return;
                        }
                        let title = s.title.clone().unwrap_or_default();
                        let lang = s.language.clone().unwrap_or_default();
                        mpv.command_now(&["sub-add", &s.path, "auto", &title, &lang]);
                    }
                    act(|p, m| {
                        if p.session.session == session {
                            match &keep {
                                Some(keep) => keep.iter().for_each(|(k, v)| m.set(k, v)),
                                None => p.pick(m),
                            }
                        }
                    });
                });
        }
        if let Some(at) = self
            .session
            .resume_from
            .filter(|r| keep.is_none() && *r > 5.0)
        {
            self.flash(
                word("phone-player-resumed-at", &[("time", clock(at))]),
                Some(Undo::StartOver),
                RESUMED_FOR,
            );
        }
    }

    /// The core's track pick over the tracks there are now.
    fn pick(&mut self, m: &Mpv) {
        self.tracks = m
            .get("track-list")
            .map(|j| parse_tracks(&j))
            .unwrap_or_default();
        let pick = tracks::pick(
            &self.tracks,
            &self.session.track_choice,
            &self.session.subtitle_defaults,
        );
        let id = |t: Option<i64>| t.map(|t| t.to_string()).unwrap_or_else(|| "no".into());
        m.set("aid", &id(pick.aid));
        m.set("sid", &id(pick.sid));
        self.held.picked(&pick);
        self.even_subtitle_size(m);
    }

    /// A styled file brings its own text size, and no two releases agree on one; its
    /// header says which, and the scale evens it out (#1857).
    fn even_subtitle_size(&self, m: &Mpv) {
        let header = m.get("sub-ass-extradata").unwrap_or_default();
        let scale = options::subtitle_scale(&self.session.subtitle_defaults, &header);
        m.set("sub-scale", &scale.to_string());
    }

    fn observed(&mut self, m: &Mpv, name: &str, value: Value, out: &mut Vec<Out>) {
        match (name, value) {
            ("time-pos", Value::Double(t)) => {
                if !self.rules.loaded {
                    return;
                }
                let jumped = (t - self.rules.position).abs() > 1.0;
                for step in self.rules.moved(t) {
                    self.apply(m, step);
                }
                let now = Instant::now();
                if jumped || self.last_at.is_none_or(|l| now - l >= AT_EVERY) {
                    self.last_at = Some(now);
                    out.push(Out::At(t, self.cached));
                }
                if !self.paused
                    && self
                        .last_tick
                        .is_none_or(|l| now - l >= Duration::from_secs(1))
                {
                    self.tick();
                }
            }
            ("duration", Value::Double(t)) if t > 0.0 => self.rules.duration = t,
            // The pause mpv makes at a broken stream's end, and any change while it waits, is
            // not the viewer's
            ("pause", Value::Flag(_))
                if self.mend.is_some()
                    || (m.get("eof-reached").as_deref() == Some("yes") && self.broke()) => {}
            ("pause", Value::Flag(paused)) => {
                let was = self.paused;
                self.paused = paused;
                if was != paused {
                    self.tick();
                }
                // A pause stops the countdown, playing back into the zone starts it again. The
                // pause mpv makes at the end of the file is not one.
                let at_end =
                    self.rules.duration > 0.0 && self.rules.position >= self.rules.duration - 1.0;
                if paused
                    && !at_end
                    && let Some(step) = self.rules.stop_count()
                {
                    self.apply(m, step);
                }
            }
            ("seeking", Value::Flag(seeking)) => {
                let was = self.seeking;
                self.seeking = seeking;
                if was && !seeking {
                    self.tick();
                }
            }
            ("paused-for-cache", Value::Flag(b)) => self.buffering = b,
            ("demuxer-cache-time", Value::Double(t)) => {
                self.cached = t;
                if self.paused {
                    out.push(Out::At(self.rules.position, t));
                }
            }
            // A seek back from the end leaves the last frame: Replay goes, Play works again
            ("eof-reached", Value::Flag(false)) if self.ended => self.ended = false,
            // A computer's file that ran out early broke: it opens again where it stopped
            ("eof-reached", Value::Flag(true)) if !self.ended && self.broke() => {
                self.mend(m, None);
            }
            // The session stays open at the end, so a seek back plays on with its history; it
            // closes as ended when the page leaves or moves on. A count the file ran out
            // before goes on to the next episode now.
            ("eof-reached", Value::Flag(true)) if !self.ended && self.rules.loaded => {
                self.ended = true;
                self.tick();
                if self.rules.next_counting {
                    self.count_gen += 1;
                    let session = self.session.session;
                    after(Duration::ZERO, move || go_next(session, |_| true));
                }
            }
            ("track-list", Value::Text(j)) => self.tracks = parse_tracks(&j),
            ("sid", _) if self.rules.loaded => self.even_subtitle_size(m),
            _ => {}
        }
    }

    /// A computer's file stopped before its end because its stream broke. One that broke
    /// three times in a row at the same place ends there, as a file shorter than it says.
    fn broke(&self) -> bool {
        let at = self.rules.position;
        self.rules.loaded
            && stream::cut_short(&self.session.path, at, self.rules.duration)
            && self
                .broke_at
                .is_none_or(|(there, times)| (there - at).abs() > 1.0 || times < 3)
    }

    /// The next try at a broken stream, at once or after a wait, or once the tries are up
    /// the page says why, as for a file that would not open: `why` is mpv's word for the try
    /// that failed.
    fn mend(&mut self, m: &Mpv, why: Option<String>) {
        let at = self.rules.position;
        if let Some(mend) = self.mend.as_mut() {
            mend.opening = false;
        } else {
            self.broke_at = match self.broke_at {
                Some((there, times)) if (there - at).abs() <= 1.0 => Some((there, times + 1)),
                _ => Some((at, 1)),
            };
            crate::log(&format!("player: stream broke at {at:.1} s"));
            // mpv paused itself at the end it ran into; a file that failed was not paused
            let pause = why.is_some() && self.paused;
            let keep = stream::KEPT
                .into_iter()
                .filter_map(|k| m.get(k).map(|v| (k, v)))
                .collect();
            self.mend = Some(stream::Mend::new(at, pause, keep));
            self.paused = pause;
        }
        let Some(mend) = self.mend.as_mut() else {
            return;
        };
        let Some(wait) = mend.next() else {
            self.mend = None;
            self.buffering = false;
            let why = why.unwrap_or_else(|| "loading failed".into());
            self.error = Some(word("player-file-failed", &[("why", why)]));
            self.close(CloseReason::Stopped);
            return;
        };
        self.buffering = true;
        if wait.is_zero() {
            self.reload(m);
            return;
        }
        let (session, generation) = (self.session.session, mend.generation);
        after(wait, move || {
            act(|p, m| {
                let due = p.mend.as_ref().is_some_and(|b| b.generation == generation);
                if due && !p.closed && p.session.session == session {
                    p.reload(m);
                }
            })
        });
    }

    /// A network came: a broken stream waiting for its next try goes now.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn mend_now(&mut self, m: &Mpv) {
        if self.closed {
            return;
        }
        match self.mend.as_mut() {
            // One that is opening already gets its answer first
            Some(mend) if !mend.opening => {
                // The try that waits is dropped
                mend.generation += 1;
                self.reload(m);
            }
            _ => {}
        }
    }

    /// The same file again from where the stream broke, paused only if the viewer wants it.
    fn reload(&mut self, m: &Mpv) {
        let Some(mend) = self.mend.as_mut() else {
            return;
        };
        mend.opening = true;
        m.set("start", &mend.at.to_string());
        m.set("pause", if mend.pause { "yes" } else { "no" });
        m.command(&["loadfile", &self.session.path]);
    }

    fn apply(&mut self, m: &Mpv, step: Step) {
        match step {
            Step::Skip { to, undo, kind } => {
                self.seek(m, to);
                let line = match kind {
                    SkipKind::Intro => "phone-player-skipped-intro",
                    SkipKind::Outro => "phone-player-skipped-outro",
                };
                self.flash(
                    word(line, &[]),
                    Some(Undo::Skip { to: undo, kind }),
                    NOTICE_FOR,
                );
            }
            Step::StartCount => {
                self.count_gen += 1;
                let (count, session) = (self.count_gen, self.session.session);
                after(COUNT, move || {
                    go_next(session, move |p| {
                        p.count_gen == count && p.rules.next_counting
                    })
                });
            }
            Step::StopCount => self.count_gen += 1,
        }
    }

    fn seek(&mut self, m: &Mpv, to: f64) {
        // A seek while a broken stream waits goes where the viewer chose instead: within what
        // was read ahead it plays, past it mpv opens the stream there itself
        if let Some(mend) = self.mend.take() {
            self.buffering = false;
            m.set("pause", if mend.pause { "yes" } else { "no" });
        }
        let to = if self.rules.duration > 0.0 {
            to.min(self.rules.duration - 0.5)
        } else {
            to
        }
        .max(0.0);
        self.seek_asked = Some(Instant::now());
        self.aim = Some(to);
        m.command(&["seek", &to.to_string(), "absolute"]);
    }

    fn undo(&mut self, m: &Mpv) {
        let Some((_, Some(undo))) = self.notice.take() else {
            return;
        };
        match undo {
            Undo::StartOver => self.seek(m, 0.0),
            Undo::Skip { to, kind } => {
                self.rules.disarm(&kind);
                self.seek(m, to);
            }
        }
    }

    /// A notice for `secs`, with what its Undo takes back.
    fn flash(&mut self, line: String, undo: Option<Undo>, secs: Duration) {
        let label = undo.map(|u| {
            word(
                match u {
                    Undo::StartOver => "phone-player-start-over",
                    Undo::Skip { .. } => "phone-player-undo",
                },
                &[],
            )
        });
        self.notice = Some((Notice { line, undo: label }, undo));
        self.notice_gen += 1;
        let (gen_, session) = (self.notice_gen, self.session.session);
        after(secs, move || {
            act(|p, _| {
                if p.session.session == session && p.notice_gen == gen_ {
                    p.notice = None;
                }
            })
        });
    }

    fn tick(&mut self) {
        if self.closed || !self.rules.loaded {
            return;
        }
        self.last_tick = Some(Instant::now());
        call(Call::Tick {
            session: self.session.session,
            position: self.rules.position,
            paused: self.paused,
        });
    }

    fn close(&mut self, reason: CloseReason) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.count_gen += 1;
        call(closing(&self.session, self.rules.position, reason));
    }
}

/// The chapters as the core wants them, from mpv's `chapter-list` JSON.
pub fn chapters(json: &str) -> Vec<Chapter> {
    let list: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    list.as_array()
        .map(|a| {
            a.iter()
                .map(|c| Chapter {
                    title: c
                        .get("title")
                        .and_then(|t| t.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    start: c.get("time").and_then(|t| t.as_f64()).unwrap_or(0.0),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_tracks(json: &str) -> Vec<tracks::Track> {
    serde_json::from_str(json)
        .map(|v| tracks::parse(&v))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The broken stream's flow, over the mpv that is no mpv (a host build links none)
    #[cfg(not(libmpv))]
    mod mending {
        use super::*;

        /// An episode a computer streams, open and playing at 1:28 of 6:00.
        fn streaming(path: &str) -> Player {
            let session = PlaybackSession {
                session: 4,
                file: 3,
                path: path.into(),
                series: 1,
                series_title: "Signal Orchard".into(),
                episode_title: None,
                code: "3".into(),
                is_extra: false,
                is_film: false,
                is_last_episode: false,
                resume_from: Some(40.0),
                prev: None,
                next: None,
                next_is_season: false,
                sidecars: Vec::new(),
                skip_windows: Vec::new(),
                artwork: None,
                subtitle_defaults: Default::default(),
                track_choice: Default::default(),
                crop: None,
            };
            let mut p = Player::new(session, AutoSkip::default(), 1.0, Instant::now());
            p.requested = true;
            p.rules.loaded = true;
            p.rules.duration = 360.0;
            p.rules.position = 88.5;
            p
        }

        const STREAM: &str = "http://203.0.113.7:8790/api/v1/files/3";

        fn run_out(p: &mut Player) {
            p.on(
                &Mpv,
                Event::Property("eof-reached", Value::Flag(true)),
                &mut Vec::new(),
            );
        }

        #[test]
        fn a_stream_that_runs_out_early_opens_again_and_goes_on_as_it_was() {
            let mut p = streaming(STREAM);
            run_out(&mut p);
            assert!(p.mend.is_some() && p.buffering && !p.ended && !p.paused);
            assert!(!p.shown().replay, "no Replay partway through");
            // mpv pauses at the end it ran into
            p.on(
                &Mpv,
                Event::Property("pause", Value::Flag(true)),
                &mut Vec::new(),
            );
            assert!(!p.paused, "mpv's own pause is not the viewer's");
            p.on(&Mpv, Event::FileLoaded, &mut Vec::new());
            assert!(p.mend.is_none() && !p.buffering);
            assert!(p.notice.is_none(), "no second Resumed at");
        }

        #[test]
        fn a_seek_while_it_waits_goes_where_the_viewer_chose() {
            let mut p = streaming(STREAM);
            run_out(&mut p);
            p.seek(&Mpv, 60.0);
            assert!(p.mend.is_none() && !p.buffering);
            assert_eq!(p.aim, Some(60.0));
        }

        #[test]
        fn a_file_that_keeps_running_out_at_one_place_ends_there() {
            let mut p = streaming(STREAM);
            for _ in 0..3 {
                run_out(&mut p);
                assert!(p.mend.is_some());
                p.on(&Mpv, Event::FileLoaded, &mut Vec::new());
                // The mpv that is no mpv knows no duration; a real one reads it again
                p.rules.duration = 360.0;
            }
            run_out(&mut p);
            assert!(p.mend.is_none() && p.ended);
        }

        #[test]
        fn the_phones_own_file_and_a_streams_last_seconds_end_as_before() {
            let mut p = streaming("/storage/emulated/0/Anime/ep.mkv");
            run_out(&mut p);
            assert!(p.mend.is_none() && p.ended);
            let mut p = streaming(STREAM);
            p.rules.position = 358.0;
            run_out(&mut p);
            assert!(p.mend.is_none() && p.ended);
        }

        #[test]
        fn a_stream_that_never_opened_says_why_at_once() {
            let mut p = streaming(STREAM);
            p.rules.loaded = false;
            let failed = Event::EndFile {
                error: Some("loading failed".into()),
            };
            p.on(&Mpv, failed, &mut Vec::new());
            assert!(p.mend.is_none() && p.error.is_some());
        }
    }

    #[test]
    fn asks_read_as_the_page_writes_them() {
        let open: Ask = serde_json::from_str(r#"{"open":{"file":7}}"#).unwrap();
        assert!(matches!(open, Ask::Open { file: 7, page: 0 }));
        let close: Ask = serde_json::from_str(r#"{"close":{"page":3}}"#).unwrap();
        assert!(matches!(close, Ask::Close { page: 3 }));
        let seek: Ask = serde_json::from_str(r#"{"seek":{"to":12.5}}"#).unwrap();
        assert!(matches!(seek, Ask::Seek { to } if to == 12.5));
        assert!(matches!(
            serde_json::from_str(r#""toggle""#).unwrap(),
            Ask::Toggle
        ));
        assert!(serde_json::from_str::<Ask>(r#""dance""#).is_err());
    }

    #[test]
    fn chapters_come_from_mpvs_list() {
        let c = chapters(
            r#"[{"title":"Opening","time":0.0},{"title":"Part A","time":90.5},{"time":1300}]"#,
        );
        assert_eq!(c.len(), 3);
        assert_eq!(
            c[1],
            Chapter {
                title: "Part A".into(),
                start: 90.5
            }
        );
        assert_eq!(c[2].title, "");
        assert!(chapters("not json").is_empty());
    }

    struct Heard(Mutex<Vec<String>>);

    impl Sink for Heard {
        fn shown(&self, json: &[u8]) {
            recover(&self.0).push(String::from_utf8_lossy(json).into_owned());
        }
        fn at(&self, _: f64, _: f64) {}
    }

    #[test]
    fn a_file_the_core_does_not_have_says_why_and_nothing_plays() {
        let dir = std::env::temp_dir().join(format!("anibeam-player-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let core = crate::open::core(&dir).unwrap();
        let heard = Arc::new(Heard(Mutex::new(Vec::new())));
        listen(heard.clone());
        ask(&core, Ask::Open { file: 99, page: 1 }).unwrap();
        let said = recover(&heard.0).clone();
        assert!(
            said.iter().any(|s| s.contains(r#""waiting":true"#)),
            "{said:?}"
        );
        let last: serde_json::Value = serde_json::from_str(said.last().unwrap()).unwrap();
        assert_eq!(last["file"], 99);
        assert!(!last["error"].as_str().unwrap().is_empty());
        // A page that went before this one closes nothing of it; Back from it leaves
        // nothing to show
        ask(&core, Ask::Close { page: 0 }).unwrap();
        assert!(recover(&heard.0).last().unwrap().contains("error"));
        ask(&core, Ask::Close { page: 1 }).unwrap();
        assert_eq!(recover(&heard.0).last().unwrap(), r#"{"file":0}"#);
        ask(&core, Ask::Toggle).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_boot_options_keep_scripts_and_outputs_off_until_a_surface() {
        let o = boot_options(Path::new("/c/mpv"), Path::new("/k/mpv"));
        let get = |k: &str| o.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("vo"), Some("null"));
        assert_eq!(get("config-dir"), Some("/c/mpv"));
        assert_eq!(get("load-scripts"), Some("no"));
        assert_eq!(get("hwdec"), Some("mediacodec,mediacodec-copy"));
    }
}
