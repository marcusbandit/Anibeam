//! Replacements that wait for a file from another machine (#2199). A torrent client there
//! finished the new episode, which says nothing about this machine: the old one goes only
//! once the library lists the new one here, whole.
//!
//! One task does all the looking, and sleeps until the next look is due. It looks when the
//! library took files in, a while after the last file finished, and before it says that one
//! has not come. The last two scan the library first, since a network share says nothing
//! when another machine writes to it. None of it needs the torrent client to answer: with
//! it off, only the old torrent stays in it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime};

use tokio::sync::Notify;

use crate::Downloads;
use crate::qbt::QbtClient;
use crate::replace::{self, BIND_SLACK_SECS, Elsewhere, Followup, Replacement};
use anibeam_contract::*;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_foundation::time::{now_secs, to_secs};
use anibeam_library::{Library, scan};

/// How long a new file has to hold still before it counts as whole, and how long after the
/// last finish the library is scanned. A copy can have its full length before its data, and
/// a share can show an old listing for up to a minute.
const QUIET: Duration = Duration::from_secs(60);
/// How long a file has to turn up before the person is told it has not.
const TELL_AFTER_SECS: i64 = 3600;
/// How often a file that is here and yet not whole is looked at once the person was told,
/// and one that is whole while the drive of the old one is out.
const SLOW: Duration = Duration::from_secs(600);
/// How much of a new file is read to see that it was written: this many blocks of this size
/// spread over it, the first and the last at its ends. A smaller block could be silence.
const BLOCKS: u64 = 32;
const BLOCK: u64 = 64 * 1024;

pub(crate) struct Arrivals {
    /// The library the files land in, linked by `Core::open`.
    library: std::sync::OnceLock<Weak<Library>>,
    looking: AtomicBool,
    woken: Arc<Notify>,
    quiet: Mutex<Duration>,
    /// When the whole library was last walked, as far as this knows.
    walked: AtomicI64,
}

impl Default for Arrivals {
    fn default() -> Self {
        Arrivals {
            library: std::sync::OnceLock::new(),
            looking: AtomicBool::new(false),
            woken: Arc::default(),
            quiet: Mutex::new(QUIET),
            walked: AtomicI64::new(0),
        }
    }
}

impl Downloads {
    pub fn land_in(&self, library: &Arc<Library>) {
        let _ = self.arrivals.library.set(Arc::downgrade(library));
    }

    /// The scan at launch starts, which is one scan the waiting files need no more.
    pub fn library_walked(&self) {
        self.arrivals.walked.store(now_secs(), Ordering::SeqCst);
    }

    /// `QUIET`, shorter. Tests only.
    pub fn settle_arrivals_in(&self, quiet: Duration) {
        *recover(&self.arrivals.quiet) = quiet;
    }
}

/// Looks now, and goes on for as long as a replacement waits for its file.
pub fn look(downloads: &Arc<Downloads>) {
    if !downloads.unattended_allowed() || waiting(&downloads.services).is_empty() {
        return;
    }
    if downloads.arrivals.looking.swap(true, Ordering::SeqCst) {
        downloads.arrivals.woken.notify_one();
        return;
    }
    let owner = Arc::downgrade(downloads);
    let woken = downloads.arrivals.woken.clone();
    downloads.services.handle.spawn(async move {
        let mut looks = Looks::default();
        loop {
            let next = match owner.upgrade() {
                Some(downloads) => looks.step(&downloads).await,
                None => return,
            };
            match next {
                None => woken.notified().await,
                Some(wait) => tokio::select! {
                    _ = woken.notified() => {}
                    _ = tokio::time::sleep(wait) => {}
                },
            }
        }
    });
}

/// Every file waited for, and the series it is of.
fn waiting(services: &Services) -> Vec<(u64, Elsewhere)> {
    let mut out = Vec::new();
    for f in replace::load(services).unwrap_or_default() {
        let Some(series) = f.series else { continue };
        out.extend(
            f.replace
                .into_iter()
                .filter_map(|r| Some((series, r.elsewhere?))),
        );
    }
    out
}

/// When each series is told about: once, an hour after the last of its torrents finished, so
/// a season is one line.
fn tell_at(waiting: &[(u64, Elsewhere)]) -> BTreeMap<u64, i64> {
    let mut out = BTreeMap::new();
    for (series, there) in waiting.iter().filter(|(_, e)| !e.told && !e.loading) {
        let at = out.entry(*series).or_insert(i64::MIN);
        *at = (*at).max(there.at + TELL_AFTER_SECS);
    }
    out
}

/// A file as it was seen: its length and modified time.
type Stamp = (u64, Option<SystemTime>);

/// The new files seen so far, and since when each has not changed.
#[derive(Default)]
struct Seen(HashMap<String, (Stamp, Instant)>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Copied {
    Whole,
    /// Changed a moment ago, or seen for the first time.
    Changing,
    /// Still, and yet not whole.
    Stuck,
}

/// What a waiting replacement asks of the library and of the disk.
struct Wanted {
    /// Its followup, by id.
    id: u64,
    entry: Replacement,
    asked_at: i64,
    /// The library's files with the new one's episode and size.
    listed: Vec<String>,
    /// The files it replaces, those the library still has.
    old: Vec<String>,
}

/// What of a waiting replacement is here.
struct Found {
    entry: Replacement,
    /// The library still has a file for it to replace.
    replaces: bool,
    /// Those the disk does not answer for, as with their drive out.
    away: Vec<String>,
    /// The disk answers for one of them.
    there: bool,
    whole: Vec<String>,
    changing: bool,
    stuck: bool,
    /// The client's own path is one of `whole`.
    shared: bool,
}

impl Found {
    fn client_id(&self) -> Option<&String> {
        self.entry.elsewhere.as_ref().map(|e| &e.client_id)
    }
}

#[derive(Default)]
struct Looks {
    seen: Seen,
}

impl Looks {
    /// One look. How long until the next, or None when nothing waits.
    async fn step(&mut self, downloads: &Arc<Downloads>) -> Option<Duration> {
        let quiet = *recover(&downloads.arrivals.quiet);
        let settle = quiet.as_secs().max(1) as i64;
        let walked = &downloads.arrivals.walked;
        // A scan is due a while after the last finish, and before anyone is told
        let scans = |waiting: &[(u64, Elsewhere)]| {
            let still = waiting.iter().filter(|(_, e)| !e.told && !e.loading);
            let rested = still.map(|(_, e)| e.at + settle).max();
            let walked = walked.load(Ordering::SeqCst);
            let all = tell_at(waiting).into_values().chain(rested);
            all.filter(|at| *at > walked).min()
        };
        let before = waiting(&downloads.services);
        let now = now_secs();
        if scans(&before).is_some_and(|at| at <= now) {
            downloads.library_walked();
            scan_library(downloads).await;
        }
        let again = if before.is_empty() {
            None
        } else {
            self.pass(downloads, &tell_at(&before), now, quiet).await
        };

        let after = waiting(&downloads.services);
        if after.is_empty() {
            self.seen.0.clear();
            return None;
        }
        let now = now_secs();
        let wait = scans(&after).map(|at| Duration::from_secs((at - now).max(0) as u64).max(quiet));
        [again, wait].into_iter().flatten().min()
    }

    /// Replaces what has arrived and settled, and tells the person of the series that are due
    /// at `now` what has not. How long until a file that is here is worth another look.
    async fn pass(
        &mut self,
        downloads: &Arc<Downloads>,
        tell: &BTreeMap<u64, i64>,
        now: i64,
        quiet: Duration,
    ) -> Option<Duration> {
        let services: &Services = &downloads.services;
        // The disk and the client answer when they like, so both are asked before the lock
        let found = match self.find(services, quiet).await {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!("new files not looked for: {e}");
                return Some(SLOW);
            }
        };
        // The client's paths are this machine's only when its new file is at the very path
        // the library lists; otherwise no old torrent is looked for by path
        let client = if found.values().any(|f| f.shared) {
            reach(downloads, &found).await
        } else {
            None
        };
        let _one = replace::TICK.lock().await;
        let before = match replace::load(services) {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!("download followups not read: {e}");
                return Some(SLOW);
            }
        };
        let new_hashes: HashSet<String> = before
            .iter()
            .filter(|f| !f.hash.is_empty())
            .map(|f| f.hash.clone())
            .collect();
        let mut fus = before.clone();
        let mut again: Vec<Duration> = Vec::new();
        let mut missing: BTreeMap<(u64, String), BTreeSet<u32>> = BTreeMap::new();
        for i in 0..fus.len() {
            let (id, Some(series)) = (fus[i].id, fus[i].series) else {
                continue;
            };
            let mut left = Vec::new();
            for mut entry in std::mem::take(&mut fus[i].replace) {
                let here = found
                    .get(&(id, entry.episode))
                    .filter(|h| h.entry.elsewhere == entry.elsewhere);
                let Some(here) = here else {
                    left.push(entry);
                    continue;
                };
                if !here.replaces {
                    continue;
                }
                // The client and the lock may have taken long, and the old file goes for good
                let size = entry.elsewhere.as_ref().map_or(0, |e| e.size);
                let whole = still_here(&here.whole, size).await;
                if whole.len() < here.whole.len() {
                    again.push(quiet);
                    left.push(entry);
                    continue;
                }
                if !whole.is_empty() && here.there {
                    let its = |id: &String| here.shared && here.client_id() == Some(id);
                    let carriers = client.as_ref().filter(|(id, ..)| its(id));
                    replace::replace_or_say(
                        services,
                        carriers.map(|(_, c, t)| (&**c, t.as_slice())),
                        &entry,
                        &here.whole,
                        &new_hashes,
                    )
                    .await;
                    replace::pass_on(&mut fus, id, series, &entry, &here.whole);
                }
                if !here.whole.is_empty() {
                    // The rest goes once its drive is back
                    entry.old.retain(|p| here.away.contains(p));
                    if !entry.old.is_empty() {
                        again.push(SLOW);
                        left.push(entry);
                    }
                    continue;
                }
                let due = tell.get(&series).is_some_and(|at| *at <= now);
                let late = |e: &Elsewhere| !e.told && !e.loading && e.at + TELL_AFTER_SECS <= now;
                if let Some(there) = entry.elsewhere.as_mut().filter(|e| late(e))
                    && due
                    && !here.changing
                {
                    there.told = true;
                    let of = (series, there.client.clone());
                    missing.entry(of).or_default().insert(entry.episode);
                }
                let told = entry.elsewhere.as_ref().is_some_and(|e| e.told);
                if here.changing || (here.stuck && !told) {
                    again.push(quiet);
                } else if here.stuck {
                    again.push(SLOW);
                }
                left.push(entry);
            }
            fus[i].replace = left;
        }
        for ((series, client), episodes) in missing {
            let episodes: Vec<u32> = episodes.into_iter().collect();
            say_missing(services, series, &client, &episodes);
        }
        let now = now_secs();
        fus.retain(|f| !f.is_done() && !f.is_expired(now));
        if let Err(e) = replace::save_changes(services, &before, &fus) {
            tracing::warn!("download followups not saved: {e}");
        }
        again.into_iter().min()
    }

    /// What of every waiting replacement is here, by followup and episode. The library is
    /// read first and the disk after it, off the runtime: a share that hangs then holds up
    /// this look alone.
    async fn find(
        &mut self,
        services: &Services,
        quiet: Duration,
    ) -> Result<HashMap<(u64, u32), Found>, CoreError> {
        let fus = replace::load(services)?;
        let wanted = services.store.read(move |c| wanted(c, fus))?;
        let mut seen = std::mem::take(&mut self.seen);
        let looked = tokio::task::spawn_blocking(move || {
            let mut out = HashMap::new();
            for w in wanted {
                out.insert((w.id, w.entry.episode), seen.find(w, quiet));
            }
            (seen, out)
        });
        let (seen, out) = looked
            .await
            .map_err(|e| CoreError::internal(e.to_string()))?;
        self.seen = seen;
        Ok(out)
    }
}

impl Seen {
    fn find(&mut self, w: Wanted, quiet: Duration) -> Found {
        let mut found = Found {
            replaces: !w.old.is_empty(),
            away: Vec::new(),
            there: false,
            whole: Vec::new(),
            changing: false,
            stuck: false,
            shared: false,
            entry: w.entry,
        };
        let Some(there) = &found.entry.elsewhere else {
            return found;
        };
        for (path, stamp) in arrived(&found.entry, there, &w.listed, w.asked_at) {
            match self.copied(&path, stamp, quiet) {
                Copied::Whole => {
                    found.shared |= replace::same_file(&path, &there.path);
                    found.whole.push(path);
                }
                Copied::Changing => found.changing = true,
                Copied::Stuck => found.stuck = true,
            }
        }
        if !found.whole.is_empty() {
            let gone = |p: &String| std::fs::symlink_metadata(p).is_err();
            let old = w.old.into_iter();
            let (away, there): (Vec<_>, Vec<_>) = old.partition(gone);
            (found.away, found.there) = (away, !there.is_empty());
        }
        found
    }

    /// Whether the file has held still for `quiet`, as seen from here (the clock of the
    /// machine that writes it is not asked), and is whole by then.
    fn copied(&mut self, path: &str, stamp: Stamp, quiet: Duration) -> Copied {
        match self.0.get(path) {
            Some((last, since)) if *last == stamp => {
                if since.elapsed() < quiet {
                    Copied::Changing
                } else if closed(path) && written(path) {
                    Copied::Whole
                } else {
                    Copied::Stuck
                }
            }
            _ => {
                self.0.insert(path.to_string(), (stamp, Instant::now()));
                Copied::Changing
            }
        }
    }
}

/// Those of `paths` that are files of `size` right now.
async fn still_here(paths: &[String], size: u64) -> Vec<String> {
    let mut paths = paths.to_vec();
    if paths.is_empty() {
        return paths;
    }
    let looked = tokio::task::spawn_blocking(move || {
        let is = |p: &String| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == size);
        paths.retain(is);
        paths
    });
    looked.await.unwrap_or_default()
}

/// The client on the other machine and its torrents, when it answers. The one in use, which
/// may not be the one whose paths were found here.
async fn reach(
    downloads: &Arc<Downloads>,
    found: &HashMap<(u64, u32), Found>,
) -> Option<(String, Arc<QbtClient>, Vec<Torrent>)> {
    let settings = crate::settings::read(&downloads.services).ok()?;
    let id = settings.active_client.clone();
    let its = |f: &Found| f.shared && f.client_id() == Some(&id);
    if crate::settings::files_here(&settings) || !found.values().any(its) {
        return None;
    }
    let client = crate::qbt_client(downloads).await.ok()?;
    let torrents = client.torrents().await.ok()?;
    Some((id, client, torrents))
}

/// Whether no other program can still write to the file. Windows gives a copy its full
/// length and modified time at once, and holds the file until the data is in.
#[cfg(windows)]
fn closed(path: &str) -> bool {
    use std::os::windows::fs::OpenOptionsExt as _;
    // A player or a client that seeds it only reads
    const FILE_SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .is_ok()
}

#[cfg(not(windows))]
fn closed(_: &str) -> bool {
    true
}

/// Whether something was written all over the file, judged by blocks spread over it. A copy
/// onto a Windows share has its full length from the start and says when it was modified only
/// once it is done, and a file fetched in several parts can have its end first. An empty
/// block is all that shows such a one is under way, or broke off.
fn written(path: &str) -> bool {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let all = || {
        let mut file = std::fs::File::open(path)?;
        let last = file.metadata()?.len().saturating_sub(BLOCK);
        let mut block = Vec::new();
        for i in 0..BLOCKS {
            file.seek(SeekFrom::Start(last * i / (BLOCKS - 1)))?;
            block.clear();
            (&mut file).take(BLOCK).read_to_end(&mut block)?;
            if block.iter().all(|b| *b == 0) {
                return Ok(false);
            }
        }
        std::io::Result::Ok(true)
    };
    all().unwrap_or(false)
}

/// Every replacement in `fus` that waits, with what the library lists for it now.
fn wanted(c: &rusqlite::Connection, fus: Vec<Followup>) -> Result<Vec<Wanted>, CoreError> {
    let mut out = Vec::new();
    for f in fus {
        for entry in f.replace {
            let Some(there) = &entry.elsewhere else {
                continue;
            };
            let listed = replace::files_of_size(c, entry.episode, there.size)?;
            out.push(Wanted {
                id: f.id,
                asked_at: f.created_at,
                listed,
                old: replace::still_listed(c, &entry)?,
                entry,
            });
        }
    }
    Ok(out)
}

/// The files of `listed` with the new one's exact size on disk. One that was here before the
/// new one was done is it only at the new one's own path, or when it was written since: the
/// same release got again has the size of the damaged one, and another folder can hold it
/// too, which `asked_at` tells apart with room for a writer's clock that is behind.
fn arrived(
    entry: &Replacement,
    there: &Elsewhere,
    listed: &[String],
    asked_at: i64,
) -> Vec<(String, Stamp)> {
    let mut out = Vec::new();
    for path in listed {
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        if !meta.is_file() || meta.len() != there.size {
            continue;
        }
        let modified = meta.modified().ok();
        let at = modified.map(to_secs);
        let before = if let Some(was) = entry.modified.get(path) {
            at.is_none_or(|at| at == *was)
        } else if entry.old.contains(path) {
            at.is_none_or(|at| at < asked_at)
        } else {
            there.others.contains(path) && at.is_none_or(|at| at < asked_at - BIND_SLACK_SECS)
        };
        let was_here = before && !replace::same_file(path, &there.path);
        if !was_here {
            out.push((path.clone(), (meta.len(), modified)));
        }
    }
    out
}

/// Scans the library folders as the watcher would, so a drive that is out or another one in
/// its place marks nothing missing, and waits for the end.
async fn scan_library(downloads: &Arc<Downloads>) {
    let Some(library) = downloads.arrivals.library.get().and_then(Weak::upgrade) else {
        return;
    };
    let folders = match downloads.services.store.read(replace::library_sources) {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!("library folders not read: {e}");
            return;
        }
    };
    scan::start(&library, scan::ScanScope::Paths(folders));
    while downloads.services.jobs.running(JobKind::Scan).is_some() {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Says once that the episodes `client` finished on another machine are not in the library
/// here.
fn say_missing(services: &Services, series: u64, client: &str, episodes: &[u32]) {
    let title = title_of(services, series);
    let list = anibeam_releases::grid::runs(episodes);
    services.bus.say(
        Level::Warn,
        Stage::Downloads,
        anibeam_contract::words!(
            "core-downloads-replace-not-here",
            count = episodes.len() as u64,
            episodes = list.as_str(),
            title = title.as_str(),
            client = client
        ),
        format!(
            "{title}: {list} finished on {client} but not in the library here, so the old files stay"
        ),
        EventBody::Notice,
    );
}

pub(crate) fn title_of(services: &Services, series: u64) -> String {
    let images = services.paths.images_dir();
    services
        .store
        .read(move |c| {
            let snap = anibeam_library::snapshot::Snapshot::load(
                c,
                &images,
                anibeam_foundation::time::now(),
                Some(&[series]),
            )?;
            Ok(snap.card(series).map(|card| card.title))
        })
        .ok()
        .flatten()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Teams;
    use anibeam_foundation::events::Collector;
    use anibeam_foundation::store::settings;
    use rusqlite::params;
    use std::path::{Path, PathBuf};

    const NEW: usize = 900;

    /// A library that lists episodes 1 to 3 of a show by its rows alone, so nothing watches
    /// it, and a torrent client that answers nothing.
    struct Rig {
        dir: tempfile::TempDir,
        teams: Teams,
        heard: Arc<Collector>,
    }

    impl Rig {
        fn open() -> Rig {
            let dir = tempfile::tempdir().unwrap();
            let teams = Teams::open(dir.path(), anibeam_net::FakeHttp::new());
            teams
                .downloads
                .settle_arrivals_in(Duration::from_millis(100));
            let heard = Arc::new(Collector::default());
            teams.services.bus.subscribe(heard.clone());
            let rig = Rig { dir, teams, heard };
            std::fs::create_dir_all(rig.show()).unwrap();
            let show = rig.show().to_string_lossy().into_owned();
            let lib = rig.show().parent().unwrap().to_string_lossy().into_owned();
            let old: Vec<String> = (1..=3).map(|n| rig.old(n)).collect();
            for path in &old {
                std::fs::write(path, b"x").unwrap();
            }
            let store = &rig.teams.services.store;
            store
                .write(move |c| {
                    c.execute("INSERT INTO sources (id, path, added_at) VALUES (1, ?1, 0)", [&lib])?;
                    c.execute(
                        "INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES (1, 1, 'show', ?1, 'Example Show', 0)",
                        [&show],
                    )?;
                    for (i, path) in old.iter().enumerate() {
                        c.execute(
                            "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, seen_at) VALUES (1, ?1, 1, 0, 'episode', ?2, 'l', ?3, 0)",
                            params![path, (i + 1) as f64, (i + 1).to_string()],
                        )?;
                    }
                    Ok(())
                })
                .unwrap();
            rig
        }

        fn show(&self) -> PathBuf {
            let root = std::fs::canonicalize(self.dir.path()).unwrap();
            root.join("lib/Example Show")
        }

        fn at(&self, name: &str) -> String {
            self.show().join(name).to_string_lossy().into_owned()
        }

        fn old(&self, n: u32) -> String {
            self.at(&format!("[Lumen] Example Show - {n:02}.mkv"))
        }

        /// Episodes a client on another machine finished at `at`.
        fn finished(&self, episodes: &[u32], at: i64) {
            self.finished_sized(episodes, at, NEW);
        }

        fn finished_sized(&self, episodes: &[u32], at: i64, size: usize) {
            let entry = |n| {
                let mut entry = entry(n, vec![self.old(n)], at);
                entry.elsewhere.as_mut().unwrap().size = size as u64;
                entry
            };
            let all: Vec<Followup> = episodes.iter().map(|n| followup(at, entry(*n))).collect();
            let store = &self.teams.services.store;
            store
                .write(move |c| settings::set(c, replace::FOLLOWUPS, &all))
                .unwrap();
        }

        fn said(&self) -> Vec<String> {
            let warned = self.heard.events().into_iter();
            warned
                .filter(|e| e.level == Level::Warn)
                .map(|e| e.message)
                .collect()
        }
    }

    fn followup(created_at: i64, entry: Replacement) -> Followup {
        Followup {
            id: u64::from(entry.episode),
            created_at,
            title: "Example Show".into(),
            magnet: String::new(),
            hash: format!("{:040}", entry.episode),
            sequential: false,
            series: Some(1),
            replace: vec![entry],
            needs_video: false,
            picked: false,
        }
    }

    fn entry(episode: u32, old: Vec<String>, at: i64) -> Replacement {
        Replacement {
            episode,
            old,
            modified: BTreeMap::new(),
            elsewhere: Some(Elsewhere {
                path: format!("/srv/TV/Example Show - {episode:02}.mkv"),
                size: NEW as u64,
                at,
                client: "qBittorrent".into(),
                ..Default::default()
            }),
        }
    }

    fn within(what: impl Fn() -> bool) -> bool {
        let began = Instant::now();
        while !what() && began.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        what()
    }

    #[test]
    fn a_new_file_that_went_since_it_was_found_is_not_here() {
        let dir = tempfile::tempdir().unwrap();
        let path = |n: &str| dir.path().join(n).to_string_lossy().into_owned();
        let (whole, cut, gone) = (path("a.mkv"), path("b.mkv"), path("c.mkv"));
        std::fs::write(&whole, [1; 9]).unwrap();
        std::fs::write(&cut, [1; 4]).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let left = runtime.block_on(still_here(&[whole.clone(), cut, gone], 9));
        assert_eq!(left, [whole]);
    }

    /// Nothing says the file is there, as on a network share. It has not held still for long
    /// enough to replace anything, and is not called missing.
    #[test]
    fn a_file_nobody_announced_is_found() {
        let rig = Rig::open();
        let quiet = Duration::from_secs(TELL_AFTER_SECS as u64);
        rig.teams.downloads.settle_arrivals_in(quiet);
        let new = rig.at("[Kumo] Example Show - 02.mkv");
        std::fs::write(&new, vec![b'n'; NEW]).unwrap();
        rig.finished(&[2], now_secs() - TELL_AFTER_SECS);
        look(&rig.teams.downloads);
        let store = &rig.teams.services.store;
        let listed = || {
            let found = store.read(|c| replace::files_of_size(c, 2, NEW as u64));
            found.unwrap()
        };
        assert!(within(|| listed().contains(&new)));
        std::thread::sleep(Duration::from_millis(500));
        assert!(rig.said().is_empty(), "{:?}", rig.said());
        assert!(Path::new(&rig.old(2)).exists());
        assert_eq!(waiting(&rig.teams.services).len(), 1);
        rig.teams.shutdown();
    }

    /// A copy that broke off has the size and a part with nothing in it.
    #[test]
    fn a_copy_that_broke_off_is_called_missing() {
        let rig = Rig::open();
        let mut half = vec![b'n'; 8 * BLOCK as usize];
        half[2 * BLOCK as usize..5 * BLOCK as usize].fill(0);
        std::fs::write(rig.at("[Kumo] Example Show - 02.mkv"), &half).unwrap();
        rig.finished_sized(&[2], now_secs() - TELL_AFTER_SECS, half.len());
        look(&rig.teams.downloads);
        assert!(within(|| rig.said().len() == 1));
        assert!(Path::new(&rig.old(2)).exists());
        rig.teams.shutdown();
    }

    /// The library lists the old file, and the disk has nothing there, as with its drive out.
    #[test]
    fn a_new_file_waits_for_the_drive_of_the_old_one() {
        let rig = Rig::open();
        let new = rig.at("[Kumo] Example Show - 02.mkv");
        std::fs::write(&new, vec![b'n'; NEW]).unwrap();
        let mut seen = Seen::default();
        let both = [rig.old(1), rig.old(2)];
        let mut look = || {
            let w = Wanted {
                id: 1,
                entry: entry(2, both.to_vec(), 0),
                asked_at: 0,
                listed: vec![new.clone()],
                old: both.to_vec(),
            };
            seen.find(w, Duration::ZERO)
        };
        assert!(look().changing);
        let found = look();
        assert!(found.there && found.away.is_empty() && found.whole == [new.clone()]);
        std::fs::remove_file(&both[1]).unwrap();
        let found = look();
        assert!(
            found.there && found.away == [both[1].clone()],
            "the other goes"
        );
        std::fs::remove_file(&both[0]).unwrap();
        assert!(!look().there);
        rig.teams.shutdown();
    }

    #[test]
    fn nothing_is_said_of_an_episode_that_left_the_library() {
        let rig = Rig::open();
        std::fs::remove_file(rig.old(2)).unwrap();
        rig.finished(&[2], now_secs() - TELL_AFTER_SECS);
        look(&rig.teams.downloads);
        assert!(within(|| waiting(&rig.teams.services).is_empty()));
        assert!(rig.said().is_empty(), "{:?}", rig.said());
        rig.teams.shutdown();
    }

    #[test]
    fn files_that_never_come_are_said_once_for_the_show_and_the_old_ones_stay() {
        let rig = Rig::open();
        rig.finished(&[2, 3], now_secs() - TELL_AFTER_SECS);
        look(&rig.teams.downloads);
        assert!(within(|| !rig.said().is_empty()));
        look(&rig.teams.downloads);
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(
            rig.said(),
            [
                "Example Show: 2-3 finished on qBittorrent but not in the library here, so the old files stay"
            ]
        );
        assert!((1..=3).all(|n| Path::new(&rig.old(n)).exists()));
        assert_eq!(waiting(&rig.teams.services).len(), 2, "still waited for");
        rig.teams.shutdown();
    }

    /// Another download of the show is due, and one still loads.
    #[test]
    fn an_episode_of_a_torrent_that_still_loads_is_not_called_missing() {
        let rig = Rig::open();
        rig.finished(&[2, 3], now_secs() - TELL_AFTER_SECS);
        let store = &rig.teams.services.store;
        let mut all = replace::load(&rig.teams.services).unwrap();
        all[1].replace[0].elsewhere.as_mut().unwrap().loading = true;
        store
            .write(move |c| settings::set(c, replace::FOLLOWUPS, &all))
            .unwrap();
        look(&rig.teams.downloads);
        assert!(within(|| !rig.said().is_empty()));
        // Said a moment before it is saved
        let told = || {
            let all = waiting(&rig.teams.services);
            all.iter().map(|(_, e)| e.told).collect::<Vec<_>>()
        };
        assert!(within(|| told() == [true, false]), "{:?}", told());
        rig.teams.shutdown();
    }

    #[test]
    fn a_show_is_told_of_an_hour_after_its_last_file() {
        let there = |at, told| {
            let mut e = entry(1, Vec::new(), at).elsewhere.unwrap();
            e.told = told;
            e
        };
        let all = [
            (1, there(10, false)),
            (1, there(500, false)),
            (1, there(900, true)),
            (2, there(20, false)),
            (3, there(30, true)),
            (4, {
                let mut e = there(40, false);
                e.loading = true;
                e
            }),
        ];
        let want = [(1, 500 + TELL_AFTER_SECS), (2, 20 + TELL_AFTER_SECS)];
        assert_eq!(tell_at(&all), BTreeMap::from(want));
    }

    /// A copy can have its full length before its data.
    #[test]
    fn a_file_counts_once_it_has_held_still() {
        let quiet = Duration::from_millis(50);
        let stamp = |secs| {
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
            (9, Some(at))
        };
        let mut seen = Seen::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.mkv").to_string_lossy().into_owned();
        std::fs::write(&path, b"x").unwrap();
        assert_eq!(seen.copied(&path, stamp(1), quiet), Copied::Changing);
        std::thread::sleep(quiet * 2);
        assert_eq!(seen.copied(&path, stamp(2), quiet), Copied::Changing);
        std::thread::sleep(quiet * 2);
        assert_eq!(seen.copied(&path, stamp(2), quiet), Copied::Whole);
        std::fs::write(&path, [0]).unwrap();
        assert_eq!(seen.copied(&path, stamp(2), quiet), Copied::Stuck);
    }

    #[test]
    fn a_new_file_is_listed_whole_and_not_the_one_it_replaces() {
        let rig = Rig::open();
        let old = rig.old(2);
        let asked = now_secs() + BIND_SLACK_SECS + 60;
        let listed = |size: usize| {
            let path = rig.old(2);
            let store = &rig.teams.services.store;
            store
                .write(move |c| {
                    c.execute(
                        "UPDATE files SET size = ?1 WHERE path = ?2",
                        params![size as i64, path],
                    )?;
                    Ok(())
                })
                .unwrap();
        };
        let found = |entry: Replacement, asked_at| {
            let there = entry.elsewhere.clone().unwrap();
            let store = &rig.teams.services.store;
            let f = followup(asked_at, entry.clone());
            let all = store.read(move |c| wanted(c, vec![f])).unwrap();
            let all = arrived(&entry, &there, &all[0].listed, asked_at);
            all.into_iter().map(|(p, _)| p).collect::<Vec<_>>()
        };
        std::fs::write(&old, vec![b'o'; NEW]).unwrap();
        listed(NEW);
        let same = || entry(2, vec![old.clone()], 0);
        assert!(found(same(), asked).is_empty(), "the damaged one itself");
        assert_eq!(
            found(same(), 0),
            std::slice::from_ref(&old),
            "written over since"
        );
        let mut again = same();
        let at = std::fs::metadata(&old).unwrap().modified().map(to_secs);
        again.modified = BTreeMap::from([(old.clone(), at.unwrap())]);
        assert!(found(again.clone(), 0).is_empty(), "by its own time");
        *again.modified.get_mut(&old).unwrap() -= 1;
        assert_eq!(found(again, asked), std::slice::from_ref(&old));
        let mut shared = same();
        // As a client on Windows and the library can spell one path two ways
        shared.elsewhere.as_mut().unwrap().path = old.replace("/lib/", "/lib//");
        assert_eq!(
            found(shared, asked),
            std::slice::from_ref(&old),
            "the client's own path"
        );
        assert_eq!(
            found(entry(2, Vec::new(), 0), asked),
            std::slice::from_ref(&old)
        );
        assert!(found(entry(3, Vec::new(), 0), asked).is_empty());
        let mut twice = entry(2, vec![rig.old(1)], 0);
        twice.elsewhere.as_mut().unwrap().others = vec![old.clone()];
        assert!(found(twice, asked).is_empty(), "in another folder already");
        std::fs::write(&old, vec![b'o'; NEW / 2]).unwrap();
        assert!(
            found(entry(2, Vec::new(), 0), asked).is_empty(),
            "cut short"
        );
        rig.teams.shutdown();
    }
}
