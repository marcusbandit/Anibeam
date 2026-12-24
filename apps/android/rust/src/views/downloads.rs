//! The Downloads page: what moves on this phone and on the owner's computers, what follows
//! new episodes, and what the episodes here take up.
//!
//! Two reads. `downloads` is the queue, asked about once a second while something moves,
//! so it carries only what a row draws. `downloads-more` is everything that changes when
//! the person does something: storage, subscriptions, sources and where Get sends. A
//! third ask, `downloads-do`, is every button on the page.

use std::collections::HashMap;
use std::sync::Mutex;

use anibeam_core::downloads::link::Linker;
use anibeam_core::{
    Call, Core, CoreError, Direction, PhoneAction, Reply, SeriesCard, Sort, Tab, Torrent,
};
use serde::{Deserialize, Serialize};

fn no(b: &bool) -> bool {
    !b
}

fn zero(n: &u64) -> bool {
    *n == 0
}

/// What a download is doing, as one word a row colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Coming in.
    Down,
    /// Asked for, no one to get it from yet.
    Peers,
    /// Reading what is already on disk.
    Check,
    /// The person paused it.
    Paused,
    /// Held for Wi-Fi.
    Waiting,
    Error,
    /// Rolling, with the episodes it keeps ahead all here; it moves on as they are watched.
    Ahead,
    /// Whole, and on this device.
    Done,
}

/// The engine's qBittorrent word, and whether every download is held for Wi-Fi.
pub fn state(word: &str, progress: f64, held: bool, rolling: bool) -> State {
    if progress >= 1.0 && !rolling {
        return State::Done;
    }
    match word {
        // A rolling download with every episode it keeps ahead already here.
        "pausedUP" | "stoppedUP" | "uploading" | "stalledUP" | "queuedUP" | "forcedUP"
            if rolling =>
        {
            State::Ahead
        }
        "pausedDL" if held => State::Waiting,
        "pausedDL" | "stoppedDL" => State::Paused,
        "stalledDL" | "metaDL" => State::Peers,
        "checkingDL" | "checkingResumeData" => State::Check,
        "error" | "missingFiles" => State::Error,
        _ if held => State::Waiting,
        _ => State::Down,
    }
}

/// One download as a row draws it.
#[derive(Debug, Serialize)]
pub struct Row {
    pub hash: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    /// The library series it fills, by this phone's id. None on a computer's row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<u64>,
    pub state: State,
    /// Thousandths, so a row redraws only when a pixel could move.
    pub done: u16,
    /// Bytes a second.
    #[serde(skip_serializing_if = "zero")]
    pub rate: u64,
    /// Seconds left, when the engine can tell.
    #[serde(skip_serializing_if = "zero")]
    pub left: u64,
    #[serde(skip_serializing_if = "zero")]
    pub size: u64,
    /// The release's group and resolution, one quiet line.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub release: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<f64>,
    /// One mark a file of a batch: `d` whole, `p` coming, `w` waiting. Empty for one file.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub files: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roll: Option<Roll>,
}

/// A rolling download: a few episodes kept ready ahead of the one watched.
#[derive(Debug, Serialize)]
pub struct Roll {
    pub id: u64,
    pub ahead: u32,
    pub through: u64,
    pub total: u64,
    pub watched: u64,
}

/// One of the owner's computers and what its torrent client is getting.
#[derive(Debug, Serialize)]
pub struct Computer {
    pub id: String,
    pub name: String,
    pub rows: Vec<Row>,
    /// Its client could not be read this time.
    #[serde(skip_serializing_if = "no")]
    pub unread: bool,
}

#[derive(Debug, Serialize)]
pub struct Queue {
    /// Every download waits for Wi-Fi.
    #[serde(skip_serializing_if = "no")]
    pub held: bool,
    /// This phone's: moving first, the soonest done first, then the whole ones, newest first.
    pub here: Vec<Row>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub computers: Vec<Computer>,
}

/// How far a computer's finished download stays in its list.
const DONE_SHOWN_SECS: i64 = 6 * 3600;

pub fn queue(core: &Core) -> Result<Queue, CoreError> {
    let (torrents, held) = match core.call(Call::PhoneTorrents)? {
        Reply::PhoneTorrents { torrents, held } => (torrents, held),
        _ => return Err(CoreError::internal("PhoneTorrents answered something else")),
    };
    let mut torrents = torrents;
    link(core, &mut torrents);
    let names = if torrents.iter().any(|t| t.series_id.is_some()) {
        names(core)?
    } else {
        Default::default()
    };
    let mut here: Vec<Row> = torrents.into_iter().map(|t| row(t, held, &names)).collect();
    order(&mut here);
    Ok(Queue {
        held,
        here,
        computers: computers(core),
    })
}

/// Moving first and the soonest done first; then paused and waiting; then whole.
fn order(rows: &mut [Row]) {
    let rank = |r: &Row| match r.state {
        State::Down | State::Check | State::Peers => 0,
        State::Error => 1,
        State::Paused | State::Waiting | State::Ahead => 2,
        State::Done => 3,
    };
    // Stable, so whole ones keep the engine's newest-first order.
    rows.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.done.cmp(&a.done)));
}

fn thousandths(progress: f64) -> u16 {
    (progress.clamp(0.0, 1.0) * 1000.0).floor() as u16
}

fn release(group: &str, resolution: &str) -> String {
    match (group.is_empty(), resolution.is_empty()) {
        (false, false) => format!("{group} {resolution}"),
        (false, true) => group.to_string(),
        (true, false) => resolution.to_string(),
        (true, true) => String::new(),
    }
}

fn row(t: Torrent, held: bool, names: &Names) -> Row {
    let rolling = t.roll.is_some();
    let state = state(&t.state, t.progress, held, rolling);
    let moving = matches!(state, State::Down | State::Peers | State::Check);
    let shown = t.series_id.and_then(|id| names.get(&id));
    let files = if t.files.len() > 1 {
        t.files
            .iter()
            .map(|f| {
                if f.progress >= 1.0 {
                    'd'
                } else if f.progress > 0.0 {
                    'p'
                } else {
                    'w'
                }
            })
            .collect()
    } else {
        String::new()
    };
    Row {
        title: shown.map_or_else(|| t.name.clone(), |s| s.0.clone()),
        poster: shown.and_then(|s| s.1.clone()),
        series: t.series_id,
        state,
        done: thousandths(t.progress),
        rate: if moving { t.dlspeed } else { 0 },
        left: if moving && t.eta > 0 && t.eta < 8_640_000 {
            t.eta as u64
        } else {
            0
        },
        size: t.size,
        release: release(&t.group, &t.resolution),
        episode: if t.batch { None } else { t.episode },
        files,
        roll: t.roll.map(|r| Roll {
            id: r.id,
            ahead: r.ahead,
            through: r.through,
            total: r.total,
            watched: r.watched,
        }),
        hash: t.hash,
    }
}

/// A title and a poster by series id.
/// The library's folders, to find each phone download's show, read again only when the
/// library changed. The phone engine leaves `series_id` empty; the desktop's list is linked
/// the same way in the core.
static LINKER: Mutex<Option<(u64, std::sync::Arc<Linker>)>> = Mutex::new(None);

fn link(core: &Core, torrents: &mut [Torrent]) {
    if torrents.is_empty() || torrents.iter().all(|t| t.series_id.is_some()) {
        return;
    }
    let now = core.generation();
    let linker = {
        let mut held = LINKER.lock().unwrap_or_else(|e| e.into_inner());
        match held.as_ref() {
            Some((at, l)) if *at == now => l.clone(),
            _ => match core.store().read(Linker::load) {
                Ok(l) => {
                    let l = std::sync::Arc::new(l);
                    *held = Some((now, l.clone()));
                    l
                }
                Err(_) => return,
            },
        }
    };
    for t in torrents.iter_mut().filter(|t| t.series_id.is_none()) {
        t.series_id = linker.find_torrent(t);
    }
}

type Names = HashMap<u64, (String, Option<String>)>;

/// The library's names, read again only when the library changed.
static NAMES: Mutex<Option<(u64, std::sync::Arc<Names>)>> = Mutex::new(None);

fn names(core: &Core) -> Result<std::sync::Arc<Names>, CoreError> {
    let now = core.generation();
    let mut held = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, names)) = held.as_ref()
        && *at == now
    {
        return Ok(names.clone());
    }
    let names: Names = library(core, Tab::All)?
        .into_iter()
        .map(|c| (c.id, (c.title, c.poster)))
        .collect();
    let names = std::sync::Arc::new(names);
    *held = Some((now, names.clone()));
    Ok(names)
}

fn library(core: &Core, tab: Tab) -> Result<Vec<SeriesCard>, CoreError> {
    match core.call(Call::ListLibrary {
        tab,
        query: String::new(),
        sort: Sort::Alpha,
        direction: Direction::Asc,
        reveal_hidden: false,
    })? {
        Reply::Library { series, .. } => Ok(series),
        _ => Err(CoreError::internal("ListLibrary answered something else")),
    }
}

/// The owner's computers, from their last read: what each client is getting, and what
/// it finished lately. Never waits on the network.
fn computers(core: &Core) -> Vec<Computer> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    core.host()
        .libraries
        .libraries()
        .iter()
        .filter(|l| l.own)
        .map(|l| {
            let titles: HashMap<u64, &str> = l
                .snapshot
                .series
                .iter()
                .map(|s| (s.id, s.title.as_str()))
                .collect();
            let mut rows: Vec<Row> = l
                .snapshot
                .torrents
                .iter()
                .flatten()
                .filter(|t| {
                    t.progress < 1.0
                        || t.completed_on
                            .is_some_and(|at| now.saturating_sub(at) < DONE_SHOWN_SECS)
                })
                .map(|t| {
                    let state = state(&t.state, t.progress, false, false);
                    let moving = matches!(state, State::Down | State::Peers | State::Check);
                    let title = t.series_id.and_then(|id| titles.get(&id));
                    Row {
                        hash: t.hash.clone(),
                        title: title.map_or_else(|| t.name.clone(), |s| (*s).to_string()),
                        poster: t.series_id.and_then(|id| l.posters.get(&id).cloned()),
                        series: None,
                        state,
                        done: thousandths(t.progress),
                        rate: if moving { t.download_speed } else { 0 },
                        left: match t.eta {
                            Some(eta) if moving && eta > 0 && eta < 8_640_000 => eta as u64,
                            _ => 0,
                        },
                        size: t.size,
                        release: String::new(),
                        episode: None,
                        files: String::new(),
                        roll: None,
                    }
                })
                .collect();
            order(&mut rows);
            Computer {
                id: l.id.clone(),
                name: l.name.clone(),
                unread: l.snapshot.torrents.is_none(),
                rows,
            }
        })
        .collect()
}

/// What the episodes on this phone take up.
#[derive(Debug, Default, Serialize)]
pub struct Storage {
    pub bytes: u64,
    /// Of those, the bytes of episodes already watched.
    pub watched: u64,
    pub episodes: u64,
    /// Shows watched to the end that still have files here.
    pub finished: u64,
}

/// A subscription: its show, and whether new episodes still come.
#[derive(Debug, Serialize)]
pub struct Follow {
    pub name: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<u64>,
    /// Downloads it took so far.
    #[serde(skip_serializing_if = "zero")]
    pub taken: u64,
    #[serde(skip_serializing_if = "no")]
    pub paused: bool,
    /// Its source answers no feed, so nothing new comes.
    #[serde(skip_serializing_if = "no")]
    pub stuck: bool,
}

/// A computer Get can send to.
#[derive(Debug, Serialize)]
pub struct Sendable {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct More {
    pub storage: Storage,
    pub following: Vec<Follow>,
    /// How many sources a search can try.
    pub sources: u32,
    /// The owner's computers that take downloads from this phone.
    pub computers: Vec<Sendable>,
    /// Where Get goes until the person picks: a computer's id, or empty for this phone.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
}

/// Whether Get goes to a computer, for Downloads and Settings alike. `stored` is
/// `download_to_desk` in `phone.json`, the switch the Slint app kept; `saved` whether a
/// computer that takes downloads is saved. A stored choice wins, a phone that never chose
/// sends to its computer, and with no computer everything stays on the phone.
pub fn to_computer(stored: Option<bool>, saved: bool) -> bool {
    saved && stored.unwrap_or(true)
}

/// The owner's computers that take downloads from this phone.
pub fn sendable(core: &Core) -> Result<Vec<Sendable>, CoreError> {
    Ok(match core.call(Call::ListTargets)? {
        Reply::Targets { hosts } => hosts
            .into_iter()
            .filter(|h| h.downloads)
            .map(|h| Sendable {
                id: h.id,
                name: h.device,
            })
            .collect(),
        _ => Vec::new(),
    })
}

/// Where Get goes: the computer `phone.json` names when it is still saved, else the first.
fn sent_to(phone: &serde_json::Map<String, serde_json::Value>, computers: &[Sendable]) -> String {
    let stored = phone
        .get("download_to_desk")
        .and_then(serde_json::Value::as_bool);
    if !to_computer(stored, !computers.is_empty()) {
        return String::new();
    }
    let named = phone.get("download_to").and_then(serde_json::Value::as_str);
    computers
        .iter()
        .find(|c| Some(c.id.as_str()) == named)
        .unwrap_or(&computers[0])
        .id
        .clone()
}

/// What the episodes on this phone take up, for Downloads and Library's glance.
pub fn storage(core: &Core) -> Result<Storage, CoreError> {
    let mut storage = Storage::default();
    for c in library(core, Tab::All)? {
        if c.bytes_on_disk == 0 {
            continue;
        }
        storage.bytes += c.bytes_on_disk;
        storage.watched += c.watched_bytes;
        storage.episodes += c.episodes_on_disk;
        storage.finished += u64::from(c.finished_watched);
    }
    Ok(storage)
}

pub fn more(core: &Core) -> Result<More, CoreError> {
    let storage = storage(core)?;
    let following = match core.call(Call::PhoneRules)? {
        Reply::PhoneRules { rules } => rules
            .into_iter()
            .map(|r| Follow {
                title: r.show.as_ref().map_or_else(
                    || {
                        if r.query.is_empty() {
                            r.name.clone()
                        } else {
                            r.query.clone()
                        }
                    },
                    |s| s.title.clone(),
                ),
                poster: r.show.as_ref().and_then(|s| s.poster.clone()),
                series: r.show.as_ref().map(|s| s.series_id),
                taken: r.torrent_count,
                paused: !r.rule_enabled,
                stuck: !r.followable,
                name: r.name,
            })
            .collect(),
        _ => Vec::new(),
    };
    let sources = match core.call(Call::PhoneSearchSources)? {
        Reply::PhoneSources { sources } => sources.iter().filter(|s| s.enabled).count() as u32,
        _ => 0,
    };
    let computers = sendable(core)?;
    let phone = super::settings::files(core)
        .map(|dir| super::settings::load(&dir, "phone.json"))
        .unwrap_or_default();
    Ok(More {
        storage,
        following,
        sources,
        to: sent_to(&phone, &computers),
        computers,
    })
}

/// A button on the page.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Do {
    Pause {
        hashes: Vec<String>,
    },
    Resume {
        hashes: Vec<String>,
    },
    /// Stops a download and deletes what it wrote.
    Cancel {
        hashes: Vec<String>,
    },
    /// Takes a whole download off the list; its episodes stay.
    Clear {
        hashes: Vec<String>,
    },
    /// A rolling download keeps `ahead` episodes ready.
    Ahead {
        id: u64,
        ahead: u32,
    },
    /// Gets the next `count` episodes of a rolling download now.
    RollMore {
        id: u64,
        count: u32,
    },
    /// Gets every episode of a rolling download at once.
    RollAll {
        id: u64,
    },
    /// Deletes watched episodes, or with `finished`, every show watched to its end.
    DeleteWatched {
        finished: bool,
    },
    /// Stops a subscription; with `files`, the downloads it took go too.
    Unfollow {
        name: String,
        files: bool,
    },
    /// Holds every download, or lets them run.
    Hold {
        held: bool,
    },
}

/// What a button did, for the line the page shows after it.
#[derive(Debug, Default, Serialize)]
pub struct Done {
    #[serde(skip_serializing_if = "zero")]
    pub episodes: u64,
    #[serde(skip_serializing_if = "zero")]
    pub bytes: u64,
    #[serde(skip_serializing_if = "zero")]
    pub removed: u64,
}

pub fn act(core: &Core, what: Do) -> Result<Done, CoreError> {
    let control = |hashes: Vec<String>, action| {
        core.call(Call::PhoneControl { hashes, action })
            .map(|_| Done::default())
    };
    match what {
        Do::Pause { hashes } => control(hashes, PhoneAction::Pause),
        Do::Resume { hashes } => control(hashes, PhoneAction::Resume),
        Do::Cancel { hashes } => control(hashes, PhoneAction::Remove),
        Do::Clear { hashes } => control(hashes, PhoneAction::Forget),
        Do::Ahead { id, ahead } => core
            .call(Call::SetRoll {
                id,
                ahead: Some(ahead.clamp(1, anibeam_core::downloads::rolling::MAX_AHEAD)),
                on: None,
                delete_watched: None,
            })
            .map(|_| Done::default()),
        Do::RollMore { id, count } => core
            .call(Call::RollMore { id, count })
            .map(|_| Done::default()),
        Do::RollAll { id } => core
            .call(Call::SetRoll {
                id,
                ahead: None,
                on: Some(false),
                delete_watched: None,
            })
            .map(|_| Done::default()),
        Do::DeleteWatched { finished } => match core.call(Call::DeleteWatched {
            finished_shows: finished,
        })? {
            Reply::Deleted {
                episodes, bytes, ..
            } => Ok(Done {
                episodes,
                bytes,
                ..Done::default()
            }),
            _ => Ok(Done::default()),
        },
        Do::Unfollow { name, files } => match core.call(Call::PhoneUnsubscribe {
            names: vec![name],
            files,
        })? {
            Reply::PhoneUnsubscribed { removed } => Ok(Done {
                removed,
                ..Done::default()
            }),
            _ => Ok(Done::default()),
        },
        Do::Hold { held } => core
            .call(Call::SetPhoneHeld { held })
            .map(|_| Done::default()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A core over an empty folder of its own, for this test alone.
    pub(crate) fn core() -> (std::sync::Arc<Core>, std::path::PathBuf) {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("anibeam-dl-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (crate::open::core(&dir).unwrap(), dir)
    }

    #[test]
    fn a_state_word_is_one_of_ours() {
        assert_eq!(state("downloading", 0.4, false, false), State::Down);
        assert_eq!(state("downloading", 0.4, true, false), State::Waiting);
        assert_eq!(state("pausedDL", 0.4, true, false), State::Waiting);
        assert_eq!(state("pausedDL", 0.4, false, false), State::Paused);
        assert_eq!(state("stalledDL", 0.0, false, false), State::Peers);
        assert_eq!(state("error", 0.1, false, false), State::Error);
        assert_eq!(state("error", 0.1, true, false), State::Error);
        assert_eq!(state("pausedUP", 1.0, false, true), State::Ahead);
        assert_eq!(state("uploading", 1.0, false, false), State::Done);
        // A rolling download is never done while it rolls
        assert_eq!(state("downloading", 1.0, false, true), State::Down);
    }

    fn some(title: &str, state: State, done: u16) -> Row {
        Row {
            hash: title.into(),
            title: title.into(),
            poster: None,
            series: None,
            state,
            done,
            rate: 0,
            left: 0,
            size: 0,
            release: String::new(),
            episode: None,
            files: String::new(),
            roll: None,
        }
    }

    #[test]
    fn moving_comes_first_and_the_nearest_done_leads() {
        let mut rows = vec![
            some("a", State::Done, 1000),
            some("b", State::Paused, 300),
            some("c", State::Down, 200),
            some("d", State::Down, 900),
        ];
        order(&mut rows);
        let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["d", "c", "b", "a"]);
    }

    #[test]
    fn a_row_says_only_what_it_has() {
        let r = some("Paper Comet", State::Paused, 0);
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(
            json,
            r#"{"hash":"Paper Comet","title":"Paper Comet","state":"paused","done":0}"#
        );
    }

    #[test]
    fn an_empty_phone_reads() {
        let (core, _dir) = core();
        let q = queue(&core).unwrap();
        assert!(q.here.is_empty());
        let m = more(&core).unwrap();
        assert_eq!(m.storage.bytes, 0);
        assert!(m.following.is_empty());
    }

    #[test]
    fn a_button_names_its_kind() {
        let d: Do = serde_json::from_str(r#"{"do":"pause","hashes":["ab"]}"#).unwrap();
        assert!(matches!(d, Do::Pause { .. }));
        let d: Do = serde_json::from_str(r#"{"do":"delete-watched","finished":true}"#).unwrap();
        assert!(matches!(d, Do::DeleteWatched { finished: true }));
    }

    fn pcs() -> Vec<Sendable> {
        vec![
            Sendable {
                id: "node-1".into(),
                name: "Study".into(),
            },
            Sendable {
                id: "node-2".into(),
                name: "Den".into(),
            },
        ]
    }

    fn phone(v: serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn absent_with_a_computer_goes_to_the_computer() {
        assert!(to_computer(None, true));
        assert_eq!(sent_to(&phone(serde_json::json!({})), &pcs()), "node-1");
        let named = phone(serde_json::json!({"download_to": "node-2"}));
        assert_eq!(sent_to(&named, &pcs()), "node-2");
        let gone = phone(serde_json::json!({"download_to": "gone"}));
        assert_eq!(sent_to(&gone, &pcs()), "node-1");
    }

    #[test]
    fn absent_without_a_computer_stays_on_the_phone() {
        assert!(!to_computer(None, false));
        assert!(!to_computer(Some(true), false));
        assert_eq!(sent_to(&phone(serde_json::json!({})), &[]), "");
    }

    #[test]
    fn stored_false_stays_on_the_phone() {
        assert!(!to_computer(Some(false), true));
        assert!(to_computer(Some(true), true));
        let off = phone(serde_json::json!({"download_to_desk": false, "download_to": "node-2"}));
        assert_eq!(sent_to(&off, &pcs()), "");
    }
}
