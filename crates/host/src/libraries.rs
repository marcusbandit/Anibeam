//! Other Anibeams' libraries, read beside this device's own (#1778). Each trusted Anibeam
//! on the tailnet that serves its library is asked for its snapshot, and the library team
//! lays what it holds over the local cards (`library::overlay`), each card and episode
//! saying where it lives. Posters come over once per tag and stay in the cache.
//!
//! Nothing polls. The hosts are read when the core starts, and again when a library page
//! opens and the last read is a minute old. Nothing goes into the local tables, so the
//! scanner, the watcher and the `files` table stay this device's own.
//!
//! An episode only a host holds plays from there, directly: its playback calls go to the
//! host's call route ([`route`]), and the player opens the host's file route. Its history
//! and resume point are kept on the host, as for the phone.
//!
//! A shell turns the reading on ([`Libraries::set_on`]), so a core in a test never asks
//! the tailnet. `ANIBEAM_HOST_LIBRARIES`, a comma list of base URLs, reads those instead of
//! the tailnet, for development and captures against a sandbox.
//!
//! A phone cannot list its tailnet, so its shell names the computers to read
//! ([`Libraries::set_computers`]) and lends its own client for them (`reach`): their reads,
//! the calls sent on and the player's file routes all go through it, signed where the
//! computer asks for that. How each read went is kept for a page that lists them.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anibeam_contract::*;
use anibeam_foundation::blocking::blocking;
use anibeam_foundation::sync::recover;
use anibeam_foundation::trust::Asker;
use anibeam_host_api as wire;
use anibeam_library::overlay::{self, HostLibrary};

use crate::Host;
use crate::kept::{self, Kept};
use crate::reach::{self, Computer, Reach, Seen};
use crate::trust;

/// The env var that names the hosts to read in place of the tailnet.
pub const LIBRARIES_ENV: &str = "ANIBEAM_HOST_LIBRARIES";
/// A library page opening reads the hosts again once the last read is this old.
const AGAIN_AFTER: Duration = Duration::from_secs(60);
/// A page waiting for a host that did not answer has them read again this long after the
/// last read began.
const LOOK_AGAIN_AFTER: Duration = Duration::from_secs(5);
/// How long one host's hello, snapshot and posters may take.
const READ_FOR: Duration = Duration::from_secs(30);
/// How long a forwarded call the player waits on may take: opening an episode, closing it.
const CALL_FOR: Duration = Duration::from_secs(8);
/// How long a call sent on without waiting may take: a tick, chapters, a track choice.
const SEND_FOR: Duration = Duration::from_secs(20);
/// A snapshot bigger than this is not one.
const SNAPSHOT_MAX: usize = 64 * 1024 * 1024;
/// A poster bigger than this is not a poster.
const POSTER_MAX: usize = 8 * 1024 * 1024;
/// Posters fetched from one host at a time.
const POSTERS_AT_ONCE: usize = 4;
/// One host's poster folder grows no bigger than this: past it, the rest show without.
const POSTERS_MAX_BYTES: u64 = 256 * 1024 * 1024;
/// The poster folder of an address that has not answered for this long goes.
const POSTERS_UNUSED_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How long a followed computer holds an unchanged answer: under the phone client's own
/// limit on one request.
const FOLLOW_WAIT: u32 = 15;
/// How long a follow loop waits after a request that failed, then longer each time.
const FOLLOW_BACKOFF: [Duration; 4] = [
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_secs(60),
];
/// A call kept for a computer that could not be reached goes once it is this old.
const QUEUED_FOR: i64 = 30 * 24 * 60 * 60;
/// The most calls kept for computers that could not be reached.
const QUEUE_MAX: usize = 500;
/// When a forwarded session asks the host for the skip windows it found: a few seconds
/// after the chapters went over, then further apart while the host has none yet.
const SKIP_AFTER: [Duration; 5] = [
    Duration::from_secs(8),
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_secs(60),
    Duration::from_secs(120),
];

/// Which card here each series of a host is, by the host's number and its own id for it:
/// true of one state generation and one read of the hosts.
#[derive(Default)]
pub(crate) struct CardsHere {
    pub(crate) generation: u64,
    pub(crate) hosts: Arc<Vec<HostLibrary>>,
    pub(crate) ids: HashMap<(u16, u64), Option<u64>>,
}

/// What this core has read of the other Anibeams.
#[derive(Default)]
pub struct Libraries {
    /// Set by a shell that shows the library.
    on: AtomicBool,
    /// Base URLs a test reads in place of the tailnet.
    fixed: Mutex<Option<Vec<String>>>,
    read: Mutex<Arc<Vec<HostLibrary>>>,
    /// Each host's base URL, at its number for `overlay::remote` ids. Only grows, so an
    /// id a shell holds names the same host for the life of the core.
    numbers: Mutex<Vec<String>>,
    /// The ids of the cards the last read put a host's place on.
    shown: Mutex<HashSet<u64>>,
    /// The card here each series of a host is (`targets::cards_here`).
    pub(crate) cards: Mutex<CardsHere>,
    /// What each host's torrent client was doing when last asked, by the host's number and
    /// under the host's own ids (`targets::torrents`).
    pub(crate) torrents: Mutex<HashMap<u16, Arc<TorrentsNow>>>,
    last: Mutex<Option<Instant>>,
    reading: AtomicBool,
    /// A read was asked for, without waiting, while one ran: the running one reads again
    /// as it ends, so a computer named during it is not left unread.
    again: AtomicBool,
    /// One client for every forwarded call, so a tick does not build one each second.
    http: OnceLock<reqwest::Client>,
    /// The hosts a tick is on its way to: the next tick waits for none, it is dropped.
    ticking: Mutex<HashSet<u16>>,
    /// The hosts whose posters are on their way.
    fetching: Mutex<HashSet<u16>>,
    /// The computers the shell named, in its order.
    computers: Mutex<Vec<Computer>>,
    /// The shell's own client for them; without one they are read as a tailnet host is.
    reach: Mutex<Option<Arc<dyn Reach>>>,
    /// How the last read of each named computer went, by base URL.
    seen: Mutex<HashMap<String, Seen>>,
    /// Each named computer's last read, by base URL: what a cold start shows, offline too,
    /// and what the next read asks for the changes since.
    kept: Mutex<HashMap<String, Kept>>,
    /// The width posters are asked for; 0 for as the host keeps them.
    poster_width: AtomicU32,
    /// Whether the named computers are followed, which a shell in the foreground asks for.
    following: AtomicBool,
    /// Moves on with each turn of `following`, so a loop from before ends.
    follow_turn: AtomicU64,
    /// The bases a follow loop runs for.
    followers: Mutex<HashSet<String>>,
    /// Calls for named computers that could not be reached, to send once they answer.
    queue: Mutex<Vec<Queued>>,
    /// Whether the queue's file was read, which happens once a process.
    queue_read: AtomicBool,
    /// Held across a save of the queue, so the file ends with the newest one.
    queue_saving: Mutex<()>,
    /// The host's own file each forwarded session opened, by this core's session id, so a
    /// close that cannot be sent is kept as one to make later.
    sessions: Mutex<HashMap<(u16, u64), u64>>,
    /// Whether this device's own finishes are heard, to write back ([`listen`]).
    listening: AtomicBool,
    /// The host series pages last read, for a show changed from here (#1979).
    pub(crate) pages: crate::edits::Pages,
    /// The pictures those pages name, on their way here (#2008).
    pub(crate) pictures: crate::pictures::Pictures,
}

/// A call kept for a computer that could not be reached (#1919).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Queued {
    /// The computer, by its stable id.
    pub host: String,
    /// When it was made here: Unix seconds.
    pub at: i64,
    pub what: Later,
}

/// What a kept call does on the computer, in its own ids.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Later {
    /// Marks an episode watched.
    Mark {
        series: u64,
        episode: f64,
        /// The file's own season (#2165). None in a call kept before it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        season: Option<u32>,
        /// The id it counts once by (`wire::call_once_path`): the one the first try
        /// carried, which a computer may have taken. None in a call kept before it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        once: Option<String>,
    },
    /// Sets episodes of one season watched or not, on no list (`Call::KeepEpisodes`).
    Keep {
        series: u64,
        season: u32,
        watched: Vec<f64>,
        unwatched: Vec<f64>,
        at: i64,
    },
    /// Opens a file and closes it at `position`, as the player did here: the computer
    /// keeps the place, or marks it watched past its end line.
    Leave {
        file: u64,
        position: f64,
        reason: CloseReason,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        once: Option<String>,
    },
}

impl Later {
    fn once(&self) -> Option<&str> {
        match self {
            Later::Mark { once, .. } | Later::Leave { once, .. } => once.as_deref(),
            Later::Keep { .. } => None,
        }
    }

    /// Whether it may be sent again when the computer may have taken it already: it carries
    /// an id to count it once by, for a computer that does, or does the same done twice.
    fn repeats(&self, host: &Host, index: u16) -> bool {
        match self {
            Later::Keep { .. } => true,
            _ => self.once().is_some() && takes_once(host, index),
        }
    }
}

/// A new id for a call to count once (`wire::call_once_path`).
fn once_id() -> String {
    format!("{:032x}", rand::random::<u128>())
}

impl Libraries {
    /// Turns reading the hosts on or off. Off forgets what was read.
    pub fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::SeqCst);
        if !on {
            *recover(&self.read) = Arc::default();
            *recover(&self.last) = None;
        }
    }

    /// For a test: read these base URLs in place of the tailnet; None goes back to it.
    pub fn set_bases(&self, bases: Option<Vec<String>>) {
        *recover(&self.fixed) = bases;
        *recover(&self.last) = None;
    }

    pub fn libraries(&self) -> Arc<Vec<HostLibrary>> {
        recover(&self.read).clone()
    }

    /// Reads these computers beside what the tailnet finds, from the next read on. A
    /// computer no longer named goes from the cards then.
    pub fn set_computers(&self, computers: Vec<Computer>) {
        let mut seen = recover(&self.seen);
        let bases: HashSet<String> = computers.iter().map(Computer::base).collect();
        seen.retain(|base, _| bases.contains(base));
        for c in &computers {
            let one = seen.entry(c.base()).or_default();
            one.address = c.address.clone();
            one.paired = !c.key.is_empty();
        }
        drop(seen);
        recover(&self.kept).retain(|base, _| bases.contains(base));
        let ids: HashSet<String> = computers.iter().map(Computer::id).collect();
        recover(&self.queue).retain(|q| ids.contains(&q.host));
        *recover(&self.computers) = computers;
        *recover(&self.last) = None;
    }

    pub fn computers(&self) -> Vec<Computer> {
        recover(&self.computers).clone()
    }

    /// Reaches the named computers through the shell's own client.
    pub fn set_reach(&self, reach: Arc<dyn Reach>) {
        *recover(&self.reach) = Some(reach);
    }

    /// Asks for posters at this width, as a phone draws them; 0 for as the host keeps them.
    pub fn set_poster_width(&self, width: u32) {
        self.poster_width.store(width, Ordering::SeqCst);
    }

    /// The calls kept for computers that could not be reached.
    pub fn queued(&self) -> Vec<Queued> {
        recover(&self.queue).clone()
    }

    /// How the last read of each named computer went, in the shell's order.
    pub fn seen(&self) -> Vec<Seen> {
        let seen = recover(&self.seen);
        self.computers()
            .iter()
            .map(|c| {
                seen.get(&c.base()).cloned().unwrap_or_else(|| Seen {
                    address: c.address.clone(),
                    paired: !c.key.is_empty(),
                    ..Seen::default()
                })
            })
            .collect()
    }

    /// The shell's client, for the host this core numbered `index` when it is a named one.
    fn reach_for_index(&self, index: u16) -> Option<Arc<dyn Reach>> {
        self.reach_for(&self.base(index)?)
    }

    /// The shell's client, for a base URL that is one of the computers it named.
    fn reach_for(&self, base: &str) -> Option<Arc<dyn Reach>> {
        let named = recover(&self.computers).iter().any(|c| c.base() == base);
        if !named {
            return None;
        }
        recover(&self.reach).clone()
    }

    fn number(&self, base: &str) -> Option<u16> {
        let mut numbers = recover(&self.numbers);
        if let Some(i) = numbers.iter().position(|b| b == base) {
            return u16::try_from(i).ok();
        }
        let i = u16::try_from(numbers.len()).ok()?;
        if i >= overlay::HOSTS_MAX {
            return None;
        }
        numbers.push(base.to_string());
        Some(i)
    }

    pub(crate) fn http(&self) -> Result<reqwest::Client, CoreError> {
        if let Some(http) = self.http.get() {
            return Ok(http.clone());
        }
        let http = anibeam_net::lan_client(SEND_FOR)?;
        Ok(self.http.get_or_init(|| http).clone())
    }

    /// One of the owner's own hosts by its stable id, with its base URL.
    pub(crate) fn own(&self, id: &str) -> Option<(HostLibrary, String)> {
        let library = self
            .libraries()
            .iter()
            .find(|l| l.own && l.id == id)
            .cloned()?;
        let base = self.base(library.index)?;
        Some((library, base))
    }

    pub(crate) fn base(&self, index: u16) -> Option<String> {
        recover(&self.numbers).get(usize::from(index)).cloned()
    }

    fn bases(&self) -> Option<Vec<String>> {
        recover(&self.fixed).clone().or_else(|| {
            let list = std::env::var(LIBRARIES_ENV).ok()?;
            Some(
                list.split(',')
                    .map(|b| b.trim().trim_end_matches('/').to_string())
                    .filter(|b| !b.is_empty())
                    .collect(),
            )
        })
    }
}

impl anibeam_library::Hosts for Host {
    fn libraries(&self) -> Arc<Vec<HostLibrary>> {
        self.libraries.libraries()
    }
}

/// Reads every host again, on a worker, unless reading is off, a read is running, or
/// (without `force`) the last one is recent. A read that changes what the cards show
/// says so with `SeriesChanged` and `SeriesRemoved`.
pub fn read(host: &Arc<Host>, force: bool) {
    read_after(host, if force { Duration::ZERO } else { AGAIN_AFTER });
}

/// Reads every host again for a page that waits for one of them, as [`read`] does, once
/// the last read is a few seconds old.
pub(crate) fn look_again(host: &Arc<Host>) {
    read_after(host, LOOK_AGAIN_AFTER);
}

fn read_after(host: &Arc<Host>, age: Duration) {
    let libs = &host.libraries;
    let fixed = libs.bases();
    if !libs.on.load(Ordering::SeqCst) && fixed.is_none() {
        return;
    }
    {
        let mut last = recover(&libs.last);
        if last.is_some_and(|at| at.elapsed() < age) {
            return;
        }
        if libs.reading.swap(true, Ordering::SeqCst) {
            if !age.is_zero() {
                return;
            }
            libs.again.store(true, Ordering::SeqCst);
            // The running read may have ended between the two.
            if libs.reading.swap(true, Ordering::SeqCst) {
                return;
            }
            libs.again.store(false, Ordering::SeqCst);
        }
        *last = Some(Instant::now());
    }
    let host = host.clone();
    let handle = host.services.handle.clone();
    handle.spawn(async move { refresh(&host, fixed).await });
}

/// Reads every host again and waits for it, for a call that names one the last read did not
/// find: it may have come up since. Nothing while reading is off.
pub(crate) async fn read_again(host: &Arc<Host>) {
    let libs = &host.libraries;
    let fixed = libs.bases();
    if !libs.on.load(Ordering::SeqCst) && fixed.is_none() {
        return;
    }
    // One already running began before the call did, so it may have asked too early.
    let give_up = Instant::now() + READ_FOR;
    while libs.reading.swap(true, Ordering::SeqCst) {
        if Instant::now() > give_up {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    *recover(&libs.last) = Some(Instant::now());
    refresh(host, fixed).await;
}

/// Whether the tailnet still says the owner's device with this id is at `base`: an address
/// can pass to another device after the last read. True for a host read by its address.
pub(crate) async fn still_own(host: &Arc<Host>, id: &str, base: &str) -> bool {
    if host.libraries.bases().is_some() {
        return true;
    }
    // A computer the shell named is the one it paired with: the shell's client checks its
    // key on every request. One only typed in may since be another device at that address.
    if let Some(c) = host.libraries.computers().iter().find(|c| c.base() == base) {
        return !c.key.is_empty() && c.id() == id;
    }
    let host = host.clone();
    let (id, base) = (id.to_string(), base.to_string());
    tokio::task::spawn_blocking(move || {
        host.tailnet(true)
            .and_then(|t| at(&t, base))
            .is_some_and(|found| found.own && found.id == id)
    })
    .await
    .unwrap_or(false)
}

/// Reads every host now and waits for it, for a test: the fixed bases, or the tailnet.
pub fn read_now(host: &Arc<Host>) {
    let fixed = host.libraries.bases();
    host.libraries.reading.store(true, Ordering::SeqCst);
    *recover(&host.libraries.last) = Some(Instant::now());
    let services = host.services.clone();
    blocking(|| services.handle.block_on(refresh(host, fixed)));
}

/// One read of every host, with `reading` already taken. The hosts are read at once, so
/// a slow one holds back none of the others, and what they hold shows before their
/// posters: those come after, and the cards are told again when they land.
async fn refresh(host: &Arc<Host>, fixed: Option<Vec<String>>) {
    let found = match fixed {
        Some(bases) => bases
            .into_iter()
            .map(|base| Found {
                id: base.clone(),
                own: true,
                base,
            })
            .collect(),
        None => {
            let mut found = named(&host.libraries);
            for one in discover(host).await {
                if !found.iter().any(|f| f.base == one.base) {
                    found.push(one);
                }
            }
            found
        }
    };
    let mut reads = tokio::task::JoinSet::new();
    for (order, one) in found.into_iter().enumerate() {
        let host = host.clone();
        reads.spawn(async move {
            let read = read_one(&host, &one).await;
            (order, one, read)
        });
    }
    let mut found = Vec::new();
    let mut answered = Vec::new();
    while let Some(done) = reads.join_next().await {
        let Ok((order, one, read)) = done else {
            continue;
        };
        match read {
            Ok(Some(library)) => {
                answered.push(one.clone());
                found.push((order, library));
            }
            Ok(None) => {}
            Err(e) => {
                tracing::debug!("host libraries: {}: {e}", one.base);
                // A named computer that is away still shows what it held.
                if let Some(library) = from_kept(host, &one).await {
                    found.push((order, library));
                }
            }
        }
    }
    found.sort_by_key(|(order, _)| *order);
    let told = !host.libraries.computers().is_empty();
    let mut read = Vec::new();
    let mut wanted = Vec::new();
    for (_, (library, want)) in found {
        if !want.posters.is_empty() {
            wanted.push((library.index, want));
        }
        read.push(library);
    }
    let dirs: Vec<PathBuf> = read
        .iter()
        .filter_map(|l| host.libraries.base(l.index))
        .map(|b| poster_dir(&host.services.paths.cache_dir, &b))
        .collect();
    let before = std::mem::replace(&mut *recover(&host.libraries.read), Arc::new(read));
    host.libraries.reading.store(false, Ordering::SeqCst);
    if host.libraries.again.swap(false, Ordering::SeqCst) {
        self::read(host, true);
    }
    if !same(&before, &host.libraries.libraries()) {
        let host = host.clone();
        // The cards are a store read: off the runtime's own threads
        let _ = tokio::task::spawn_blocking(move || announce(&host)).await;
    }
    if told {
        host.services.bus.debug(
            Stage::Library,
            "the named computers were read",
            EventBody::HostsRead,
        );
    }
    for (index, want) in wanted {
        fetch_posters(host, index, want);
    }
    for one in &answered {
        send_queued(host, one);
    }
    follow(host);
    forget_old_posters(&host.services.paths.cache_dir, &dirs).await;
}

/// A named computer's library as last kept, for one that did not answer.
async fn from_kept(host: &Arc<Host>, found: &Found) -> Option<(HostLibrary, Wanted)> {
    host.libraries.reach_for(&found.base)?;
    let kept = host.libraries.kept_of(&found.base)?;
    if kept.id != found.id {
        return None;
    }
    let snapshot = wire::Snapshot {
        host: kept.name.clone(),
        generated_at: kept.read_at,
        series: kept.series,
        ..wire::Snapshot::default()
    };
    library_of(host, found, &kept.name, &kept.features, snapshot)
        .await
        .ok()
}

/// Lays each named computer's kept read over the cards at once, before any computer
/// answers: a cold start shows the whole collective library, offline too. Reads the kept
/// files the first time; blocking.
pub fn lay_kept(host: &Arc<Host>) {
    let libs = &host.libraries;
    let cache = host.services.paths.cache_dir.clone();
    // A computer no longer named takes its kept read with it.
    let named: Vec<PathBuf> = libs
        .computers()
        .iter()
        .map(|c| kept::path(&cache, &c.base()))
        .chain(std::iter::once(queue_path(host)))
        .collect();
    kept::forget_others(&cache, &named);
    let mut laid = Vec::new();
    for c in libs.computers() {
        let base = c.base();
        let kept = match libs.kept_of(&base) {
            Some(k) => Some(k),
            None => kept::load(&kept::path(&cache, &base)).inspect(|k| {
                recover(&libs.kept).insert(base.clone(), k.clone());
            }),
        };
        let Some(kept) = kept.filter(|k| k.id == c.id()) else {
            continue;
        };
        let Some(index) = libs.number(&base) else {
            continue;
        };
        if libs.libraries().iter().any(|l| l.index == index) {
            continue;
        }
        let tags: HashMap<u64, &str> = kept
            .series
            .iter()
            .filter(|s| overlay::holds(s))
            .filter_map(|s| Some((s.id, s.poster.as_deref()?)))
            .collect();
        let posters = posters_here(&poster_dir(&cache, &base), &tags);
        let mut snapshot = wire::Snapshot {
            host: kept.name.clone(),
            generated_at: kept.read_at,
            series: kept.series.clone(),
            ..wire::Snapshot::default()
        };
        if !kept.features.iter().any(|f| f == wire::FEATURE_STREAM) {
            for e in snapshot
                .series
                .iter_mut()
                .flat_map(|s| s.episodes.iter_mut())
            {
                e.file = None;
                e.versions.clear();
            }
        }
        laid.push(HostLibrary {
            index,
            id: c.id(),
            own: true,
            name: kept.name.clone(),
            snapshot,
            posters,
            features: kept.features.clone(),
        });
    }
    if laid.is_empty() {
        return;
    }
    {
        let mut read = recover(&libs.read);
        let mut next = (**read).clone();
        next.extend(laid);
        *read = Arc::new(next);
    }
    announce(host);
}

/// The posters of `tags` already in a host's folder, by series id; nothing is taken away.
fn posters_here(dir: &Path, tags: &HashMap<u64, &str>) -> HashMap<u64, String> {
    let mut here = HashMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return here;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some((id, tag)) = poster_name(&name)
            && tags.get(&id).is_some_and(|t| tag_name(t) == tag)
        {
            here.insert(id, entry.path().to_string_lossy().into_owned());
        }
    }
    here
}

/// Follows the named computers that answer the library by change, or stops: a shell in
/// the foreground follows them, so a change there shows here within a second or two, and
/// one in the background asks nothing. A loop that is waiting ends with its answer.
pub fn set_following(host: &Arc<Host>, on: bool) {
    let libs = &host.libraries;
    if libs.following.swap(on, Ordering::SeqCst) == on {
        return;
    }
    libs.follow_turn.fetch_add(1, Ordering::SeqCst);
    if on {
        // What changed while it was away, then a loop per computer.
        read(host, true);
    }
}

/// A follow loop for each named computer that answers by change and has none yet.
fn follow(host: &Arc<Host>) {
    let libs = &host.libraries;
    if !libs.following.load(Ordering::SeqCst) {
        return;
    }
    let turn = libs.follow_turn.load(Ordering::SeqCst);
    for c in libs.computers() {
        let base = c.base();
        let by_change = libs
            .kept_of(&base)
            .is_some_and(|k| !k.rev.is_empty() && k.id == c.id());
        if !by_change || !recover(&libs.followers).insert(base.clone()) {
            continue;
        }
        let host = host.clone();
        host.services.handle.clone().spawn(async move {
            let read_whole = follow_one(&host, &base, turn).await;
            recover(&host.libraries.followers).remove(&base);
            // Out of the followers first, so the read can start following it again.
            if read_whole {
                read(&host, true);
                return;
            }
            // Turned off and on again while this loop still waited on its answer: the new
            // turn found it running and started none, so it starts here.
            let libs = &host.libraries;
            if libs.following.load(Ordering::SeqCst)
                && libs.follow_turn.load(Ordering::SeqCst) != turn
            {
                follow(&host);
            }
        });
    }
}

/// Asks one computer for what changed, again as each answer lands, while following is on
/// and the computer is still named. An unchanged answer comes back after [`FOLLOW_WAIT`].
/// True when it ends for a whole read to take over: the computer answered with something
/// this way cannot take.
async fn follow_one(host: &Arc<Host>, base: &str, turn: u64) -> bool {
    let libs = &host.libraries;
    let mut failed = 0usize;
    loop {
        let still = libs.following.load(Ordering::SeqCst)
            && libs.follow_turn.load(Ordering::SeqCst) == turn;
        let Some(reach) = libs.reach_for(base).filter(|_| still) else {
            return false;
        };
        let Some(kept) = libs.kept_of(base).filter(|k| !k.rev.is_empty()) else {
            return false;
        };
        let (b, since) = (base.to_string(), kept.rev.clone());
        let asked = tokio::task::spawn_blocking(move || {
            reach.get(&b, &wire::library_query(Some(&since), FOLLOW_WAIT))
        })
        .await;
        let library = match asked {
            Ok(Ok(body)) => match crate::changes::decode(&body, SNAPSHOT_MAX) {
                Some(library) => Some(library),
                None => return true,
            },
            Ok(Err(e)) if !unreached(&e) => return true,
            _ => None,
        };
        let Some(library) = library else {
            let wait = FOLLOW_BACKOFF[failed.min(FOLLOW_BACKOFF.len() - 1)];
            failed += 1;
            tokio::time::sleep(wait).await;
            continue;
        };
        failed = 0;
        // A whole read may have kept a newer one while this answer was held: from that.
        let moved = libs.kept_of(base).is_none_or(|now| now.rev != kept.rev);
        if library.rev == kept.rev || moved {
            continue;
        }
        let full = library.full;
        let changed = full || !library.series.is_empty() || !library.gone.is_empty();
        let hello = wire::Hello {
            app: wire::APP.into(),
            api: wire::API_VERSION,
            version: String::new(),
            host: kept.name.clone(),
            now: 0,
            features: kept.features.clone(),
            key: String::new(),
            streaming_off: false,
            relayed: false,
            profile: None,
            limited: false,
            tickets: false,
            seal: String::new(),
        };
        let mut next = apply(Some(kept.clone()), library, &hello);
        next.id = kept.id.clone();
        next.features = kept.features.clone();
        next.read_at = anibeam_foundation::time::now_secs();
        let series = next.series.clone();
        let rev = next.rev.clone();
        libs.keep(host, base, next);
        if changed {
            lay_new(host, base, series, &rev).await;
        }
    }
}

/// Puts a followed computer's new series on the cards, and fetches the posters it lacks.
async fn lay_new(host: &Arc<Host>, base: &str, series: Vec<wire::Series>, rev: &str) {
    let libs = &host.libraries;
    let Some(index) = libs.number(base) else {
        return;
    };
    let Some(mut library) = libs.libraries().iter().find(|l| l.index == index).cloned() else {
        return;
    };
    let mut snapshot = wire::Snapshot {
        series,
        ..library.snapshot.clone()
    };
    if !library.features.iter().any(|f| f == wire::FEATURE_STREAM) {
        for e in snapshot
            .series
            .iter_mut()
            .flat_map(|s| s.episodes.iter_mut())
        {
            e.file = None;
            e.versions.clear();
        }
    }
    let tags: HashMap<u64, &str> = snapshot
        .series
        .iter()
        .filter(|s| overlay::holds(s))
        .filter_map(|s| Some((s.id, s.poster.as_deref()?)))
        .collect();
    let dir = poster_dir(&host.services.paths.cache_dir, base);
    let (posters, kept_bytes) = kept_posters(&dir, &tags).await;
    let mut wanted: Vec<(u64, String)> = tags
        .iter()
        .filter(|(id, _)| !posters.contains_key(id))
        .map(|(id, tag)| (*id, (*tag).to_string()))
        .collect();
    wanted.sort_unstable();
    library.snapshot = snapshot;
    library.posters = posters;
    {
        let mut read = recover(&libs.read);
        // A newer read landed while the posters were looked for: it stands.
        if libs.kept_of(base).is_none_or(|k| k.rev != rev) {
            return;
        }
        let mut next = (**read).clone();
        match next.iter_mut().find(|l| l.index == index) {
            Some(l) => *l = library,
            None => return,
        }
        *read = Arc::new(next);
    }
    let announcer = host.clone();
    let _ = tokio::task::spawn_blocking(move || announce(&announcer)).await;
    if !wanted.is_empty() {
        fetch_posters(
            host,
            index,
            Wanted {
                posters: wanted,
                kept_bytes,
            },
        );
    }
}

/// Keeps a call for a named computer that could not be reached, on disk too.
fn queue(host: &Arc<Host>, index: u16, what: Later) {
    let libs = &host.libraries;
    let Some(base) = libs.base(index) else {
        return;
    };
    let Some(c) = libs.computers().into_iter().find(|c| c.base() == base) else {
        return;
    };
    let now = anibeam_foundation::time::now_secs();
    {
        let mut queue = recover(&libs.queue);
        queue.push(Queued {
            host: c.id(),
            at: now,
            what,
        });
        if queue.len() > QUEUE_MAX {
            let over = queue.len() - QUEUE_MAX;
            queue.drain(..over);
        }
    }
    save_queue(host);
}

fn queue_path(host: &Host) -> PathBuf {
    kept::dir(&host.services.paths.cache_dir).join("queue.json")
}

pub fn save_queue(host: &Arc<Host>) {
    let host = host.clone();
    host.services.handle.clone().spawn_blocking(move || {
        let _saving = recover(&host.libraries.queue_saving);
        let queue = host.libraries.queued();
        let path = queue_path(&host);
        let _ = std::fs::create_dir_all(kept::dir(&host.services.paths.cache_dir));
        if let Ok(bytes) = serde_json::to_vec(&queue) {
            let _ = anibeam_foundation::atomic_file::write_private(&path, &bytes);
        }
    });
}

/// Reads the calls kept from before, once a process: after that the queue in memory is the
/// newer. Only those for a computer still named are taken.
pub fn load_queue(host: &Arc<Host>) {
    let libs = &host.libraries;
    if libs.queue_read.swap(true, Ordering::SeqCst) {
        return;
    }
    let Ok(bytes) = std::fs::read(queue_path(host)) else {
        return;
    };
    if let Ok(list) = serde_json::from_slice::<Vec<Queued>>(&bytes) {
        let ids: HashSet<String> = libs.computers().iter().map(|c| c.id()).collect();
        let mut queue = recover(&libs.queue);
        let newer = std::mem::take(&mut *queue);
        *queue = list.into_iter().filter(|q| ids.contains(&q.host)).collect();
        queue.extend(newer);
    }
}

/// Starts writing this device's own finishes back to the computers that hold the show
/// (#1919), once per core. Playback says an episode finished by clearing its resume point,
/// on the tick that crossed its end line or on the close.
pub fn listen(host: &Arc<Host>) {
    if host.libraries.listening.swap(true, Ordering::SeqCst) {
        return;
    }
    struct Finishes(std::sync::Weak<Host>);
    impl EventListener for Finishes {
        fn on_event(&self, event: Event) {
            let EventBody::ResumePointChanged {
                file,
                position: None,
            } = event.body
            else {
                return;
            };
            if overlay::split(file).is_some() {
                return;
            }
            if let Some(host) = self.0.upgrade() {
                // Off the bus: what follows reads the store
                let handle = host.services.handle.clone();
                handle.spawn_blocking(move || finished_here(&host, file));
            }
        }
    }
    host.services
        .bus
        .subscribe(Arc::new(Finishes(Arc::downgrade(host))));
}

/// An episode the player's button finished on this device alone, written back like one played
/// to its end (#2165): the computer finishes its own file of it and writes no tracker.
pub fn finished_by_hand(host: &Arc<Host>, series: u64, season: u32, episode: f64) {
    let file = host.services.store.read(|c| {
        Ok(c.query_row(
            "SELECT id FROM files WHERE series_id = ?1 AND kind = 'episode'
               AND COALESCE(season, 1) = ?2 AND number = ?3 LIMIT 1",
            rusqlite::params![series as i64, season, episode],
            |r| r.get::<_, i64>(0),
        )?)
    });
    if let Ok(file) = file {
        finished_here(host, file as u64);
    }
}

/// This device's own `file` finished, written back to each of the owner's named computers
/// that holds the same show: that computer finishes its own file of the episode. One that is
/// away gets it through the queue once it answers again.
fn finished_here(host: &Arc<Host>, file: u64) {
    if host.libraries.computers().is_empty() {
        return;
    }
    let owner = anibeam_foundation::trust::OWNER;
    // Only an episode the library counts: an extra completes without a row
    let finished = host
        .services
        .store
        .read(|c| {
            Ok(c.query_row(
                "SELECT f.series_id, f.episode_key, c.at, s.anilist_id, s.mal_id FROM files f
                 JOIN completed c ON c.series_id = f.series_id AND c.episode_key = f.episode_key
                     AND c.profile_id = ?2
                 JOIN series s ON s.id = f.series_id
                 WHERE f.id = ?1",
                rusqlite::params![file as i64, owner as i64],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)? as u64,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<i64>>(3)?.map(|v| v as u64),
                        r.get::<_, Option<i64>>(4)?.map(|v| v as u64),
                    ))
                },
            )?)
        })
        .ok();
    let Some((ours, key, at, anilist, mal)) = finished else {
        return;
    };
    // Named by the finish itself, so the same finish heard twice sends one id
    let once = {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hash);
        format!("done-{ours:x}-{at:x}-{:016x}", hash.finish())
    };
    for (index, series) in holders(host, anilist, mal) {
        let Some(theirs) = series
            .episodes
            .iter()
            .find(|e| e.key == key)
            .and_then(|e| e.file)
        else {
            continue;
        };
        // Closed as ended at its start: the computer finishes it, and neither counts a
        // view nor writes the trackers this device's own player already wrote
        hand_back(
            host,
            index,
            Later::Leave {
                file: theirs,
                position: 0.0,
                reason: CloseReason::Ended,
                once: Some(once.clone()),
            },
        );
    }
}

/// An episode of this device's own `series` marked watched, written back to each of the
/// owner's named computers that holds the same show (#1919), through the queue when away.
/// How many it went to.
pub fn marked_here(host: &Arc<Host>, series: u64, episode: f64, season: Option<u32>) -> usize {
    if host.libraries.computers().is_empty() {
        return 0;
    }
    let (anilist, mal) = ids_of(host, series);
    let holders = holders(host, anilist, mal);
    for (index, theirs) in &holders {
        let (index, theirs) = (*index, theirs);
        hand_back(
            host,
            index,
            Later::Mark {
                series: theirs.id,
                episode,
                season,
                once: Some(once_id()),
            },
        );
    }
    holders.len()
}

/// Whether another device's library is laid over this one's.
pub fn any(host: &Host) -> bool {
    !host.libraries.libraries().is_empty()
}

/// What setting `season` to `progress` changes on the other devices (#2165): for each of the
/// owner's that holds one, the episodes `page` drew the other way round. One the page did not
/// show as watched is never taken back there. Refused when no device that takes the change
/// holds any of them, this one included, so a tick is never lost without a word.
pub fn ticks(
    host: &Host,
    page: &SeriesDetail,
    season: u32,
    progress: u32,
) -> Result<Vec<(u16, Later)>, CoreError> {
    let past = f64::from(progress) + 1.0;
    let rows = page.episodes.iter();
    let changed: Vec<&Episode> = rows
        .filter(|e| e.season.unwrap_or(1) == season && e.number >= 1.0)
        .filter(|e| e.watched != (e.number < past))
        .collect();
    let at = anibeam_foundation::time::now_secs();
    let hosts = host.libraries.libraries();
    let mut out = Vec::new();
    for (library, theirs) in overlay::host_series(&page.card, &hosts) {
        if !library.own || !library.features.iter().any(|f| f == wire::FEATURE_KEEP) {
            continue;
        }
        let of = |watched: bool| -> Vec<f64> {
            let there = |n: f64| {
                let same = |e: &wire::Episode| e.season.unwrap_or(1) == season && e.number == n;
                theirs.episodes.iter().any(same)
            };
            let rows = changed.iter().filter(|e| e.watched != watched);
            let mut numbers: Vec<f64> = rows.map(|e| e.number).filter(|n| there(*n)).collect();
            numbers.dedup();
            numbers
        };
        let (watched, unwatched) = (of(true), of(false));
        if !(watched.is_empty() && unwatched.is_empty()) {
            let what = Later::Keep {
                series: theirs.id,
                season,
                watched,
                unwatched,
                at,
            };
            out.push((library.index, what));
        }
    }
    let here = |e: &&Episode| overlay::split(e.file).is_none() && e.file != 0;
    if out.is_empty() && !changed.iter().any(here) {
        let holder = changed.iter().find_map(|e| {
            let place = e.places.iter().find(|p| p.holder == Holder::Host)?;
            hosts.iter().find(|l| l.id == place.id)
        });
        if let Some(library) = holder {
            let device = library.name.clone().into();
            let (code, words) = match library.own {
                true => ("no-edits", "core-edit-not-taken"),
                false => ("not-yours", "core-edit-not-yours"),
            };
            let said = anibeam_contract::i18n::tr(words, &[("device", device)]);
            return Err(CoreError::service("host", code, said));
        }
    }
    Ok(out)
}

/// Sends what [`ticks`] read, once the count is kept here. The rows drawn from those devices
/// show it at once, so a second tick is read off what the first one did. A named computer that
/// is away gets it through the queue.
pub fn keep(host: &Arc<Host>, ticks: Vec<(u16, Later)>) {
    if ticks.is_empty() {
        return;
    }
    {
        let mut read = recover(&host.libraries.read);
        let mut next = (**read).clone();
        for (index, what) in &ticks {
            let Later::Keep {
                series,
                season,
                watched,
                unwatched,
                ..
            } = what
            else {
                continue;
            };
            let library = next.iter_mut().find(|l| l.index == *index);
            let shows = library.into_iter().flat_map(|l| &mut l.snapshot.series);
            let episodes = shows
                .filter(|s| s.id == *series)
                .flat_map(|s| &mut s.episodes);
            for e in episodes.filter(|e| e.season.unwrap_or(1) == *season) {
                if watched.contains(&e.number) || unwatched.contains(&e.number) {
                    e.finished = watched.contains(&e.number);
                    e.watched = e.finished;
                }
            }
        }
        *read = Arc::new(next);
    }
    for (index, what) in ticks {
        hand_back(host, index, what);
    }
    let host = host.clone();
    let handle = host.services.handle.clone();
    handle.spawn_blocking(move || announce(&host));
}

/// The AniList and MyAnimeList ids of a series here.
fn ids_of(host: &Host, series: u64) -> (Option<u64>, Option<u64>) {
    let ids = host.services.store.read(|c| {
        Ok(c.query_row(
            "SELECT anilist_id, mal_id FROM series WHERE id = ?1",
            [series as i64],
            |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?.map(|v| v as u64),
                    r.get::<_, Option<i64>>(1)?.map(|v| v as u64),
                ))
            },
        )?)
    });
    ids.unwrap_or_default()
}

/// The show these ids name in a host's library.
fn series_of(
    library: &HostLibrary,
    anilist: Option<u64>,
    mal: Option<u64>,
) -> Option<&wire::Series> {
    let same = |s: &&wire::Series| {
        (anilist.is_some() && s.anilist_id == anilist) || (mal.is_some() && s.mal_id == mal)
    };
    library.snapshot.series.iter().find(same)
}

/// The owner's named computers read now that hold the show these ids name, and their
/// series of it.
fn holders(host: &Host, anilist: Option<u64>, mal: Option<u64>) -> Vec<(u16, wire::Series)> {
    if anilist.is_none() && mal.is_none() {
        return Vec::new();
    }
    let named: HashSet<String> = host
        .libraries
        .computers()
        .iter()
        .map(Computer::id)
        .collect();
    host.libraries
        .libraries()
        .iter()
        .filter(|l| l.own && named.contains(&l.id))
        .filter_map(|l| {
            let series = series_of(l, anilist, mal)?;
            Some((l.index, series.clone()))
        })
        .collect()
}

/// Sends a call made here to a computer now, and keeps it for when that computer answers
/// again when it is away or too slow to say whether it took it.
fn hand_back(host: &Arc<Host>, index: u16, what: Later) {
    let host = host.clone();
    host.services.handle.clone().spawn(async move {
        match deliver(&host, index, &what).await {
            Err(e) if unreached(&e) || (late(&e) && what.repeats(&host, index)) => {
                queue(&host, index, what)
            }
            Err(e) => tracing::debug!("host libraries: a write back to host {index}: {e}"),
            // The rows here were drawn ahead of it
            Ok(()) if matches!(what, Later::Keep { .. }) => read(&host, true),
            Ok(()) => {}
        }
    });
}

/// One kept call carried out on a computer.
async fn deliver(host: &Arc<Host>, index: u16, what: &Later) -> Result<(), CoreError> {
    let once = what.once();
    let call = match what {
        Later::Mark {
            series,
            episode,
            season,
            ..
        } => Call::MarkEpisode {
            series: *series,
            episode: *episode,
            season: *season,
        },
        Later::Keep {
            series,
            season,
            watched,
            unwatched,
            at,
        } => Call::KeepEpisodes {
            series: *series,
            season: *season,
            watched: watched.clone(),
            unwatched: unwatched.clone(),
            at: *at,
        },
        Later::Leave {
            file,
            position,
            reason,
            ..
        } => return leave(host, index, *file, *position, *reason, once).await,
    };
    post_once(host, index, &call, once, CALL_FOR)
        .await
        .map(|_| ())
}

/// Sends a computer that just answered the calls kept for it, in order, and forgets each
/// one it took. One that fails again stays for the next time; one a month old goes.
fn send_queued(host: &Arc<Host>, found: &Found) {
    let now = anibeam_foundation::time::now_secs();
    let Some(index) = host.libraries.number(&found.base) else {
        return;
    };
    // Taken out while they are sent, so a read that ends meanwhile sends none of them again.
    let mine: Vec<Queued> = {
        let mut queue = recover(&host.libraries.queue);
        let before = queue.len();
        queue.retain(|q| now - q.at < QUEUED_FOR);
        let (mine, rest): (Vec<Queued>, Vec<Queued>) = std::mem::take(&mut *queue)
            .into_iter()
            .partition(|q| q.host == found.id);
        *queue = rest;
        if mine.is_empty() {
            if queue.len() != before {
                drop(queue);
                save_queue(host);
            }
            return;
        }
        mine
    };
    let host = host.clone();
    host.services.handle.clone().spawn(async move {
        let mut left = mine.into_iter();
        while let Some(q) = left.next() {
            if let Err(e) = deliver(&host, index, &q.what).await {
                tracing::debug!("host libraries: a kept call for {}: {e}", q.host);
                // Refused, or taken too late to say and not safe to send twice
                if !(unreached(&e) || (late(&e) && q.what.repeats(&host, index))) {
                    continue;
                }
                // Back in front, in order, for the next time it answers.
                let mut queue = recover(&host.libraries.queue);
                let back: Vec<Queued> = std::iter::once(q).chain(left).collect();
                queue.splice(0..0, back);
                break;
            }
        }
        save_queue(&host);
    });
}

/// Opens a host's file and closes it at `position`: what a close that could not be sent
/// does later. With `once`, a computer that took this close already answers the open with
/// `Ok` and opens nothing.
async fn leave(
    host: &Arc<Host>,
    index: u16,
    file: u64,
    position: f64,
    reason: CloseReason,
    once: Option<&str>,
) -> Result<(), CoreError> {
    let session = match post_once(host, index, &Call::OpenPlayback { file }, once, CALL_FOR).await?
    {
        Reply::Playback { session } => session,
        Reply::Ok if once.is_some() => return Ok(()),
        _ => return Err(CoreError::internal("the playback reply was not one")),
    };
    let close = Call::ClosePlayback {
        session: session.session,
        position,
        reason,
    };
    post_once(host, index, &close, once, CALL_FOR)
        .await
        .map(|_| ())
}

/// The forwarded sessions whose file is remembered at most, for a close kept for later.
const SESSIONS_KEPT: usize = 64;

/// The error of a call the computer did not answer in time: it may have taken it.
const LATE: &str = "late";

/// Whether an error says the computer was not reached, rather than that it refused or
/// answered [`LATE`].
fn unreached(e: &CoreError) -> bool {
    matches!(e, CoreError::Service { code, .. } if code == "unreachable")
}

/// Whether an error says the computer took too long to answer: it may have taken the call.
fn late(e: &CoreError) -> bool {
    matches!(e, CoreError::Service { code, .. } if code == LATE)
}

/// Whether the computer this core numbered `index` counts a call once by its id
/// (`wire::FEATURE_ONCE`), so one that only timed out may go again.
fn takes_once(host: &Host, index: u16) -> bool {
    host.libraries
        .libraries()
        .iter()
        .find(|l| l.index == index)
        .is_some_and(|l| l.features.iter().any(|f| f == wire::FEATURE_ONCE))
}

/// Whether a call sent under an id that failed this way goes again later: one not
/// reached, or one that timed out on a computer that counts it once.
fn again(host: &Host, index: u16, e: &CoreError) -> bool {
    unreached(e) || (late(e) && takes_once(host, index))
}

/// The computers the shell named, as hosts to read. Only a paired one is the owner's to send
/// to: its key proves it is the same device.
fn named(libs: &Libraries) -> Vec<Found> {
    libs.computers()
        .iter()
        .map(|c| Found {
            base: c.base(),
            id: c.id(),
            own: !c.key.is_empty(),
        })
        .collect()
}

/// Whether two reads show the same: the same hosts holding the same series.
fn same(a: &[HostLibrary], b: &[HostLibrary]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.index == b.index
                && a.id == b.id
                && a.own == b.own
                && a.name == b.name
                && a.features == b.features
                && a.snapshot.series == b.snapshot.series
                && a.posters == b.posters
        })
}

/// Tells the shells which cards changed: every card a host's place is on now or was on
/// before, and the host's own cards that are gone.
fn announce(host: &Arc<Host>) {
    let cards = match anibeam_library::reads::all_cards(&host.library) {
        Ok(cards) => cards,
        Err(e) => {
            tracing::debug!("host libraries: the cards could not be read: {e}");
            return;
        }
    };
    let now: HashSet<u64> = cards
        .iter()
        .filter(|c| c.places.iter().any(|p| p.holder == Holder::Host))
        .map(|c| c.id)
        .collect();
    let before = std::mem::replace(&mut *recover(&host.libraries.shown), now.clone());
    let all: HashSet<u64> = cards.iter().map(|c| c.id).collect();
    let changed: Vec<SeriesCard> = cards
        .into_iter()
        .filter(|c| now.contains(&c.id) || before.contains(&c.id))
        .collect();
    let gone: Vec<u64> = before
        .iter()
        .copied()
        .filter(|id| !all.contains(id))
        .collect();
    let bus = &host.services.bus;
    if !changed.is_empty() {
        bus.debug(
            Stage::Library,
            "series changed by a host's library",
            EventBody::SeriesChanged { series: changed },
        );
    }
    if !gone.is_empty() {
        bus.debug(
            Stage::Library,
            "series gone with a host's library",
            EventBody::SeriesRemoved { ids: gone },
        );
    }
}

/// A host to read: its base URL, its stable id, and whether it is the owner's own.
#[derive(Clone, Debug, PartialEq)]
struct Found {
    base: String,
    id: String,
    own: bool,
}

/// The device the tailnet has at a base URL. Who it is and whose is what Tailscale says of
/// the address, never what the device says of itself. None for an address of no peer.
fn at(tailnet: &trust::Tailnet, base: String) -> Option<Found> {
    let ip = base
        .strip_prefix("http://")?
        .parse::<std::net::SocketAddr>()
        .ok()?
        .ip();
    let peer = tailnet.peer(trust::canonical(ip))?;
    Some(Found {
        id: peer.id.clone(),
        // A machine that cannot say whose it is has no devices of the same person.
        own: tailnet.me_user.is_some() && trust::whose(tailnet, Some(peer)) == Asker::Owner,
        base,
    })
}

/// Every trusted Anibeam on the tailnet that answers its hello.
async fn discover(host: &Arc<Host>) -> Vec<Found> {
    let reader = host.clone();
    let asked = tokio::task::spawn_blocking(move || {
        let tailnet = reader.tailnet(false)?;
        let asked = crate::peers::candidates(&tailnet, &reader.switched_off(), wire::DEFAULT_PORT);
        Some((tailnet, asked))
    })
    .await
    .ok()
    .flatten();
    let Some((tailnet, asked)) = asked else {
        return Vec::new();
    };
    crate::peers::find(asked)
        .await
        .into_iter()
        .filter_map(|h| at(&tailnet, h.url))
        .collect()
}

/// Reads one GET's body, up to `max` bytes. Not a 200 is an error.
async fn fetch(
    http: &reqwest::Client,
    url: &str,
    max: usize,
) -> Result<(Vec<u8>, Option<String>), CoreError> {
    let unreachable = |e: reqwest::Error| CoreError::internal(anibeam_net::error_shown(e));
    let mut answer = http.get(url).send().await.map_err(unreachable)?;
    if !answer.status().is_success() {
        return Err(CoreError::internal(format!(
            "{url} answered {}",
            answer.status()
        )));
    }
    let kind = answer
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(unreachable)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > max {
            return Err(CoreError::internal(format!("{url}: too big")));
        }
    }
    Ok((bytes, kind))
}

/// How a request reaches one host: as anyone on the tailnet, or through the shell's client
/// for a computer it named.
#[derive(Clone)]
pub(crate) enum Way {
    Plain(reqwest::Client),
    Shell(Arc<dyn Reach>),
}

impl Way {
    /// The shell's client for a named computer, else `plain`.
    pub(crate) fn to(
        host: &Libraries,
        base: &str,
        plain: impl FnOnce() -> Result<reqwest::Client, CoreError>,
    ) -> Result<Way, CoreError> {
        Ok(match host.reach_for(base) {
            Some(reach) => Way::Shell(reach),
            None => Way::Plain(plain()?),
        })
    }

    /// A series' poster, of up to `max` bytes, and what it says it is.
    async fn poster(
        &self,
        base: &str,
        series: u64,
        width: u32,
        max: usize,
    ) -> Result<(Vec<u8>, Option<String>), CoreError> {
        let Way::Shell(reach) = self else {
            let path = match width {
                0 => wire::poster_path(series),
                w => wire::poster_sized_path(series, w),
            };
            return self.get(base, &path, max).await;
        };
        let (reach, base) = (reach.clone(), base.to_string());
        let body = tokio::task::spawn_blocking(move || reach.poster(&base, series, width))
            .await
            .map_err(|e| CoreError::internal(format!("host read: {e}")))??;
        if body.len() > max {
            return Err(CoreError::internal("too big"));
        }
        Ok((body, None))
    }

    /// A picture a show's page names, of up to `max` bytes.
    pub(crate) async fn picture(
        &self,
        base: &str,
        name: &str,
        max: usize,
    ) -> Result<Vec<u8>, CoreError> {
        let Way::Shell(reach) = self else {
            let (body, _) = self.get(base, &wire::picture_path(name), max).await?;
            return Ok(body);
        };
        let (reach, base, name) = (reach.clone(), base.to_string(), name.to_string());
        let body = tokio::task::spawn_blocking(move || reach.picture(&base, &name))
            .await
            .map_err(|e| CoreError::internal(format!("host read: {e}")))??;
        if body.len() > max {
            return Err(CoreError::internal("too big"));
        }
        Ok(body)
    }

    /// A `GET` that answered 200, its body and what it says it is.
    async fn get(
        &self,
        base: &str,
        path: &str,
        max: usize,
    ) -> Result<(Vec<u8>, Option<String>), CoreError> {
        match self {
            Way::Plain(http) => fetch(http, &format!("{base}{path}"), max).await,
            Way::Shell(reach) => {
                let (reach, base, path) = (reach.clone(), base.to_string(), path.to_string());
                let body = tokio::task::spawn_blocking(move || reach.get(&base, &path))
                    .await
                    .map_err(|e| CoreError::internal(format!("host read: {e}")))??;
                if body.len() > max {
                    return Err(CoreError::internal("too big"));
                }
                Ok((body, None))
            }
        }
    }
}

/// The posters one read of a host still wants, and the room its folder has left.
#[derive(Default)]
struct Wanted {
    posters: Vec<(u64, String)>,
    kept_bytes: u64,
}

/// One host's library with the posters already here, and the posters it still wants;
/// None when what answers is not an Anibeam.
async fn read_one(
    host: &Arc<Host>,
    found: &Found,
) -> Result<Option<(HostLibrary, Wanted)>, CoreError> {
    let base = found.base.as_str();
    let answer = match host.libraries.reach_for(base) {
        Some(reach) => {
            let read = read_named(host, reach, found).await;
            host.libraries.saw(base, &read);
            read
        }
        None => read_plain(base).await,
    };
    let Some((hello, snapshot)) = answer? else {
        return Ok(None);
    };
    library_of(host, found, &hello.host, &hello.features, snapshot)
        .await
        .map(Some)
}

/// One host's library out of what it said, with the posters already here, and the posters
/// it still wants. None when this core has no number left for it.
async fn library_of(
    host: &Arc<Host>,
    found: &Found,
    name: &str,
    features: &[String],
    mut snapshot: wire::Snapshot,
) -> Result<(HostLibrary, Wanted), CoreError> {
    let base = found.base.as_str();
    let index = host
        .libraries
        .number(base)
        .ok_or_else(|| CoreError::internal("no number left for another host"))?;
    // A host that does not stream shows where its episodes are, and none of them plays.
    if !features.iter().any(|f| f == wire::FEATURE_STREAM) {
        for e in snapshot
            .series
            .iter_mut()
            .flat_map(|s| s.episodes.iter_mut())
        {
            e.file = None;
            e.versions.clear();
        }
    }
    // Only a series that holds something shows, so only its poster is kept or fetched.
    let tags: HashMap<u64, &str> = snapshot
        .series
        .iter()
        .filter(|s| overlay::holds(s))
        .filter_map(|s| Some((s.id, s.poster.as_deref()?)))
        .collect();
    let dir = poster_dir(&host.services.paths.cache_dir, base);
    let (posters, kept_bytes) = kept_posters(&dir, &tags).await;
    let mut wanted: Vec<(u64, String)> = tags
        .iter()
        .filter(|(id, _)| !posters.contains_key(id))
        .map(|(id, tag)| (*id, (*tag).to_string()))
        .collect();
    wanted.sort_unstable();
    let name = if name.is_empty() {
        snapshot.host.clone()
    } else {
        name.to_string()
    };
    Ok((
        HostLibrary {
            index,
            id: found.id.clone(),
            own: found.own,
            name,
            snapshot,
            posters,
            features: features.to_vec(),
        },
        Wanted {
            posters: wanted,
            kept_bytes,
        },
    ))
}

/// A hello and a snapshot over the tailnet, as anyone there may ask; None when what
/// answers is not an Anibeam this core reads.
async fn read_plain(base: &str) -> Result<Option<(wire::Hello, wire::Snapshot)>, CoreError> {
    let http = anibeam_net::lan_client(READ_FOR)?;
    let (body, _) = fetch(&http, &format!("{base}{}", wire::HELLO), 64 * 1024).await?;
    let Ok(hello) = serde_json::from_slice::<wire::Hello>(&body) else {
        return Ok(None);
    };
    if !readable(&hello) {
        return Ok(None);
    }
    let (body, _) = fetch(&http, &format!("{base}{}", wire::SNAPSHOT), SNAPSHOT_MAX).await?;
    let snapshot: wire::Snapshot = serde_json::from_slice(&body)
        .map_err(|e| CoreError::internal(format!("{base}: the snapshot: {e}")))?;
    Ok(Some((hello, snapshot)))
}

/// The same through the shell's client, for a computer it named: only what changed since
/// the read kept for it where it answers the library by change, the whole snapshot from
/// one older than that. What it holds now is kept, on disk too.
async fn read_named(
    host: &Arc<Host>,
    reach: Arc<dyn Reach>,
    found: &Found,
) -> Result<Option<(wire::Hello, wire::Snapshot)>, CoreError> {
    let base = found.base.clone();
    let prior = host.libraries.kept_of(&base).filter(|k| k.id == found.id);
    let (hello, kept) = tokio::task::spawn_blocking(move || {
        let hello = reach.hello(&base)?;
        if !readable(&hello) {
            return Ok::<_, CoreError>((hello, None));
        }
        let by_change = hello.features.iter().any(|f| f == wire::FEATURE_LIBRARY);
        let since = prior
            .as_ref()
            .map(|k| k.rev.as_str())
            .filter(|r| !r.is_empty());
        let changed = if by_change {
            // An answer that does not read is followed by the whole snapshot, and so is one
            // that failed though the computer answered: the client may take less in one
            // answer than it holds.
            match reach.get(&base, &wire::library_query(since, 0)) {
                Ok(body) => crate::changes::decode(&body, SNAPSHOT_MAX),
                Err(e) if unreached(&e) => return Err(e),
                Err(_) => None,
            }
        } else {
            None
        };
        let kept = match changed {
            Some(library) => apply(prior, library, &hello),
            None => {
                let snapshot = reach.snapshot(&base)?;
                Kept {
                    rev: String::new(),
                    series: snapshot.series,
                    ..Kept::default()
                }
            }
        };
        Ok((hello, Some(kept)))
    })
    .await
    .map_err(|e| CoreError::internal(format!("host read: {e}")))??;
    let Some(mut kept) = kept else {
        return Ok(None);
    };
    kept.id = found.id.clone();
    kept.name = hello.host.clone();
    kept.features = hello.features.clone();
    kept.read_at = anibeam_foundation::time::now_secs();
    let snapshot = wire::Snapshot {
        api: hello.api,
        host: hello.host.clone(),
        version: hello.version.clone(),
        generated_at: kept.read_at,
        series: kept.series.clone(),
        ..wire::Snapshot::default()
    };
    host.libraries.keep(host, &found.base, kept);
    Ok(Some((hello, snapshot)))
}

/// What a computer holds now: the read kept for it with a change list laid on, or the
/// change list alone when it is the whole library.
fn apply(prior: Option<Kept>, library: wire::Library, hello: &wire::Hello) -> Kept {
    let mut series: Vec<wire::Series> = match prior {
        Some(k) if !library.full => k.series,
        _ => Vec::new(),
    };
    let gone: HashSet<u64> = library.gone.iter().copied().collect();
    let mut changed: HashMap<u64, wire::Series> = library
        .series
        .into_iter()
        .map(|mut s| {
            for e in &mut s.episodes {
                wire::fill_episode(e);
            }
            (s.id, s)
        })
        .collect();
    series.retain(|s| !gone.contains(&s.id));
    for s in &mut series {
        if let Some(new) = changed.remove(&s.id) {
            *s = new;
        }
    }
    series.extend(changed.into_values());
    series.sort_by_key(|s| s.id);
    Kept {
        rev: library.rev,
        name: hello.host.clone(),
        series,
        ..Kept::default()
    }
}

/// Whether a hello is an Anibeam whose snapshot this core reads.
fn readable(hello: &wire::Hello) -> bool {
    hello.app == wire::APP && hello.api <= wire::API_VERSION
}

impl Libraries {
    /// The read kept for a named computer, from memory or else from disk.
    fn kept_of(&self, base: &str) -> Option<Kept> {
        recover(&self.kept).get(base).cloned()
    }

    /// Keeps what a named computer holds now, writing it to disk when it changed.
    fn keep(&self, host: &Arc<Host>, base: &str, kept: Kept) {
        let same = {
            let mut all = recover(&self.kept);
            let same = all
                .get(base)
                .is_some_and(|k| k.rev == kept.rev && k.series == kept.series && k.id == kept.id);
            all.insert(base.to_string(), kept);
            same
        };
        if same {
            return;
        }
        let (host, base) = (host.clone(), base.to_string());
        // Off the caller's thread: a few hundred kilobytes, written on every change. Each
        // write takes what is kept by then, so two in a row never leave the older one.
        host.services.handle.clone().spawn_blocking(move || {
            let Some(latest) = host.libraries.kept_of(&base) else {
                return;
            };
            let path = kept::path(&host.services.paths.cache_dir, &base);
            if let Err(e) = kept::save(&path, &latest) {
                tracing::debug!("host libraries: keeping {}: {e}", path.display());
            }
        });
    }

    /// Keeps how one read of a named computer went.
    fn saw(&self, base: &str, read: &Result<Option<(wire::Hello, wire::Snapshot)>, CoreError>) {
        let now = anibeam_foundation::time::now_secs();
        let mut seen = recover(&self.seen);
        let Some(one) = seen.get_mut(base) else {
            return;
        };
        one.checked_at = now;
        match read {
            Ok(Some((hello, snapshot))) => {
                let held = snapshot.series.iter().filter(|s| overlay::holds(s));
                let (series, episodes) = held.fold((0u32, 0u32), |(n, e), s| {
                    (n + 1, e.saturating_add(s.episodes.len() as u32))
                });
                one.online = true;
                one.pair_first = false;
                one.answered_at = now;
                one.name = if hello.host.is_empty() {
                    snapshot.host.clone()
                } else {
                    hello.host.clone()
                };
                one.version = hello.version.clone();
                one.series = series;
                one.episodes = episodes;
                one.error = None;
            }
            Ok(None) => {
                one.online = false;
                one.pair_first = false;
                one.error = None;
            }
            Err(e) => {
                one.online = false;
                one.pair_first =
                    matches!(e, CoreError::Service { code, .. } if code == reach::PAIR_FIRST);
                one.error = Some(e.to_string());
            }
        }
    }
}

/// Where one host's posters are kept: a folder per host, named for its address.
fn poster_dir(cache: &str, base: &str) -> PathBuf {
    let name: String = base
        .trim_start_matches("http://")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    hosts_dir(cache).join(name)
}

fn hosts_dir(cache: &str) -> PathBuf {
    Path::new(cache).join("hosts")
}

/// A short, stable name for a poster tag.
fn tag_name(tag: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in tag.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The id and tag name a poster's file is named for: `<id>-<tag name>.<ext>`.
fn poster_name(name: &str) -> Option<(u64, &str)> {
    let (id, rest) = name.split_once('-')?;
    let (tag, ext) = rest.split_once('.')?;
    (ext != "part").then_some(())?;
    Some((id.parse().ok()?, tag))
}

/// The posters in one host's folder that are still the poster of a series it holds, and
/// the bytes they take. Every other file goes: a poster half written by a stop, an older
/// poster of a series, the poster of a series the host no longer holds.
async fn kept_posters(dir: &Path, tags: &HashMap<u64, &str>) -> (HashMap<u64, String>, u64) {
    let mut kept = HashMap::new();
    let mut bytes = 0;
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        return (kept, bytes);
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().into_owned();
        let current = poster_name(&name).is_some_and(|(id, tag)| {
            tags.get(&id).is_some_and(|t| tag_name(t) == tag) && !kept.contains_key(&id)
        });
        if !current {
            let _ = tokio::fs::remove_file(entry.path()).await;
            continue;
        }
        if let Some((id, _)) = poster_name(&name) {
            bytes += entry.metadata().await.map(|m| m.len()).unwrap_or(0);
            kept.insert(id, entry.path().to_string_lossy().into_owned());
        }
    }
    (kept, bytes)
}

/// Fetches one host's missing posters on a worker, a few at a time and no more than its
/// folder has room for, then tells the cards they are here.
fn fetch_posters(host: &Arc<Host>, index: u16, want: Wanted) {
    if !recover(&host.libraries.fetching).insert(index) {
        return;
    }
    let host = host.clone();
    let handle = host.services.handle.clone();
    handle.spawn(async move {
        let got = posters(&host, index, want).await;
        recover(&host.libraries.fetching).remove(&index);
        if got.is_empty() {
            return;
        }
        {
            let mut read = recover(&host.libraries.read);
            let mut next = (**read).clone();
            let Some(library) = next.iter_mut().find(|l| l.index == index) else {
                return;
            };
            library.posters.extend(got);
            *read = Arc::new(next);
        }
        let _ = tokio::task::spawn_blocking(move || announce(&host)).await;
    });
}

/// The posters one host still wants, fetched `POSTERS_AT_ONCE` at a time, by series id.
async fn posters(host: &Arc<Host>, index: u16, want: Wanted) -> HashMap<u64, String> {
    let mut got = HashMap::new();
    let Some(base) = host.libraries.base(index) else {
        return got;
    };
    let Ok(way) = Way::to(&host.libraries, &base, || anibeam_net::lan_client(READ_FOR)) else {
        return got;
    };
    let width = host.libraries.poster_width.load(Ordering::SeqCst);
    let dir = poster_dir(&host.services.paths.cache_dir, &base);
    if tokio::fs::create_dir_all(&dir).await.is_err() {
        return got;
    }
    let room = Arc::new(Mutex::new(
        POSTERS_MAX_BYTES.saturating_sub(want.kept_bytes),
    ));
    let gate = Arc::new(tokio::sync::Semaphore::new(POSTERS_AT_ONCE));
    let mut set = tokio::task::JoinSet::new();
    let mut take = |done: Result<Option<(u64, PathBuf)>, tokio::task::JoinError>| {
        if let Ok(Some((id, path))) = done {
            got.insert(id, path.to_string_lossy().into_owned());
        }
    };
    for (id, tag) in want.posters {
        let Ok(permit) = gate.clone().acquire_owned().await else {
            break;
        };
        while let Some(done) = set.try_join_next() {
            take(done);
        }
        if *recover(&room) == 0 {
            break;
        }
        let (way, base, dir, room) = (way.clone(), base.clone(), dir.clone(), room.clone());
        set.spawn(async move {
            let _permit = permit;
            match poster(&way, width, &base, &dir, &room, id, &tag).await {
                Ok(path) => Some((id, path)),
                Err(e) => {
                    tracing::debug!("host libraries: a poster from {base}: {e}");
                    None
                }
            }
        });
    }
    while let Some(done) = set.join_next().await {
        take(done);
    }
    got
}

/// Fetches one series' poster into the host's folder, as `<id>-<tag name>.<ext>`, if the
/// folder has room for it.
async fn poster(
    way: &Way,
    width: u32,
    base: &str,
    dir: &Path,
    room: &Mutex<u64>,
    id: u64,
    tag: &str,
) -> Result<PathBuf, CoreError> {
    let io = |e: std::io::Error| CoreError::internal(format!("poster: {e}"));
    let left = usize::try_from(*recover(room)).unwrap_or(usize::MAX);
    let (bytes, kind) = way.poster(base, id, width, POSTER_MAX.min(left)).await?;
    // The shell's client says nothing of the kind: the first bytes do.
    let kind =
        kind.or_else(|| Some(crate::server::content_type(Path::new(""), &bytes).to_string()));
    {
        let mut room = recover(room);
        let len = bytes.len() as u64;
        if len > *room {
            *room = 0;
            return Err(CoreError::internal("the poster folder is full"));
        }
        *room -= len;
    }
    let ext = match kind.as_deref() {
        Some(k) if k.contains("png") => "png",
        Some(k) if k.contains("webp") => "webp",
        _ => "jpg",
    };
    let stem = format!("{id}-{}", tag_name(tag));
    let path = dir.join(format!("{stem}.{ext}"));
    // Written beside and moved in, so a poster read halfway is never shown.
    let part = dir.join(format!("{stem}.part"));
    tokio::fs::write(&part, &bytes).await.map_err(io)?;
    tokio::fs::rename(&part, &path).await.map_err(io)?;
    Ok(path)
}

/// Takes away the poster folders of addresses that answered no read for a month: a host
/// that moved, or one gone for good. The folders of the hosts just read stay.
async fn forget_old_posters(cache: &str, read: &[PathBuf]) {
    let Ok(mut entries) = tokio::fs::read_dir(hosts_dir(cache)).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if read.contains(&path) {
            continue;
        }
        let old = entry
            .metadata()
            .await
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age > POSTERS_UNUSED_FOR);
        if old {
            let _ = tokio::fs::remove_dir_all(&path).await;
        }
    }
}

/// The playback calls that name what a host holds, answered by that host. None for any
/// other call, which the core answers itself.
pub fn route(host: &Arc<Host>, call: &Call) -> Option<Result<Reply, CoreError>> {
    let remote = |id: u64| overlay::split(id);
    match call {
        Call::OpenPlayback { file } => {
            let (index, file) = remote(*file)?;
            Some(open(host, index, file))
        }
        Call::Tick {
            session,
            position,
            paused,
        } => {
            let (index, session) = remote(*session)?;
            // Every second, so never waited on: one on its way at a time, the next one
            // that comes while it is dropped.
            if recover(&host.libraries.ticking).insert(index) {
                let call = Call::Tick {
                    session,
                    position: *position,
                    paused: *paused,
                };
                send(host, index, call, |host, index, _| {
                    recover(&host.libraries.ticking).remove(&index);
                });
            }
            Some(Ok(Reply::Ok))
        }
        Call::ClosePlayback {
            session,
            position,
            reason,
        } => {
            let (index, session) = remote(*session)?;
            let call = Call::ClosePlayback {
                session,
                position: *position,
                reason: *reason,
            };
            // Nothing waits on the close: a host gone to sleep must not hold the window,
            // and the host keeps the last tick's place if this one never arrives. A named
            // computer that is not reached, or took too long to answer, gets the close once
            // it answers again, under the same id, so one that took it already counts it
            // once (#1919).
            let file = recover(&host.libraries.sessions).remove(&(index, session));
            let (position, reason) = (*position, *reason);
            let once = once_id();
            send_once(
                host,
                index,
                call,
                Some(once.clone()),
                move |host, index, sent| {
                    if matches!(&sent, Err(e) if again(host, index, e))
                        && let Some(file) = file
                    {
                        queue(
                            host,
                            index,
                            Later::Leave {
                                file,
                                position,
                                reason,
                                once: Some(once),
                            },
                        );
                    }
                },
            );
            Some(Ok(Reply::Ok))
        }
        Call::ReportChapters {
            session,
            chapters,
            duration,
        } => {
            let (index, theirs) = remote(*session)?;
            let ours = *session;
            let call = Call::ReportChapters {
                session: theirs,
                chapters: chapters.clone(),
                duration: *duration,
            };
            // The host's job is the host's: nothing here to follow.
            send(host, index, call, move |host, index, sent| {
                if sent.is_ok() {
                    skip_later(host, index, theirs, ours);
                }
            });
            Some(Ok(Reply::Ok))
        }
        Call::SetTrackChoice {
            series,
            audio,
            subtitle,
        } => {
            let (index, series) = remote(*series)?;
            let call = Call::SetTrackChoice {
                series,
                audio: audio.clone(),
                subtitle: subtitle.clone(),
            };
            send(host, index, call, |_, _, _| {});
            Some(Ok(Reply::Ok))
        }
        Call::MarkEpisode {
            series,
            episode,
            season,
        } => {
            let ours = *series;
            let (index, series) = remote(*series)?;
            let call = Call::MarkEpisode {
                series,
                episode: *episode,
                season: *season,
            };
            // The host's job runs on the host, so its number means nothing here: the
            // mark went over, and that is the answer. A named computer that is not reached,
            // or took too long to answer, gets it once it answers again, under the same id
            // (#1919).
            let once = once_id();
            Some(match forward_once(host, index, &call, Some(&once)) {
                Err(e)
                    if again(host, index, &e)
                        && host.libraries.reach_for_index(index).is_some() =>
                {
                    queue(
                        host,
                        index,
                        Later::Mark {
                            series,
                            episode: *episode,
                            season: *season,
                            once: Some(once),
                        },
                    );
                    Ok(Reply::Ok)
                }
                other => other.map(|_| {
                    // Its page shows the mark at once (#1979).
                    crate::edits::marked(host, index, ours);
                    Reply::Ok
                }),
            })
        }
        // A show's page and its edits (#1979)
        _ => crate::edits::route(host, call),
    }
}

/// Whether a call names something a host holds, so this core would hand it on. A call
/// that came in over the host API never is: a guest on this device must not reach
/// through it to a host it reads, and a host is never asked to hand a call on again.
pub fn names_a_host(call: &Call) -> bool {
    let id = match call {
        Call::OpenPlayback { file } => *file,
        Call::Tick { session, .. }
        | Call::ClosePlayback { session, .. }
        | Call::ReportChapters { session, .. } => *session,
        Call::SetTrackChoice { series, .. } | Call::MarkEpisode { series, .. } => *series,
        _ => return crate::edits::names_a_host(call),
    };
    overlay::split(id).is_some()
}

/// Sends one call to the host this core numbered `index` and waits for its reply, for the
/// calls the player waits on.
fn forward(host: &Arc<Host>, index: u16, call: &Call) -> Result<Reply, CoreError> {
    forward_once(host, index, call, None)
}

/// [`forward`] under an id the computer counts it once by.
fn forward_once(
    host: &Arc<Host>,
    index: u16,
    call: &Call,
    once: Option<&str>,
) -> Result<Reply, CoreError> {
    let services = &host.services;
    blocking(|| {
        services
            .handle
            .block_on(post_once(host, index, call, once, CALL_FOR))
    })
}

/// Sends one call on without waiting, and calls `then` with how it went.
fn send(
    host: &Arc<Host>,
    index: u16,
    call: Call,
    then: impl FnOnce(&Arc<Host>, u16, Result<(), CoreError>) + Send + 'static,
) {
    send_once(host, index, call, None, then);
}

/// [`send`] under an id the computer counts it once by.
fn send_once(
    host: &Arc<Host>,
    index: u16,
    call: Call,
    once: Option<String>,
    then: impl FnOnce(&Arc<Host>, u16, Result<(), CoreError>) + Send + 'static,
) {
    let host = host.clone();
    let handle = host.services.handle.clone();
    handle.spawn(async move {
        let sent = post_once(&host, index, &call, once.as_deref(), SEND_FOR).await;
        if let Err(e) = &sent {
            tracing::debug!("host libraries: {} to host {index}: {e}", call.name());
        }
        then(&host, index, sent.map(|_| ()));
    });
}

/// One call to a host's call route, and its reply. A refusal comes back as the host's
/// own error where it sends one.
pub(crate) async fn post(
    host: &Host,
    index: u16,
    call: &Call,
    wait: Duration,
) -> Result<Reply, CoreError> {
    post_once(host, index, call, None, wait).await
}

/// [`post`] under an id the computer counts it once by (`wire::call_once_path`).
async fn post_once(
    host: &Host,
    index: u16,
    call: &Call,
    once: Option<&str>,
    wait: Duration,
) -> Result<Reply, CoreError> {
    post_path(host, index, call, wire::call_path(once, false), wait).await
}

/// [`post`] to the call route at `path` ([`wire::call_path`]).
pub(crate) async fn post_path(
    host: &Host,
    index: u16,
    call: &Call,
    path: String,
    wait: Duration,
) -> Result<Reply, CoreError> {
    let base = host.libraries.base(index).ok_or_else(|| gone(index))?;
    if let Some(reach) = host.libraries.reach_for(&base) {
        return post_through(reach, index, base, path, call, wait).await;
    }
    let url = format!("{base}{path}");
    let http = host.libraries.http()?;
    let answer = http
        .post(&url)
        .timeout(wait)
        .json(call)
        .send()
        .await
        .map_err(|e| {
            CoreError::service(
                "host",
                "unreachable",
                anibeam_contract::i18n::tr(
                    "core-host-library-unreachable",
                    &[("error", anibeam_net::error_shown(e).into())],
                ),
            )
        })?;
    let status = answer.status();
    let body: serde_json::Value = answer
        .json()
        .await
        .map_err(|_| CoreError::internal(format!("host {index} answered {status}")))?;
    if !status.is_success() {
        if let Ok(error) = serde_json::from_value::<CoreError>(body["core"].clone()) {
            return Err(error);
        }
        let why = body["error"].as_str().unwrap_or("").to_string();
        return Err(CoreError::service("host", "refused", why));
    }
    serde_json::from_value::<Reply>(body)
        .map_err(|e| CoreError::internal(format!("host {index}: the reply: {e}")))
}

/// [`post`] through the shell's client, for a computer it named.
async fn post_through(
    reach: Arc<dyn Reach>,
    index: u16,
    base: String,
    path: String,
    call: &Call,
    wait: Duration,
) -> Result<Reply, CoreError> {
    let body = serde_json::to_vec(call)?;
    let sent = tokio::task::spawn_blocking(move || reach.post(&base, &path, &body));
    // The shell's client has its own, longer limit: past `wait` the answer is not waited
    // for, as a plain request's timeout would not.
    let (status, body) = tokio::time::timeout(wait, sent)
        .await
        .map_err(|_| {
            CoreError::service(
                "host",
                LATE,
                anibeam_contract::i18n::tr(
                    "core-host-library-unreachable",
                    &[("error", "timed out".into())],
                ),
            )
        })?
        .map_err(|e| CoreError::internal(format!("host call: {e}")))??;
    let body: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|_| CoreError::internal(format!("host {index} answered {status}")))?;
    if status != 200 {
        if let Ok(error) = serde_json::from_value::<CoreError>(body["core"].clone()) {
            return Err(error);
        }
        let why = body["error"].as_str().unwrap_or("").to_string();
        return Err(CoreError::service("host", "refused", why));
    }
    serde_json::from_value::<Reply>(body)
        .map_err(|e| CoreError::internal(format!("host {index}: the reply: {e}")))
}

fn gone(index: u16) -> CoreError {
    CoreError::NotFound {
        what: Entity::File,
        id: u64::from(index),
    }
}

/// Opens a host's episode there, and hands the player a session that plays its file
/// route directly. Every id in it is this core's id for the host's own.
fn open(host: &Arc<Host>, index: u16, file: u64) -> Result<Reply, CoreError> {
    let base = host.libraries.base(index).ok_or_else(|| gone(index))?;
    let reply = forward(host, index, &Call::OpenPlayback { file })?;
    let Reply::Playback { mut session } = reply else {
        return Err(CoreError::internal(format!(
            "{base}: the playback reply was not one"
        )));
    };
    let ours = |id: u64| overlay::remote(index, id).ok_or_else(|| gone(index));
    let theirs = session.session;
    session.session = ours(session.session)?;
    session.file = ours(session.file)?;
    session.series = ours(session.series)?;
    session.prev = session.prev.map(ours).transpose()?;
    session.next = session.next.map(ours).transpose()?;
    // Which file it was, should its close not reach the computer. A session never closed
    // leaves its entry, so past a few the oldest-numbered go.
    if host.libraries.reach_for_index(index).is_some() {
        let mut sessions = recover(&host.libraries.sessions);
        if sessions.len() >= SESSIONS_KEPT {
            let mut keys: Vec<(u16, u64)> = sessions.keys().copied().collect();
            keys.sort_unstable_by_key(|(_, s)| *s);
            for key in keys.iter().take(SESSIONS_KEPT / 2) {
                sessions.remove(key);
            }
        }
        sessions.insert((index, theirs), file);
    }
    // A named computer may want a ticket for the player, which cannot sign.
    let play = match host.libraries.reach_for(&base) {
        Some(reach) => blocking(|| reach.play_base(&base, file))?,
        None => base.clone(),
    };
    session.path = format!("{play}{}", wire::file_path(file));
    for (i, sidecar) in session.sidecars.iter_mut().enumerate() {
        sidecar.path = format!("{play}{}", wire::sidecar_path(file, i));
    }
    // The subtitles look the way this device's settings say, not the host's.
    if let Ok(settings) = host
        .services
        .store
        .read(anibeam_foundation::prefs::load_settings)
    {
        session.subtitle_defaults = settings.subtitle_defaults;
    }
    // The host's artwork is a path on the host; the poster read with its library is here.
    session.artwork = host
        .libraries
        .libraries()
        .iter()
        .find(|l| l.index == index)
        .and_then(|l| l.posters.get(&overlay::split(session.series)?.1).cloned());
    Ok(Reply::Playback { session })
}

/// Asks the host, a few seconds on and again while it has none, for the skip windows it
/// found for a forwarded session, and hands them to the player as the core's own would come.
fn skip_later(host: &Arc<Host>, index: u16, theirs: u64, ours: u64) {
    let Some(base) = host.libraries.base(index) else {
        return;
    };
    let bus = host.services.bus.clone();
    let Ok(way) = Way::to(&host.libraries, &base, || host.libraries.http()) else {
        return;
    };
    host.services.handle.spawn(async move {
        let path = wire::skip_path(theirs);
        // The host's lookup may wait on its own limiter: asked again, further apart each
        // time, until it has some or the episode is long over.
        for wait in SKIP_AFTER {
            tokio::time::sleep(wait).await;
            let Ok((body, _)) = way.get(&base, &path, 256 * 1024).await else {
                continue;
            };
            if let Ok(windows) = serde_json::from_slice::<Vec<SkipWindow>>(&body)
                && !windows.is_empty()
            {
                bus.debug(
                    Stage::Playback,
                    "skip windows from the host",
                    EventBody::SkipWindowsReady {
                        session: ours,
                        windows,
                    },
                );
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host is who the tailnet says is at its address, and only the owner's own device
    /// is one to send to.
    #[test]
    fn whose_a_host_is_comes_from_the_tailnet() {
        let t = trust::read_status(
            br#"{
                "Self": {"ID": "nSelf", "UserID": 1, "TailscaleIPs": ["100.64.0.1"]},
                "Peer": {
                    "a": {"ID": "nDesk", "HostName": "desk", "UserID": 1, "Online": true, "TailscaleIPs": ["100.64.0.2"]},
                    "b": {"ID": "nGuest", "HostName": "desk", "UserID": 2, "Online": true, "TailscaleIPs": ["100.64.0.3"]},
                    "c": {"ID": "nNobody", "HostName": "desk", "Online": true, "TailscaleIPs": ["100.64.0.4"]}
                },
                "User": {"1": {"ID": 1}, "2": {"ID": 2}}
            }"#,
        )
        .unwrap();
        let seen = |ip: &str| at(&t, format!("http://{ip}:8790")).map(|f| (f.id, f.own));
        assert_eq!(seen("100.64.0.2"), Some(("nDesk".into(), true)));
        assert_eq!(seen("100.64.0.3"), Some(("nGuest".into(), false)));
        assert_eq!(seen("100.64.0.4"), Some(("nNobody".into(), false)));
        assert_eq!(seen("100.64.0.9"), None, "no device of the tailnet");
    }

    #[test]
    fn a_host_keeps_its_number_and_a_poster_its_name() {
        let libs = Libraries::default();
        assert_eq!(libs.number("http://a:8790"), Some(0));
        assert_eq!(libs.number("http://b:8790"), Some(1));
        assert_eq!(libs.number("http://a:8790"), Some(0));
        assert_eq!(libs.base(1).as_deref(), Some("http://b:8790"));
        assert_eq!(libs.base(2), None);
        assert_eq!(tag_name("x"), tag_name("x"));
        assert_ne!(tag_name("x"), tag_name("y"));
        assert!(poster_dir("/c", "http://198.51.100.7:8790").ends_with("hosts/198-51-100-7-8790"));
    }

    #[test]
    fn only_a_call_naming_a_hosts_thing_is_handed_on() {
        let theirs = overlay::remote(0, 5).unwrap();
        let tick = |session| Call::Tick {
            session,
            position: 1.0,
            paused: false,
        };
        assert!(names_a_host(&tick(theirs)));
        assert!(!names_a_host(&tick(5)));
        assert!(names_a_host(&Call::OpenPlayback { file: theirs }));
        assert!(!names_a_host(&Call::About));
    }

    #[test]
    fn a_hosts_folder_keeps_only_the_posters_of_what_it_holds_now() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: usize| {
            std::fs::write(dir.path().join(name), vec![0u8; bytes]).unwrap();
        };
        let (old, new) = (tag_name("a"), tag_name("b"));
        file(&format!("1-{new}.jpg"), 10);
        file(&format!("2-{old}.jpg"), 20);
        file(&format!("3-{old}.png"), 30);
        file(&format!("4-{old}.part"), 40);
        file("stray.txt", 50);
        let tags: HashMap<u64, &str> = [(1, "b"), (2, "b"), (4, "a")].into();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (kept, bytes) = rt.block_on(kept_posters(dir.path(), &tags));
        assert_eq!(kept.keys().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(bytes, 10);
        let mut left: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [format!("1-{new}.jpg")],
            "a new tag, a series gone, a half write and a stranger all go"
        );
    }

    #[test]
    fn off_reads_nothing_and_forgets() {
        let libs = Libraries::default();
        *recover(&libs.read) = Arc::new(vec![HostLibrary::default()]);
        libs.set_on(false);
        assert!(libs.libraries().is_empty());
    }
}
