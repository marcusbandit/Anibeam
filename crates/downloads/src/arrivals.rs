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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime};

use rusqlite::params;
use tokio::sync::Notify;

use crate::Downloads;
use crate::qbt::QbtClient;
use crate::replace::{self, Elsewhere, Followup, Replacement};
use anibeam_contract::*;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_foundation::time::now_secs;
use anibeam_library::{Library, scan};

/// How long a new file has to hold still before it counts as whole, and how long after the
/// last finish the library is scanned. A copy can have its full length before its data, and
/// a share can show an old listing for up to a minute.
const QUIET: Duration = Duration::from_secs(60);
/// How long a file has to turn up before the person is told it has not.
const TELL_AFTER_SECS: i64 = 3600;
/// How much of the end of a new file is read, to see that it was written.
const END: u64 = 64 * 1024;

pub(crate) struct Arrivals {
    /// The library the files land in, linked by `Core::open`.
    library: std::sync::OnceLock<Weak<Library>>,
    looking: AtomicBool,
    woken: Arc<Notify>,
    quiet: Mutex<Duration>,
}

impl Default for Arrivals {
    fn default() -> Self {
        Arrivals {
            library: std::sync::OnceLock::new(),
            looking: AtomicBool::new(false),
            woken: Arc::default(),
            quiet: Mutex::new(QUIET),
        }
    }
}

impl Downloads {
    pub fn land_in(&self, library: &Arc<Library>) {
        let _ = self.arrivals.library.set(Arc::downgrade(library));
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

/// When each series is told about: once, an hour after the last of its files finished, so a
/// season is one line.
fn tell_at(waiting: &[(u64, Elsewhere)]) -> BTreeMap<u64, i64> {
    let mut out = BTreeMap::new();
    for (series, there) in waiting.iter().filter(|(_, e)| !e.told) {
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
    /// Whether the library still has a file for it to replace.
    replaces: bool,
}

/// What of a waiting replacement is here.
struct Found {
    entry: Replacement,
    replaces: bool,
    whole: Vec<String>,
    changing: bool,
    stuck: bool,
    /// The client's own path is one of `whole`.
    shared: bool,
}

#[derive(Default)]
struct Looks {
    seen: Seen,
    /// The last finish a scan was made for.
    scanned: i64,
}

impl Looks {
    /// One look. How long until the next, or None when nothing waits.
    async fn step(&mut self, downloads: &Arc<Downloads>) -> Option<Duration> {
        let quiet = *recover(&downloads.arrivals.quiet);
        let settle = quiet.as_secs() as i64;
        let before = waiting(&downloads.services);
        let now = now_secs();
        let newest = before
            .iter()
            .filter(|(_, e)| !e.told)
            .map(|(_, e)| e.at)
            .max();
        let due: BTreeSet<u64> = tell_at(&before)
            .into_iter()
            .filter(|(_, at)| *at <= now)
            .map(|(series, _)| series)
            .collect();
        let rested = newest.filter(|at| *at > self.scanned && now - at >= settle);
        if rested.is_some() || !due.is_empty() {
            scan_library(downloads).await;
            self.scanned = rested.unwrap_or(self.scanned);
        }
        let settling = !before.is_empty() && self.pass(downloads, &due, quiet).await;

        let after = waiting(&downloads.services);
        if after.is_empty() {
            self.seen.0.clear();
            return None;
        }
        let now = now_secs();
        let scan_at = after
            .iter()
            .filter(|(_, e)| !e.told && e.at > self.scanned)
            .map(|(_, e)| e.at + settle)
            .max();
        let next = tell_at(&after).into_values().chain(scan_at).min();
        let wait = next.map(|at| Duration::from_secs((at - now).max(0) as u64).max(quiet));
        if settling { Some(quiet) } else { wait }
    }

    /// Replaces what has arrived and settled, and tells the person of the series in `due`
    /// what has not. Whether a file is here and still settling.
    async fn pass(
        &mut self,
        downloads: &Arc<Downloads>,
        due: &BTreeSet<u64>,
        quiet: Duration,
    ) -> bool {
        let services: &Services = &downloads.services;
        // The disk and the client answer when they like, so both are asked before the lock
        let found = match self.find(services, quiet).await {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!("new files not looked for: {e}");
                return false;
            }
        };
        // The client's paths are this machine's only when its new file is at the very path
        // the library lists; otherwise no old torrent is looked for by path
        let client = if found.values().any(|f| f.shared) {
            reach(downloads).await
        } else {
            None
        };
        let _one = replace::TICK.lock().await;
        let before = match replace::load(services) {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!("download followups not read: {e}");
                return false;
            }
        };
        let new_hashes: HashSet<String> = before
            .iter()
            .filter(|f| !f.hash.is_empty())
            .map(|f| f.hash.clone())
            .collect();
        let mut fus = before.clone();
        let mut settling = false;
        let mut missing: BTreeMap<u64, BTreeSet<u32>> = BTreeMap::new();
        for f in fus.iter_mut() {
            let Some(series) = f.series else { continue };
            let mut left = Vec::new();
            for mut entry in std::mem::take(&mut f.replace) {
                let here = found
                    .get(&(f.id, entry.episode))
                    .filter(|h| h.entry == entry);
                let Some(here) = here else {
                    left.push(entry);
                    continue;
                };
                if !here.replaces {
                    continue;
                }
                if !here.whole.is_empty() {
                    let carriers = client.as_ref().filter(|_| here.shared);
                    replace::replace_or_say(
                        services,
                        carriers.map(|(c, t)| (&**c, t.as_slice())),
                        series,
                        &entry,
                        &here.whole,
                        &new_hashes,
                    )
                    .await;
                    continue;
                }
                if let Some(there) = entry.elsewhere.as_mut().filter(|e| !e.told) {
                    if due.contains(&series) && !here.changing {
                        there.told = true;
                        missing.entry(series).or_default().insert(entry.episode);
                    } else {
                        settling |= here.stuck;
                    }
                }
                settling |= here.changing;
                left.push(entry);
            }
            f.replace = left;
        }
        for (series, episodes) in missing {
            say_missing(services, series, episodes.into_iter().collect());
        }
        let now = now_secs();
        fus.retain(|f| !f.is_done() && !f.is_expired(now));
        if let Err(e) = replace::save_changes(services, &before, &fus) {
            tracing::warn!("download followups not saved: {e}");
        }
        settling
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
            replaces: w.replaces,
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
        found
    }

    /// Whether the file has held still for `quiet`, as seen from here (the clock of the
    /// machine that writes it is not asked), and is whole by then.
    fn copied(&mut self, path: &str, stamp: Stamp, quiet: Duration) -> Copied {
        match self.0.get(path) {
            Some((last, since)) if *last == stamp => {
                if since.elapsed() < quiet {
                    Copied::Changing
                } else if closed(path) && written_to_the_end(path) {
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

/// The client on the other machine and its torrents, when it answers.
async fn reach(downloads: &Arc<Downloads>) -> Option<(Arc<QbtClient>, Vec<Torrent>)> {
    let settings = crate::settings::read(&downloads.services).ok()?;
    if crate::settings::files_here(&settings) {
        return None;
    }
    let client = crate::qbt_client(downloads).await.ok()?;
    let torrents = client.torrents().await.ok()?;
    Some((client, torrents))
}

/// Whether no other program has the file open. Windows gives a copy its full length and
/// modified time at once, and holds the file until the data is in.
#[cfg(windows)]
fn closed(path: &str) -> bool {
    use std::os::windows::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .is_ok()
}

#[cfg(not(windows))]
fn closed(_: &str) -> bool {
    true
}

/// Whether the end of the file holds anything. A copy onto a Windows share has its full
/// length from the start and says when it was modified only once it is done, so an empty end
/// is all that shows it is under way, or broke off.
fn written_to_the_end(path: &str) -> bool {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let end = || {
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        file.seek(SeekFrom::Start(len.saturating_sub(END)))?;
        let mut end = Vec::new();
        file.take(END).read_to_end(&mut end)?;
        std::io::Result::Ok(end)
    };
    end().is_ok_and(|end| end.iter().any(|b| *b != 0))
}

/// Every replacement in `fus` that waits, with what the library lists for it now. The new
/// file is looked for in any series: a client on another machine names the show's folder
/// its own way.
fn wanted(c: &rusqlite::Connection, fus: Vec<Followup>) -> Result<Vec<Wanted>, CoreError> {
    let mut stmt = c.prepare(
        "SELECT path FROM files WHERE kind = 'episode' AND number = ?1 AND size = ?2 ORDER BY path",
    )?;
    let mut out = Vec::new();
    for f in fus {
        let Some(series) = f.series else { continue };
        for entry in f.replace {
            let Some(there) = &entry.elsewhere else {
                continue;
            };
            let rows = stmt.query_map(params![entry.episode as f64, there.size as i64], |r| {
                r.get::<_, String>(0)
            })?;
            let listed = rows.collect::<Result<_, _>>()?;
            let old = replace::library_files(c, series, entry.episode)?;
            out.push(Wanted {
                id: f.id,
                asked_at: f.created_at,
                listed,
                replaces: !replace::still_listed(&entry, &old).is_empty(),
                entry,
            });
        }
    }
    Ok(out)
}

/// The files of `listed` with the new one's exact size on disk. One of the old files is the
/// new one only at the new one's own path, or when it was written since `asked_at`: the
/// same release got again has the size of the damaged one.
fn arrived(
    entry: &Replacement,
    there: &Elsewhere,
    listed: &[String],
    asked_at: i64,
) -> Vec<(String, Stamp)> {
    let asked_at = SystemTime::UNIX_EPOCH + Duration::from_secs(asked_at.max(0) as u64);
    let mut out = Vec::new();
    for path in listed {
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        if !meta.is_file() || meta.len() != there.size {
            continue;
        }
        let modified = meta.modified().ok();
        let was_here = entry.old.contains(path)
            && !replace::same_file(path, &there.path)
            && modified.is_none_or(|m| m < asked_at);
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

/// Says once that the episodes finished on another machine are not in the library here.
fn say_missing(services: &Services, series: u64, episodes: Vec<u32>) {
    let client = crate::settings::read(services)
        .ok()
        .and_then(|s| {
            let active = s.active_client;
            s.saved_clients.into_iter().find(|c| c.id == active)
        })
        .map(|c| c.name)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| TorrentClient::Qbittorrent.as_str().to_string());
    let title = title_of(services, series);
    let list = anibeam_releases::grid::runs(&episodes);
    services.bus.say(
        Level::Warn,
        Stage::Downloads,
        anibeam_contract::words!(
            "core-downloads-replace-not-here",
            count = episodes.len() as u64,
            episodes = list.as_str(),
            title = title.as_str(),
            client = client.as_str()
        ),
        format!(
            "{title}: {list} finished on {client} but not in the library here, so the old files stay"
        ),
        EventBody::Notice,
    );
}

fn title_of(services: &Services, series: u64) -> String {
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
        }
    }

    fn entry(episode: u32, old: Vec<String>, at: i64) -> Replacement {
        Replacement {
            episode,
            old,
            elsewhere: Some(Elsewhere {
                path: format!("/srv/TV/Example Show - {episode:02}.mkv"),
                size: NEW as u64,
                at,
                told: false,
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
        let listed = || store.read(|c| replace::library_files(c, 1, 2)).unwrap();
        assert!(within(|| listed().contains(&new)));
        std::thread::sleep(Duration::from_millis(500));
        assert!(rig.said().is_empty(), "{:?}", rig.said());
        assert!(Path::new(&rig.old(2)).exists());
        assert_eq!(waiting(&rig.teams.services).len(), 1);
        rig.teams.shutdown();
    }

    /// A copy that broke off has the size and none of the end.
    #[test]
    fn a_copy_that_broke_off_is_called_missing() {
        let rig = Rig::open();
        let mut half = vec![0; NEW + END as usize];
        half[..NEW].fill(b'n');
        std::fs::write(rig.at("[Kumo] Example Show - 02.mkv"), &half).unwrap();
        rig.finished_sized(&[2], now_secs() - TELL_AFTER_SECS, half.len());
        look(&rig.teams.downloads);
        assert!(within(|| rig.said().len() == 1));
        assert!(Path::new(&rig.old(2)).exists());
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
        let asked = now_secs() + 60;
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
        std::fs::write(&old, vec![b'o'; NEW / 2]).unwrap();
        assert!(
            found(entry(2, Vec::new(), 0), asked).is_empty(),
            "cut short"
        );
        rig.teams.shutdown();
    }
}
