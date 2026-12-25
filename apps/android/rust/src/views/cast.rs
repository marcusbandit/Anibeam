//! The phone as a linked TV's remote (#1991). The core keeps the link and plays the episode
//! on it: the session, the place, the skips and the next episode are its own. Here is what
//! the control panel, the strip over the tabs, the sheet of TVs and the notification draw of
//! it, and the orders their buttons give.
//!
//! Orders come one at a time: the app sends them in turn from one worker, so a pause after a
//! seek reaches the TV after it.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use anibeam_core::i18n::{Arg, tr};
use anibeam_core::{
    Call, CastDevice, CastItem, CastKind, CastLink, CastPlayState, Core, CoreError, EventBody,
    Reply, SkipKind, TrackerOutcome,
};
use serde::{Deserialize, Serialize};

/// The TVs the last look found, kept from `CastDevicesChanged` as the event goes by.
static DEVICES: Mutex<Vec<CastDevice>> = Mutex::new(Vec::new());
/// Where the last seek from here aimed, in which file, and when: the TV's own word on it
/// trails, and quick taps on ten seconds add up from the aim.
static AIM: Mutex<Option<(u64, f64, Instant)>> = Mutex::new(None);
/// How long a seek's aim counts over what the TV says.
const AIM_FOR: Duration = Duration::from_millis(1500);
/// A window ends this close to the position is not worth a Skip.
const SKIP_MARGIN: f64 = 2.0;

fn recover<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the core says about the TVs and the marks and scores of the show on one, before the
/// app hears it, so the read that follows the event has them.
pub fn heard(body: &EventBody) {
    match body {
        EventBody::CastDevicesChanged { devices } => *recover(&DEVICES) = devices.clone(),
        EventBody::Marked {
            series,
            episode,
            outcomes,
        } => marked(*series, *episode, outcomes),
        EventBody::Scored {
            series,
            score,
            outcomes,
        } => scored(*series, *score, outcomes),
        _ => {}
    }
}

// The two questions about the show on the TV (#1997), as the desktop's cast page asks them:
// whether an episode of a show already finished is a rewatch (#1915), and a score once the
// last episode is marked.

/// A pressed rewatch shows its check this long.
const CHECK_FOR: Duration = Duration::from_millis(900);

struct Asks {
    /// The file whose series was read last, and its number there.
    read: u64,
    number: Option<f64>,
    rewatch: Option<Rewatch>,
    /// The series the rewatch question was asked for, while its episodes follow on.
    run: Option<u64>,
    /// The last episode of a show that counted as watched on the TV, until its mark lands,
    /// which can be once the next season is on: its series, title and number.
    last: Option<(u64, String, u32)>,
    /// A show whose last episode was marked, until it is rated or put off.
    rate: Option<(u64, String)>,
    /// The series a score went out for from here, until its trackers answer.
    scoring: Option<u64>,
    /// How that score went, for the app to say once.
    said: Option<String>,
}

/// What the rewatch question would start, and when it was pressed.
struct Rewatch {
    series: u64,
    number: f64,
    season: Option<u32>,
    pressed: Option<Instant>,
}

static ASKS: Mutex<Asks> = Mutex::new(Asks {
    read: 0,
    number: None,
    rewatch: None,
    run: None,
    last: None,
    rate: None,
    scoring: None,
    said: None,
});

fn asks() -> std::sync::MutexGuard<'static, Asks> {
    recover(&ASKS)
}

/// The episode counts as watched from its ending or 85 percent on: a rewatch started after
/// that would be one behind.
fn counts(item: &CastItem, position: f64, duration: f64) -> bool {
    if duration <= 0.0 {
        return false;
    }
    let from = item
        .skip_windows
        .iter()
        .filter(|w| w.kind == SkipKind::Outro)
        .fold(duration * 0.85, |from, w| from.min(w.start));
    position >= from
}

/// Brings the questions up to what the TV shows, reading the series of a new episode, and
/// puts them on `panel`.
fn ask(core: &Core, link: Option<&CastLink>, panel: &mut Panel) {
    let item = link.and_then(|l| l.item.as_ref());
    if link.is_none() {
        // A link that ended takes its questions along: the next one starts clean
        let mut a = asks();
        a.read = 0;
        a.rewatch = None;
        a.run = None;
        a.last = None;
        a.rate = None;
    }
    if let Some(item) = item {
        let new = {
            let mut a = asks();
            let new = a.read != item.file;
            if new {
                a.read = item.file;
                a.number = None;
                a.rewatch = a.rewatch.take().filter(|r| r.pressed.is_some());
            }
            new
        };
        if new {
            read_series(core, item);
        }
        let mut a = asks();
        let counted = counts(item, panel.position, panel.duration);
        let pressed = a.rewatch.as_ref().and_then(|r| r.pressed);
        if pressed.map_or(counted, |at| at.elapsed() >= CHECK_FOR) {
            a.rewatch = None;
        }
        // Watched to its ending, the last episode waits for its mark to ask for a score
        if let (true, true, Some(n)) = (counted, item.is_last_episode, a.number) {
            a.last = Some((item.series, item.series_title.clone(), n.floor() as u32));
        }
    }
    ask_shown(panel, item.map(|i| i.series));
}

/// The questions as the panel shows them, with `on` the series on the TV.
fn ask_shown(panel: &mut Panel, on: Option<u64>) {
    let mut a = asks();
    panel.rewatch = a.rewatch.as_ref().map(|r| r.pressed.is_some());
    panel.rate = a.rate.as_ref().map(|(series, title)| Rate {
        series: *series,
        title: if on == Some(*series) {
            String::new()
        } else {
            title.clone()
        },
    });
    if panel.rate.is_some() {
        panel.rewatch = None;
    }
    panel.said = a.said.take();
}

/// The episode's number in its series, whether it is the last one, and whether it asks about
/// a rewatch, which comes once for a run of episodes.
fn read_series(core: &Core, item: &CastItem) {
    let Ok(Reply::SeriesDetail { detail }) = core.call(Call::GetSeries {
        series: item.series,
    }) else {
        return;
    };
    let ep = detail.episodes.iter().find(|e| e.file == item.file);
    let mut a = asks();
    if a.read != item.file {
        return;
    }
    a.number = ep.map(|e| e.number);
    let Some(ep) = ep.filter(|_| detail.asks_rewatch.contains(&item.file)) else {
        a.run = None;
        return;
    };
    if a.run != Some(item.series) {
        a.rewatch = Some(Rewatch {
            series: item.series,
            number: ep.number,
            season: ep.season,
            pressed: None,
        });
    }
    a.run = Some(item.series);
}

fn marked(series: u64, episode: u32, outcomes: &[TrackerOutcome]) {
    if !outcomes.iter().any(|o| o.ok) {
        return;
    }
    let mut a = asks();
    if !a
        .last
        .as_ref()
        .is_some_and(|(s, _, n)| *s == series && *n == episode)
    {
        return;
    }
    if let Some((series, title, _)) = a.last.take() {
        a.rewatch = None;
        a.rate = Some((series, title));
    }
}

fn scored(series: u64, score: Option<f64>, outcomes: &[TrackerOutcome]) {
    let ok = outcomes.iter().all(|o| o.ok);
    let mut a = asks();
    if a.scoring == Some(series) {
        a.scoring = None;
        a.said = Some(if ok {
            rated(score)
        } else {
            tr("player-score-failed", &[])
        });
    }
    // Rated from anywhere
    if ok && a.rate.as_ref().is_some_and(|(s, _)| *s == series) {
        a.rate = None;
    }
}

fn rated(score: Option<f64>) -> String {
    match score {
        Some(s) => tr(
            "player-rated",
            &[("score", Arg::from(super::show::score(s).as_str()))],
        ),
        None => tr("show-score-cleared", &[]),
    }
}

/// The rewatch question pressed: the rewatch starts from the episode on the TV.
fn start_rewatch(core: &Core) -> Result<Done, CoreError> {
    let asked = {
        let mut a = asks();
        a.rewatch.as_mut().filter(|r| r.pressed.is_none()).map(|r| {
            r.pressed = Some(Instant::now());
            (r.series, r.number, r.season)
        })
    };
    let Some((series, episode, season)) = asked else {
        return Ok(Done::default());
    };
    core.call(Call::StartRewatch {
        series,
        episode,
        season,
    })
    .inspect_err(|_| asks().rewatch = None)?;
    Ok(Done::default())
}

/// A score for `series` from the sheet the rating prompt opened, or none to take one away.
/// The prompt may have gone while the sheet was open; the score goes all the same.
fn rate(core: &Core, series: u64, score: Option<f64>) -> Result<Done, CoreError> {
    {
        let mut a = asks();
        if a.rate.as_ref().is_some_and(|(s, _)| *s == series) {
            a.rate = None;
        }
        a.scoring = Some(series);
    }
    match core.call(Call::SetScore { series, score }) {
        // A tracker answers later, in `Scored`
        Ok(Reply::Started { .. }) => Ok(Done::default()),
        // Kept on this phone, with nothing to report back (#213)
        Ok(_) => {
            asks().scoring = None;
            Ok(Done {
                said: Some(rated(score)),
                ..Done::default()
            })
        }
        Err(e) => {
            asks().scoring = None;
            Err(e)
        }
    }
}

/// Everything the cast pages draw. Nothing linked is `linked: false` and the TVs found.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Panel {
    #[serde(skip_serializing_if = "no")]
    linked: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    device: String,
    /// "Playing on ...", "Connected to ...", or the TV's name once the episode is over.
    #[serde(skip_serializing_if = "String::is_empty")]
    place: String,
    /// What the TV is doing where the buttons do not show it, or why it fails.
    #[serde(skip_serializing_if = "String::is_empty")]
    line: String,
    #[serde(skip_serializing_if = "no")]
    failed: bool,
    #[serde(skip_serializing_if = "no")]
    busy: bool,
    #[serde(skip_serializing_if = "no")]
    playing: bool,
    /// The episode on the TV, or the one asked for while it opens or after it failed.
    #[serde(skip_serializing_if = "is_zero")]
    file: u64,
    #[serde(skip_serializing_if = "is_zero")]
    series: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    episode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    poster: Option<String>,
    #[serde(skip_serializing_if = "zero")]
    position: f64,
    #[serde(skip_serializing_if = "zero")]
    duration: f64,
    /// The skip windows on the bar, in seconds; the opening first where there is one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bands: Vec<[f64; 2]>,
    /// Skip's words while the TV is in a window.
    #[serde(skip_serializing_if = "Option::is_none")]
    skip: Option<String>,
    #[serde(skip_serializing_if = "no")]
    prev: bool,
    #[serde(skip_serializing_if = "no")]
    next: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    audio: Vec<Row>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    subtitles: Vec<Row>,
    #[serde(skip_serializing_if = "no")]
    subtitles_off: bool,
    /// 0 to 1; absent on a TV whose volume is its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    volume: Option<f64>,
    #[serde(skip_serializing_if = "no")]
    muted: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    devices: Vec<Device>,
    /// The rewatch question while it is up: `true` once pressed.
    #[serde(skip_serializing_if = "Option::is_none")]
    rewatch: Option<bool>,
    /// The rating prompt.
    #[serde(skip_serializing_if = "Option::is_none")]
    rate: Option<Rate>,
    /// How a score went, said once.
    #[serde(skip_serializing_if = "Option::is_none")]
    said: Option<String>,
}

/// The show the rating prompt asks about: its title only when another show is on by now.
#[derive(Debug, PartialEq, Serialize)]
pub struct Rate {
    series: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    title: String,
}

/// A track the TV can be switched to.
#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    id: u64,
    label: String,
    #[serde(skip_serializing_if = "no")]
    on: bool,
}

/// A TV in the sheet: its name, what it is, and whether it is the linked one.
#[derive(Debug, PartialEq, Serialize)]
pub struct Device {
    id: String,
    name: String,
    kind: String,
    #[serde(skip_serializing_if = "no")]
    on: bool,
}

fn no(b: &bool) -> bool {
    !*b
}

fn zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

fn link(core: &Core) -> Result<Option<CastLink>, CoreError> {
    match core.call(Call::GetCastLink)? {
        Reply::CastLink { link } => Ok(link),
        _ => Err(CoreError::internal("not a cast link")),
    }
}

/// The panel as it is now.
pub fn read(core: &Core) -> Result<Panel, CoreError> {
    let link = link(core)?;
    let devices = recover(&DEVICES).clone();
    let mut panel = panel(link.as_ref(), &devices, aim(link.as_ref()));
    ask(core, link.as_ref(), &mut panel);
    Ok(panel)
}

/// Looks around the network for TVs; what turns up comes as `CastDevicesChanged`.
pub fn look(core: &Core) -> Result<Panel, CoreError> {
    if let Reply::CastDevices { devices } = core.call(Call::CastDevices)? {
        *recover(&DEVICES) = devices;
    }
    read(core)
}

/// The seek aim while it still counts, and only in the file it was aimed in.
fn aim(link: Option<&CastLink>) -> Option<f64> {
    let file = link?.item.as_ref()?.file;
    recover(&AIM)
        .filter(|(f, _, at)| *f == file && at.elapsed() < AIM_FOR)
        .map(|(_, to, _)| to)
}

fn panel(link: Option<&CastLink>, devices: &[CastDevice], aim: Option<f64>) -> Panel {
    let on = link.map(|l| l.device.id.as_str());
    let devices = devices
        .iter()
        .map(|d| Device {
            id: d.id.clone(),
            name: d.name.clone(),
            kind: kind(d),
            on: on == Some(d.id.as_str()),
        })
        .collect();
    let Some(link) = link else {
        return Panel {
            devices,
            ..Panel::default()
        };
    };
    let item = link.item.as_ref();
    let busy = matches!(
        link.state,
        CastPlayState::Connecting | CastPlayState::Buffering
    );
    let position = aim.unwrap_or(link.position);
    let duration = link.duration;
    Panel {
        linked: true,
        device: link.device.name.clone(),
        place: place(link),
        line: line(link),
        failed: link.state == CastPlayState::Failed,
        busy,
        playing: link.state == CastPlayState::Playing,
        file: link.asked.or(item.map(|i| i.file)).unwrap_or(0),
        series: item.map_or(0, |i| i.series),
        title: item.map(|i| i.series_title.clone()).unwrap_or_default(),
        episode: item.map(episode).unwrap_or_default(),
        poster: item.and_then(|i| i.artwork.clone()),
        position,
        duration,
        bands: item.map(bands).unwrap_or_default(),
        skip: item
            .and_then(|i| skip_window(i, position))
            .map(|(kind, _)| match kind {
                SkipKind::Intro => tr("player-skip-intro", &[]),
                SkipKind::Outro => tr("player-skip-outro", &[]),
            }),
        prev: item.is_some_and(|i| i.prev.is_some()),
        next: item.is_some_and(|i| i.next.is_some()),
        audio: item.map(|i| rows(&i.audio, i.audio_on)).unwrap_or_default(),
        subtitles: item
            .map(|i| rows(&i.subtitles, i.subtitle_on))
            .unwrap_or_default(),
        subtitles_off: item.is_some_and(|i| i.subtitle_on.is_none()),
        volume: link.volume,
        muted: link.muted,
        devices,
        ..Panel::default()
    }
}

fn rows(tracks: &[anibeam_core::CastTrack], on: Option<u64>) -> Vec<Row> {
    tracks
        .iter()
        .map(|t| Row {
            id: t.id,
            label: t.label.clone(),
            on: on == Some(t.id),
        })
        .collect()
}

fn kind(d: &CastDevice) -> String {
    match d.kind {
        CastKind::Chromecast => d.model.clone().unwrap_or_else(|| "Chromecast".into()), // i18n: none
        CastKind::Dlna => tr("phone-player-cast-tv", &[]),
    }
}

/// The line that names the TV.
fn place(link: &CastLink) -> String {
    let device = Arg::from(link.device.name.as_str());
    let over = matches!(link.state, CastPlayState::Ended | CastPlayState::Stopped);
    match link.item {
        Some(_) if link.error.is_some() || over => link.device.name.clone(),
        Some(_) => tr("player-cast-playing-on", &[("device", device)]),
        None => tr("phone-cast-linked", &[("device", device)]),
    }
}

/// What the TV is doing where the buttons and the bar do not show it.
fn line(link: &CastLink) -> String {
    if let Some(e) = &link.error {
        return e.clone();
    }
    match link.state {
        CastPlayState::Connecting if link.asked.is_some() => tr("phone-player-cast-loading", &[]),
        CastPlayState::Connecting => tr("player-connecting", &[]),
        CastPlayState::Buffering => tr("phone-player-cast-loading", &[]),
        CastPlayState::Playing | CastPlayState::Paused => String::new(),
        CastPlayState::Ended => tr("phone-player-cast-finished", &[]),
        CastPlayState::Failed | CastPlayState::Stopped if link.item.is_some() => {
            tr("phone-player-cast-stopped", &[])
        }
        CastPlayState::Failed | CastPlayState::Stopped => String::new(),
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

fn bands(item: &CastItem) -> Vec<[f64; 2]> {
    let mut windows: Vec<_> = item.skip_windows.iter().collect();
    windows.sort_by_key(|w| w.kind != SkipKind::Intro);
    windows.iter().map(|w| [w.start, w.end]).collect()
}

/// The window the TV is in, with its end, while a Skip still has somewhere to go.
fn skip_window(item: &CastItem, at: f64) -> Option<(SkipKind, f64)> {
    item.skip_windows
        .iter()
        .find(|w| at >= w.start && at < w.end - SKIP_MARGIN)
        .map(|w| (w.kind, w.end))
}

/// A button of the panel, the strip, the notification, a headset or the volume keys.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    /// Links a TV, and takes along what plays: the episode in the player here, or the one
    /// on the TV linked before.
    Connect {
        device: String,
    },
    /// Plays an episode on the TV, from where it was left.
    Episode {
        file: u64,
    },
    Play,
    Pause,
    Toggle,
    /// Try again: the episode asked for last, from where it was.
    Retry,
    Next,
    Prev,
    Seek {
        to: f64,
    },
    Jump {
        by: f64,
    },
    Skip,
    Audio {
        track: u64,
    },
    Subtitles {
        track: Option<u64>,
    },
    Volume {
        level: f64,
    },
    /// Mute on or off; the other way round from now when absent.
    Mute {
        muted: Option<bool>,
    },
    Stop,
    /// The rewatch question's button.
    Rewatch,
    /// A score for a show from the rating prompt, or none to take one away.
    Rate {
        series: u64,
        score: Option<f64>,
    },
    /// The rating prompt's Not now.
    NotNow,
}

/// What an order did, for the app: whether the player here handed its episode to the TV, and
/// a line to say.
#[derive(Debug, Default, Serialize)]
pub struct Done {
    #[serde(skip_serializing_if = "no")]
    handed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    said: Option<String>,
}

/// Gives one order. Blocks while the core answers, so never on the UI thread.
pub fn order(core: &Core, order: Order) -> Result<Done, CoreError> {
    match order {
        Order::Connect { device } => return connect(core, device),
        Order::Rewatch => return start_rewatch(core),
        Order::Rate { series, score } => return rate(core, series, score),
        Order::NotNow => {
            asks().rate = None;
            return Ok(Done::default());
        }
        _ => {}
    }
    let Some(link) = link(core)? else {
        return Ok(Done::default());
    };
    if let Some(call) = call_for(&link, order, aim(Some(&link))) {
        let seek = match call {
            Call::CastSeek { to } => link.item.as_ref().map(|i| (i.file, to)),
            _ => None,
        };
        core.call(call)?;
        // Set once the TV took it; any other order leaves the aim to its own file
        if let Some((file, to)) = seek {
            *recover(&AIM) = Some((file, to, Instant::now()));
        }
    }
    Ok(Done::default())
}

/// The call an order stands for, by what the TV shows now.
fn call_for(link: &CastLink, order: Order, aim: Option<f64>) -> Option<Call> {
    let item = link.item.as_ref();
    let at = aim.unwrap_or(link.position);
    let to = |secs: f64| Call::CastSeek {
        to: if link.duration > 0.0 {
            secs.clamp(0.0, link.duration)
        } else {
            secs.max(0.0)
        },
    };
    let episode = |file: Option<u64>| file.map(|file| Call::CastEpisode { file, from: None });
    Some(match order {
        Order::Connect { .. } | Order::Rewatch | Order::Rate { .. } | Order::NotNow => {
            return None;
        }
        Order::Episode { file } => Call::CastEpisode { file, from: None },
        Order::Play | Order::Retry => go_on(link),
        Order::Pause => Call::CastPause,
        Order::Toggle if going(link) => Call::CastPause,
        Order::Toggle => go_on(link),
        Order::Next => return episode(item?.next),
        Order::Prev => return episode(item?.prev),
        Order::Seek { to: secs } => to(secs),
        Order::Jump { by } => to(at + by),
        Order::Skip => to(skip_window(item?, at)?.1),
        Order::Audio { track } => Call::CastAudio { track },
        Order::Subtitles { track } => Call::CastSubtitles { track },
        Order::Volume { level } => Call::CastVolume {
            level: level.clamp(0.0, 1.0),
        },
        Order::Mute { muted } => Call::CastMute {
            muted: muted.unwrap_or(!link.muted),
        },
        Order::Stop => Call::CastStop,
    })
}

fn going(link: &CastLink) -> bool {
    matches!(
        link.state,
        CastPlayState::Connecting | CastPlayState::Buffering | CastPlayState::Playing
    )
}

/// Play, pressed on what stands still: a paused episode goes on, one that ended starts over
/// and one that failed or was stopped is tried again.
fn go_on(link: &CastLink) -> Call {
    let from = match link.state {
        CastPlayState::Ended => Some(0.0),
        CastPlayState::Failed | CastPlayState::Stopped => None,
        _ => return Call::CastPlay,
    };
    // The one asked for last, which is not the one shown when it did not open
    match link.asked.or(link.item.as_ref().map(|i| i.file)) {
        Some(file) => Call::CastEpisode { file, from },
        None => Call::CastPlay,
    }
}

/// Links `device`. The player here closes only once the TV answered, and its episode goes
/// along from the place it had then; with nothing playing here, what the TV linked before
/// played goes along instead.
fn connect(core: &Core, device: String) -> Result<Done, CoreError> {
    let before = link(core).ok().flatten();
    let same = before.as_ref().is_some_and(|l| l.device.id == device);
    let there = before
        .filter(|l| !same && !matches!(l.state, CastPlayState::Ended))
        .and_then(|l| l.item.map(|i| (i.file, Some(l.position))));
    core.call(Call::CastConnect { device })?;
    let here = crate::player::hand_over(core);
    let handed = here.is_some();
    if let Some((file, from)) = here.or(there) {
        // The TV is linked whatever this answers: a file that cannot open fails later on the
        // link, where the panel shows why with Try again. Refused now only when the link
        // dropped in between, and the player here is already gone, so the panel still
        // opens and says so.
        if let Err(e) = core.call(Call::CastEpisode { file, from })
            && !handed
        {
            return Err(e);
        }
    }
    Ok(Done {
        handed,
        ..Done::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_core::{SkipSource, SkipWindow};

    fn device(id: &str) -> CastDevice {
        CastDevice {
            id: id.into(),
            name: "Living room".into(),
            kind: CastKind::Chromecast,
            model: Some("Chromecast Ultra".into()),
            address: "198.51.100.20:8009".into(),
        }
    }

    fn link() -> CastLink {
        CastLink {
            device: device("tv"),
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
                is_last_episode: false,
                artwork: Some("/posters/2.jpg".into()),
                prev: Some(3),
                next: None,
                audio: vec![
                    anibeam_core::CastTrack {
                        id: 1,
                        label: "Japanese".into(),
                    },
                    anibeam_core::CastTrack {
                        id: 2,
                        label: "English".into(),
                    },
                ],
                subtitles: Vec::new(),
                audio_on: Some(1),
                subtitle_on: None,
                skip_windows: vec![
                    SkipWindow {
                        kind: SkipKind::Outro,
                        start: 1300.0,
                        end: 1390.0,
                        source: SkipSource::Chapters,
                    },
                    SkipWindow {
                        kind: SkipKind::Intro,
                        start: 50.0,
                        end: 140.0,
                        source: SkipSource::Chapters,
                    },
                ],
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
    fn the_panel_draws_the_episode_on_the_tv() {
        let p = panel(Some(&link()), &[device("tv"), device("other")], None);
        assert!(p.linked && p.playing && !p.busy);
        assert_eq!(p.title, "Sample Show");
        assert_eq!(p.episode, "S01E04  The start");
        assert_eq!(p.poster.as_deref(), Some("/posters/2.jpg"));
        assert_eq!(p.bands, vec![[50.0, 140.0], [1300.0, 1390.0]]);
        assert!(p.skip.is_some(), "in the opening");
        assert!(p.prev && !p.next);
        assert!(p.audio[0].on && !p.audio[1].on);
        assert!(p.subtitles_off);
        assert!(p.devices[0].on && !p.devices[1].on);
        assert_eq!(p.devices[0].kind, "Chromecast Ultra");
    }

    #[test]
    fn nothing_linked_is_only_the_tvs_found() {
        let p = panel(None, &[device("tv")], None);
        assert!(!p.linked);
        assert_eq!(p.devices.len(), 1);
        let json = serde_json::to_value(&p).unwrap();
        assert!(json.get("linked").is_none());
    }

    #[test]
    fn a_failed_episode_says_why_and_try_again_asks_for_it() {
        let failed = CastLink {
            state: CastPlayState::Failed,
            error: Some("the Chromecast could not play this file".into()),
            asked: Some(5),
            item: None,
            ..link()
        };
        let p = panel(Some(&failed), &[], None);
        assert!(p.failed);
        assert_eq!(p.line, "the Chromecast could not play this file");
        assert_eq!(p.file, 5);
        assert_eq!(
            call_for(&failed, Order::Retry, None),
            Some(Call::CastEpisode {
                file: 5,
                from: None
            })
        );
    }

    #[test]
    fn play_starts_over_what_ended_and_toggle_pauses_what_goes() {
        let at = |state| CastLink { state, ..link() };
        assert_eq!(
            call_for(&at(CastPlayState::Playing), Order::Toggle, None),
            Some(Call::CastPause)
        );
        assert_eq!(
            call_for(&at(CastPlayState::Paused), Order::Toggle, None),
            Some(Call::CastPlay)
        );
        assert_eq!(
            call_for(&at(CastPlayState::Ended), Order::Play, None),
            Some(Call::CastEpisode {
                file: 4,
                from: Some(0.0)
            })
        );
    }

    #[test]
    fn a_button_is_an_order_for_the_episode_on_the_tv() {
        let l = link();
        assert_eq!(
            call_for(&l, Order::Prev, None),
            Some(Call::CastEpisode {
                file: 3,
                from: None
            })
        );
        assert_eq!(call_for(&l, Order::Next, None), None, "nothing after it");
        assert_eq!(
            call_for(&l, Order::Jump { by: -90.0 }, None),
            Some(Call::CastSeek { to: 0.0 })
        );
        assert_eq!(
            call_for(&l, Order::Seek { to: 9000.0 }, None),
            Some(Call::CastSeek { to: 1400.0 })
        );
        assert_eq!(
            call_for(&l, Order::Skip, None),
            Some(Call::CastSeek { to: 140.0 })
        );
        assert_eq!(
            call_for(&l, Order::Volume { level: 1.4 }, None),
            Some(Call::CastVolume { level: 1.0 })
        );
        assert_eq!(
            call_for(&l, Order::Mute { muted: None }, None),
            Some(Call::CastMute { muted: true })
        );
    }

    #[test]
    fn quick_jumps_add_up_from_where_the_last_aimed() {
        let l = link();
        assert_eq!(
            call_for(&l, Order::Jump { by: 10.0 }, Some(80.0)),
            Some(Call::CastSeek { to: 90.0 })
        );
        // The bar shows the aim until the TV catches up
        assert_eq!(panel(Some(&l), &[], Some(80.0)).position, 80.0);
    }

    #[test]
    fn orders_read_as_the_app_writes_them() {
        let read = |s: &str| serde_json::from_str::<Order>(s).unwrap();
        assert_eq!(read(r#""toggle""#), Order::Toggle);
        assert_eq!(read(r#"{"jump":{"by":-10.0}}"#), Order::Jump { by: -10.0 });
        assert_eq!(
            read(r#"{"subtitles":{"track":null}}"#),
            Order::Subtitles { track: None }
        );
        assert_eq!(read(r#"{"mute":{}}"#), Order::Mute { muted: None });
        assert_eq!(
            read(r#"{"connect":{"device":"cast:1"}}"#),
            Order::Connect {
                device: "cast:1".into()
            }
        );
    }

    fn outcome(ok: bool) -> TrackerOutcome {
        TrackerOutcome {
            tracker: anibeam_core::Tracker::Anilist,
            ok,
            progress: None,
            reason: None,
            message: None,
        }
    }

    #[test]
    fn an_episode_counts_from_its_ending_or_85_percent() {
        let mut item = link().item.unwrap();
        item.skip_windows.clear();
        assert!(!counts(&item, 1100.0, 1400.0));
        assert!(counts(&item, 1190.0, 1400.0));
        assert!(!counts(&item, 50.0, 0.0));
    }

    /// One test, since the questions are the process's: the mark of the last episode asks
    /// for a score, which the trackers' answer settles and says.
    #[test]
    fn the_last_episode_marked_asks_for_a_score() {
        asks().last = Some((2, "Sample Show".into(), 12));
        marked(2, 11, &[outcome(true)]);
        assert!(asks().rate.is_none());
        marked(2, 12, &[outcome(false)]);
        assert!(asks().rate.is_none());
        marked(2, 12, &[outcome(true)]);
        assert_eq!(asks().rate, Some((2, "Sample Show".to_string())));
        assert!(asks().last.is_none());

        let mut panel = Panel::default();
        let title = |p: &Panel| p.rate.as_ref().map(|r| r.title.clone());
        ask_shown(&mut panel, Some(2));
        assert_eq!(title(&panel).as_deref(), Some(""));
        ask_shown(&mut panel, Some(3));
        assert_eq!(title(&panel).as_deref(), Some("Sample Show"));

        asks().scoring = Some(2);
        scored(2, Some(8.5), &[outcome(true)]);
        assert!(asks().rate.is_none());
        ask_shown(&mut panel, Some(2));
        assert_eq!(panel.said.as_deref(), Some("Rated 8.5"));
        ask_shown(&mut panel, Some(2));
        assert_eq!(panel.said, None);
    }

    #[test]
    fn an_episode_is_named_by_what_it_has() {
        let item = link().item.unwrap();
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
