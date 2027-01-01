//! Sources, the Scan job, and the reconciliation that writes a walk into
//! the tables. A series the walk no longer produces goes missing rather
//! than away when Anibeam alone tracked it, or when it came with an import
//! and no scan has found its files yet. Any other goes with its row.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OptionalExtension, Transaction, params, params_from_iter};

use crate::Library;
use crate::cards;
use crate::drives;
use crate::history;
use crate::mounts;
use crate::readings;
use crate::renames;
use crate::sidecar::sidecars_of;
use crate::walk::{self, ScannedSeries};
use crate::watcher::Trigger;
use anibeam_contract::i18n::tr;
use anibeam_contract::*;
use anibeam_foundation::jobs::{Finished, JobCtx};
use anibeam_foundation::paths::{normalise, under};
use anibeam_foundation::services::Services;
use anibeam_foundation::store::sql::placeholders;
use anibeam_foundation::sync::recover;
use anibeam_foundation::time;

/// How long a folder has to sit still before the core believes the copying
/// into it has finished and a match is worth attempting.
pub const SETTLE: Duration = Duration::from_secs(4);

/// The library's in-memory state, the part that has no column.
#[derive(Default)]
pub struct LibraryState {
    pub movie_folders: Mutex<HashMap<u64, Vec<String>>>,
    /// One armed settle timer per series, re-armed on every reconcile that
    /// touched it, so the timer only fires once the folder stops changing.
    pub settle: Mutex<HashMap<u64, tokio::task::JoinHandle<()>>>,
    /// Paths the watcher reported that no scan has looked at yet. Scan runs
    /// one at a time, so a trigger arriving while a scan is walking waits
    /// here and the running job comes back for it.
    pub pending_paths: Mutex<Vec<String>>,
    /// Files a backend without close-write reported, each waiting for its
    /// size to hold still before it is taken in. Empty on Linux.
    pub settling: Mutex<HashSet<String>>,
    /// Series whose auto-match is running right now, filled by Task 16. A
    /// settle timer is never armed for one of these: the match it would ask
    /// for is already under way.
    pub match_in_flight: Mutex<HashSet<u64>>,
    /// Sources a person asked to scan by name, each with the job that was to do it, None until
    /// that is known: what it finds is the library, also with the drive it was on before gone
    /// (`drives::remember`). A later job may find the drive out, so one that was cancelled
    /// leaves nothing to it, and one that `finished` before it was asked leaves it all.
    asked: Mutex<HashMap<u64, Option<u64>>>,
    /// The last scan that ran to its end. Until its slot is free, a call is still handed its id
    /// though it takes no more scopes.
    finished: AtomicU64,
    /// Scopes asked for while a scan was already walking. Scan runs one at
    /// a time, so those calls were handed the running job's id, and that
    /// job resolved its targets before the request existed: without this
    /// the request is simply lost. The drain loop takes them.
    pending_scopes: Mutex<PendingScopes>,
    /// Folders that are there without their shows, a source's own or one inside
    /// it that a drive is mounted on, and the activity log says so already.
    refused: Mutex<HashMap<String, Without>>,
    /// By source, what its drive failed to give and will be asked for again.
    owed: Mutex<HashMap<u64, Owed>>,
    /// How often in a row a source was read and could not be written.
    unwritten: Mutex<HashMap<u64, u32>>,
}

/// Folders and files a drive or a server failed to give, all of them since the
/// source was last read without a failure.
#[derive(Default)]
struct Owed {
    /// The path of the source.
    source: String,
    paths: HashSet<String>,
    /// How often they have been asked for again.
    tries: u32,
    /// What will ask next.
    timer: Option<tokio::task::JoinHandle<()>>,
    /// It has asked, and no scan has read the source since.
    due: bool,
}

impl Drop for Owed {
    fn drop(&mut self) {
        if let Some(timer) = &self.timer {
            timer.abort();
        }
    }
}

/// A whole library, whole sources and single series, in the order the drain
/// loop honours them. `all` swallows the other two, since a full walk
/// covers every source and every series in it.
#[derive(Default)]
struct PendingScopes {
    all: bool,
    launch: bool,
    sources: HashSet<u64>,
    series: HashSet<u64>,
}

impl LibraryState {
    fn folders(&self) -> MutexGuard<'_, HashMap<u64, Vec<String>>> {
        recover(&self.movie_folders)
    }

    pub fn movie_folders_for(&self, source: u64) -> Vec<String> {
        self.folders().get(&source).cloned().unwrap_or_default()
    }

    fn set_movie_folders(&self, source: u64, folders: Vec<String>) {
        self.folders().insert(source, folders);
    }

    fn forget_source(&self, source: u64, path: &str) {
        self.folders().remove(&source);
        recover(&self.refused).retain(|p, _| !under(p, path));
        recover(&self.owed).remove(&source);
        recover(&self.unwritten).remove(&source);
    }

    pub(crate) fn push_pending(&self, paths: Vec<String>) {
        recover(&self.pending_paths).extend(paths);
    }

    fn take_pending(&self) -> Vec<String> {
        std::mem::take(&mut *recover(&self.pending_paths))
    }

    fn pending_is_empty(&self) -> bool {
        recover(&self.pending_paths).is_empty()
    }

    /// Keeps a scope the running scan cannot be speaking for. Paths go on
    /// the path queue, which the drain already reads.
    fn remember_scope(&self, scope: ScanScope) {
        match scope {
            ScanScope::Paths(paths) => self.push_pending(paths),
            ScanScope::All => {
                let mut pending = recover(&self.pending_scopes);
                pending.all = true;
                pending.launch = false;
                pending.sources.clear();
                pending.series.clear();
            }
            ScanScope::Launch => {
                let mut pending = recover(&self.pending_scopes);
                pending.launch = !pending.all;
            }
            ScanScope::Source(id) => {
                let mut pending = recover(&self.pending_scopes);
                if !pending.all {
                    pending.sources.insert(id);
                }
            }
            ScanScope::Series(id) => {
                let mut pending = recover(&self.pending_scopes);
                if !pending.all {
                    pending.series.insert(id);
                }
            }
        }
    }

    /// The next pass the running scan owes, taken off the queue, or nothing
    /// when it owes none and the job can finish.
    fn take_next_scope(&self) -> Option<ScanScope> {
        {
            let mut pending = recover(&self.pending_scopes);
            if pending.all {
                *pending = PendingScopes::default();
                return Some(ScanScope::All);
            }
            if std::mem::take(&mut pending.launch) {
                return Some(ScanScope::Launch);
            }
            // Smallest id first, so a run of queued scopes is walked in a
            // deterministic order rather than a hash set's.
            if let Some(id) = pending.sources.iter().copied().min() {
                pending.sources.remove(&id);
                return Some(ScanScope::Source(id));
            }
            if let Some(id) = pending.series.iter().copied().min() {
                pending.series.remove(&id);
                return Some(ScanScope::Series(id));
            }
        }
        if self.pending_is_empty() {
            None
        } else {
            Some(ScanScope::Paths(Vec::new()))
        }
    }

    pub fn is_matching(&self, series: u64) -> bool {
        recover(&self.match_in_flight).contains(&series)
    }
}

#[derive(Clone, Debug)]
pub enum ScanScope {
    /// Every source, whatever is there now, because a person asked.
    All,
    /// Every source, as the app starts. Nobody asked, so a folder that came or
    /// went meanwhile still has to hold its shows.
    Launch,
    Source(u64),
    Series(u64),
    Paths(Vec<String>),
}

/// A file row as it stood before this reconcile: what decides whether its
/// series changed, and where its history sits.
struct OldRow {
    id: u64,
    mtime: i64,
    /// kind, number, season, extra kind, extra index, label
    reading: (
        String,
        Option<f64>,
        Option<u32>,
        Option<String>,
        Option<u32>,
        String,
    ),
    key: String,
    /// As its column holds them.
    sidecars: String,
}

#[derive(Default, Debug)]
pub struct Reconciled {
    pub added: Vec<u64>,
    pub changed: Vec<u64>,
    pub removed: Vec<u64>,
    /// Blank rows dropped so an older row could take their path.
    pub deleted: Vec<u64>,
    /// Gone series forgotten because nothing but their folder held them
    /// (#1738); a gone series Anibeam alone tracked stays in `removed`.
    pub forgotten: Vec<u64>,
}

/// What `series.awaits_files` says of a show an import stored (#2238).
const FOUND: i64 = 0;
const WAITS: i64 = 1;
const FOUND_ELSEWHERE: i64 = 2;

pub(crate) struct Existing {
    pub(crate) id: u64,
    pub(crate) missing: bool,
    /// An import stored it and no scan has found it since (#2238), or it is missing since the
    /// folder it was found in elsewhere turned out to be several shows.
    awaits_files: bool,
    /// Its files are there, or were, but not in the folder its match was made with, so they
    /// may be another show's.
    found_elsewhere: bool,
    /// The folder its files were in when its match and history were made
    /// (#2238). None until a scan has written it.
    pub(crate) files_folder: Option<String>,
    name: String,
}

/// True when a series row carries nothing the user gave it: no match, not
/// hidden, no track choice, no episode count set by hand, no list entry, no
/// schedule note and no history.
pub(crate) fn is_blank(tx: &Transaction, id: u64) -> Result<bool, CoreError> {
    Ok(tx.query_row(
        "SELECT provider IS NULL AND confirmed = 0 AND anilist_id IS NULL AND mal_id IS NULL
            AND tmdb_id IS NULL AND tvmaze_id IS NULL AND hidden = 0 AND track_choice IS NULL
            AND episodes_set IS NULL AND episodes_set_season IS NULL
            AND NOT EXISTS (SELECT 1 FROM local_lists WHERE series_id = ?1
                             AND (status IS NOT NULL OR score IS NOT NULL))
            AND NOT EXISTS (SELECT 1 FROM schedule_notes WHERE series_id = ?1)
            AND NOT EXISTS (SELECT 1 FROM watch_log WHERE series_id = ?1)
            AND NOT EXISTS (SELECT 1 FROM views WHERE series_id = ?1)
            AND NOT EXISTS (SELECT 1 FROM completed WHERE series_id = ?1)
            AND NOT EXISTS (SELECT 1 FROM resume_points WHERE series_id = ?1)
         FROM series WHERE id = ?1",
        params![id as i64],
        |r| r.get(0),
    )?)
}

/// True when a row has a match or a watch history, the things a tie-break
/// between old rows may go by.
fn has_match_or_history(tx: &Transaction, id: u64) -> Result<bool, CoreError> {
    Ok(tx.query_row(
        "SELECT provider IS NOT NULL OR confirmed <> 0
            OR EXISTS (SELECT 1 FROM views WHERE series_id = ?1)
            OR EXISTS (SELECT 1 FROM completed WHERE series_id = ?1)
            OR EXISTS (SELECT 1 FROM resume_points WHERE series_id = ?1)
         FROM series WHERE id = ?1",
        params![id as i64],
        |r| r.get(0),
    )?)
}

/// True when a series whose folder is gone is still worth keeping (#1738):
/// Anibeam tracked it (a view, a finished episode, a resume point, a log
/// line or a local list entry) and no tracker list holds it for any profile.
/// Anything else is forgotten with its folder: nothing on disk and nothing
/// only this device knows.
fn previously_tracked(tx: &Transaction, id: u64) -> Result<bool, CoreError> {
    Ok(tx.query_row(
        "SELECT (EXISTS (SELECT 1 FROM views WHERE series_id = s.id)
                 OR EXISTS (SELECT 1 FROM completed WHERE series_id = s.id)
                 OR EXISTS (SELECT 1 FROM resume_points WHERE series_id = s.id)
                 OR EXISTS (SELECT 1 FROM watch_log WHERE series_id = s.id)
                 OR EXISTS (SELECT 1 FROM local_lists WHERE series_id = s.id AND status IS NOT NULL))
            AND NOT EXISTS (SELECT 1 FROM tracker_entries t
                             WHERE t.status IS NOT NULL
                               AND ((t.tracker = 'anilist' AND t.media_id = s.anilist_id)
                                 OR (t.tracker = 'mal' AND t.media_id = s.mal_id)))
         FROM series s WHERE s.id = ?1",
        params![id as i64],
        |r| r.get(0),
    )?)
}

/// A show's row whose path the walk did not produce.
struct Orphan {
    path: String,
    id: u64,
    missing: bool,
    awaits_files: bool,
}

/// Specials, OVA, Extras or a later season, by the folder's own name.
fn is_side(path: &str) -> bool {
    Path::new(path)
        .file_name()
        .is_some_and(|n| walk::is_side_folder(&n.to_string_lossy()))
}

/// A folder of the show that is not its first season: a side folder, unless its name says it
/// has the first season too (`Show S01+OVA`) or the show's title has the word (`Special A`).
fn is_beside(path: &str, show: &str) -> bool {
    is_side(path)
        && !(Path::new(path).parent() == Some(Path::new(show))
            && part_in(path, show) == Some(walk::Part::Season(1)))
}

fn files_on_record(tx: &Transaction, id: u64) -> Result<HashSet<String>, CoreError> {
    let mut stmt = tx.prepare_cached("SELECT path FROM files WHERE series_id = ?1")?;
    let files = stmt.query_map(params![id as i64], |r| r.get(0))?;
    Ok(files.collect::<Result<_, _>>()?)
}

fn shares_a_file(old: &HashSet<String>, s: &ScannedSeries) -> bool {
    s.files.iter().any(|f| old.contains(&f.path))
}

/// Whether any of the show's files is in the folder a row is at.
fn has_files_in(s: &ScannedSeries, folder: &str) -> bool {
    s.files.iter().any(|f| under(&f.path, folder))
}

/// What is right inside the show's own folder on the way to a path in it.
fn child_of<'a>(path: &'a Path, show: &str) -> Option<&'a Path> {
    path.ancestors()
        .find(|p| p.parent() == Some(Path::new(show)))
}

/// The part of the show that is in a folder: its own folder is the first season's, and one
/// inside it says it by its name. None for a folder with a title of its own.
fn part_in(folder: &str, show: &str) -> Option<walk::Part> {
    if folder == show {
        return Some(walk::Part::Season(1));
    }
    walk::part_of_show(
        &child_of(Path::new(folder), show)?
            .file_name()?
            .to_string_lossy(),
        &Path::new(show).file_name()?.to_string_lossy(),
    )
}

/// `Season 1` right inside the show's own folder, with nothing else in its name.
fn is_plain_first_season(path: &str, show: &str) -> bool {
    let name = |path: &str| Some(Path::new(path).file_name()?.to_string_lossy().into_owned());
    Path::new(path).parent() == Some(Path::new(show))
        && part_in(path, show) == Some(walk::Part::Season(1))
        && name(path)
            .zip(name(show))
            .is_some_and(|(folder, show)| walk::is_part_folder(&folder, &show))
}

/// The part of the show a file of it is. One loose in the show's own folder says it by its
/// number, and a film there is none.
fn part_of_file(f: &walk::ScannedFile, show: &str) -> Option<walk::Part> {
    let path = Path::new(&f.path);
    if path.parent() != Some(Path::new(show)) {
        return part_in(path.parent()?.to_str()?, show);
    }
    let name = path.file_name()?.to_string_lossy();
    let is_film = walk::names_a_film(&name, &Path::new(show).file_name()?.to_string_lossy());
    (f.classified.extra.is_none() && !is_film && crate::classifier::names_a_number(&name))
        .then(|| walk::Part::of_season(f.classified.season.unwrap_or(1)))
}

/// Whether two folders inside the show's own are of one title, whichever release each is.
fn is_same_title(a: &str, b: &str, show: &str) -> bool {
    let name = |folder: &str| {
        let name = child_of(Path::new(folder), show)?.file_name()?;
        Some(name.to_string_lossy().into_owned())
    };
    name(a)
        .zip(name(b))
        .is_some_and(|(a, b)| walk::is_same_title(&a, &b))
}

/// Whether what is right inside the show's own folder on the way to a file says by its name
/// that it is not of what a row's own folder is for (`Show (2001) S01`, `Show (2019) S01`).
fn is_told_apart(f: &walk::ScannedFile, row: &str, show: &str) -> bool {
    let name = |path: &str| {
        let name = child_of(Path::new(path), show)?.file_name()?;
        Some(name.to_string_lossy().into_owned())
    };
    name(&f.path)
        .zip(name(row))
        .is_some_and(|(a, b)| walk::are_told_apart(&a, &b))
}

/// Whether a folder inside the show's own goes by the title of what a row's folder is for, and
/// by nothing that says it is something else: the show's title for its first season, or the
/// one that folder has of its own.
fn may_be_the_same(folder: &str, row: &str, show: &str) -> bool {
    let name = |path: &str| Some(Path::new(path).file_name()?.to_string_lossy().into_owned());
    let inside = |path: &str| name(child_of(Path::new(path), show)?.to_str()?);
    let title = match part_in(row, show) {
        Some(walk::Part::Season(1)) => name(show),
        None => inside(row),
        Some(_) => None,
    };
    inside(folder)
        .zip(title)
        .is_some_and(|(folder, title)| walk::may_be_of_show(&folder, &title))
}

/// Whether a show has files of what a row's own folder is for, in a folder by another name:
/// the same part of the show (`Season 1`, `Show S01 1080p`) or another release of one title.
fn has_the_same(s: &ScannedSeries, row: &str) -> bool {
    let part = part_in(row, &s.path);
    let folder_of = |f: &walk::ScannedFile| {
        let folder = Path::new(&f.path).parent()?.to_str()?;
        Some(folder.to_string())
    };
    s.files.iter().any(|f| {
        (part.is_some() && part_of_file(f, &s.path) == part && !is_told_apart(f, row, &s.path))
            || folder_of(f).is_some_and(|folder| {
                is_same_title(&folder, row, &s.path)
                    || (may_be_the_same(&folder, row, &s.path) && !is_told_apart(f, row, &s.path))
            })
    })
}

/// Whether all of a show's files are of something else than a row's own folder is for:
/// another part of the show, or another show of the same title.
fn is_another(s: &ScannedSeries, row: &str) -> bool {
    let part = part_in(row, &s.path);
    s.files.iter().all(|f| {
        is_told_apart(f, row, &s.path)
            || part.is_some_and(|part| part_of_file(f, &s.path).is_some_and(|p| p != part))
    })
}

/// Whether a show has files where a row's were when its match was made: in that folder, or for
/// one that is the show's own, loose, in several folders of it or in a plain `Season 1`.
fn is_in_its_folder(s: &ScannedSeries, folder: &str) -> bool {
    if folder != s.path {
        return has_files_in(s, folder);
    }
    let inside = |path: &str| -> Option<String> {
        let path = child_of(Path::new(path).parent()?, &s.path)?;
        Some(path.to_str()?.to_string())
    };
    let mut files = s
        .files
        .iter()
        .map(|f| f.path.as_str())
        .filter(|f| inside(f).is_none_or(|folder| !is_beside(&folder, &s.path)))
        .peekable();
    files.peek().is_some() && {
        let all = folder_with_all(files, &s.path);
        all == s.path
            || child_of(Path::new(&all), &s.path)
                .and_then(Path::to_str)
                .is_some_and(|folder| is_plain_first_season(folder, &s.path))
    }
}

/// The folder that has all of a show's files, the show's own or one in it.
pub(crate) fn folder_with_all<'a>(files: impl IntoIterator<Item = &'a str>, show: &str) -> String {
    let mut files = files.into_iter();
    let mut folder = files
        .next()
        .and_then(|f| Path::new(f).parent()?.to_str())
        .filter(|f| under(f, show))
        .unwrap_or(show);
    for f in files {
        while folder != show && !under(f, folder) {
            folder = Path::new(folder)
                .parent()
                .and_then(Path::to_str)
                .unwrap_or(show);
        }
    }
    folder.to_string()
}

/// Drops a missing row that waits at the show's path for one that was on disk until this scan
/// and holds what the user gave it: a match of their own or a history. The missing one stays
/// when Anibeam alone tracks it.
fn give_way(
    tx: &Transaction,
    o: &Orphan,
    s: &ScannedSeries,
    existing: &mut HashMap<(String, String), Existing>,
    deleted: &mut Vec<u64>,
) -> Result<(), CoreError> {
    let key = (SeriesKind::Show.as_str().to_string(), s.path.clone());
    let Some(waiting) = existing
        .get(&key)
        .filter(|e| e.missing && e.awaits_files)
        .map(|e| e.id)
    else {
        return Ok(());
    };
    let is_the_users = !o.missing
        && !o.awaits_files
        && tx.query_row(
            "SELECT confirmed <> 0
                OR EXISTS (SELECT 1 FROM views WHERE series_id = ?1)
                OR EXISTS (SELECT 1 FROM completed WHERE series_id = ?1)
                OR EXISTS (SELECT 1 FROM resume_points WHERE series_id = ?1)
             FROM series WHERE id = ?1",
            params![o.id as i64],
            |r| r.get(0),
        )?;
    if is_the_users && !previously_tracked(tx, waiting)? {
        tx.execute("DELETE FROM series WHERE id = ?1", params![waiting as i64])?;
        deleted.push(waiting);
        existing.remove(&key);
    }
    Ok(())
}

/// Gives a row the path of the show the walk read its files as. A row already
/// there is dropped when blank, and keeps the path otherwise.
fn repoint(
    tx: &Transaction,
    (id, from): (u64, &str),
    s: &ScannedSeries,
    existing: &mut HashMap<(String, String), Existing>,
    deleted: &mut Vec<u64>,
) -> Result<bool, CoreError> {
    let show = SeriesKind::Show.as_str().to_string();
    let key = (show.clone(), s.path.clone());
    if let Some(e) = existing.get(&key) {
        if !is_blank(tx, e.id)? {
            return Ok(false);
        }
        tx.execute("DELETE FROM series WHERE id = ?1", params![e.id as i64])?;
        deleted.push(e.id);
    }
    tx.execute(
        "UPDATE series SET path = ?2, folder_name = ?3 WHERE id = ?1",
        params![id as i64, s.path, s.name],
    )?;
    if let Some(mut e) = existing.remove(&(show, from.to_string())) {
        e.files_folder = Some(if under(from, &s.path) {
            e.files_folder.unwrap_or_else(|| from.to_string())
        } else {
            s.path.clone()
        });
        existing.insert(key, e);
    }
    Ok(true)
}

/// A show now read one folder up, or one down, keeps its old row, moved to the
/// new path. The move up needs one old row under that path that shares a file
/// with the show: a sample it held or an episode deleted since need not be
/// there, or else the only one with a match or a history; a Specials, OVA,
/// Extras or later-season row never moves, and a new-path row is dropped first
/// only when blank. Returns (moved, dropped).
///
/// A missing row, or one that waits for its files (#2238), has none to share,
/// so the show's files being in its own folder stand in for that. When no such
/// row's folder has any of them, the folder may have come under another name. A
/// missing row then takes it unless it is for another part of the show, and one
/// that waits only when it is for the same part or has the same title, since any
/// other may be another show's (`Gundam/Wing`, `Gundam/Seed`). Both give way to
/// one that could take the path and whose files are known, and a waiting row to
/// a blank one that waits at the path itself, whose own files are on their way.
///
/// The move down is to the folder the row's match and history were made with,
/// when a show is read there: whatever came to the row since is another's. The
/// name of a folder is no proof that it is the same show, so the row goes to no
/// other, but for one: a row whose match was made for the show's own folder, as
/// by an import, goes to a plain `Season 1` that has all its files. A match
/// nobody confirmed was made for the old name, so the show is matched again when
/// it goes by another one there, but not when that folder is only named for a
/// part of it.
fn repoint_moved_shows(
    tx: &Transaction,
    scanned: &[&ScannedSeries],
    in_scope: &dyn Fn(&str) -> bool,
    is_unsure: &dyn Fn(&str) -> bool,
    existing: &mut HashMap<(String, String), Existing>,
) -> Result<(Vec<u64>, Vec<u64>), CoreError> {
    let show = SeriesKind::Show.as_str();
    let scanned_keys: HashSet<(&str, &str)> = scanned
        .iter()
        .map(|s| (s.kind.as_str(), s.path.as_str()))
        .collect();
    let mut orphans: Vec<Orphan> = Vec::new();
    for ((kind, path), e) in existing.iter() {
        if kind != show || scanned_keys.contains(&(kind.as_str(), path.as_str())) {
            continue;
        }
        // One whose folder, or something in it, was not read may be there after all.
        let gone = e.missing || e.awaits_files;
        if gone && is_unsure(path) && (e.missing || files_on_record(tx, e.id)?.is_empty()) {
            continue;
        }
        if in_scope(path) {
            orphans.push(Orphan {
                path: path.clone(),
                id: e.id,
                missing: e.missing,
                awaits_files: e.awaits_files,
            });
        }
    }
    if orphans.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    orphans.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    let mut moved: Vec<u64> = Vec::new();
    let mut deleted: Vec<u64> = Vec::new();
    for s in scanned.iter().filter(|s| s.kind == SeriesKind::Show) {
        let above_waits = existing
            .get(&(show.to_string(), s.path.clone()))
            .is_some_and(|e| e.awaits_files);
        // Out of scope or not, a gone row whose folder has files again is
        // there under its own name.
        let other_name = !existing.iter().any(|((kind, path), e)| {
            (e.awaits_files || e.missing)
                && kind == show
                && *path != s.path
                && under(path, &s.path)
                && !is_beside(path, &s.path)
                && has_files_in(s, path)
        });
        // With whether its files on record are here
        let mut found: Vec<(&Orphan, bool)> = Vec::new();
        let mut read_here: Vec<&Orphan> = Vec::new();
        let mut known = false;
        for o in &orphans {
            if o.path == s.path || !under(&o.path, &s.path) || moved.contains(&o.id) {
                continue;
            }
            let child = Path::new(&o.path).parent() == Some(Path::new(&s.path));
            let here = has_files_in(s, &o.path);
            let renamed = o.missing && child && other_name;
            let is_known = !o.missing && shares_a_file(&files_on_record(tx, o.id)?, s);
            if o.awaits_files && here {
                read_here.push(o);
            }
            let fits = is_known
                || if o.awaits_files {
                    !above_waits && (here || (renamed && has_the_same(s, &o.path)))
                } else {
                    o.missing && ((here && child) || (renamed && !is_another(s, &o.path)))
                };
            if fits {
                known |= is_known && !is_beside(&o.path, &s.path) && !is_blank(tx, o.id)?;
                found.push((o, is_known));
            }
        }
        if known {
            found.retain(|(_, is_known)| *is_known);
        }
        let mut found: Vec<&Orphan> = found.into_iter().map(|(o, _)| o).collect();
        // Several old rows fit when a wrapper used to split the show: the
        // one with a match or a history wins, if only one has, or else the
        // only one with anything else the user gave it.
        if found.len() > 1 {
            found.retain(|o| !is_beside(&o.path, &s.path));
            let (mut held, mut kept) = (Vec::new(), Vec::new());
            for o in found {
                if has_match_or_history(tx, o.id)? {
                    held.push(o);
                } else if !is_blank(tx, o.id)? {
                    kept.push(o);
                }
            }
            found = if held.is_empty() { kept } else { held };
        }
        let took = match found[..] {
            [o] if !is_beside(&o.path, &s.path) => {
                give_way(tx, o, s, existing, &mut deleted)?;
                repoint(tx, (o.id, &o.path), s, existing, &mut deleted)?.then_some(o.id)
            }
            _ => None,
        };
        moved.extend(took);
        // The rest of the rows an import stored for this one show have been
        // found, here. One with anything the user gave it waits on.
        for o in read_here.into_iter().filter(|o| took != Some(o.id)) {
            if is_blank(tx, o.id)? {
                tx.execute(
                    "UPDATE series SET awaits_files = 0 WHERE id = ?1",
                    params![o.id as i64],
                )?;
                if let Some(e) = existing.get_mut(&(show.to_string(), o.path.clone())) {
                    e.awaits_files = false;
                }
            }
        }
    }
    // The other way: the first of a show's season folders reads as the show
    // itself until the second is there. The row goes back down to the one
    // folder that has its files.
    for o in &orphans {
        if moved.contains(&o.id) {
            continue;
        }
        let files = files_on_record(tx, o.id)?;
        let parts: Vec<&ScannedSeries> = scanned
            .iter()
            .copied()
            .filter(|s| {
                s.kind == SeriesKind::Show && under(&s.path, &o.path) && shares_a_file(&files, s)
            })
            .collect();
        let row = existing.get(&(show.to_string(), o.path.clone()));
        let name = row.map(|e| e.name.clone());
        let folder = row
            .and_then(|e| e.files_folder.clone())
            .unwrap_or_else(|| folder_with_all(files.iter().map(String::as_str), &o.path));
        // The very folder its match was made with is its own, whatever came to the row since.
        let own = scanned
            .iter()
            .copied()
            .find(|s| s.kind == SeriesKind::Show && s.path == folder && under(&s.path, &o.path));
        let only = match parts[..] {
            [s] if files.iter().all(|f| under(f, &s.path))
                && (under(&folder, &s.path)
                    || folder == o.path && is_plain_first_season(&s.path, &o.path)) =>
            {
                Some(s)
            }
            _ => None,
        };
        if let Some(s) = own.or(only)
            && !is_beside(&s.path, &o.path)
            && repoint(tx, (o.id, &o.path), s, existing, &mut deleted)?
        {
            if name.is_some_and(|name| name != s.name) && part_in(&s.path, &o.path).is_none() {
                tx.execute(
                    "UPDATE series SET provider = NULL, anilist_id = NULL, mal_id = NULL, tmdb_id = NULL,
                            tmdb_kind = NULL, tvmaze_id = NULL, matched_at = NULL,
                            attempted_at = NULL, attempt_version = NULL
                     WHERE id = ?1 AND provider IS NOT NULL AND confirmed = 0",
                    params![o.id as i64],
                )?;
            }
            moved.push(o.id);
        }
    }
    Ok((moved, deleted))
}

/// The walk with what is known of each `unknown` file put in from its row. One
/// without a row is left out until it can be read. A subtitle that failed, or that
/// a folder that failed did not name, stays with its video.
fn as_on_record(
    tx: &Transaction,
    scanned: &[ScannedSeries],
    unknown: &HashSet<&str>,
) -> Result<Vec<ScannedSeries>, CoreError> {
    let mut row = tx.prepare_cached("SELECT size, mtime, sidecars FROM files WHERE path = ?1")?;
    let mut out = Vec::with_capacity(scanned.len());
    for s in scanned {
        let mut s = s.clone();
        let mut files = Vec::with_capacity(s.files.len());
        for mut f in std::mem::take(&mut s.files) {
            let known: Option<(i64, i64, String)> = row
                .query_row([&f.path], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .optional()?;
            let unseen = unknown.contains(f.path.as_str());
            let Some((size, mtime, sidecars)) = known else {
                if !unseen {
                    files.push(f);
                }
                continue;
            };
            let mut sidecars = sidecars_of(&sidecars);
            if unseen {
                (f.size, f.mtime, f.sidecars) = (size as u64, mtime, sidecars);
            } else {
                sidecars.retain(|s| {
                    let folder = Path::new(&s.path).parent().and_then(Path::to_str);
                    let failed = unknown.contains(s.path.as_str())
                        || folder.is_some_and(|f| unknown.contains(f));
                    failed && !f.sidecars.iter().any(|now| now.path == s.path)
                });
                if !sidecars.is_empty() {
                    f.sidecars.append(&mut sidecars);
                    f.sidecars.sort_by(|a, b| a.path.cmp(&b.path));
                }
            }
            files.push(f);
        }
        if !files.is_empty() {
            s.files = files;
            out.push(s);
        }
    }
    Ok(out)
}

fn has_one_of(tx: &Transaction, series: u64, files: &HashSet<&str>) -> Result<bool, CoreError> {
    let mut stmt = tx.prepare_cached("SELECT path FROM files WHERE series_id = ?1")?;
    let mut rows = stmt.query([series as i64])?;
    while let Some(row) = rows.next()? {
        if files.contains(row.get::<_, String>(0)?.as_str()) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What a scan of `paths` alone has to answer for. A folder that comes or goes
/// can change how the ones around it are read: a second season folder makes one
/// show two, and the files of the first are then in another series (#2143). So
/// each path stands for the highest series that holds it, on record or in the
/// walk, with everything under it. A series the walk names anew was read by
/// what is beside it too, and so may one be that is in no series yet and shares
/// a folder of the source with a path. A new show elsewhere is not looked at.
///
/// Two things wait for a full scan. A folder can change the season of one beside
/// it and not its name (`1st Season/Disc 1`), and the season on record is not
/// always the walk's, as a match or a quick fix sets it. And one that goes can
/// leave a folder beside it too deep to be read as a show: its files are there,
/// so its row stays until then.
fn whole_shows(
    tx: &Transaction,
    source_id: u64,
    paths: &[String],
    scanned: &[ScannedSeries],
    existing: &HashMap<(String, String), Existing>,
) -> Result<Vec<String>, CoreError> {
    let source: String = tx.query_row(
        "SELECT path FROM sources WHERE id = ?1",
        params![source_id as i64],
        |r| r.get(0),
    )?;
    let folder = |path| Path::new(path).strip_prefix(&source).ok()?.iter().next();
    let folders: HashSet<_> = paths.iter().filter_map(|p| folder(p.as_str())).collect();
    let mut named: Vec<&String> = paths.iter().collect();
    for s in scanned {
        let anew = match existing.get(&(s.kind.as_str().to_string(), s.path.clone())) {
            Some(e) => e.name != s.name,
            None => {
                folder(s.path.as_str()).is_some_and(|f| folders.contains(f))
                    && !renames::on_record(tx, s)?
            }
        };
        if anew {
            named.push(&s.path);
        }
    }
    let known = existing.keys().map(|(_, path)| path);
    let series: Vec<&String> = known.chain(scanned.iter().map(|s| &s.path)).collect();
    let highest = |path: &String| {
        let above = series.iter().copied().filter(|s| under(path, s));
        above.min_by_key(|s| s.len()).unwrap_or(path).clone()
    };
    Ok(named.into_iter().map(highest).collect())
}

/// Writes one source's walk into the tables. `only_under` limits the work to
/// the shows the given paths are in ([`whole_shows`]) and to what lies under
/// the paths: a series inside that scope the walk did not produce is marked
/// missing exactly as a full scan would mark it, and only series outside it are
/// left alone. A renamed series is the exception: it moves when either of its
/// two paths is in the scope.
///
/// What is on record of a file in `unknown` stays: the walk read the rest as if it
/// were there ([`walk::Walked`]).
pub fn reconcile_source(
    tx: &Transaction,
    source_id: u64,
    scanned: &[ScannedSeries],
    unknown: &[String],
    only_under: Option<&[String]>,
    now: i64,
) -> Result<Reconciled, CoreError> {
    let mut out = Reconciled::default();
    let touches = |p: &str, all: &[String]| all.iter().any(|r| under(p, r) || under(r, p));
    let mut existing: HashMap<(String, String), Existing> = HashMap::new();
    {
        let mut stmt = tx.prepare(
            "SELECT id, kind, path, missing_since, folder_name, awaits_files, files_folder FROM series WHERE source_id = ?1",
        )?;
        let rows = stmt.query_map(params![source_id as i64], |r| {
            let missing = r.get::<_, Option<i64>>(3)?.is_some();
            let awaits: i64 = r.get(5)?;
            Ok((
                (r.get::<_, String>(1)?, r.get::<_, String>(2)?),
                Existing {
                    id: r.get::<_, i64>(0)? as u64,
                    missing,
                    name: r.get(4)?,
                    awaits_files: awaits == WAITS || awaits == FOUND_ELSEWHERE && missing,
                    found_elsewhere: awaits == FOUND_ELSEWHERE,
                    files_folder: r.get(6)?,
                },
            ))
        })?;
        for row in rows {
            let (key, value) = row?;
            existing.insert(key, value);
        }
    }
    let scope = only_under
        .map(|paths| whole_shows(tx, source_id, paths, scanned, &existing))
        .transpose()?;
    let in_scope = |p: &str| {
        let roots = scope.as_deref();
        roots.is_none_or(|roots| roots.iter().any(|root| under(p, root)))
    };
    let unseen: HashSet<&str> = unknown.iter().map(String::as_str).collect();
    let filled;
    let scanned = if unknown.is_empty() {
        scanned
    } else {
        filled = as_on_record(tx, scanned, &unseen)?;
        &filled
    };
    let renamed = renames::follow(tx, source_id, scanned, &unseen, &in_scope, &mut existing)?;
    let scanned_keys: HashSet<(&str, &str)> = scanned
        .iter()
        .map(|s| (s.kind.as_str(), s.path.as_str()))
        .collect();
    // A series renamed out of the scope is written like one in it.
    let followed = |s: &ScannedSeries| {
        !renamed.moved.is_empty()
            && existing
                .get(&(s.kind.as_str().to_string(), s.path.clone()))
                .is_some_and(|e| renamed.moved.contains(&e.id))
    };
    let in_scope_series: Vec<&ScannedSeries> = scanned
        .iter()
        .filter(|s| in_scope(&s.path) || followed(s))
        .collect();
    let is_unsure = |p: &str| touches(p, unknown);
    let (mut moved, deleted) =
        repoint_moved_shows(tx, &in_scope_series, &in_scope, &is_unsure, &mut existing)?;
    moved.extend(renamed.moved);
    out.deleted = renamed.deleted;
    out.deleted.extend(deleted);
    // A blank film an import stored whose file now reads as an episode has been
    // found, as part of that show. One with anything the user gave it waits on:
    // a film copied before the show beside it reads as an episode until then.
    for f in in_scope_series
        .iter()
        .filter(|s| s.kind == SeriesKind::Show)
        .flat_map(|s| &s.files)
    {
        let film = (SeriesKind::Movie.as_str().to_string(), f.path.clone());
        if let Some(e) = existing.get_mut(&film).filter(|e| e.awaits_files)
            && is_blank(tx, e.id)?
        {
            tx.execute(
                "UPDATE series SET awaits_files = 0 WHERE id = ?1",
                params![e.id as i64],
            )?;
            e.awaits_files = false;
        }
    }
    // What an import stored that this walk did not find either.
    let waiting: Vec<String> = existing
        .iter()
        .filter(|((kind, path), e)| {
            e.awaits_files && !scanned_keys.contains(&(kind.as_str(), path.as_str()))
        })
        .map(|((_, path), _)| path.clone())
        .collect();

    // What the user said files are (#170), by path; few, so read once.
    let fixes = readings::load_fixes(tx)?;
    let mut seen: HashSet<u64> = HashSet::new();
    // Series that lost a file to another one during this reconcile. A file
    // changes series without moving on disk whenever the walk reclassifies
    // the folder above it, and both rows exist at once inside this
    // transaction, so the row is handed over rather than inserted twice.
    let mut lost_a_file: HashSet<u64> = HashSet::new();
    for s in in_scope_series {
        let key = (s.kind.as_str().to_string(), s.path.clone());
        // A name read without what is beside the files is no better than the one on record.
        let all_unseen = s.files.iter().all(|f| unseen.contains(f.path.as_str()));
        let mut renamed = false;
        let is_show = s.kind == SeriesKind::Show;
        let now_in = folder_with_all(s.files.iter().map(|f| f.path.as_str()), &s.path);
        let (id, was_missing, is_new) = match existing.get(&key) {
            Some(e) => {
                // The same path under a new name is a better reading of it. The auto-match
                // searched for the old one, so a miss gets another look; a match the user
                // cleared has no version and stays out.
                renamed = e.name != s.name && !all_unseen;
                if renamed {
                    tx.execute(
                        "UPDATE series SET attempted_at = NULL, attempt_version = NULL
                         WHERE id = ?1 AND provider IS NULL AND attempt_version IS NOT NULL",
                        params![e.id as i64],
                    )?;
                }
                // What the row holds was made with the files it had first. A row
                // that holds nothing goes by those it has now.
                let folder = match &e.files_folder {
                    Some(folder) if *folder == now_in => now_in,
                    _ if is_blank(tx, e.id)? => now_in,
                    Some(folder) => folder.clone(),
                    None if e.missing || e.awaits_files => s.path.clone(),
                    None => {
                        let files = files_on_record(tx, e.id)?;
                        folder_with_all(files.iter().map(String::as_str), &s.path)
                    }
                };
                // A show read only from the folder of one that waits inside it is not found
                // itself, and that one keeps its claim. One with a match or a history that
                // is found by another folder's name is marked so: when the show is split,
                // nothing says which of them it is (#2238).
                let is_read_from_a_waiting_one = || {
                    !s.files.is_empty()
                        && s.files.iter().all(|f| {
                            waiting
                                .iter()
                                .any(|path| under(path, &s.path) && under(&f.path, path))
                        })
                };
                let awaits = if e.awaits_files && !e.found_elsewhere && is_read_from_a_waiting_one()
                {
                    WAITS
                } else if (e.awaits_files || e.found_elsewhere)
                    && is_show
                    && !is_in_its_folder(s, &folder)
                    && !is_blank(tx, e.id)?
                {
                    FOUND_ELSEWHERE
                } else {
                    FOUND
                };
                tx.execute(
                    "UPDATE series SET folder_name = ?2, missing_since = NULL, awaits_files = ?3, files_folder = ?4
                     WHERE id = ?1",
                    params![
                        e.id as i64,
                        if all_unseen { &e.name } else { &s.name },
                        awaits,
                        is_show.then_some(folder)
                    ],
                )?;
                (e.id, e.missing, false)
            }
            None => {
                tx.execute(
                    "INSERT INTO series (source_id, kind, path, folder_name, added_at, files_folder) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![source_id as i64, s.kind.as_str(), s.path, s.name, now, is_show.then_some(now_in)],
                )?;
                (tx.last_insert_rowid() as u64, false, true)
            }
        };
        seen.insert(id);
        // The names as the walk read them, then what the series' own record
        // and the user's fixes say they are (`readings`).
        let mut files = s.files.clone();
        let record = readings::record(tx, id)?;
        readings::apply(s.kind, &record, &mut files, &fixes);

        let mut old: HashMap<String, OldRow> = HashMap::new();
        {
            let mut stmt = tx.prepare_cached(
                "SELECT id, path, mtime, kind, number, season, extra_kind, extra_index, label, episode_key, sidecars FROM files WHERE series_id = ?1",
            )?;
            let rows = stmt.query_map(params![id as i64], |r| {
                Ok((
                    r.get::<_, String>(1)?,
                    OldRow {
                        id: r.get::<_, i64>(0)? as u64,
                        mtime: r.get(2)?,
                        reading: (
                            r.get(3)?,
                            r.get(4)?,
                            r.get::<_, Option<i64>>(5)?.map(|v| v as u32),
                            r.get(6)?,
                            r.get::<_, Option<i64>>(7)?.map(|v| v as u32),
                            r.get(8)?,
                        ),
                        key: r.get(9)?,
                        sidecars: r.get(10)?,
                    },
                ))
            })?;
            for row in rows {
                let (path, value) = row?;
                old.insert(path, value);
            }
        }

        separate_shared_keys(&s.path, &mut files, &old);

        let mut file_changed = false;
        // Files whose key changed: their history follows them once every row
        // carries its new key.
        let mut moves: Vec<history::Move> = Vec::new();
        let mut adopted: Vec<history::Move> = Vec::new();
        let new_paths: HashSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
        for (path, row) in &old {
            if !new_paths.contains(path.as_str()) && !unseen.contains(path.as_str()) {
                tx.execute("DELETE FROM files WHERE id = ?1", params![row.id as i64])?;
                file_changed = true;
            }
        }
        for f in &files {
            let kind = if f.classified.extra.is_some() {
                "extra"
            } else {
                "episode"
            };
            let sidecars = serde_json::to_string(&f.sidecars)?;
            match old.get(&f.path) {
                Some(row) => {
                    let file_id = &row.id;
                    // A new reading changes the page as surely as a new file.
                    let reading = (
                        kind.to_string(),
                        episode_number(f),
                        f.classified.season,
                        f.classified.extra.map(|k| k.as_str().to_string()),
                        f.classified.extra_index,
                        f.label.clone(),
                    );
                    if row.mtime != f.mtime
                        || row.reading != reading
                        || row.key != f.episode_key
                        || row.sidecars != sidecars
                    {
                        file_changed = true;
                    }
                    if row.key != f.episode_key {
                        moves.push(history::Move {
                            file: row.id,
                            from: row.key.clone(),
                            to: f.episode_key.clone(),
                        });
                    }
                    tx.execute(
                        "UPDATE files SET size = ?2, mtime = ?3, kind = ?4, number = ?5, season = ?6, extra_kind = ?7, extra_index = ?8, label = ?9, episode_key = ?10, sidecars = ?11, seen_at = ?12 WHERE id = ?1",
                        params![
                            *file_id as i64,
                            f.size as i64,
                            f.mtime,
                            kind,
                            episode_number(f),
                            f.classified.season,
                            f.classified.extra.map(|k| k.as_str()),
                            f.classified.extra_index,
                            f.label,
                            f.episode_key,
                            sidecars,
                            now
                        ],
                    )?;
                }
                None => {
                    file_changed = true;
                    // A path exists on disk once, so a row for it under
                    // another series is stale by definition, whichever
                    // order the two series come in. Take it.
                    let owner: Option<i64> = {
                        let mut stmt =
                            tx.prepare_cached("SELECT series_id FROM files WHERE path = ?1")?;
                        stmt.query_row(params![f.path], |r| r.get(0)).optional()?
                    };
                    if let Some(other) = owner.map(|v| v as u64).filter(|other| *other != id) {
                        tx.execute("DELETE FROM files WHERE path = ?1", params![f.path])?;
                        lost_a_file.insert(other);
                    }
                    let folder = crate::classifier::folder_below(&s.path, &f.path);
                    let adopts = (f.classified.extra.is_some()
                        && !folder.is_empty()
                        && !f.episode_key.contains('/'))
                    .then(|| crate::classifier::key_in_folder(&folder, &f.episode_key))
                    .map(|from| -> Result<_, CoreError> {
                        let waiting: bool = tx.prepare_cached(
                            "SELECT EXISTS (SELECT 1 FROM completed WHERE series_id = ?1 AND episode_key = ?2)
                                 OR EXISTS (SELECT 1 FROM resume_points WHERE series_id = ?1 AND episode_key = ?2)
                                 OR EXISTS (SELECT 1 FROM views WHERE series_id = ?1 AND episode_key = ?2)",
                        )?
                        .query_row(params![id as i64, from], |r| r.get(0))?;
                        Ok(waiting.then_some(from))
                    })
                    .transpose()?
                    .flatten();
                    tx.execute(
                        "INSERT INTO files (series_id, path, size, mtime, kind, number, season, extra_kind, extra_index, label, episode_key, sidecars, seen_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                        params![
                            id as i64,
                            f.path,
                            f.size as i64,
                            f.mtime,
                            kind,
                            episode_number(f),
                            f.classified.season,
                            f.classified.extra.map(|k| k.as_str()),
                            f.classified.extra_index,
                            f.label,
                            f.episode_key,
                            sidecars,
                            now
                        ],
                    )?;
                    // A new copy that keys by its name alone may have history
                    // waiting under its folder's key: an import names a copy
                    // in a later folder that way (#1085), and so did this
                    // library while another copy of the name was there.
                    if let Some(from) = adopts {
                        adopted.push(history::Move {
                            file: tx.last_insert_rowid() as u64,
                            from,
                            to: f.episode_key.clone(),
                        });
                    }
                }
            }
        }
        history::follow(tx, id, &moves)?;
        history::follow(tx, id, &adopted)?;

        if is_new {
            out.added.push(id);
        } else if was_missing || file_changed || renamed || moved.contains(&id) {
            out.changed.push(id);
        }
    }

    // A scoped scan walked the whole source for context but speaks only for
    // the shows its paths are in. It speaks for them fully, though: a series
    // inside the scope that the walk did not produce is gone, and it goes
    // missing exactly as a full scan would mark it. Series outside the scope
    // are the ones it says nothing about. Sorted so the terminal event's order
    // does not depend on a hash map's.
    //
    // A show an import stored stays until a scan has found it once, whatever
    // tracks it (#2238). Its folder may be there with no video in it yet. One found by
    // another folder's name waits again when that folder reads as a show of its own, for as
    // long as there is one.
    let is_split = |path: &str| {
        scanned
            .iter()
            .any(|s| s.kind == SeriesKind::Show && under(&s.path, path))
    };
    let mut vanished: Vec<(u64, i64, &str)> = existing
        .iter()
        .filter(|((_, path), e)| !e.missing && !seen.contains(&e.id) && in_scope(path))
        .map(|((_, path), e)| {
            let awaits = if e.found_elsewhere && is_split(path) {
                FOUND_ELSEWHERE
            } else if e.awaits_files {
                WAITS
            } else {
                FOUND
            };
            (e.id, awaits, path.as_str())
        })
        .collect();
    vanished.sort_unstable();
    for (id, awaits, path) in vanished {
        // One of its files is not known to be gone, and is in no other series.
        if !unseen.is_empty() && has_one_of(tx, id, &unseen)? {
            continue;
        }
        if awaits != FOUND || previously_tracked(tx, id)? {
            let files = files_on_record(tx, id)?;
            let folder = folder_with_all(files.iter().map(String::as_str), path);
            tx.execute(
                "UPDATE series SET missing_since = ?2, awaits_files = ?4,
                        files_folder = CASE WHEN kind = 'show' THEN COALESCE(files_folder, ?3) END
                 WHERE id = ?1",
                params![id as i64, now, folder, awaits],
            )?;
            tx.execute("DELETE FROM files WHERE series_id = ?1", params![id as i64])?;
            out.removed.push(id);
        } else {
            tx.execute("DELETE FROM series WHERE id = ?1", params![id as i64])?;
            out.forgotten.push(id);
        }
    }
    // Rows already gone before this pass follow the same rule: one a tracker
    // list now holds, or that never had any tracking, goes for good, unless it
    // still waits for its files.
    let mut stale: Vec<u64> = existing
        .iter()
        .filter(|((_, path), e)| {
            e.missing
                && (!e.awaits_files || e.found_elsewhere && !is_split(path))
                && !seen.contains(&e.id)
                && in_scope(path)
                && !touches(path, unknown)
        })
        .map(|(_, e)| e.id)
        .collect();
    stale.sort_unstable();
    for id in stale {
        if !previously_tracked(tx, id)? {
            tx.execute("DELETE FROM series WHERE id = ?1", params![id as i64])?;
            out.forgotten.push(id);
        }
    }
    // Only a full walk can claim the source was scanned in full.
    if only_under.is_none() {
        tx.execute(
            "UPDATE sources SET scanned_at = ?2 WHERE id = ?1",
            params![source_id as i64, now],
        )?;
    }

    // A series that lost a file to another one is changed too, even when
    // its own turn saw nothing move, or it never had a turn because the
    // series that took the file belongs to another source. One that went
    // missing in the same pass is already reported as that, and counting it
    // twice would only inflate the terminal event.
    let mut lost: Vec<u64> = lost_a_file.into_iter().collect();
    lost.sort_unstable();
    for other in lost {
        if !out.added.contains(&other)
            && !out.changed.contains(&other)
            && !out.removed.contains(&other)
            && !out.forgotten.contains(&other)
        {
            out.changed.push(other);
        }
    }
    Ok(out)
}

/// Pushes a series' settle timer out by another four seconds, replacing the
/// one already armed. When it finally fires, the folder has stopped
/// changing and `Library::settle_fired` decides what to do about it; Task 16
/// makes that an auto-match.
///
/// The task holds a `Weak`, never an `Arc`: a timer must not be the reason
/// the core is still alive.
pub fn arm_settle(library: &Arc<Library>, series_id: u64) {
    let mut settle = recover(&library.state.settle);
    if let Some(previous) = settle.remove(&series_id) {
        previous.abort();
    }
    let weak = Arc::downgrade(library);
    let handle = library.services.handle.spawn(async move {
        tokio::time::sleep(SETTLE).await;
        let Some(library) = weak.upgrade() else {
            return;
        };
        {
            let mut armed = recover(&library.state.settle);
            // `abort` cannot reach a timer that is already past its sleep,
            // so a re-arm landing in that window would otherwise fire the
            // old timer as well. The map says which one is the live timer.
            match armed.get(&series_id) {
                Some(current) if current.id() == tokio::task::id() => armed.remove(&series_id),
                _ => return,
            };
        }
        library.settle_fired(series_id);
    });
    settle.insert(series_id, handle);
}

/// Which of these series have never been matched and never been attempted:
/// the ones a settled folder is worth an auto-match for. A MAL-only
/// confirmed match has a `provider` and is left alone.
fn never_attempted(conn: &Connection, ids: &[u64]) -> Result<Vec<u64>, CoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!(
        "SELECT id FROM series WHERE attempted_at IS NULL AND provider IS NULL AND id IN ({})",
        placeholders(ids.len())
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(ids.iter().map(|id| *id as i64)), |r| {
        r.get::<_, i64>(0).map(|v| v as u64)
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Extras of one name in two folders of a show key apart (#1085). One copy
/// keeps the bare key, so the history the name already had stays with a
/// file: the copy whose row holds it already, so a copy added later never
/// takes it over, or else the first folder, the show's own before any below
/// it and then by name, `Season 2` before `Season 10`. Every other copy keys
/// with its folder in front, `Season 2/NCOP1.mkv`, or `./NCOP1.mkv` in the
/// show's own folder. A name in one folder only
/// keeps the bare key, as every extra's was. Episodes key by number and are
/// left alone: two files of one number are two releases of it.
fn separate_shared_keys(
    series: &str,
    files: &mut [walk::ScannedFile],
    old: &HashMap<String, OldRow>,
) {
    let mut by_key: HashMap<String, Vec<(usize, String)>> = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        if f.classified.extra.is_some() {
            by_key
                .entry(f.episode_key.clone())
                .or_default()
                .push((i, crate::classifier::folder_below(series, &f.path)));
        }
    }
    let first = |folders: &mut dyn Iterator<Item = &String>| {
        folders
            .min_by(|a, b| {
                folder_depth(a)
                    .cmp(&folder_depth(b))
                    .then(natural_order(a, b))
            })
            .cloned()
    };
    for (key, found) in by_key {
        if found.iter().all(|(_, folder)| *folder == found[0].1) {
            continue;
        }
        let holds = |i: usize| old.get(&files[i].path).is_some_and(|row| row.key == key);
        let keeper = first(&mut found.iter().filter(|(i, _)| holds(*i)).map(|(_, d)| d))
            .or_else(|| first(&mut found.iter().map(|(_, d)| d)))
            .unwrap_or_default();
        for (i, folder) in found {
            if folder != keeper {
                // The show's own folder has no name to put in front: `./`
                // stands for it, a path that still finds the file.
                let folder = if folder.is_empty() { "." } else { &folder };
                files[i].episode_key = crate::classifier::key_in_folder(folder, &key);
            }
        }
    }
}

/// How many folders deep below its show a file's folder is.
fn folder_depth(folder: &str) -> usize {
    if folder.is_empty() {
        0
    } else {
        folder.matches('/').count() + 1
    }
}

/// Names in the order a person reads them: a run of digits compares as a
/// number, so `Season 2` comes before `Season 10`.
fn natural_order(a: &str, b: &str) -> std::cmp::Ordering {
    fn runs(s: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut start = 0;
        let mut digits = None;
        for (i, c) in s.char_indices() {
            let d = c.is_ascii_digit();
            if digits.is_some_and(|was| was != d) {
                out.push(&s[start..i]);
                start = i;
            }
            digits = Some(d);
        }
        if start < s.len() {
            out.push(&s[start..]);
        }
        out
    }
    let number = |r: &str| r.starts_with(|c: char| c.is_ascii_digit());
    for (x, y) in runs(a).into_iter().zip(runs(b)) {
        let order = if number(x) && number(y) {
            let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
            x.len().cmp(&y.len()).then(x.cmp(y))
        } else {
            x.cmp(y)
        };
        if order != std::cmp::Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len()).then(a.cmp(b))
}

/// An extra's number column is NULL; an episode's is its number.
fn episode_number(f: &walk::ScannedFile) -> Option<f64> {
    if f.classified.extra.is_some() {
        None
    } else {
        Some(f.classified.number)
    }
}

/// One source the job is about to walk.
struct Target {
    id: u64,
    path: String,
    available: bool,
}

/// What the scope resolved to: the sources to walk, the paths the work is
/// limited to, and the source id the terminal event names.
struct Plan {
    targets: Vec<Target>,
    only_under: Option<Vec<String>>,
    reply_source: Option<u64>,
}

fn all_targets(conn: &Connection) -> Result<Vec<Target>, CoreError> {
    let mut stmt = conn.prepare("SELECT id, path, available FROM sources ORDER BY id")?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Target {
                id: r.get::<_, i64>(0)? as u64,
                path: r.get(1)?,
                available: r.get::<_, i64>(2)? == 1,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// A series on record: its path, and the path, and the size and modified time,
/// of each of its files.
type KnownSeries = (String, Vec<(String, (u64, i64))>);

/// Whether a folder that came or went is the source (#1701), or for one inside
/// the source, whether it still holds what is on record there. A folder further
/// in that is in doubt itself says nothing about this one: its drive may be out.
async fn holds_its_shows(
    library: &Arc<Library>,
    source: &Target,
    folder: &str,
) -> Result<bool, CoreError> {
    let (services, id, at) = (library.services.clone(), source.id, folder.to_string());
    let out: Vec<String> = library
        .doubts_inside(folder)
        .into_iter()
        .map(|(at, _)| at)
        .collect();
    let holds = tokio::task::spawn_blocking(move || {
        Ok(OnRecord::load(&services, id, &at, &out)?.is_at(&at))
    });
    holds
        .await
        .map_err(|e| CoreError::internal(e.to_string()))?
}

/// Those of `folders` that have something on record at or below them.
async fn with_shows(
    library: &Library,
    source: u64,
    folders: Vec<String>,
) -> Result<HashSet<String>, CoreError> {
    if folders.is_empty() {
        return Ok(HashSet::new());
    }
    let shows = library
        .services
        .store
        .write_async(move |c| known_series(c, source));
    let shows = shows.await?;
    let holds = |at: &String| {
        shows.iter().any(|(show, files)| {
            files.is_empty() && under(show, at) || files.iter().any(|(file, _)| under(file, at))
        })
    };
    Ok(folders.into_iter().filter(holds).collect())
}

/// Whether a drive came or went in a source since its doubts were `inside`, in a folder
/// that matters to what the walk made of it: one with shows on record, or one it found
/// some in. Containers mount theirs all day long.
async fn moved_inside(
    library: &Library,
    source: &Target,
    inside: &[(String, u64)],
    scanned: &[ScannedSeries],
) -> Result<bool, CoreError> {
    let now = library.doubts_inside(&source.path);
    let new = now.iter().filter(|d| !inside.contains(d));
    let old = inside.iter().filter(|d| !now.contains(d));
    let changed: Vec<String> = new.chain(old).map(|(at, _)| at.clone()).collect();
    let mut files = scanned.iter().flat_map(|s| &s.files);
    if files.any(|f| changed.iter().any(|at| under(&f.path, at))) {
        return Ok(true);
    }
    Ok(!with_shows(library, source.id, changed).await?.is_empty())
}

/// The question of [`holds_its_shows`] from a thread that may wait as long as it
/// takes, with nothing of the library held while it does.
pub(crate) fn shows_are_back(library: &Weak<Library>, source: u64, path: &str) -> bool {
    let known = library.upgrade().map(|library| {
        let out = library.doubts_inside(path).into_iter().map(|(at, _)| at);
        OnRecord::load(&library.services, source, path, &out.collect::<Vec<_>>())
    });
    // Named is not enough to start a scan: a file that gives a permission error is
    // one the walk leaves out.
    let opens = |(show, _): &KnownSeries| !walk::videos(Path::new(show)).is_empty();
    matches!(known, Some(Ok(known))
        if known.is_at(path) && (known.shows.is_empty() || known.shows.iter().any(opens)))
}

/// Whether a scan would see anything there, from the same kind of thread: for a
/// source where nothing could be read, some of which may never be.
pub(crate) fn gives_a_video(library: &Weak<Library>, path: &str) -> bool {
    let out = library.upgrade().map(|l| l.doubts_inside(path));
    let out = out.unwrap_or_default().into_iter().map(|(at, _)| at);
    walk::gives_a_video(Path::new(path), out.collect())
}

/// The shows on record at a folder, without those in the folders to leave out.
struct OnRecord {
    shows: Vec<KnownSeries>,
    /// There are some, and all of them are in those folders.
    all_out: bool,
}

impl OnRecord {
    fn load(
        services: &Services,
        source: u64,
        at: &str,
        out: &[String],
    ) -> Result<OnRecord, CoreError> {
        let shows = known_there(services, source, at, out)?;
        let all_out = shows.is_empty()
            && !out.is_empty()
            && !known_there(services, source, at, &[])?.is_empty();
        Ok(OnRecord { shows, all_out })
    }

    /// Whether they are there. When all of them are in the folders left out, `at` only
    /// has to have something in it, as the folder a second drive is mounted on.
    fn is_at(&self, at: &str) -> bool {
        if self.all_out {
            return !walk::names(Path::new(at)).is_empty();
        }
        mostly_there(&self.shows)
    }
}

/// Whether what is on record in `at`, a folder that was left alone, has just come up
/// in a folder beside it: its drive was mounted under another name. A copy on a drive
/// that is on record itself is not that, unless a person has `named` the source: the new
/// place may have been read while the drive was still in both.
fn is_elsewhere(shows: &[KnownSeries], scanned: &[ScannedSeries], at: &str, named: bool) -> bool {
    let (folder, at) = (at.to_string(), Path::new(at));
    let Some(beside) = at.parent() else {
        return false;
    };
    let files = || shows.iter().flat_map(|(_, files)| files);
    let known: HashSet<&str> = files().map(|(path, _)| path.as_str()).collect();
    let mut lost: HashMap<&Path, (u64, i64)> = HashMap::new();
    for (path, stamp) in files() {
        if let Ok(rest) = Path::new(path).strip_prefix(at) {
            lost.insert(rest, *stamp);
        }
    }
    let mut found: HashMap<&std::ffi::OsStr, usize> = HashMap::new();
    let files = scanned.iter().flat_map(|s| &s.files);
    // Not what the walk put in from the record.
    let news = |f: &&walk::ScannedFile| {
        named && !under(&f.path, &folder) || !known.contains(f.path.as_str())
    };
    for f in files.filter(news) {
        let Ok(rest) = Path::new(&f.path).strip_prefix(beside) else {
            continue;
        };
        let mut parts = rest.components();
        if let Some(folder) = parts.next()
            && lost.get(parts.as_path()) == Some(&(f.size, f.mtime))
        {
            *found.entry(folder.as_os_str()).or_default() += 1;
        }
    }
    found.values().any(|n| n * 2 >= lost.len())
}

/// What is on record at or below `at`, leaving `out` what is below those folders.
fn known_there(
    services: &Services,
    source: u64,
    at: &str,
    out: &[String],
) -> Result<Vec<KnownSeries>, CoreError> {
    let mut shows = services.store.read(move |c| known_series(c, source))?;
    let there = |p: &str| under(p, at) && !out.iter().any(|o| under(p, o));
    shows.retain_mut(|(show, files)| {
        if files.is_empty() {
            return there(show);
        }
        files.retain(|(file, _)| there(file));
        !files.is_empty()
    });
    Ok(shows)
}

/// What a folder has instead of its shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Without {
    /// Nothing at all, as the mount point of a drive that is out, or for a folder
    /// inside a source, no video.
    Empty,
    Unreadable,
    Other,
}

impl Without {
    fn words(self, path: &str) -> Words {
        let folder = folder_of(path);
        match self {
            Without::Empty => {
                anibeam_contract::words!("core-library-source-unavailable", folder = folder)
            }
            Without::Unreadable => {
                anibeam_contract::words!("core-library-source-unreadable", folder = folder)
            }
            Without::Other => {
                anibeam_contract::words!("core-library-source-other-folder", folder = folder)
            }
        }
    }
}

/// What came of looking for the shows of a folder that is in doubt.
enum Found {
    Shows,
    /// The folder is there, and they are not in it.
    Without(Without),
    /// The folder is gone, or something came or went while it was looked at.
    Moved,
}

/// Whether a folder is not there, which a server that is down takes its time to say.
async fn is_gone(folder: &str) -> Result<bool, CoreError> {
    let at = PathBuf::from(folder);
    let gone = tokio::task::spawn_blocking(move || !at.is_dir());
    gone.await.map_err(|e| CoreError::internal(e.to_string()))
}

/// Looks for the shows on record at `folder`, a source's own or one inside it.
/// The first time they are not there it looks twice: a desktop makes the folder
/// it mounts a drive on first, and removes it after the drive.
async fn look_for_shows(
    library: &Arc<Library>,
    ctx: &JobCtx,
    source: &Target,
    folder: &str,
) -> Result<Found, CoreError> {
    let doubt = library.doubt(folder);
    if holds_its_shows(library, source, folder).await? {
        return Ok(Found::Shows);
    }
    if is_gone(folder).await? {
        // Another one there later is said again.
        recover(&library.state.refused).remove(folder);
        return Ok(Found::Moved);
    }
    if !recover(&library.state.refused).contains_key(folder) {
        tokio::time::sleep(MOUNTING).await;
        ctx.checkpoint()?;
        if library.doubt(folder) != doubt || is_gone(folder).await? {
            return Ok(Found::Moved);
        }
        if holds_its_shows(library, source, folder).await? {
            return Ok(Found::Shows);
        }
    }
    let (at, inside) = (PathBuf::from(folder), folder != source.path);
    let why = tokio::task::spawn_blocking(move || {
        if !mounts::readable(&at) {
            Without::Unreadable
        } else if walk::names(&at).is_empty() || inside && walk::videos(&at).is_empty() {
            Without::Empty
        } else {
            Without::Other
        }
    });
    let why = why.await.map_err(|e| CoreError::internal(e.to_string()))?;
    Ok(Found::Without(why))
}

fn known_series(conn: &Connection, source: u64) -> Result<Vec<KnownSeries>, CoreError> {
    let mut rows = conn.prepare(
        "SELECT s.path, f.path, f.size, f.mtime
         FROM series s LEFT JOIN files f ON f.series_id = s.id
         WHERE s.source_id = ?1 AND (f.id IS NOT NULL OR s.missing_since IS NOT NULL)
         ORDER BY s.id",
    )?;
    let mut rows = rows.query([source as i64])?;
    let mut shows: Vec<KnownSeries> = Vec::new();
    while let Some(row) = rows.next()? {
        let path: String = row.get(0)?;
        if shows.last().is_none_or(|(last, ..)| *last != path) {
            shows.push((path, Vec::new()));
        }
        if let (Some(file), Some((_, files))) = (row.get(1)?, shows.last_mut()) {
            files.push((file, (row.get::<_, i64>(2)? as u64, row.get(3)?)));
        }
    }
    Ok(shows)
}

/// Whether at least as many episodes are there as are not, asked of no more
/// shows than it takes to know: on a network share each folder is a wait. A
/// show marked missing has none on record, so its folder counts as one: the
/// videos in it may all be new.
fn mostly_there(shows: &[KnownSeries]) -> bool {
    let mut names = HashMap::new();
    let mut found = 0;
    // Every episode that has not been found, looked for or not.
    let mut lost: usize = shows.iter().map(|(_, files)| files.len()).sum();
    for (path, files) in shows {
        if found >= lost {
            return true;
        }
        if files.is_empty() {
            found += usize::from(Path::new(path).exists());
            continue;
        }
        let there = videos_there(Path::new(path), files, &mut names);
        found += there;
        lost -= there;
    }
    found >= lost
}

/// Whether the listing of its folder has this file. `names` keeps the listings.
fn is_named(file: &Path, names: &mut HashMap<PathBuf, HashSet<OsString>>) -> bool {
    let (Some(dir), Some(name)) = (file.parent(), file.file_name()) else {
        return false;
    };
    let listed = names.entry(dir.to_path_buf());
    listed.or_insert_with(|| walk::names(dir)).contains(name)
}

/// How many of a show's files are there, under their old name or any other: a
/// renamed file keeps its size and modified time, and a download has its own.
/// `names` keeps the folders already listed; the files are only looked at when
/// some of them are not there by name.
fn videos_there(
    show: &Path,
    files: &[(String, (u64, i64))],
    names: &mut HashMap<PathBuf, HashSet<OsString>>,
) -> usize {
    if files
        .iter()
        .all(|(path, _)| is_named(Path::new(path), names))
    {
        return files.len();
    }
    let mut videos = walk::videos(show);
    let known = files.iter().filter(|(path, stamp)| {
        let at = videos
            .iter()
            .position(|v| Path::new(&v.0) == Path::new(path))
            .or_else(|| videos.iter().position(|v| v.1 == *stamp));
        at.map(|i| videos.swap_remove(i)).is_some()
    });
    known.count()
}

fn series_count(conn: &Connection, source: u64) -> Result<u64, CoreError> {
    let n: i64 = conn.query_row(
        "SELECT count(*) FROM series WHERE source_id = ?1 AND missing_since IS NULL",
        params![source as i64],
        |r| r.get(0),
    )?;
    Ok(n as u64)
}

/// The stored half of a `Source`: everything but the movie folders, which
/// live in memory.
fn source_row(conn: &Connection, id: u64) -> Result<Option<(String, bool)>, CoreError> {
    let row = conn
        .query_row(
            "SELECT path, available FROM sources WHERE id = ?1",
            params![id as i64],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? == 1)),
        )
        .optional()?;
    Ok(row)
}

pub fn load_source(
    conn: &Connection,
    state: &LibraryState,
    id: u64,
) -> Result<Option<Source>, CoreError> {
    let Some((path, available)) = source_row(conn, id)? else {
        return Ok(None);
    };
    Ok(Some(Source {
        id,
        path,
        available,
        series_count: series_count(conn, id)?,
        movie_folders: state.movie_folders_for(id),
    }))
}

pub fn list_sources(conn: &Connection, state: &LibraryState) -> Result<Vec<Source>, CoreError> {
    let ids: Vec<u64> = {
        let mut stmt = conn.prepare("SELECT id FROM sources ORDER BY id")?;
        stmt.query_map([], |r| r.get::<_, i64>(0).map(|v| v as u64))?
            .collect::<Result<Vec<_>, _>>()?
    };
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(source) = load_source(conn, state, id)? {
            out.push(source);
        }
    }
    Ok(out)
}

fn is_unique_violation(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.code == ErrorCode::ConstraintViolation)
}

// The calls -------------------------------------------------------------

pub fn list_sources_call(library: &Library) -> Result<Reply, CoreError> {
    Ok(Reply::Sources {
        sources: library
            .services
            .store
            .read(|c| list_sources(c, &library.state))?,
    })
}

/// Inserts the row, says so, and starts a scan scoped to it. A path that
/// is not a directory right now is still a source, just an unavailable
/// one; the job leaves everything under it alone.
pub fn add_source(library: &Arc<Library>, path: &str) -> Result<Reply, CoreError> {
    if !Path::new(path).is_absolute() {
        return Err(CoreError::invalid(
            "path",
            tr("core-library-source-not-absolute", &[]),
        ));
    }
    let owner = library.clone();
    let path = normalise(path);
    let available = Path::new(&path).is_dir();
    let now = time::now_secs();
    let insert = path.clone();
    // The overlap check and the insert share one transaction, so two calls
    // racing each other cannot both find the tree free.
    let id = library.services.store.tx(move |tx| {
        // Two sources that overlap walk the same tree and both claim every
        // file in it: the second one's series hit `UNIQUE (kind, path)` and
        // fail the reconcile, and every full scan after that fails the same
        // way. Refuse the overlap at the door instead.
        let existing: Vec<String> = {
            let mut stmt = tx.prepare("SELECT path FROM sources")?;
            stmt.query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?
        };
        for other in &existing {
            if *other == insert {
                return Err(CoreError::invalid(
                    "path",
                    tr("core-library-source-exists", &[]),
                ));
            }
            if under(&insert, other) || under(other, &insert) {
                return Err(CoreError::invalid(
                    "path",
                    tr("core-library-source-nested", &[]),
                ));
            }
        }
        match tx.execute(
            "INSERT INTO sources (path, available, added_at) VALUES (?1, ?2, ?3)",
            params![insert, i64::from(available), now],
        ) {
            Ok(_) => Ok(tx.last_insert_rowid() as u64),
            // The check above is the real guard; the column's own
            // constraint stays the backstop.
            Err(e) if is_unique_violation(&e) => Err(CoreError::invalid(
                "path",
                tr("core-library-source-exists", &[]),
            )),
            Err(e) => Err(e.into()),
        }
    })?;
    let source = Source {
        id,
        path: path.clone(),
        available,
        series_count: 0,
        movie_folders: Vec::new(),
    };
    library.services.bus.say(
        Level::Info,
        Stage::Library,
        anibeam_contract::words!("core-library-source-added", folder = folder_of(&path)),
        format!("source added: {path}"),
        EventBody::SourceChanged {
            source: source.clone(),
        },
    );
    // A scan already running knows nothing about this source and the
    // one-at-a-time rule means the call below starts nothing. Queued here,
    // the running job comes back for it before it finishes; when no scan is
    // running, the scan the next line starts covers the path and takes it
    // straight back off the queue.
    library.state.push_pending(vec![path.clone()]);
    start(&owner, ScanScope::Source(id));
    Ok(Reply::Source { source })
}

/// Points a source at the folder its files sit in now, as when a phone app's
/// container moves on a reinstall or a re-sign. The source keeps its id, and
/// every series, file, quick fix and torrent origin under the old folder
/// takes the new one, so matches and history stay. Refused as `add_source`
/// refuses a path: not absolute, or overlapping another source. A scan of
/// the source follows, which watches the new folder.
pub fn move_source(library: &Arc<Library>, source: u64, path: &str) -> Result<Reply, CoreError> {
    if !Path::new(path).is_absolute() {
        return Err(CoreError::invalid(
            "path",
            tr("core-library-source-not-absolute", &[]),
        ));
    }
    let owner = library.clone();
    let path = normalise(path);
    let available = Path::new(&path).is_dir();
    let to = path.clone();
    let from = library.services.store.tx(move |tx| {
        let from: Option<String> = tx
            .query_row(
                "SELECT path FROM sources WHERE id = ?1",
                params![source as i64],
                |r| r.get(0),
            )
            .optional()?;
        let from = from.ok_or(CoreError::NotFound {
            what: Entity::Source,
            id: source,
        })?;
        let others: Vec<String> = {
            let mut stmt = tx.prepare("SELECT path FROM sources WHERE id != ?1")?;
            stmt.query_map(params![source as i64], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?
        };
        for other in &others {
            if *other == to {
                return Err(CoreError::invalid(
                    "path",
                    tr("core-library-source-exists", &[]),
                ));
            }
            if under(&to, other) || under(other, &to) {
                return Err(CoreError::invalid(
                    "path",
                    tr("core-library-source-nested", &[]),
                ));
            }
        }
        tx.execute(
            "UPDATE sources SET path = ?2, available = ?3 WHERE id = ?1",
            params![source as i64, to, i64::from(available)],
        )?;
        if from != to {
            drives::forget(tx, &from)?;
        }
        // The old root itself, or anything below it on either separator, takes
        // the new root in front of the rest of its path.
        let below = "(path = ?1 OR substr(path, 1, length(?1) + 1) IN (?1 || '/', ?1 || '\\'))";
        let moved = "?2 || substr(path, length(?1) + 1)";
        tx.execute(
            &format!("UPDATE series SET path = {moved} WHERE source_id = ?3 AND {below}"),
            params![from, to, source as i64],
        )?;
        // Its own column, since a row not found yet has none
        tx.execute(
            &format!(
                "UPDATE series SET files_folder = {} WHERE source_id = ?3 AND {}",
                moved.replace("path", "files_folder"),
                below.replace("path", "files_folder"),
            ),
            params![from, to, source as i64],
        )?;
        tx.execute(
            &format!(
                "UPDATE files SET path = {moved} WHERE {below} AND series_id IN \
                 (SELECT id FROM series WHERE source_id = ?3)"
            ),
            params![from, to, source as i64],
        )?;
        // Keyed by path alone, so a stale row already at the new path gives way.
        for table in ["file_fixes", "file_origins"] {
            tx.execute(
                &format!("UPDATE OR REPLACE {table} SET path = {moved} WHERE {below}"),
                params![from, to],
            )?;
        }
        Ok(from)
    })?;
    let unchanged = from == path;
    if !unchanged {
        library.state.forget_source(source, &from);
        library.unwatch_source(&from);
    }
    let moved = library
        .services
        .store
        .read(|c| load_source(c, &library.state, source))?
        .ok_or(CoreError::NotFound {
            what: Entity::Source,
            id: source,
        })?;
    if unchanged {
        return Ok(Reply::Source { source: moved });
    }
    // Not a change a person made, so not one the activity log shows.
    library.services.bus.debug(
        Stage::Library,
        format!("source moved: {from} to {path}"),
        EventBody::SourceChanged {
            source: moved.clone(),
        },
    );
    library.state.push_pending(vec![path]);
    start(&owner, ScanScope::Source(source));
    Ok(Reply::Source { source: moved })
}

/// Deletes the row; every series under it goes with it through the
/// cascade, and both removals are announced.
pub fn remove_source(library: &Library, source: u64) -> Result<Reply, CoreError> {
    let (path, ids) = library.services.store.tx(move |tx| {
        let path: Option<String> = tx
            .query_row(
                "SELECT path FROM sources WHERE id = ?1",
                params![source as i64],
                |r| r.get(0),
            )
            .optional()?;
        let path = path.ok_or(CoreError::NotFound {
            what: Entity::Source,
            id: source,
        })?;
        let ids: Vec<u64> = {
            let mut stmt = tx.prepare("SELECT id FROM series WHERE source_id = ?1 ORDER BY id")?;
            stmt.query_map(params![source as i64], |r| {
                r.get::<_, i64>(0).map(|v| v as u64)
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        tx.execute("DELETE FROM sources WHERE id = ?1", params![source as i64])?;
        drives::forget(tx, &path)?;
        Ok((path, ids))
    })?;
    library.state.forget_source(source, &path);
    library.unwatch_source(&path);
    let shows = ids.len();
    if !ids.is_empty() {
        library.services.bus.info(
            Stage::Library,
            format!("source removed with {} series", ids.len()),
            EventBody::SeriesRemoved { ids },
        );
    }
    let folder = folder_of(&path);
    library.services.bus.say(
        Level::Info,
        Stage::Library,
        if shows == 0 {
            anibeam_contract::words!("core-library-source-removed", folder = &folder)
        } else {
            anibeam_contract::words!(
                "core-library-source-removed-with-shows",
                folder = &folder,
                count = shows
            )
        },
        format!("source removed: {path}"),
        EventBody::SourceRemoved { source },
    );
    Ok(Reply::Ok)
}

/// Drops a missing series for good, history and match included. A series
/// still on disk is refused: the scan would only bring it back.
pub fn forget_series(services: &Services, series: u64) -> Result<Reply, CoreError> {
    let name = services.store.tx(move |tx| {
        let row: Option<(String, Option<i64>)> = tx
            .query_row(
                "SELECT folder_name, missing_since FROM series WHERE id = ?1",
                params![series as i64],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (name, missing_since) = row.ok_or(CoreError::NotFound {
            what: Entity::Series,
            id: series,
        })?;
        if missing_since.is_none() {
            return Err(CoreError::Refused {
                reason: Refusal::OnDisk,
            });
        }
        // The one way out that takes the hours along: the person asked for all of it to go.
        tx.execute(
            "DELETE FROM watch_log WHERE series_id = ?1",
            params![series as i64],
        )?;
        tx.execute("DELETE FROM series WHERE id = ?1", params![series as i64])?;
        Ok(name)
    })?;
    services.bus.say(
        Level::Info,
        Stage::Library,
        anibeam_contract::words!("core-library-series-forgotten", name = &name),
        format!("forgot {name}"),
        EventBody::SeriesRemoved { ids: vec![series] },
    );
    Ok(Reply::Ok)
}

pub fn scan(library: &Arc<Library>, source: Option<u64>) -> Result<Reply, CoreError> {
    let Some(id) = source else {
        // Not asked for by name: a scan of everything names no folder whose drive may be out.
        let job = start(library, ScanScope::All);
        return Ok(Reply::Started { job });
    };
    // Said before the job can read the folder. Not locked over the start: that tells the
    // shells, and one may ask for another scan from there.
    recover(&library.state.asked).insert(id, None);
    let job = start(library, ScanScope::Source(id));
    if let Some(by) = recover(&library.state.asked).get_mut(&id) {
        *by = Some(job);
    }
    Ok(Reply::Started { job })
}

/// Rescans one series in its source's context. A source that is not there
/// right now is refused rather than walked, so the series is never marked
/// missing by a scan that could not look.
pub fn rescan_series(library: &Arc<Library>, series: u64) -> Result<Reply, CoreError> {
    let row: Option<(String, bool)> = library.services.store.read(|c| {
        Ok(c.query_row(
            "SELECT src.path, src.available FROM series s JOIN sources src ON src.id = s.source_id WHERE s.id = ?1",
            params![series as i64],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? == 1)),
        )
        .optional()?)
    })?;
    let (path, available) = row.ok_or(CoreError::NotFound {
        what: Entity::Series,
        id: series,
    })?;
    if !available {
        return Err(CoreError::Unavailable { path });
    }
    Ok(Reply::Started {
        job: start(library, ScanScope::Series(series)),
    })
}

/// Rescans several series in one scan (#208): each picked series is a
/// series scope, exactly as a single rescan walks it, all queued for one
/// scan job to drain, so the activity log gets the one line a scan ends
/// with. A series whose source is not there right now is left out; when
/// none is there, the call is refused as a single rescan would be.
pub fn rescan_many(library: &Arc<Library>, series: &[u64]) -> Result<Reply, CoreError> {
    let mut there = Vec::new();
    let mut away = None;
    for &id in series {
        let row: Option<(String, bool)> = library.services.store.read(|c| {
            Ok(c.query_row(
                "SELECT src.path, src.available FROM series s JOIN sources src ON src.id = s.source_id WHERE s.id = ?1",
                params![id as i64],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? == 1)),
            )
            .optional()?)
        })?;
        let (source, available) = row.ok_or(CoreError::NotFound {
            what: Entity::Series,
            id,
        })?;
        if available {
            there.push(id);
        } else {
            away.get_or_insert(source);
        }
    }
    let Some((&first, rest)) = there.split_first() else {
        return Err(CoreError::Unavailable {
            path: away.unwrap_or_default(),
        });
    };
    // The rest go on the queue before the scan starts, so the job the first
    // one starts (or the one already running) walks them before it ends.
    for &id in rest {
        library.state.remember_scope(ScanScope::Series(id));
    }
    Ok(Reply::Started {
        job: start(library, ScanScope::Series(first)),
    })
}

// The job ---------------------------------------------------------------

/// Writes a source's availability and says so once, in the words given or the
/// usual ones. Called when the flag actually turns over, so the log line is a
/// state change rather than a report of every pass.
async fn set_available(
    library: &Library,
    ctx: &JobCtx,
    source_id: u64,
    path: &str,
    available: bool,
    said: Option<Words>,
) -> Result<(), CoreError> {
    library
        .services
        .store
        .write_async(move |c| {
            c.execute(
                "UPDATE sources SET available = ?2 WHERE id = ?1",
                params![source_id as i64, i64::from(available)],
            )?;
            Ok(())
        })
        .await?;
    let Some((row_path, row_available)) = library
        .services
        .store
        .write_async(move |c| source_row(c, source_id))
        .await?
    else {
        return Ok(());
    };
    let count = library
        .services
        .store
        .write_async(move |c| series_count(c, source_id))
        .await?;
    let source = Source {
        id: source_id,
        path: row_path,
        available: row_available,
        series_count: count,
        movie_folders: library.state.movie_folders_for(source_id),
    };
    let message = if available {
        format!("source available again: {path}")
    } else {
        format!("source unavailable: {path}")
    };
    let folder = folder_of(path);
    let said = said.unwrap_or_else(|| {
        if available {
            anibeam_contract::words!("core-library-source-back", folder = &folder)
        } else {
            anibeam_contract::words!("core-library-source-unavailable", folder = &folder)
        }
    });
    ctx.say(
        if available { Level::Info } else { Level::Warn },
        said,
        message,
        EventBody::SourceChanged { source },
    );
    Ok(())
}

/// A source whose folder is not there: unavailable, and waited for. A drive
/// plugged in later is seen from here, with no restart (#1191).
async fn away(library: &Arc<Library>, ctx: &JobCtx, target: &Target) -> Result<(), CoreError> {
    let path = &target.path;
    recover(&library.state.refused).remove(path);
    // All of it is read when it comes back.
    recover(&library.state.owed).remove(&target.id);
    if target.available {
        set_available(library, ctx, target.id, path, false, None).await?;
    }
    let owner = library.clone();
    let root = path.clone();
    let awaited = tokio::task::spawn_blocking(move || owner.await_source(&root))
        .await
        .map_err(|e| CoreError::internal(e.to_string()))?;
    if let Err(e) = awaited {
        // Nothing the user can act on: a rescan finds it.
        ctx.emit(
            Level::Info,
            format!("cannot watch for {path} to come back: {e}"),
            EventBody::Notice,
        );
    }
    Ok(())
}

/// A source whose folder is there without its shows: unavailable, with the
/// reason said once for as long as it stays so.
async fn refuse(
    library: &Arc<Library>,
    ctx: &JobCtx,
    target: &Target,
    why: Without,
) -> Result<(), CoreError> {
    let path = &target.path;
    if target.available {
        recover(&library.state.refused).insert(path.clone(), why);
        let words = why.words(path);
        set_available(library, ctx, target.id, path, false, Some(words)).await?;
    } else {
        say_refused(library, ctx, path, why);
    }
    // Writes from another computer make no event here.
    library.await_shows(path, target.id);
    Ok(())
}

fn say_refused(library: &Library, ctx: &JobCtx, path: &str, why: Without) {
    let said = recover(&library.state.refused).insert(path.to_string(), why);
    if said != Some(why) {
        ctx.say(
            Level::Warn,
            why.words(path),
            format!("{path} is there without the shows it held"),
            EventBody::Notice,
        );
    }
}

/// How long a folder without its shows gets before that is said.
const MOUNTING: Duration = Duration::from_secs(2);

/// How often in one job a source that will not hold still is read.
const READS: u32 = 3;

/// How long until what a drive failed to give is asked for again, five times as
/// long after each try, and how many tries there are: a folder on a damaged disk
/// never comes.
const ASK_AGAIN: Duration = Duration::from_secs(60);
const ASKS: u32 = 3;

/// Asks later for what the drive failed to give, by reading the whole source: a new
/// show may read otherwise once all of it does. Says whether anything failed that had
/// not before.
fn ask_again(library: &Arc<Library>, source: u64, path: &str, unread: &[String]) -> bool {
    let mut all = recover(&library.state.owed);
    // The count goes on until a scan reads everything. A failing disk fails
    // somewhere else each time, and each try reads all of it.
    let owed = all.entry(source).or_default();
    owed.source = path.to_string();
    let known = owed.paths.len();
    owed.paths.extend(unread.iter().cloned());
    let news = owed.paths.len() > known;
    arm(library, source, owed, ASKS);
    news
}

/// Sets the timer of what is owed, unless it was set `most` times already.
fn arm(library: &Arc<Library>, source: u64, owed: &mut Owed, most: u32) {
    owed.due = false;
    if owed.timer.is_some() || owed.tries >= most {
        return;
    }
    let after = ASK_AGAIN * 5u32.pow(owed.tries.min(ASKS - 1));
    owed.tries += 1;
    let weak = Arc::downgrade(library);
    let path = owed.source.clone();
    owed.timer = Some(library.services.handle.spawn(async move {
        tokio::time::sleep(after).await;
        let Some(library) = weak.upgrade() else {
            return;
        };
        // `abort` cannot reach a timer that is past its sleep.
        match recover(&library.state.owed).get_mut(&source) {
            Some(owed) if owed.timer.as_ref().map(|t| t.id()) == tokio::task::try_id() => {
                owed.timer = None;
                owed.due = true;
            }
            _ => return,
        }
        library.on_watch_triggers(vec![Trigger::NewDirectory(path)]);
    }));
}

/// A scan, for what is owed: a source that was asked for again and not read by the
/// end of it, as when the scan is cancelled, is asked for once more.
struct Asking(Arc<Library>);

impl Drop for Asking {
    fn drop(&mut self) {
        for (source, owed) in recover(&self.0.state.owed).iter_mut() {
            if owed.due {
                // Not without end: it may never get further.
                arm(&self.0, *source, owed, 2 * ASKS);
            }
        }
    }
}

/// A source the scan is to read. The scan ends the look for it on its share, so
/// one that is cancelled or gives up starts that again.
struct Reading {
    library: Arc<Library>,
    path: String,
    source: u64,
    available: bool,
    /// It has been read or is not there, or nothing was looking.
    over: bool,
}

impl Reading {
    fn new(library: &Arc<Library>, target: &Target) -> Self {
        Self {
            library: library.clone(),
            path: target.path.clone(),
            source: target.id,
            available: target.available,
            over: !library.awaits(&target.path),
        }
    }

    fn end(&mut self) {
        self.over = true;
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        if !self.over {
            // Of one that is there they are there too, which would start the scan again.
            if !self.available || self.library.doubt(&self.path).is_some() {
                self.library.await_shows(&self.path, self.source);
            }
            // One at a time, so only when nothing looks for the source itself.
            let inside = self.library.doubts_inside(&self.path);
            let inside = inside.into_iter().map(|(at, _)| at).collect();
            self.library.await_inside(&self.path, self.source, inside);
        }
    }
}

/// The last part of a folder's path, which is how a person knows it.
pub fn folder_of(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// What a finished scan tells a person; nothing when it found nothing new,
/// since the catch-up scan at launch would otherwise say so every time.
fn scan_words(added: u64, changed: u64, removed: u64) -> Option<Words> {
    // `$first` names the part that leads, so the parts after it are set off by a comma
    let first = [("added", added), ("changed", changed), ("removed", removed)]
        .into_iter()
        .find(|(_, n)| *n > 0)?
        .0;
    Some(anibeam_contract::words!(
        "core-library-scan-done",
        first = first,
        added = added,
        changed = changed,
        removed = removed
    ))
}

/// Starts the Scan job and returns its id. Scan runs one at a time, so a
/// second call while one is running returns the running job's id, and the
/// scope it asked for is queued for that job's drain rather than dropped:
/// the running pass resolved its own targets before this call happened, so
/// its id is not an answer to this question.
pub fn start(library: &Arc<Library>, scope: ScanScope) -> u64 {
    let requested = scope.clone();
    let (id, started) = spawn(library, scope);
    if started {
        return id;
    }
    library.state.remember_scope(requested);
    // A job is registered until its own task takes it out, which happens
    // after its last look at the queue. So the scan this call was handed the
    // id of may have finished asking by the time the scope above was
    // written, and nobody would ever drain it. Asking again once the slot is
    // free is what closes that window; the queued scope is what the new job
    // walks.
    if library.services.jobs.running(JobKind::Scan).is_none() {
        return spawn(library, ScanScope::Paths(Vec::new())).0;
    }
    id
}

/// The job body itself, handed to the registry. Separate from `start` so
/// the call above can hand it over twice without recursion.
fn spawn(library: &Arc<Library>, scope: ScanScope) -> (u64, bool) {
    let owner = library.clone();
    owner.services.jobs.clone().start_reporting(JobKind::Scan, {
        let library = owner.clone();
        async move |ctx| {
            let _asking = Asking(library.clone());
            let (mut added, mut changed, mut removed) = (0u64, 0u64, 0u64);
            let mut reply_source = None;
            let mut scope = scope;
            let mut first_pass = true;
            let mut reads: HashMap<u64, u32> = HashMap::new();

            loop {
                // A `Paths` scan is the drain: it takes the whole queue, both
                // the paths it was handed and whatever the watcher reported
                // while an earlier scan was walking. An empty list means "just
                // the queue", which is how the watcher asks for one.
                if let ScanScope::Paths(handed) = &scope {
                    let mut all = library.state.take_pending();
                    all.extend(handed.iter().cloned());
                    all.sort_unstable();
                    all.dedup();
                    scope = ScanScope::Paths(all);
                }
                let plan = resolve(&library.services, &scope).await?;
                // Any other scope takes off the queue only what its own walk
                // covers anyway, so a scan of a source does not leave a
                // redundant follow-up pass behind it. What it does not cover
                // stays queued for the drain.
                if !matches!(scope, ScanScope::Paths(_)) {
                    recover(&library.state.pending_paths).retain(|p| !covered_by(&plan, p));
                }
                if first_pass {
                    reply_source = plan.reply_source;
                    first_pass = false;
                }
                let Plan {
                    targets,
                    only_under,
                    ..
                } = plan;
                let asked = matches!(scope, ScanScope::All | ScanScope::Source(_));
                let total = targets.len() as u64;

                let readings: Vec<(Target, Reading)> = targets
                    .into_iter()
                    .map(|t| {
                        let reading = Reading::new(&library, &t);
                        (t, reading)
                    })
                    .collect();
                for (i, (target, mut reading)) in readings.into_iter().enumerate() {
                    ctx.checkpoint()?;
                    ctx.progress(i as u64, Some(total), &target.path);

                    let source_id = target.id;
                    let path = target.path.clone();
                    // Only for the scan that was asked for: another one may leave the
                    // source unread.
                    let by = asked.then(|| recover(&library.state.asked).remove(&source_id));
                    let finished = library.state.finished.load(Ordering::SeqCst);
                    let named = by
                        .flatten()
                        .is_some_and(|by| by.is_none_or(|job| job == ctx.id || job == finished));
                    // The cheap half of the question, and only the cheap
                    // half: a path that is not a directory at all is gone,
                    // and there is nothing to read. Whether a directory
                    // that is there can actually be read is the walk's
                    // answer, below, and the row is not flipped back to
                    // available until it says yes. Deciding here instead
                    // announced a drive as back and then gone again, twice
                    // a pass, for a drive that never came back.
                    if is_gone(&path).await? {
                        reading.end();
                        away(&library, ctx, &target).await?;
                        continue;
                    }

                    // The recursive watch is installed here rather than by
                    // `AddSource`, because notify installs one by walking every
                    // directory under the root: that is disk work at library
                    // scale and belongs to a job. Idempotent per root, so every
                    // later scan asking again costs a string compare.
                    let owner = library.clone();
                    let root = path.clone();
                    let watched = tokio::task::spawn_blocking(move || {
                        let failed = owner.install_watch(&root).err()?;
                        Some((failed, Path::new(&root).is_dir()))
                    })
                    .await
                    .map_err(|e| CoreError::internal(e.to_string()))?;
                    if let Some((e, there)) = watched {
                        // Ejected since the look above.
                        if !there {
                            reading.end();
                            away(&library, ctx, &target).await?;
                            continue;
                        }
                        ctx.emit(
                            Level::Warn,
                            format!("cannot watch {path}: {e}"),
                            EventBody::Notice,
                        );
                    }

                    // A folder that came or went is the source only when its
                    // shows are there. It may be the bare mount point of an
                    // unmounted drive, or another drive with the same name,
                    // and reading that would mark every show missing. A scan
                    // of the whole source that the user asks for takes what is
                    // there. Asked after the watch is in, so the rest of a
                    // folder still being filled is an event that asks again.
                    let doubt = library.doubt(&path);
                    if doubt.is_some() && !asked {
                        match look_for_shows(&library, ctx, &target, &path).await? {
                            Found::Shows => {}
                            Found::Without(why) => {
                                refuse(&library, ctx, &target, why).await?;
                                continue;
                            }
                            // Whoever saw it go or be mounted has queued it.
                            Found::Moved => {
                                if is_gone(&path).await? {
                                    reading.end();
                                    away(&library, ctx, &target).await?;
                                } else {
                                    // A server that was out for a moment makes no event.
                                    library.await_shows(&path, source_id);
                                }
                                continue;
                            }
                        }
                    }
                    // The same for each folder inside it where a drive came or
                    // went, and only what is in that folder is left alone. A
                    // person who asks gets what is there, when there is a video.
                    let inside = library.doubts_inside(&path);
                    let mut left_alone: Vec<String> = Vec::new();
                    let folders = inside.iter().map(|(at, _)| at.clone()).collect();
                    let holding = with_shows(&library, source_id, folders).await?;
                    for (at, _) in inside.iter().filter(|(at, _)| holding.contains(at)) {
                        let leave = if asked {
                            let at = at.clone();
                            tokio::task::spawn_blocking(move || {
                                walk::videos(Path::new(&at)).is_empty()
                            })
                            .await
                            .map_err(|e| CoreError::internal(e.to_string()))?
                        } else {
                            let found = look_for_shows(&library, ctx, &target, at).await?;
                            if let Found::Without(why) = found {
                                say_refused(&library, ctx, at, why);
                            }
                            !matches!(found, Found::Shows)
                        };
                        if leave {
                            left_alone.push(at.clone());
                        }
                    }

                    // A drive that is not mounted still answers `is_dir`
                    // for its mount point, and the failure only shows when
                    // the root is read. A root that cannot be read says
                    // nothing about what is under it, so the source is
                    // unavailable for this pass and every series it owns
                    // is left exactly as it was.
                    let (owner, root, mut alone) = (library.clone(), path.clone(), left_alone);
                    let (mount, left_alone, walked) = tokio::task::spawn_blocking(move || {
                        let on_record = owner
                            .services
                            .store
                            .read(move |c| known_series(c, source_id));
                        let root = Path::new(&root);
                        // The drive is asked for first: one pulled during the walk was
                        // read from it all the same.
                        let mount = drives::mount_of(root);
                        let walked = on_record
                            .and_then(|shows| {
                                let files = shows.iter().flat_map(|(_, files)| files);
                                let known: Vec<_> = files.map(|(path, _)| path.clone()).collect();
                                let walked = walk::read_source(root, known.clone(), alone.clone())?;
                                let before = alone.len();
                                alone.retain(|at| !is_elsewhere(&shows, &walked.series, at, named));
                                if alone.len() == before {
                                    return Ok(walked);
                                }
                                walk::read_source(root, known, alone.clone())
                            })
                            .map_err(|e| (e, root.is_dir()));
                        (mount, alone, walked)
                    })
                    .await
                    .map_err(|e| CoreError::internal(e.to_string()))?;
                    let walk::Walked {
                        series: scanned,
                        unread,
                        unknown,
                        swapped,
                    } = match walked {
                        Ok(walked) => walked,
                        Err((_, false)) => {
                            reading.end();
                            away(&library, ctx, &target).await?;
                            continue;
                        }
                        Err((e, true)) => {
                            ctx.say(
                                Level::Warn,
                                anibeam_contract::words!(
                                    "core-library-source-unreadable",
                                    folder = folder_of(&path)
                                ),
                                format!("cannot read {path}: {e}"),
                                EventBody::Notice,
                            );
                            if target.available {
                                set_available(&library, ctx, source_id, &path, false, None).await?;
                            }
                            library.await_share(&path);
                            continue;
                        }
                    };
                    // The drive came or went under the walk, so what it saw is
                    // not the source, or not all of it. It is read again, for
                    // whoever asked for this, unless it never holds still: the
                    // doubt stays, so the next event asks again.
                    if swapped {
                        library.distrust(&path);
                    }
                    let mut read_again = || {
                        let nth = reads.entry(source_id).or_default();
                        *nth += 1;
                        if *nth >= READS {
                            let what = format!("{path} changed under {nth} reads in a row");
                            if asked {
                                let folder = folder_of(&path);
                                let words = anibeam_contract::words!(
                                    "core-library-source-reconcile-failed",
                                    folder = folder
                                );
                                ctx.say(Level::Warn, words, what, EventBody::Notice);
                            } else {
                                ctx.emit(Level::Info, what, EventBody::Notice);
                            }
                        } else if asked {
                            if named {
                                let mut names = recover(&library.state.asked);
                                names.entry(source_id).or_insert(Some(ctx.id));
                            }
                            library.state.remember_scope(ScanScope::Source(source_id));
                        } else {
                            library.state.push_pending(vec![path.clone()]);
                        }
                    };
                    if swapped
                        || library.doubt(&path) != doubt
                        || moved_inside(&library, &target, &inside, &scanned).await?
                    {
                        read_again();
                        continue;
                    }
                    // Before this pass is counted in.
                    let owed = recover(&library.state.owed).contains_key(&source_id);
                    let news = !unread.is_empty() && ask_again(&library, source_id, &path, &unread);
                    let all_read = unread.is_empty();
                    // What was put in from the record says nothing about the folder or
                    // the drive that is there.
                    let not_seen: HashSet<&str> = unknown.iter().map(String::as_str).collect();
                    let files = scanned.iter().flat_map(|s| &s.files).map(|f| &f.path);
                    let seen: Vec<String> = files
                        .filter(|f| !not_seen.contains(f.as_str()))
                        .cloned()
                        .collect();
                    // A root that reads as empty is the same story when the
                    // source held series a moment ago: an empty listing and
                    // a filesystem that answered nothing look identical
                    // from here, and marking a whole library missing is the
                    // far more expensive way to be wrong. An emptied source
                    // is emptied by Forget or by RemoveSource.
                    if seen.is_empty() {
                        // Those in a folder left alone are looked after already, while
                        // there is anything in the source at all.
                        let (owner, root, out) =
                            (library.clone(), path.clone(), left_alone.clone());
                        let held = tokio::task::spawn_blocking(move || {
                            let bare = walk::names(Path::new(&root)).is_empty();
                            let out = if bare { Vec::new() } else { out };
                            let shows = known_there(&owner.services, source_id, &root, &out)?;
                            Ok::<_, CoreError>(shows.iter().filter(|s| !s.1.is_empty()).count())
                        });
                        let held = held
                            .await
                            .map_err(|e| CoreError::internal(e.to_string()))??;
                        if !unread.is_empty() && (held > 0 || unread.contains(&path)) {
                            if news || target.available || asked {
                                ctx.say(
                                    Level::Warn,
                                    anibeam_contract::words!(
                                        "core-library-source-unreadable",
                                        folder = folder_of(&path)
                                    ),
                                    format!("cannot read anything in {path}"),
                                    EventBody::Notice,
                                );
                            }
                            if target.available {
                                set_available(&library, ctx, source_id, &path, false, None).await?;
                            }
                            library.await_a_video(&path);
                            continue;
                        }
                        if held > 0 {
                            if target.available || asked {
                                ctx.say(
                                    Level::Warn,
                                    anibeam_contract::words!(
                                        "core-library-source-looks-empty",
                                        folder = folder_of(&path)
                                    ),
                                    format!("{path} read as empty while it holds {held} series"),
                                    EventBody::Notice,
                                );
                            }
                            // Whatever lands in it next is not the source.
                            library.distrust(&path);
                            if target.available {
                                set_available(&library, ctx, source_id, &path, false, None).await?;
                            }
                            library.await_shows(&path, source_id);
                            continue;
                        }
                    }
                    // The read worked, so now the source really is back.
                    if !target.available {
                        set_available(&library, ctx, source_id, &path, true, None).await?;
                        reading.available = true;
                    }
                    recover(&library.state.refused).remove(&path);
                    if news {
                        ctx.emit(
                            Level::Info,
                            format!("{path} failed to give {} paths", unread.len()),
                            EventBody::Notice,
                        );
                    }
                    let root = path.clone();
                    let skip = unread.iter().chain(&left_alone).map(PathBuf::from);
                    let skip: HashSet<PathBuf> = skip.collect();
                    let mut movie_folders = tokio::task::spawn_blocking(move || {
                        walk::find_movie_folders(Path::new(&root), &skip)
                    })
                    .await
                    .map_err(|e| CoreError::internal(e.to_string()))?;
                    // Those in a folder that was not read are there still.
                    let not_read = |at: &String| {
                        let mut out = unread.iter().chain(&left_alone);
                        out.any(|o| under(at, o)) && !movie_folders.contains(at)
                    };
                    let mut before = library.state.movie_folders_for(source_id);
                    before.retain(not_read);
                    movie_folders.append(&mut before);
                    library.state.set_movie_folders(source_id, movie_folders);

                    // Once more, right before the write: that a drive went is said a
                    // moment after it is gone, and its mount point reads as empty.
                    if library.doubt(&path) != doubt
                        || moved_inside(&library, &target, &inside, &scanned).await?
                    {
                        read_again();
                        continue;
                    }
                    reads.remove(&source_id);

                    // A source that is back is read whole, whatever event said so.
                    // So is one where something was left out of an earlier pass:
                    // nothing else would ever write it.
                    let drives =
                        |(at, _): &(String, u64)| holding.contains(at) || !library.is_scratch(at);
                    let settled = doubt.is_none() && !inside.iter().any(drives) && !owed;
                    let only = only_under
                        .clone()
                        .filter(|paths| settled && !paths.contains(&path));
                    let now = time::now_secs();
                    let root = path.clone();
                    // One source failing to reconcile is one source's
                    // problem: the pass carries on to the next rather than
                    // abandoning a library because one drive misbehaved.
                    let r = match library
                        .services
                        .store
                        .tx_async(move |tx| {
                            let held = drives::on_record(tx, source_id)?;
                            let r = reconcile_source(
                                tx,
                                source_id,
                                &scanned,
                                &unknown,
                                only.as_deref(),
                                now,
                            )?;
                            // Not when it was removed or moved while it was read
                            let still = source_row(tx, source_id)?.is_some_and(|(p, _)| p == root);
                            if only.is_none() && still {
                                let videos = seen.len() as u64;
                                let mount = mount.as_deref();
                                drives::remember(tx, &root, mount, videos, held, named)?;
                                if named {
                                    drives::picks_found(tx, seen.iter().map(String::as_str))?;
                                }
                            }
                            Ok(r)
                        })
                        .await
                    {
                        Ok(r) => r,
                        Err(e) => {
                            ctx.say(
                                Level::Warn,
                                anibeam_contract::words!(
                                    "core-library-source-reconcile-failed",
                                    folder = folder_of(&path)
                                ),
                                format!("cannot reconcile {path}: {e}"),
                                EventBody::Notice,
                            );
                            // A look at a share would read all of it again each time.
                            let mut unwritten = recover(&library.state.unwritten);
                            let nth = unwritten.entry(source_id).or_default();
                            *nth += 1;
                            if *nth >= ASKS {
                                reading.end();
                            }
                            continue;
                        }
                    };
                    reading.end();
                    recover(&library.state.unwritten).remove(&source_id);
                    if all_read {
                        recover(&library.state.owed).remove(&source_id);
                    }
                    // Not before: a scan cancelled on the way has not read it. One that
                    // is owed a part of it has: it was the source.
                    if let Some(doubt) = doubt {
                        library.settle_doubt(&path, doubt);
                    }
                    for (at, doubt) in &inside {
                        if !left_alone.contains(at) {
                            library.settle_doubt(at, *doubt);
                            recover(&library.state.refused).remove(at);
                        }
                    }
                    if asked {
                        for at in &left_alone {
                            ctx.say(
                                Level::Warn,
                                Without::Empty.words(at),
                                format!("{at} is there without the shows it held"),
                                EventBody::Notice,
                            );
                        }
                    }
                    library.await_inside(&path, source_id, left_alone);
                    if !r.forgotten.is_empty() {
                        ctx.emit(
                            Level::Debug,
                            format!("forgot {} series whose folder is gone", r.forgotten.len()),
                            EventBody::SeriesRemoved {
                                ids: r.forgotten.clone(),
                            },
                        );
                    }
                    if !r.deleted.is_empty() {
                        ctx.emit(
                            Level::Debug,
                            format!("dropped {} blank series for moved shows", r.deleted.len()),
                            EventBody::SeriesRemoved {
                                ids: r.deleted.clone(),
                            },
                        );
                    }
                    added += r.added.len() as u64;
                    changed += r.changed.len() as u64;
                    removed += r.removed.len() as u64;

                    // The batch carries what went missing too: those cards say
                    // `missing: true`, which is how a shell patching its grid
                    // from events knows to drop them. `SeriesRemoved` answers
                    // Forget and RemoveSource, and the blank rows dropped above.
                    let touched: Vec<u64> = r
                        .added
                        .iter()
                        .chain(r.changed.iter())
                        .chain(r.removed.iter())
                        .copied()
                        .collect();
                    if !touched.is_empty() {
                        let dir = library.services.paths.images_dir();
                        let cards = library
                            .services
                            .store
                            .write_async(move |c| cards::cards_for(c, &dir, &touched))
                            .await?;
                        ctx.changed_all(cards);
                    }

                    // A folder that changed is a folder still being copied
                    // into, so every series this pass added or changed has its
                    // settle timer pushed out again. Only one that has never
                    // been matched and is not being matched right now is worth
                    // a timer at all, and a folder that just vanished is worth
                    // none.
                    let ids: Vec<u64> = r.added.iter().chain(r.changed.iter()).copied().collect();
                    if !ids.is_empty() {
                        let unmatched = library
                            .services
                            .store
                            .write_async(move |c| never_attempted(c, &ids))
                            .await?;
                        for id in unmatched
                            .into_iter()
                            .filter(|id| !library.state.is_matching(*id))
                        {
                            arm_settle(&library, id);
                        }
                    }
                }

                // A trigger or a call that arrived while this pass was
                // walking is not in it. Going round again inside this job is
                // the only way to reach it: Scan runs one at a time, so
                // asking for a new job from here would only be handed this
                // one's own id back.
                let Some(next) = library.state.take_next_scope() else {
                    library.state.finished.store(ctx.id, Ordering::SeqCst);
                    break;
                };
                scope = next;
            }

            // The torrent each new file came from, while the client that
            // fetched it still lists it (#241)
            if added + changed > 0
                && let Some(incoming) = library.incoming.get()
            {
                incoming.files_arrived();
            }
            Ok(Finished {
                plain: scan_words(added, changed, removed),
                level: Level::Info,
                message: format!(
                    "scan finished: {added} added, {changed} changed, {removed} missing"
                ),
                body: EventBody::ScanFinished {
                    source: reply_source,
                    added,
                    changed,
                    removed,
                },
            })
        }
    })
}

/// Whether this run is going to look at `path` anyway: some target contains
/// it, and either the run is a full walk of that source or the path is at or
/// below one in its scope. A folder above one of those holds more than is written.
fn covered_by(plan: &Plan, path: &str) -> bool {
    plan.targets.iter().any(|t| under(path, &t.path))
        && plan
            .only_under
            .as_ref()
            .is_none_or(|roots| roots.iter().any(|r| under(path, r)))
}

/// Turns a scope into the sources to walk and the paths to limit the work
/// to. A scoped scan still walks its source in full, since a folder's
/// classification only makes sense in the source's context.
async fn resolve(services: &Services, scope: &ScanScope) -> Result<Plan, CoreError> {
    let sources = services.store.write_async(|c| all_targets(c)).await?;
    let plan = match scope {
        ScanScope::All | ScanScope::Launch => Plan {
            targets: sources,
            only_under: None,
            reply_source: None,
        },
        ScanScope::Source(id) => {
            let id = *id;
            Plan {
                targets: sources.into_iter().filter(|s| s.id == id).collect(),
                only_under: None,
                reply_source: Some(id),
            }
        }
        ScanScope::Series(id) => {
            let id = *id;
            let row: Option<(u64, String)> = services
                .store
                .write_async(move |c| {
                    Ok(c.query_row(
                        "SELECT source_id, path FROM series WHERE id = ?1",
                        params![id as i64],
                        |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?)),
                    )
                    .optional()?)
                })
                .await?;
            match row {
                Some((source_id, path)) => Plan {
                    targets: sources.into_iter().filter(|s| s.id == source_id).collect(),
                    only_under: Some(vec![path]),
                    reply_source: None,
                },
                // The series went away between the call and the job.
                None => Plan {
                    targets: Vec::new(),
                    only_under: None,
                    reply_source: None,
                },
            }
        }
        ScanScope::Paths(paths) => {
            let targets: Vec<Target> = sources
                .into_iter()
                .filter(|s| paths.iter().any(|p| under(p, &s.path)))
                .collect();
            Plan {
                targets,
                only_under: Some(paths.clone()),
                reply_source: None,
            }
        }
    };
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classifier::Classified;
    use anibeam_foundation::store::Store;

    fn scanned(kind: SeriesKind, path: &str, name: &str, files: &[&str]) -> ScannedSeries {
        let files = files
            .iter()
            .enumerate()
            .map(|(i, p)| walk::ScannedFile {
                path: (*p).to_string(),
                size: 1,
                mtime: 1,
                classified: Classified {
                    extra: None,
                    number: (i + 1) as f64,
                    season: None,
                    extra_index: None,
                    extra_variant: None,
                    raw_label: None,
                },
                label: format!("Episode {}", i + 1),
                episode_key: format!("{}", i + 1),
                sidecars: Vec::new(),
            })
            .collect();
        ScannedSeries {
            kind,
            path: path.to_string(),
            name: name.to_string(),
            season_hint: None,
            files,
        }
    }

    /// A file belongs to one series. A second source nested inside the
    /// first walks the same file and claims it, so the row moves and the
    /// series that lost it is reported changed, even though that series
    /// belongs to a source this reconcile never looked at.
    #[test]
    fn a_path_claimed_by_another_source_moves_and_counts_the_loser_changed() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let file = "/lib/A/ep01.mkv";

        let (show_id, inner_source) = store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                let outer_source = tx.last_insert_rowid() as u64;
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib/A', 1, 0)",
                    [],
                )?;
                let inner_source = tx.last_insert_rowid() as u64;
                let r = reconcile_source(
                    tx,
                    outer_source,
                    &[scanned(SeriesKind::Show, "/lib/A", "A", &[file])],
                    &[],
                    None,
                    10,
                )?;
                Ok((r.added[0], inner_source))
            })
            .unwrap();

        let r = store
            .tx(move |tx| {
                reconcile_source(
                    tx,
                    inner_source,
                    &[scanned(SeriesKind::Movie, file, "ep01", &[file])],
                    &[],
                    None,
                    20,
                )
            })
            .unwrap();
        assert_eq!(r.added.len(), 1);
        assert_eq!(r.changed, vec![show_id]);
        assert!(r.removed.is_empty());

        // Exactly one row for that path, and it is the new series'.
        let (rows, owner): (i64, i64) = store
            .write(move |c| {
                Ok(c.query_row(
                    "SELECT count(*), max(series_id) FROM files WHERE path = ?1",
                    params![file],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap();
        assert_eq!(rows, 1);
        assert_eq!(owner as u64, r.added[0]);
        store.close();
    }

    /// Asks for a scan of source 1 by name while a scan is ending.
    struct AsksAtTheEnd(Mutex<Option<Arc<Library>>>, Mutex<Option<u64>>);

    impl crate::Incoming for AsksAtTheEnd {
        fn overlay(self: Arc<Self>, _: &mut [SeriesCard]) {}
        fn overlay_detail(self: Arc<Self>, _: &mut SeriesDetail) {}
        fn is_writing(&self, _: &str) -> bool {
            false
        }
        fn files_gone(self: Arc<Self>, _: Vec<std::path::PathBuf>) {}
        fn stop_following(self: Arc<Self>, _: u64, _: String) {}
        fn stop_downloading(self: Arc<Self>, _: u64, _: Vec<u32>, _: String) {}
        fn files_arrived(self: Arc<Self>) {
            if let Some(library) = recover(&self.0).take()
                && let Ok(Reply::Started { job }) = scan(&library, Some(1))
            {
                *recover(&self.1) = Some(job);
            }
        }
    }

    /// The job whose id it was handed takes no more scopes: the next one does it, as asked.
    #[test]
    fn a_scan_asked_for_as_another_ends_is_still_one_asked_for() {
        use anibeam_foundation::store::settings as kv;
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let running = anibeam_foundation::testing::Running::open(dir.path(), http);
        let services = running.services.clone();
        let net = Arc::new(anibeam_net::Net::new(services.clone(), cards::cards_for));
        let library = Arc::new(Library::new(services.clone(), net, Default::default()));
        let lib = dir.path().join("lib");
        std::fs::create_dir_all(lib.join("Show")).unwrap();
        std::fs::write(lib.join("Show/Show - 01.mkv"), b"x").unwrap();
        // Its drive is out, and what is there is a stray until a scan is asked for by name
        let path = lib.to_string_lossy().into_owned();
        let seen = std::collections::BTreeMap::from([(path.clone(), (path.clone(), 40))]);
        services
            .store
            .write(move |c| {
                let sql = "INSERT INTO sources (path, available, added_at) VALUES (?1, 1, 0)";
                c.execute(sql, [path])?;
                kv::set(c, kv::LIBRARY_DRIVES, &seen)
            })
            .unwrap();
        let out = || {
            let drives = services.store.read(drives::Drives::load).unwrap();
            drives.source_out(&lib.to_string_lossy())
        };
        let run = || {
            let job = start(&library, ScanScope::All);
            while services.jobs.running(JobKind::Scan).is_some() {
                std::thread::sleep(Duration::from_millis(5));
            }
            job
        };
        let asks = Arc::new(AsksAtTheEnd(
            Mutex::new(Some(library.clone())),
            Mutex::new(None),
        ));
        let above: Arc<dyn crate::Incoming> = asks.clone();
        library.incoming.set(Arc::downgrade(&above));
        let first = run();
        assert_eq!(*recover(&asks.1), Some(first));
        assert!(out());
        run();
        assert!(!out());
        running.shutdown();
    }

    const INNER: &str = "/lib/Show/Show.S01E11-GRP";
    const EP11: &str = "/lib/Show/Show.S01E11-GRP/Show.S01E11-GRP.mkv";
    const EP12: &str = "/lib/Show/Show.S01E12-GRP/Show.S01E12-GRP.mkv";

    /// A source holding a matched show at the inner folder a passthrough
    /// used to read it at, with an episode watched.
    fn store_with_matched_inner_show() -> (tempfile::TempDir, Arc<Store>, u64) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let id = store
            .tx(|tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                let r = reconcile_source(
                    tx,
                    1,
                    &[scanned(SeriesKind::Show, INNER, "Show", &[EP11])],
                    &[],
                    None,
                    10,
                )?;
                let id = r.added[0];
                tx.execute(
                    "UPDATE series SET provider = 'anilist', confirmed = 1 WHERE id = ?1",
                    params![id as i64],
                )?;
                tx.execute(
                    "INSERT INTO completed (series_id, episode_key, at) VALUES (?1, '1', 5)",
                    params![id as i64],
                )?;
                Ok(id)
            })
            .unwrap();
        (dir, store, id)
    }

    fn shows(store: &Store) -> Vec<(u64, String, Option<String>, bool)> {
        store
            .write(|c| {
                let mut stmt = c.prepare(
                    "SELECT id, path, provider, missing_since IS NOT NULL FROM series ORDER BY id",
                )?;
                let rows = stmt
                    .query_map([], |r| {
                        Ok((r.get::<_, i64>(0)? as u64, r.get(1)?, r.get(2)?, r.get(3)?))
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            })
            .unwrap()
    }

    /// A past scan already made the parent row and left the old one missing.
    fn scan_parent_beside_missing_inner(store: &Store) -> u64 {
        store
            .tx(|tx| {
                tx.execute(
                    "UPDATE series SET missing_since = 15 WHERE path = ?1",
                    params![INNER],
                )?;
                tx.execute("DELETE FROM files", [])?;
                tx.execute(
                    "INSERT INTO series (source_id, kind, path, folder_name, added_at) VALUES (1, 'show', '/lib/Show', 'Show', 15)",
                    [],
                )?;
                Ok(tx.last_insert_rowid() as u64)
            })
            .unwrap()
    }

    #[test]
    fn a_blank_parent_row_gives_way_to_the_old_one() {
        let (_dir, store, id) = store_with_matched_inner_show();
        let blank = scan_parent_beside_missing_inner(&store);
        let r = store
            .tx(|tx| {
                reconcile_source(
                    tx,
                    1,
                    &[scanned(
                        SeriesKind::Show,
                        "/lib/Show",
                        "Show",
                        &[EP11, EP12],
                    )],
                    &[],
                    None,
                    20,
                )
            })
            .unwrap();
        assert_eq!(r.deleted, vec![blank]);
        assert_eq!(r.changed, vec![id]);
        assert_eq!(
            shows(&store),
            vec![(
                id,
                "/lib/Show".to_string(),
                Some("anilist".to_string()),
                false
            )]
        );
        store.close();
    }

    #[test]
    fn a_parent_row_with_history_is_never_merged() {
        let (_dir, store, id) = store_with_matched_inner_show();
        let parent = scan_parent_beside_missing_inner(&store);
        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO views (series_id, episode_key, at) VALUES (?1, '2', 16)",
                    params![parent as i64],
                )?;
                Ok(())
            })
            .unwrap();
        let r = store
            .tx(|tx| {
                reconcile_source(
                    tx,
                    1,
                    &[scanned(
                        SeriesKind::Show,
                        "/lib/Show",
                        "Show",
                        &[EP11, EP12],
                    )],
                    &[],
                    None,
                    20,
                )
            })
            .unwrap();
        assert!(r.deleted.is_empty());
        assert_eq!(
            shows(&store),
            vec![
                (id, INNER.to_string(), Some("anilist".to_string()), true),
                (parent, "/lib/Show".to_string(), None, false),
            ]
        );
        store.close();
    }

    /// A second live show row under `/lib/Show`, holding `file`, with a
    /// view when `history` is set.
    fn add_old_row(store: &Store, path: &'static str, file: &'static str, history: bool) -> u64 {
        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO series (source_id, kind, path, folder_name, added_at) VALUES (1, 'show', ?1, 'Show', 10)",
                    params![path],
                )?;
                let id = tx.last_insert_rowid();
                tx.execute(
                    "INSERT INTO files (series_id, path, size, mtime, kind, label, episode_key, sidecars, seen_at) VALUES (?1, ?2, 1, 1, 'episode', 'Episode 1', '1', '[]', 10)",
                    params![id, file],
                )?;
                if history {
                    tx.execute(
                        "INSERT INTO views (series_id, episode_key, at) VALUES (?1, '1', 12)",
                        params![id],
                    )?;
                }
                Ok(id as u64)
            })
            .unwrap()
    }

    fn reconcile_parent(store: &Store, files: &'static [&'static str]) -> Reconciled {
        store
            .tx(move |tx| {
                reconcile_source(
                    tx,
                    1,
                    &[scanned(SeriesKind::Show, "/lib/Show", "Show", files)],
                    &[],
                    None,
                    20,
                )
            })
            .unwrap()
    }

    #[test]
    fn an_old_row_holding_a_sample_still_moves_up() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let sample = "/lib/Show/Show.S01E11-GRP/Sample/x-sample.mkv";
        let id = store
            .tx(|tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                let r = reconcile_source(
                    tx,
                    1,
                    &[scanned(SeriesKind::Show, INNER, "Show", &[EP11, sample])],
                    &[],
                    None,
                    10,
                )?;
                tx.execute(
                    "UPDATE series SET provider = 'anilist', confirmed = 1 WHERE id = ?1",
                    params![r.added[0] as i64],
                )?;
                Ok(r.added[0])
            })
            .unwrap();
        let r = store
            .tx(|tx| {
                reconcile_source(
                    tx,
                    1,
                    &[scanned(
                        SeriesKind::Show,
                        "/lib/Show",
                        "Show",
                        &[EP11, EP12],
                    )],
                    &[],
                    None,
                    20,
                )
            })
            .unwrap();
        assert!(r.added.is_empty(), "{r:?}");
        assert_eq!(
            shows(&store),
            vec![(
                id,
                "/lib/Show".to_string(),
                Some("anilist".to_string()),
                false
            )]
        );
        store.close();
    }

    #[test]
    fn of_several_old_rows_the_only_one_with_a_match_moves_up() {
        let (_dir, store, id) = store_with_matched_inner_show();
        let blank = add_old_row(&store, "/lib/Show/Specials", SPECIAL, false);
        let r = reconcile_parent(&store, &[EP11, EP12, SPECIAL]);
        assert!(r.added.is_empty() && r.deleted.is_empty());
        assert_eq!(r.changed, vec![id]);
        // Nothing tracked the gone Specials row, so it goes for good (#1738)
        assert!(r.removed.is_empty());
        assert_eq!(r.forgotten, vec![blank]);
        assert_eq!(
            shows(&store),
            vec![(
                id,
                "/lib/Show".to_string(),
                Some("anilist".to_string()),
                false
            )]
        );
        store.close();
    }

    const SPECIAL: &str = "/lib/Show/Specials/Show - SP01.mkv";

    #[test]
    fn a_source_is_told_by_its_shows_whatever_their_files_are_called() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        let save = |name: &str, size: u64| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![0; size as usize]).unwrap();
            path
        };
        // As last read by a scan, at a time of its own
        let keep = |name: &str, size: u64| {
            let file = std::fs::File::options().write(true).open(save(name, size));
            let read = std::time::UNIX_EPOCH + Duration::from_secs(size);
            file.unwrap().set_modified(read).unwrap();
        };
        let show = |name: &str, sizes: std::ops::Range<u64>| -> KnownSeries {
            let file = |size: u64| (at(&format!("{name}/{size}.mkv")), (size, size as i64));
            (at(name), sizes.map(file).collect())
        };
        assert!(mostly_there(&[]));

        // One new episode and its sample, in a bare mount point
        let airing = [show("Airing", 10..12)];
        save("Airing/New.mkv", 50);
        keep("Airing/Sample/New.mkv", 10);
        keep("Airing/New-sample.mkv", 11);
        assert!(!mostly_there(&airing));
        // Renamed, and moved into a season folder
        keep("Airing/Season 1/S01E01.mkv", 10);
        assert!(mostly_there(&airing));

        // The same release downloaded again, under its first names
        save("Renamed/First.mkv", 30);
        assert!(!mostly_there(&[show("Renamed", 30..31)]));

        // One small show is not the drive a long one is also on
        save("Short/20.mkv", 20);
        assert!(!mostly_there(&[
            show("Short", 20..21),
            show("Long", 100..124)
        ]));
        // Nor are new episodes of shows marked missing
        let missing = |name: &str| -> KnownSeries { (at(name), Vec::new()) };
        save("Film.mkv", 5);
        let returned = [missing("Short"), missing("Film.mkv")];
        let with = |other: KnownSeries| [&returned[..], &[other]].concat();
        assert!(!mostly_there(&with(show("Long", 100..124))));
        assert!(mostly_there(&with(show("Gone", 1..3))));
        // However many of them there are
        for size in 300..312 {
            save(&format!("Again/{size}.mkv"), size);
        }
        assert!(!mostly_there(&[missing("Again"), show("Long", 100..112)]));
        // Films deleted elsewhere do not outweigh a show that is there
        for size in 200..224 {
            save(&format!("Kept/{size}.mkv"), size);
        }
        let films = ["A", "B", "C"].map(|name| show(name, 1..2));
        assert!(mostly_there(
            &[&films[..], &[show("Kept", 200..224)]].concat()
        ));
    }

    fn store_with_source() -> (tempfile::TempDir, Arc<Store>) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        store
            .tx(|tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        (dir, store)
    }

    /// A show row at `path` holding `file`, or missing with none, with
    /// `set` applied to it.
    fn old_row(
        store: &Store,
        path: &'static str,
        file: Option<&'static str>,
        set: &'static str,
    ) -> u64 {
        let update = format!("UPDATE series SET {set} WHERE id = ?1");
        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO series (source_id, kind, path, folder_name, added_at, missing_since) VALUES (1, 'show', ?1, 'Show', 10, ?2)",
                    params![path, file.is_none().then_some(15)],
                )?;
                let id = tx.last_insert_rowid();
                if let Some(file) = file {
                    tx.execute(
                        "INSERT INTO files (series_id, path, size, mtime, kind, label, episode_key, sidecars, seen_at) VALUES (?1, ?2, 1, 1, 'episode', 'Episode 1', '1', '[]', 10)",
                        params![id, file],
                    )?;
                }
                if !set.is_empty() {
                    tx.execute(&update, params![id])?;
                }
                Ok(id as u64)
            })
            .unwrap()
    }

    fn paths_of(store: &Store) -> Vec<(u64, String)> {
        shows(store).into_iter().map(|r| (r.0, r.1)).collect()
    }

    #[test]
    fn a_lone_specials_or_later_season_row_never_takes_the_shows_path() {
        let (_dir, store) = store_with_source();
        let specials = old_row(
            &store,
            "/lib/Show/Specials",
            Some(SPECIAL),
            "provider = 'anilist'",
        );
        watched(&store, specials);
        let r = reconcile_parent(&store, &[EP11, SPECIAL]);
        assert_eq!(r.added.len(), 1);
        assert_eq!(
            paths_of(&store)[0],
            (specials, "/lib/Show/Specials".to_string())
        );
        store.close();

        let (_dir, store) = store_with_source();
        let season = old_row(&store, "/lib/Show/Season 2", None, "provider = 'anilist'");
        watched(&store, season);
        let r = reconcile_parent(&store, &[EP11]);
        assert_eq!(r.added.len(), 1);
        assert_eq!(
            paths_of(&store)[0],
            (season, "/lib/Show/Season 2".to_string())
        );
        store.close();
    }

    /// Gives a series a view, the smallest local tracking there is.
    fn watched(store: &Store, id: u64) {
        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO views (series_id, episode_key, at) VALUES (?1, '1', 12)",
                    params![id as i64],
                )?;
                Ok(())
            })
            .unwrap();
    }

    fn reconcile_empty(store: &Store) -> Reconciled {
        store
            .tx(|tx| reconcile_source(tx, 1, &[], &[], None, 20))
            .unwrap()
    }

    #[test]
    fn a_gone_folder_is_forgotten_unless_only_anibeam_tracked_it() {
        let (_dir, store) = store_with_source();
        let untracked = old_row(&store, "/lib/A", Some("/lib/A/A - 01.mkv"), "");
        let local = old_row(&store, "/lib/B", Some("/lib/B/B - 01.mkv"), "mal_id = 7");
        watched(&store, local);
        let listed = old_row(&store, "/lib/C", Some("/lib/C/C - 01.mkv"), "mal_id = 8");
        watched(&store, listed);
        store
            .tx(|tx| {
                tx.execute(
                    "INSERT INTO tracker_entries (tracker, media_id, status, fetched_at) VALUES ('mal', 8, 'completed', 1)",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let r = reconcile_empty(&store);
        assert_eq!(r.removed, vec![local]);
        assert_eq!(r.forgotten, vec![untracked, listed]);
        let left = shows(&store);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].0, local);
        assert!(left[0].3, "kept as previously tracked");
        store.close();
    }

    fn waits(store: &Store, ids: &[u64]) {
        for id in ids.iter().copied() {
            store
                .tx(move |tx| {
                    tx.execute(
                        "UPDATE series SET awaits_files = 1 WHERE id = ?1",
                        params![id as i64],
                    )?;
                    Ok(())
                })
                .unwrap();
        }
    }

    const MATCHED: &str = "provider = 'anilist', confirmed = 1";
    const LOOSE: &str = "/lib/Show/Show - 03.mkv";

    /// #2238: the show above a waiting one, found and still unmatched, keeps its row.
    #[test]
    fn a_show_that_waits_takes_no_path_without_files_of_its_own() {
        let (_dir, store) = store_with_source();
        let outer = old_row(&store, "/lib/Show", Some(LOOSE), "");
        let inner = old_row(&store, "/lib/Show/Film", None, MATCHED);
        waits(&store, &[inner]);
        reconcile_parent(&store, &[LOOSE]);
        assert_eq!(
            paths_of(&store),
            vec![
                (outer, "/lib/Show".to_string()),
                (inner, "/lib/Show/Film".to_string())
            ]
        );
        store.close();
    }

    /// #2238: an export with a show and one inside it, of which only the inner folder is
    /// there yet. It reads as the outer show, scan after scan, and neither takes the other.
    #[test]
    fn a_show_read_from_a_waiting_folder_is_not_found_yet() {
        let (_dir, store) = store_with_source();
        let outer = old_row(&store, "/lib/Show", None, "");
        let inner = old_row(&store, INNER, None, MATCHED);
        waits(&store, &[outer, inner]);
        for _ in 0..2 {
            reconcile_parent(&store, &[EP11]);
        }
        store
            .tx(|tx| {
                let both = [
                    scanned(SeriesKind::Show, "/lib/Show", "Show", &[LOOSE]),
                    scanned(SeriesKind::Show, INNER, "Film", &[EP11]),
                ];
                reconcile_source(tx, 1, &both, &[], None, 30)
            })
            .unwrap();
        assert_eq!(
            shows(&store),
            vec![
                (outer, "/lib/Show".to_string(), None, false),
                (inner, INNER.to_string(), Some("anilist".to_string()), false)
            ]
        );
        store.close();
    }

    /// #2238: an export from before the walk read the show one folder up. Its files are there,
    /// so it takes the place of the row the scan made for them.
    #[test]
    fn a_waiting_show_whose_files_are_read_one_folder_up_moves_there() {
        let (_dir, store) = store_with_source();
        old_row(&store, "/lib/Show", Some(EP11), "");
        let inner = old_row(&store, INNER, None, MATCHED);
        waits(&store, &[inner]);
        reconcile_parent(&store, &[EP11]);
        assert_eq!(
            shows(&store),
            vec![(
                inner,
                "/lib/Show".to_string(),
                Some("anilist".to_string()),
                false
            )]
        );
        store.close();
    }

    /// #2238: a show on disk moves up with its match past one that waits beside it, whose
    /// files may be there too, and past a blank one that waits above it. One that waits above
    /// it with a status from the export keeps its place.
    #[test]
    fn a_waiting_show_costs_no_other_show_its_match() {
        for files in [&[EP11, LOOSE][..], &[EP11, EP12, LOOSE][..]] {
            let (_dir, store) = store_with_source();
            let live = old_row(&store, INNER, Some(EP11), MATCHED);
            let beside = old_row(&store, "/lib/Show/Show.S01E12-GRP", None, MATCHED);
            waits(&store, &[beside]);
            reconcile_parent(&store, files);
            assert_eq!(paths_of(&store)[0], (live, "/lib/Show".to_string()));
            assert_eq!(paths_of(&store).len(), 2);
            store.close();
        }

        for status in [None, Some("watching")] {
            let (_dir, store) = store_with_source();
            let above = old_row(&store, "/lib/Show", None, "");
            let live = old_row(&store, INNER, Some(EP11), MATCHED);
            watched(&store, live);
            waits(&store, &[above]);
            store
                .tx(move |tx| {
                    tx.execute(
                        "INSERT INTO local_entries (series_id, status, updated_at) VALUES (?1, ?2, 1)",
                        params![above as i64, status],
                    )?;
                    Ok(())
                })
                .unwrap();
            reconcile_parent(&store, &[EP11, LOOSE]);
            let expected = if status.is_some() {
                vec![(above, "/lib/Show".to_string()), (live, INNER.to_string())]
            } else {
                vec![(live, "/lib/Show".to_string())]
            };
            assert_eq!(paths_of(&store), expected);
            store.close();
        }
    }

    const INNER12: &str = "/lib/Show/Show.S01E12-GRP";

    /// #2238: an export with a row for each episode folder of one show, all there. The one
    /// with a match takes the show, or the only one with anything set, and the rest are found
    /// with it. Two with a match each keep theirs.
    #[test]
    fn waiting_rows_of_one_show_do_not_hold_each_other_up() {
        for set in [MATCHED, "hidden = 1"] {
            let (_dir, store) = store_with_source();
            let first = old_row(&store, INNER, None, set);
            let second = old_row(&store, INNER12, None, "");
            waits(&store, &[first, second]);
            reconcile_parent(&store, &[EP11, EP12]);
            assert_eq!(paths_of(&store), vec![(first, "/lib/Show".to_string())]);
            assert!(!shows(&store)[0].3);
            store.close();
        }

        let (_dir, store) = store_with_source();
        let first = old_row(&store, INNER, None, MATCHED);
        let second = old_row(&store, INNER12, None, MATCHED);
        waits(&store, &[first, second]);
        for _ in 0..2 {
            reconcile_parent(&store, &[EP11, EP12]);
        }
        assert_eq!(
            paths_of(&store)[..2],
            [(first, INNER.to_string()), (second, INNER12.to_string())]
        );
        store.close();

        let (_dir, store) = store_with_source();
        let blank = [INNER, INNER12].map(|path| old_row(&store, path, None, ""));
        waits(&store, &blank);
        let r = reconcile_parent(&store, &[EP11, EP12]);
        assert_eq!(
            paths_of(&store),
            vec![(r.added[0], "/lib/Show".to_string())]
        );
        store.close();
    }

    /// #2238: rows on disk that cannot take the path, a Specials folder and one with nothing
    /// set, leave it to the show that waits, on the first scan.
    #[test]
    fn a_row_that_cannot_take_the_path_leaves_it_to_a_waiting_show() {
        for (path, file) in [("/lib/Show/Specials", SPECIAL), (INNER12, EP12)] {
            let (_dir, store) = store_with_source();
            old_row(&store, path, Some(file), "");
            let waiting = old_row(&store, INNER, None, MATCHED);
            waits(&store, &[waiting]);
            let files: &'static [&'static str] = if file == EP12 {
                &[EP11, EP12]
            } else {
                &[EP11, SPECIAL]
            };
            reconcile_parent(&store, files);
            assert_eq!(paths_of(&store), vec![(waiting, "/lib/Show".to_string())]);
            store.close();
        }
    }

    /// #2238: a scan of one show knows what the walk found outside its scope.
    #[test]
    fn a_film_out_of_scope_does_not_hold_a_waiting_show_up() {
        const FILM: &str = "/lib/Show/Show - Movie.mkv";
        let (_dir, store) = store_with_source();
        let film = old_row(&store, FILM, None, "kind = 'movie'");
        let waiting = old_row(&store, INNER, None, MATCHED);
        waits(&store, &[film, waiting]);
        store
            .tx(|tx| {
                let both = [
                    scanned(SeriesKind::Show, "/lib/Show", "Show", &[EP11]),
                    scanned(SeriesKind::Movie, FILM, "Show - Movie", &[FILM]),
                ];
                reconcile_source(tx, 1, &both, &[], Some(&[INNER.to_string()]), 20)
            })
            .unwrap();
        assert_eq!(
            paths_of(&store),
            vec![(film, FILM.to_string()), (waiting, "/lib/Show".to_string())]
        );
        store.close();
    }

    /// #2238: a show that waits with a match is found by files of its own, loose or in a plain
    /// first season, or by those of a release folder, and goes with them. Read from the folder
    /// of one that waits inside it, it has its files and waits on: they may turn out to be
    /// another's.
    #[test]
    fn a_matched_show_is_found_by_files_of_its_own() {
        const RELEASE: &str = "/lib/Show/[Group] Show (1080p)/Show - 01.mkv";
        const CASES: [(&[&str], bool); 4] = [
            (&[EP11], false),
            (&[LOOSE], true),
            (&[S1E1], true),
            (&[RELEASE], true),
        ];
        for (files, found) in CASES {
            let (_dir, store) = store_with_source();
            let outer = old_row(&store, "/lib/Show", None, MATCHED);
            let inner = old_row(&store, INNER, None, "");
            watched(&store, inner);
            waits(&store, &[outer, inner]);
            reconcile_parent(&store, files);
            assert!(!shows(&store)[0].3, "{files:?}");
            reconcile_empty(&store);
            let mut left = vec![(inner, INNER.to_string())];
            if !found {
                left.insert(0, (outer, "/lib/Show".to_string()));
            }
            assert_eq!(paths_of(&store), left, "{files:?}");
            store.close();
        }
    }

    const S1: &str = "/lib/Show/Season 1";
    const S1E1: &str = "/lib/Show/Season 1/Show S01E01.mkv";
    const S2: &str = "/lib/Show/Season 2";
    const S2E1: &str = "/lib/Show/Season 2/Show S02E01.mkv";

    /// #2238: a show read from its first season alone goes back down to that folder when the
    /// second arrives, also when the scan is only of the second. A later season never takes it.
    #[test]
    fn a_show_that_splits_into_seasons_keeps_its_row_on_the_first() {
        for scope in [None, Some(S2)] {
            let (_dir, store) = store_with_source();
            let show = old_row(&store, "/lib/Show", Some(S1E1), MATCHED);
            store
                .tx(move |tx| {
                    let seasons = [
                        scanned(SeriesKind::Show, S1, "Show Season 1", &[S1E1]),
                        scanned(SeriesKind::Show, S2, "Show Season 2", &[S2E1]),
                    ];
                    let scope = scope.map(|path| [path.to_string()]);
                    reconcile_source(tx, 1, &seasons, &[], scope.as_ref().map(|s| &s[..]), 20)
                })
                .unwrap();
            let rows = shows(&store);
            assert_eq!(rows.len(), 2);
            assert_eq!(
                rows[0],
                (show, S1.to_string(), Some("anilist".to_string()), false)
            );
            assert_eq!((rows[1].1.as_str(), &rows[1].2), (S2, &None));
            store.close();
        }

        let (_dir, store) = store_with_source();
        old_row(&store, "/lib/Show", Some(S2E1), MATCHED);
        store
            .tx(|tx| {
                let seasons = [
                    scanned(SeriesKind::Show, S1, "Show Season 1", &[S1E1]),
                    scanned(SeriesKind::Show, S2, "Show Season 2", &[S2E1]),
                ];
                reconcile_source(tx, 1, &seasons, &[], None, 20)
            })
            .unwrap();
        assert!(shows(&store).iter().all(|r| r.2.is_none()));
        store.close();
    }

    /// The walk of two shows below `/lib/Show`, by name and file.
    fn reconcile_two(store: &Store, shows: [(&'static str, &'static str); 2]) -> Reconciled {
        store
            .tx(move |tx| {
                let both = shows.map(|(name, file)| {
                    let folder = Path::new(file).parent().unwrap().to_str().unwrap();
                    scanned(SeriesKind::Show, folder, name, &[file])
                });
                reconcile_source(tx, 1, &both, &[], None, 20)
            })
            .unwrap()
    }

    /// #2238: a row with files outside a folder never goes down to it, though the files that
    /// are left are all there: what moved to another folder was the show's as well.
    #[test]
    fn a_show_whose_files_were_in_more_than_one_folder_goes_down_to_none() {
        const SECOND: &str = "/lib/Show/Show 2/Show 2 - 01.mkv";
        let (_dir, store) = store_with_source();
        let show = old_row(&store, "/lib/Show", Some(LOOSE), MATCHED);
        watched(&store, show);
        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO files (series_id, path, size, mtime, kind, label, episode_key, sidecars, seen_at) VALUES (?1, ?2, 1, 1, 'episode', 'Episode 1', '1', '[]', 10)",
                    params![show as i64, SECOND],
                )?;
                Ok(())
            })
            .unwrap();
        reconcile_two(&store, [("Show", S1E1), ("Show 2", SECOND)]);
        let rows = shows(&store);
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[0].0, rows[0].1.as_str()), (show, "/lib/Show"));
        assert!(rows[0].3);
        assert!(rows[1..].iter().all(|r| r.2.is_none()));
        store.close();
    }

    /// #2238: a match found by the name of the folder above does not follow a show that goes by
    /// a name of its own. One made by hand does, and so does the history.
    #[test]
    fn an_automatic_match_stays_only_with_a_show_of_the_same_name() {
        const WING: &str = "/lib/Show/Wing/Wing - 01.mkv";
        const SEED: &str = "/lib/Show/Seed/Seed - 01.mkv";
        for (name, set, kept) in [
            ("Wing", "provider = 'anilist', attempted_at = 5", false),
            ("Show", "provider = 'anilist', attempted_at = 5", true),
            ("Wing", MATCHED, true),
        ] {
            let (_dir, store) = store_with_source();
            let show = old_row(&store, "/lib/Show", Some(WING), set);
            watched(&store, show);
            reconcile_two(&store, [(name, WING), ("Seed", SEED)]);
            let provider = kept.then(|| "anilist".to_string());
            assert_eq!(
                shows(&store)[0],
                (show, "/lib/Show/Wing".to_string(), provider, false)
            );
            let again = store.read(move |c| never_attempted(c, &[show])).unwrap();
            assert_eq!(again.is_empty(), kept);
            store.close();
        }
    }

    /// #2238: an imported show whose only folder on disk has another name than in the export
    /// attaches, also after a scan has listed that folder. A folder for another season or
    /// with a title of its own is no other name for it.
    #[test]
    fn a_waiting_show_under_another_folder_name_moves_up() {
        const RENAMED: &str = "/lib/Show/Show S01 1080p/Show S01E01.mkv";
        const SEED: &str = "/lib/Show/Seed/Seed - 01.mkv";
        const SEED_S1: &str = "/lib/Show/Seed Season 1/Seed S01E01.mkv";
        for listed in [false, true] {
            for (file, moves) in [
                (RENAMED, true),
                (S2E1, false),
                (SEED, false),
                (SEED_S1, false),
            ] {
                let (_dir, store) = store_with_source();
                let first = old_row(&store, S1, None, MATCHED);
                let second = old_row(&store, S2, None, MATCHED);
                watched(&store, first);
                if listed {
                    old_row(&store, "/lib/Show", Some(file), "");
                }
                // The later season is there itself, unless it is another folder that is.
                let waiting = [first, second];
                waits(&store, &waiting[..if file == S2E1 { 1 } else { 2 }]);
                store
                    .tx(move |tx| {
                        let show = scanned(SeriesKind::Show, "/lib/Show", "Show", &[file]);
                        reconcile_source(tx, 1, &[show], &[], None, 20)
                    })
                    .unwrap();
                let expected = if moves { "/lib/Show" } else { S1 };
                assert_eq!(
                    paths_of(&store)[0],
                    (first, expected.to_string()),
                    "{file}, listed: {listed}"
                );
                assert_eq!(shows(&store)[0].3, !moves);
                store.close();
            }
        }
    }

    /// #2238: an unrelated folder scanned first takes nothing from a season that waits, which
    /// attaches with its match when it arrives.
    #[test]
    fn a_waiting_season_attaches_after_another_shows_folder() {
        const SEED: &str = "/lib/Show/Seed/Seed - 01.mkv";
        let (_dir, store) = store_with_source();
        let first = old_row(&store, S1, None, MATCHED);
        watched(&store, first);
        waits(&store, &[first]);
        reconcile_parent(&store, &[SEED]);
        reconcile_two(&store, [("Show Season 1", S1E1), ("Seed", SEED)]);
        assert_eq!(
            shows(&store)[0],
            (first, S1.to_string(), Some("anilist".to_string()), false)
        );
        store.close();
    }

    /// #2238: a scan of one folder does not take the files of a waiting show outside it for
    /// those of the one that waits inside it.
    #[test]
    fn a_scan_of_one_waiting_folder_sees_the_one_beside_it() {
        const RENAMED: &str = "/lib/Show/Show S01 1080p/Show S01E01.mkv";
        let (_dir, store) = store_with_source();
        let first = old_row(&store, S1, None, MATCHED);
        let beside = old_row(&store, "/lib/Show/Show S01 1080p", None, MATCHED);
        waits(&store, &[first, beside]);
        store
            .tx(move |tx| {
                let show = scanned(SeriesKind::Show, "/lib/Show", "Show", &[RENAMED]);
                reconcile_source(tx, 1, &[show], &[], Some(&[S1.to_string()]), 20)
            })
            .unwrap();
        assert_eq!(paths_of(&store)[0], (first, S1.to_string()));
        assert!(shows(&store)[0].3);
        store.close();
    }

    /// #2238: the watcher scans only the folder that came. The show that waits for it under
    /// another folder's name is found by that scan, before the files are a show of their own.
    #[test]
    fn a_scan_of_the_folder_that_came_finds_the_show_that_waits() {
        const TAGGED: &str = "/lib/Show/Show S01 1080p";
        const TAGGED1: &str = "/lib/Show/Show S01 1080p/Show S01E01.mkv";
        let (_dir, store) = store_with_source();
        let first = old_row(&store, S1, None, MATCHED);
        waits(&store, &[first]);
        store
            .tx(move |tx| {
                let show = scanned(SeriesKind::Show, "/lib/Show", "Show", &[TAGGED1]);
                reconcile_source(tx, 1, &[show], &[], Some(&[TAGGED.to_string()]), 20)
            })
            .unwrap();
        assert_eq!(
            shows(&store),
            vec![(
                first,
                "/lib/Show".to_string(),
                Some("anilist".to_string()),
                false
            )]
        );
        store.close();
    }

    /// #2238: an automatic match for the show stays when its files turn out to be in a folder
    /// named for a part of it.
    #[test]
    fn an_automatic_match_stays_with_the_first_season_of_the_show() {
        let (_dir, store) = store_with_source();
        let show = old_row(&store, "/lib/Show", Some(S1E1), "provider = 'anilist'");
        reconcile_two(&store, [("Show Season 1", S1E1), ("Show Season 2", S2E1)]);
        assert_eq!(
            shows(&store)[0],
            (show, S1.to_string(), Some("anilist".to_string()), false)
        );
        store.close();
    }

    /// #2238: a film copied before the show beside it reads as an episode until that one is
    /// there. Its row waits, and is found with its match when the walk reads the film.
    #[test]
    fn an_imported_film_waits_for_the_show_beside_it() {
        const FILM: &str = "/lib/Franchise/Film.mkv";
        const SHOW: &str = "/lib/Franchise/Show A";
        const EPISODE: &str = "/lib/Franchise/Show A/Show A - 01.mkv";
        let (_dir, store) = store_with_source();
        let film = old_row(
            &store,
            FILM,
            None,
            "kind = 'movie', provider = 'anilist', confirmed = 1",
        );
        let show = old_row(&store, SHOW, None, MATCHED);
        waits(&store, &[film, show]);
        for both in [false, true] {
            let r = store
                .tx(move |tx| {
                    let read = if both {
                        vec![
                            scanned(SeriesKind::Movie, FILM, "Film", &[FILM]),
                            scanned(SeriesKind::Show, SHOW, "Show A", &[EPISODE]),
                        ]
                    } else {
                        vec![scanned(
                            SeriesKind::Show,
                            "/lib/Franchise",
                            "Franchise",
                            &[FILM],
                        )]
                    };
                    reconcile_source(tx, 1, &read, &[], None, 20)
                })
                .unwrap();
            assert!(!r.forgotten.contains(&film));
            let matched = Some("anilist".to_string());
            assert_eq!(
                shows(&store)[..2],
                [
                    (film, FILM.to_string(), matched.clone(), !both),
                    (show, SHOW.to_string(), matched, !both),
                ]
            );
        }
        store.close();
    }

    /// #2238: an imported row beside the one that takes the show keeps what the user set.
    #[test]
    fn a_waiting_row_with_a_flag_is_kept_beside_the_one_that_moves() {
        const OVA: &str = "/lib/Show/Show OVA";
        const OVA1: &str = "/lib/Show/Show OVA/Show OVA - 01.mkv";
        let (_dir, store) = store_with_source();
        let first = old_row(&store, INNER, None, MATCHED);
        let ova = old_row(&store, OVA, None, "hidden = 1");
        waits(&store, &[first, ova]);
        for _ in 0..2 {
            reconcile_parent(&store, &[EP11, OVA1]);
            assert_eq!(
                paths_of(&store),
                vec![(first, "/lib/Show".to_string()), (ova, OVA.to_string())]
            );
        }
        store.close();
    }

    /// #2238: a show that waits takes no other show's folder, and a missing one none that a row
    /// beside it waits for.
    #[test]
    fn a_missing_show_does_not_take_the_folder_of_another() {
        const WING: &str = "/lib/Show/Wing/Wing - 01.mkv";
        const SEED: &str = "/lib/Show/Seed/Seed - 01.mkv";
        const ZETA: &str = "/lib/Show/Zeta/Zeta - 01.mkv";
        for beside in [false, true] {
            let (_dir, store) = store_with_source();
            let wing = old_row(&store, "/lib/Show/Wing", None, MATCHED);
            watched(&store, wing);
            if beside {
                let seed = old_row(&store, "/lib/Show/Seed", None, MATCHED);
                waits(&store, &[seed]);
                reconcile_parent(&store, &[SEED]);
                assert_eq!(paths_of(&store)[1], (seed, "/lib/Show".to_string()));
            } else {
                waits(&store, &[wing]);
                reconcile_parent(&store, &[SEED]);
            }
            assert_eq!(paths_of(&store)[0], (wing, "/lib/Show/Wing".to_string()));
            reconcile_two(&store, [("Seed", SEED), ("Zeta", ZETA)]);
            reconcile_two(&store, [("Seed", SEED), ("Wing", WING)]);
            assert_eq!(
                shows(&store)[0],
                (
                    wing,
                    "/lib/Show/Wing".to_string(),
                    Some("anilist".to_string()),
                    false
                )
            );
            store.close();
        }
    }

    /// #2238: a gone season does not hold up the show beside it that was on disk until now.
    #[test]
    fn a_missing_show_gives_way_to_one_whose_files_are_known() {
        const NEW: &str = "/lib/Show/[New] Show (1080p)";
        const NEW1: &str = "/lib/Show/[New] Show (1080p)/Show - 01.mkv";
        let (_dir, store) = store_with_source();
        let gone = old_row(&store, S1, None, MATCHED);
        let live = old_row(&store, NEW, Some(NEW1), MATCHED);
        watched(&store, gone);
        watched(&store, live);
        reconcile_parent(&store, &[NEW1]);
        assert_eq!(
            paths_of(&store),
            vec![(gone, S1.to_string()), (live, "/lib/Show".to_string())]
        );
        assert!(!shows(&store)[1].3);
        store.close();
    }

    /// #2238: a first season that is gone, imported or not, is found whichever way its episodes
    /// come: loose, in a folder with the show's title alone, beside its OVA or one by one, with
    /// or without another part of the show there. A later season's episode is not it. A film
    /// there or a folder with a title of its own is not known to be it, which is enough for a
    /// season that was here and not for one an import brought.
    #[test]
    fn a_first_season_is_found_in_another_layout() {
        const LOOSE: &str = "/lib/Show/Show - 01.mkv";
        let cases: [(&'static [&'static str], [bool; 2]); 10] = [
            (&[LOOSE], [true, true]),
            (&[LOOSE, "/lib/Show/Specials/Show - SP1.mkv"], [true, true]),
            (&[LOOSE, S2E1], [true, true]),
            (
                &["/lib/Show/[Group] Show (1080p)/Show - 01.mkv"],
                [true, true],
            ),
            (&["/lib/Show/Show S01+OVA/Show - 01.mkv"], [true, true]),
            (
                &["/lib/Show/Show.S01E11-GRP/Show.S01E11-GRP.mkv"],
                [true, true],
            ),
            (&["/lib/Show/Show S02E01.mkv"], [false, false]),
            (&["/lib/Show/Show - Movie.mkv"], [true, false]),
            (&["/lib/Show/Show Movie 1.mkv"], [true, false]),
            (&["/lib/Show/Seed (1080p)/Seed - 01.mkv"], [true, false]),
        ];
        for (files, found) in cases {
            for (imported, found) in [false, true].into_iter().zip(found) {
                let (_dir, store) = store_with_source();
                let first = old_row(&store, S1, None, MATCHED);
                let second = old_row(&store, S2, None, MATCHED);
                let specials = old_row(&store, "/lib/Show/Specials", None, MATCHED);
                let all = [first, second, specials];
                for id in all {
                    watched(&store, id);
                }
                if imported {
                    waits(&store, &all);
                }
                store
                    .tx(move |tx| {
                        let mut show = scanned(SeriesKind::Show, "/lib/Show", "Show", files);
                        for f in &mut show.files {
                            let name = f.path.rsplit('/').next().unwrap();
                            f.classified = crate::classifier::classify(name);
                        }
                        reconcile_source(tx, 1, &[show], &[], None, 20)
                    })
                    .unwrap();
                let expected = if found { "/lib/Show" } else { S1 };
                assert_eq!(
                    paths_of(&store)[..3],
                    [
                        (first, expected.to_string()),
                        (second, S2.to_string()),
                        (specials, "/lib/Show/Specials".to_string())
                    ],
                    "{files:?}, imported: {imported}"
                );
                store.close();
            }
        }
    }

    /// #2238: a show's row that another show's files came to stays behind at the split, with the
    /// match and the history of the first. So does an imported row for the folder above.
    #[test]
    fn a_row_does_not_go_down_with_the_files_of_another_show() {
        const WING: &str = "/lib/Show/Wing/Wing - 01.mkv";
        const SEED: &str = "/lib/Show/Seed/Seed - 01.mkv";
        const ZETA: &str = "/lib/Show/Zeta/Zeta - 01.mkv";
        for imported in [false, true] {
            let (_dir, store) = store_with_source();
            let show = if imported {
                let show = old_row(&store, "/lib/Show", None, MATCHED);
                waits(&store, &[show]);
                show
            } else {
                reconcile_parent(&store, &[WING]);
                let show = shows(&store)[0].0;
                store
                    .tx(move |tx| {
                        tx.execute(
                            "UPDATE series SET provider = 'anilist', confirmed = 1 WHERE id = ?1",
                            params![show as i64],
                        )?;
                        Ok(())
                    })
                    .unwrap();
                show
            };
            watched(&store, show);
            if !imported {
                reconcile_empty(&store);
            }
            reconcile_parent(&store, &[SEED]);
            reconcile_parent(&store, &[SEED]);
            reconcile_two(&store, [("Seed", SEED), ("Zeta", ZETA)]);
            let rows = shows(&store);
            let matched = Some("anilist".to_string());
            assert_eq!(rows[0], (show, "/lib/Show".to_string(), matched, true));
            assert!(rows[1..].iter().all(|r| r.2.is_none()), "{rows:?}");
            store.close();
        }
    }

    /// #2238: the same moves as the folder walk really reads them. A matched and watched show
    /// starts missing at the first path, the folders come and go, and it ends at the last.
    #[test]
    fn a_show_follows_its_files_through_the_real_walk() {
        const WING: &str = "Gundam/Wing/Wing - 01.mkv";
        const SEED: &str = "Gundam/Seed/Seed - 01.mkv";
        const ZETA: &str = "Gundam/Zeta/Zeta - 01.mkv";
        const S2: &str = "Show/Season 2/Show S02E01.mkv";
        const LOOSE: [&str; 2] = ["Show/Show - 01.mkv", "Show/Show - 02.mkv"];
        const TITLE: &str = "Show/[Group] Show (1080p)/Show - 01.mkv";
        const WITH_OVA: &str = "Show/Show S01+OVA/Show - 01.mkv";
        const TAGGED: &str = "Show/Show S01 1080p/Show S01E01.mkv";
        const SPECIAL: &str = "Show/Specials/Show - SP1.mkv";
        const BATCH: &str = "Show/[Group] Show - 01-12 [1080p]/Show - 01.mkv";
        const ONE_BY_ONE: [&str; 2] = [
            "Show/[Group] Show - 01 [1080p]/Show - 01.mkv",
            "Show/[Group] Show - 02 [1080p]/Show - 02.mkv",
        ];
        const NUMBERS: [&str; 2] = ["Show/S01E01/Show S01E01.mkv", "Show/S01E02/Show S01E02.mkv"];
        const DATED: &str = "Show/Show.2019.S01.1080p.BluRay-GRP/Show.S01E01.mkv";
        const SPECIAL_A: &str = "Special A/[Group] Special A (1080p)/Special A - 01.mkv";
        const SPECIAL_A2: &str = "Special A/Season 2/Special A S02E01.mkv";
        const WING_BD: &str = "Gundam/[B] Gundam Wing (BD 1080p)/Gundam Wing - 01.mkv";
        const Y1999: &str = "Hunter/Hunter (1999)/Hunter - 01.mkv";
        const Y2011: &str = "Hunter/Hunter (2011)/Hunter - 01.mkv";
        const ROUND1: &str = "Show/Show (Season 1)/Show - 01.mkv";
        const ROUND2: &str = "Show/Show (Season 2)/Show - 01.mkv";
        const S1: &str = "Show/Season 1/Show S01E01.mkv";
        const S1_OVA: &str = "Show/Season 1 OVA/Show OVA - 01.mkv";
        const FILM: &str = "Show/Show Movie 1.mkv";
        const WING_S1: &str = "Gundam/Gundam Wing S01 1080p/Gundam Wing S01E01.mkv";
        const WING_ONE_BY_ONE: [&str; 2] = [
            "Gundam/[Group] Gundam Wing - 01 [1080p]/Gundam Wing - 01.mkv",
            "Gundam/[Group] Gundam Wing - 02 [1080p]/Gundam Wing - 02.mkv",
        ];
        const BD: &str = "Show/[Group] Show BD [1080p]/Show - 01.mkv";
        const DUAL: &str = "Show/Show Dual Audio 1080p/Show - 01.mkv";
        const SEQUEL: &str = "Show/[Group] Show 2 - 05 [1080p]/Show 2 - 05.mkv";
        const NCOP: &str = "Show/Show S01 NCOP/Show - 01.mkv";
        const NEW_WORLD: &str = "Dr. Stone/Dr. Stone New World/Dr. Stone - 01.mkv";
        const RYUSUI: &str = "Dr. Stone/Dr. Stone Ryusui/Dr. Stone - 01.mkv";
        const ROUND_BATCH: &str = "Show/[Group] Show (01-12) (1080p) [Batch]/Show - 01.mkv";
        const FRUITS_2001: &str = "Fruits/Fruits (2001) S01/Fruits - 01.mkv";
        const FRUITS_2019: &str = "Fruits/Fruits (2019) S01/Fruits - 01.mkv";
        type Steps = &'static [&'static [&'static str]];
        // Where it starts, the folders at each step, and where it ends
        let cases: [(&str, Steps, &str); 48] = [
            // A name that says more than the season is still the season's
            (
                "Show/Season 1",
                &[&["Show/Show S01 Special Edition 1080p/Show - 01.mkv"]],
                "Show",
            ),
            (
                "Show/Season 1",
                &[&["Show/Show S01 (OVA included)/Show - 01.mkv"]],
                "Show",
            ),
            (
                "Show/Season 1",
                &[&["Show/Show S01, OVA/Show - 01.mkv"]],
                "Show",
            ),
            (
                "Show/Season 1",
                &[&["Show/Show S01 (ONA) [1080p]/Show - 01.mkv"]],
                "Show",
            ),
            (
                "Show/Show (Season 1)",
                &[&["Show/Show (S01) [BD]/Show - 01.mkv"]],
                "Show",
            ),
            (
                "Show/Show (Season 1)",
                &[&["Show/Show (Season 1 + OVA)/Show - 01.mkv"]],
                "Show",
            ),
            (
                "Show/Season 1",
                &[&["Show/[Group] Show (01-12+SP) [BD 1080p]/Show - 01.mkv"]],
                "Show",
            ),
            (
                "Show/Season 1",
                &[&["Show/Show The Complete Series 1080p/Show - 01.mkv"]],
                "Show",
            ),
            (
                "Show/Season 1",
                &[&["Show/[Group]_Show_-_01_[1080p]/Show - 01.mkv"]],
                "Show",
            ),
            (
                "Gundam/Gundam Wing",
                &[&["Gundam/Gundam Wing (Netflix)/Gundam Wing - 01.mkv"]],
                "Gundam",
            ),
            ("Show/Season 1", &[&LOOSE], "Show"),
            ("Show/Season 1", &[&[LOOSE[0], LOOSE[1], SPECIAL]], "Show"),
            ("Show/Season 1", &[&[TITLE]], "Show"),
            ("Show/Season 1", &[&[TITLE], &[TITLE, S2]], "Show"),
            ("Show/Season 1", &[&[WITH_OVA]], "Show"),
            ("Show/Season 1", &[&[WITH_OVA], &[WITH_OVA, S2]], "Show"),
            (
                "Show/Season 1",
                &[&[WITH_OVA], &[WITH_OVA, S2], &[WITH_OVA]],
                "Show",
            ),
            ("Show/Season 1", &[&[TAGGED], &[TAGGED, S2]], "Show"),
            // The export was made with the show read from its own folder
            ("Show", &[&[TAGGED], &[TAGGED, S2]], "Show"),
            ("Show", &[&[TAGGED], &[TAGGED, S2], &[TAGGED]], "Show"),
            // The same season of another show with the same title
            (
                "Fruits/Fruits (2001) S01",
                &[&[FRUITS_2019]],
                "Fruits/Fruits (2001) S01",
            ),
            (
                "Fruits/Fruits (2001) S01",
                &[&[FRUITS_2019], &[FRUITS_2019, FRUITS_2001]],
                "Fruits/Fruits (2001) S01",
            ),
            ("Show/Season 1", &[&[BATCH]], "Show"),
            ("Show/Season 1", &[&ONE_BY_ONE], "Show"),
            ("Show/Season 1", &[&NUMBERS], "Show"),
            ("Show/Season 1", &[&[DATED]], "Show"),
            (
                "Special A/Season 1",
                &[&[SPECIAL_A], &[SPECIAL_A, SPECIAL_A2], &[SPECIAL_A]],
                "Special A",
            ),
            (
                "Gundam/[A] Gundam Wing [720p]",
                &[&[WING_BD], &[WING_BD, ZETA]],
                "Gundam",
            ),
            // The same folder as before is its own again at a split, whatever it is called
            (
                "Show/Show S01+OVA",
                &[&[WITH_OVA], &[WITH_OVA, S2]],
                "Show/Show S01+OVA",
            ),
            (
                "Show/Show S01+OVA",
                &[&[WITH_OVA], &[WITH_OVA, S2], &[WITH_OVA]],
                "Show",
            ),
            // And one that only looks like it is not
            (
                "Show/Season 1",
                &[&[SEQUEL], &[SEQUEL, TAGGED]],
                "Show|Show/Season 1",
            ),
            (
                "Show/Season 1",
                &[&[NCOP], &[NCOP, TAGGED]],
                "Show|Show/Season 1",
            ),
            (
                "Dr. Stone/Dr. Stone Stone Wars",
                &[&[NEW_WORLD], &[NEW_WORLD, RYUSUI]],
                "Dr. Stone|Dr. Stone/Dr. Stone Stone Wars",
            ),
            ("Show/Season 1", &[&[ROUND_BATCH]], "Show"),
            // Another title, season, OVA or film copied first: once its own folder is there,
            // the show is in it
            (
                "Hunter/Hunter (1999)",
                &[&[Y2011], &[Y2011, Y1999]],
                "Hunter/Hunter (1999)",
            ),
            (
                "Show/Show (Season 1)",
                &[&[ROUND2], &[ROUND2, ROUND1]],
                "Show/Show (Season 1)",
            ),
            (
                "Show/Season 1",
                &[&[S1_OVA], &[S1_OVA, S1]],
                "Show/Season 1",
            ),
            ("Show/Season 1", &[&[FILM], &[FILM, S1]], "Show/Season 1"),
            ("Gundam/Wing", &[&[SEED], &[SEED, WING]], "Gundam/Wing"),
            ("Gundam/Wing", &[&[SEED], &[], &[SEED, WING]], "Gundam/Wing"),
            ("Gundam/Gundam Wing", &[&[WING_S1]], "Gundam"),
            ("Gundam/Gundam Wing", &[&WING_ONE_BY_ONE], "Gundam"),
            ("Show/Season 1", &[&[BD]], "Show"),
            ("Show/Season 1", &[&[DUAL]], "Show"),
            ("Gundam/[A] Gundam Wing [720p]", &[&[WING_BD]], "Gundam"),
            // An imported row never takes another show's folder. One that was here does, as
            // it may be the same show, and stays there when that one goes its own way.
            (
                "Gundam/Wing",
                &[&[SEED], &[SEED, ZETA]],
                "Gundam|Gundam/Wing",
            ),
            (
                "Gundam/Wing",
                &[&[WING], &[], &[SEED], &[SEED, ZETA]],
                "Gundam",
            ),
            ("Gundam/Wing", &[&[WING], &[WING, ZETA]], "Gundam/Wing"),
        ];
        for (start, steps, end) in cases {
            let (gone, imported) = end.split_once('|').unwrap_or((end, end));
            let own = |files: &&[&str]| files.iter().any(|f| f.starts_with(&format!("{start}/")));
            // Found in its own folder, a show nobody watched goes with its files
            let stays = !steps.iter().any(own);
            for (imported, is_watched, end) in [
                (false, true, gone),
                (true, true, imported),
                (true, false, imported),
            ] {
                if !is_watched && !stays {
                    continue;
                }
                let (dir, store) = store_with_source();
                let at = |rel: &str| {
                    let path = normalise(dir.path().join("lib").to_str().unwrap());
                    format!("{path}/{rel}")
                };
                let path = at(start);
                store
                    .tx(move |tx| {
                        tx.execute(
                            "INSERT INTO series (id, source_id, kind, path, folder_name, added_at, missing_since,
                                                 provider, confirmed, awaits_files)
                             VALUES (50, 1, 'show', ?1, 'Name', 10, 15, 'anilist', 1, ?2)",
                            params![path, imported],
                        )?;
                        Ok(())
                    })
                    .unwrap();
                if is_watched {
                    watched(&store, 50);
                }
                for files in steps {
                    let _ = std::fs::remove_dir_all(at(""));
                    std::fs::create_dir_all(at("")).unwrap();
                    for file in *files {
                        let file = std::path::PathBuf::from(at(file));
                        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                        std::fs::write(file, b"x").unwrap();
                    }
                    let read = walk::scan_source(Path::new(at("").trim_end_matches('/'))).unwrap();
                    store
                        .tx(move |tx| reconcile_source(tx, 1, &read, &[], None, 20))
                        .unwrap();
                }
                let rows = shows(&store);
                let row = rows.iter().find(|r| r.0 == 50);
                let row = row.unwrap_or_else(|| panic!("{steps:?}, watched: {is_watched}: gone"));
                assert_eq!(
                    (&row.1, row.2.as_deref()),
                    (&at(end), Some("anilist")),
                    "{steps:?}, imported: {imported}: {rows:?}"
                );
                store.close();
            }
        }
    }

    /// #2238: an imported row for the show's own folder goes to the first season when both are
    /// there, though the first was copied before the second.
    #[test]
    fn an_imported_show_goes_down_to_its_first_season() {
        let (_dir, store) = store_with_source();
        let show = old_row(&store, "/lib/Show", None, MATCHED);
        waits(&store, &[show]);
        reconcile_parent(&store, &[S1E1]);
        reconcile_two(&store, [("Show Season 1", S1E1), ("Show Season 2", S2E1)]);
        assert_eq!(
            shows(&store)[0],
            (show, S1.to_string(), Some("anilist".to_string()), false)
        );
        store.close();
    }

    /// #2238: an imported show that was found by a release's folder and then split from it gives
    /// its place up to the row of that folder, when the user matched that one and the other
    /// season goes again. With nothing left on disk it goes as well.
    #[test]
    fn an_imported_show_split_from_its_files_gives_way_to_them() {
        const TAGGED: &str = "/lib/Show/Show S01 1080p/Show S01E01.mkv";
        for is_matched in [true, false] {
            let (_dir, store) = store_with_source();
            let show = old_row(&store, "/lib/Show", None, MATCHED);
            waits(&store, &[show]);
            reconcile_parent(&store, &[TAGGED]);
            reconcile_two(&store, [("Show S01", TAGGED), ("Show Season 2", S2E1)]);
            let rows = shows(&store);
            assert_eq!((rows[0].0, rows[0].3), (show, true));
            let live = rows.iter().find(|r| r.1.ends_with("1080p")).unwrap().0;
            if !is_matched {
                reconcile_empty(&store);
                reconcile_empty(&store);
                assert_eq!(paths_of(&store), vec![]);
                store.close();
                continue;
            }
            store
                .tx(move |tx| {
                    tx.execute(
                        "UPDATE series SET provider = 'tvmaze', confirmed = 1 WHERE id = ?1",
                        params![live as i64],
                    )?;
                    Ok(())
                })
                .unwrap();
            reconcile_parent(&store, &[TAGGED]);
            assert_eq!(
                shows(&store),
                vec![(
                    live,
                    "/lib/Show".to_string(),
                    Some("tvmaze".to_string()),
                    false
                )]
            );
            store.close();
        }
    }

    /// #2238: a blank imported film whose file reads as an episode here has been found, so it
    /// goes like any other row without a file.
    #[test]
    fn an_imported_film_read_as_an_episode_waits_no_more() {
        let (_dir, store) = store_with_source();
        let film = old_row(&store, LOOSE, None, "kind = 'movie'");
        waits(&store, &[film]);
        let r = reconcile_parent(&store, &[LOOSE]);
        assert_eq!(r.forgotten, vec![film]);
        store.close();
    }

    #[test]
    fn an_old_missing_row_nothing_tracks_goes_on_the_next_scan() {
        let (_dir, store) = store_with_source();
        let stale = old_row(&store, "/lib/A", None, "provider = 'anilist'");
        let kept = old_row(&store, "/lib/B", None, "");
        watched(&store, kept);
        let r = reconcile_empty(&store);
        assert!(r.removed.is_empty());
        assert_eq!(r.forgotten, vec![stale]);
        assert_eq!(paths_of(&store), vec![(kept, "/lib/B".to_string())]);
        store.close();
    }

    /// A scan of one folder in a show answers for the whole show.
    #[test]
    fn a_scoped_scan_moves_the_row_of_a_folder_beside_it() {
        let (_dir, store, id) = store_with_matched_inner_show();
        let r = store
            .tx(|tx| {
                reconcile_source(
                    tx,
                    1,
                    &[scanned(
                        SeriesKind::Show,
                        "/lib/Show",
                        "Show",
                        &[EP11, EP12],
                    )],
                    &[],
                    Some(&["/lib/Show/Show.S01E12-GRP".to_string()]),
                    20,
                )
            })
            .unwrap();
        assert!(r.added.is_empty());
        assert_eq!(r.changed, vec![id]);
        assert_eq!(paths_of(&store), vec![(id, "/lib/Show".to_string())]);
        store.close();
    }

    #[test]
    fn a_scoped_scan_leaves_another_show_where_it_is() {
        let (_dir, store, id) = store_with_matched_inner_show();
        let r = store
            .tx(|tx| {
                reconcile_source(
                    tx,
                    1,
                    &[
                        scanned(SeriesKind::Show, "/lib/Show", "Show", &[EP11, EP12]),
                        scanned(
                            SeriesKind::Show,
                            "/lib/Shown",
                            "Shown",
                            &["/lib/Shown/1.mkv"],
                        ),
                    ],
                    &[],
                    Some(&["/lib/Shown".to_string()]),
                    20,
                )
            })
            .unwrap();
        assert_eq!(r.added.len(), 1);
        assert!(r.changed.is_empty());
        assert_eq!(
            shows(&store)[0],
            (id, INNER.to_string(), Some("anilist".to_string()), false)
        );
        store.close();
    }

    /// #2238: the scan of a folder that was deleted knows the show beside it is on disk, so a
    /// gone one takes nothing of it.
    #[test]
    fn a_scan_of_a_deleted_folder_leaves_the_show_beside_it_its_files() {
        const SEED: &str = "/lib/Show/Seed";
        const SEED1: &str = "/lib/Show/Seed/Seed - 01.mkv";
        let (_dir, store) = store_with_source();
        let wing = old_row(&store, "/lib/Show/Wing", None, MATCHED);
        let seed = old_row(&store, SEED, Some(SEED1), MATCHED);
        watched(&store, wing);
        store
            .tx(move |tx| {
                let show = scanned(SeriesKind::Show, "/lib/Show", "Show", &[SEED1]);
                reconcile_source(
                    tx,
                    1,
                    &[show],
                    &[],
                    Some(&["/lib/Show/Zeta".to_string()]),
                    20,
                )
            })
            .unwrap();
        assert_eq!(
            paths_of(&store),
            vec![
                (wing, "/lib/Show/Wing".to_string()),
                (seed, "/lib/Show".to_string())
            ]
        );
        store.close();
    }

    /// The Girls und Panzer OVA folder as the walk reads it: `OVA n` names,
    /// numbered specials by name (#167).
    fn ova_folder() -> ScannedSeries {
        let files = (1..=2)
            .map(|n| {
                let name = format!("Girls und Panzer - OVA {n} [BD 1080p].mkv");
                let classified = crate::classifier::classify(&name);
                walk::ScannedFile {
                    path: format!("/lib/GuP/{name}"),
                    size: 1,
                    mtime: 1,
                    episode_key: crate::classifier::episode_key(&classified, &name),
                    label: "Special".to_string(),
                    classified,
                    sidecars: Vec::new(),
                }
            })
            .collect();
        ScannedSeries {
            kind: SeriesKind::Show,
            path: "/lib/GuP".into(),
            name: "GuP".into(),
            season_hint: None,
            files,
        }
    }

    /// SP01 beside SP01v2, as the walk reads them; `old` keys each by its whole
    /// file name, as the scan did before #468.
    fn special_releases(old: bool) -> ScannedSeries {
        let files = ["Show - SP01.mkv", "Show - SP01v2.mkv"]
            .iter()
            .map(|name| {
                let classified = crate::classifier::classify(name);
                walk::ScannedFile {
                    path: format!("/lib/Show/{name}"),
                    size: 1,
                    mtime: 1,
                    episode_key: if old {
                        name.to_string()
                    } else {
                        crate::classifier::episode_key(&classified, name)
                    },
                    label: "Special 1".to_string(),
                    classified,
                    sidecars: Vec::new(),
                }
            })
            .collect();
        ScannedSeries {
            kind: SeriesKind::Show,
            path: "/lib/Show".into(),
            name: "Show".into(),
            season_hint: None,
            files,
        }
    }

    /// Two revisions of one extra, each with its own history from before they
    /// shared a key: the rescan merges the two into the one key, once (#468).
    #[test]
    fn a_rescan_merges_the_history_of_two_revisions_of_an_extra() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let series = store
            .tx(|tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                let r = reconcile_source(tx, 1, &[special_releases(true)], &[], None, 10)?;
                Ok(r.added[0] as i64)
            })
            .unwrap();
        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO completed (series_id, episode_key, at) VALUES (?1, 'Show - SP01.mkv', 5), (?1, 'Show - SP01v2.mkv', 7)",
                    params![series],
                )?;
                tx.execute(
                    "INSERT INTO resume_points (series_id, episode_key, position, duration, at) VALUES (?1, 'Show - SP01.mkv', 300, 1500, 5), (?1, 'Show - SP01v2.mkv', 90, 1500, 7)",
                    params![series],
                )?;
                Ok(())
            })
            .unwrap();
        store
            .tx(|tx| reconcile_source(tx, 1, &[special_releases(false)], &[], None, 20))
            .unwrap();
        // Each row as "key at" text, which the three tables share a shape for.
        let rows = |sql: &'static str| -> Vec<String> {
            store
                .read(move |c| {
                    let mut stmt = c.prepare(sql)?;
                    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
                    Ok(rows.collect::<Result<Vec<_>, _>>()?)
                })
                .unwrap()
        };
        let keys = rows("SELECT episode_key FROM files ORDER BY path");
        let completed = rows("SELECT episode_key || ' ' || at FROM completed");
        let resume =
            rows("SELECT episode_key || ' ' || CAST(position AS INTEGER) FROM resume_points");
        assert_eq!(keys, vec!["Show - SP01.mkv", "Show - SP01.mkv"]);
        assert_eq!(completed, vec!["Show - SP01.mkv 7"]);
        assert_eq!(resume, vec!["Show - SP01.mkv 300"]);
        store.close();
    }

    /// A show with an NCOP of one name in two season folders, as the walk
    /// reads it from disk: two files, two histories (#1085). History from
    /// before, when the two shared the bare name, stays with the first
    /// folder's file, which keeps that key.
    #[test]
    fn same_named_extras_in_two_season_folders_key_apart() {
        let lib = tempfile::tempdir().unwrap();
        let show = lib.path().join("Show");
        for file in [
            show.join("Show - 01.mkv"),
            show.join("Show - 02.mkv"),
            show.join("Season 1").join("NCOP1.mkv"),
            show.join("Season 2").join("NCOP1.mkv"),
        ] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, b"x").unwrap();
        }
        let walked = walk::scan_source(lib.path()).unwrap();
        assert_eq!(walked.len(), 1, "one show");
        // The keys as a scan before #1085 wrote them: the name alone.
        let mut before = walked.clone();
        for f in &mut before[0].files {
            if f.classified.extra.is_some() {
                f.episode_key = "NCOP1.mkv".to_string();
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let series = store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                let r = reconcile_source(tx, 1, &before, &[], None, 10)?;
                tx.execute(
                    "INSERT INTO completed (series_id, episode_key, at) VALUES (?1, 'NCOP1.mkv', 5)",
                    params![r.added[0] as i64],
                )?;
                Ok(r.added[0] as i64)
            })
            .unwrap();
        store
            .tx(move |tx| reconcile_source(tx, 1, &walked, &[], None, 20))
            .unwrap();
        let rows = |sql: &'static str| -> Vec<String> {
            store
                .read(move |c| {
                    let mut stmt = c.prepare(sql)?;
                    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
                    Ok(rows.collect::<Result<Vec<_>, _>>()?)
                })
                .unwrap()
        };
        assert_eq!(
            rows("SELECT episode_key FROM files WHERE kind = 'extra' ORDER BY path"),
            vec!["NCOP1.mkv", "Season 2/NCOP1.mkv"]
        );
        assert_eq!(
            rows("SELECT episode_key FROM files WHERE kind = 'episode' ORDER BY path"),
            vec!["1", "2"]
        );
        assert_eq!(rows("SELECT episode_key FROM completed"), vec!["NCOP1.mkv"]);

        // Each copy now takes its own finish.
        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO completed (series_id, episode_key, at) VALUES (?1, 'Season 2/NCOP1.mkv', 30)",
                    params![series],
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(
            rows("SELECT episode_key || ' ' || at FROM completed ORDER BY episode_key"),
            vec!["NCOP1.mkv 5", "Season 2/NCOP1.mkv 30"]
        );

        // A copy the drive does not give is still one of the two.
        let first = show.join("Season 1");
        let first = first.to_string_lossy().into_owned();
        let on_record = rows("SELECT path FROM files");
        let read = walk::read_source(lib.path(), on_record, vec![first]).unwrap();
        store
            .tx(move |tx| reconcile_source(tx, 1, &read.series, &read.unknown, None, 35))
            .unwrap();
        assert_eq!(
            rows("SELECT episode_key FROM files WHERE kind = 'extra' ORDER BY path"),
            vec!["NCOP1.mkv", "Season 2/NCOP1.mkv"]
        );

        // With the first season's copy gone, the other is the only one of its
        // name: it takes the bare key back, and its history follows it there.
        std::fs::remove_file(show.join("Season 1").join("NCOP1.mkv")).unwrap();
        let walked = walk::scan_source(lib.path()).unwrap();
        store
            .tx(move |tx| reconcile_source(tx, 1, &walked, &[], None, 40))
            .unwrap();
        assert_eq!(
            rows("SELECT episode_key FROM files WHERE kind = 'extra'"),
            vec!["NCOP1.mkv"]
        );
        assert_eq!(
            rows("SELECT episode_key || ' ' || at FROM completed"),
            vec!["NCOP1.mkv 30"]
        );
        store.close();
    }

    /// The copy that holds the bare key keeps it whatever comes in beside
    /// it, folders sort the way a person reads them, and a copy that comes
    /// in alone takes over the history an import left under its folder's
    /// key (#1085).
    #[test]
    fn the_copy_with_the_bare_key_keeps_it_and_a_new_one_adopts_its_folders() {
        let lib = tempfile::tempdir().unwrap();
        let show = lib.path().join("Show");
        let put = |rel: &str| {
            let file = show.join(rel);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, b"x").unwrap();
        };
        put("Show - 01.mkv");
        put("Show - 02.mkv");
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let reconcile = |now: i64| {
            let walked = walk::scan_source(lib.path()).unwrap();
            store
                .tx(move |tx| reconcile_source(tx, 1, &walked, &[], None, now))
                .unwrap()
        };
        store
            .tx(|tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let series = reconcile(10).added[0] as i64;
        // An import, before the copy was on disk, named it in its folder.
        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO completed (series_id, episode_key, at) VALUES (?1, 'Season 10/NCOP1.mkv', 5)",
                    params![series],
                )?;
                Ok(())
            })
            .unwrap();
        let rows = |sql: &'static str| -> Vec<String> {
            store
                .read(move |c| {
                    let mut stmt = c.prepare(sql)?;
                    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
                    Ok(rows.collect::<Result<Vec<_>, _>>()?)
                })
                .unwrap()
        };
        let keys = || rows("SELECT episode_key FROM files WHERE kind = 'extra' ORDER BY path");

        // Alone, the copy keys by its name and takes that history over.
        put("Season 10/NCOP1.mkv");
        reconcile(20);
        assert_eq!(keys(), vec!["NCOP1.mkv"]);
        assert_eq!(
            rows("SELECT episode_key || ' ' || at FROM completed"),
            vec!["NCOP1.mkv 5"]
        );

        // Copies that come in later, in folders that sort before it, key by
        // their folders: the bare key and its history stay where they were.
        put("Season 2/NCOP1.mkv");
        put("NCOP1.mkv");
        reconcile(30);
        // By path: the show's own folder, Season 10, Season 2.
        assert_eq!(
            keys(),
            vec!["./NCOP1.mkv", "NCOP1.mkv", "Season 2/NCOP1.mkv"]
        );
        assert_eq!(
            rows("SELECT episode_key || ' ' || at FROM completed"),
            vec!["NCOP1.mkv 5"]
        );
        store.close();
    }

    /// A record of OVAs landing turns the series' numbered specials into its
    /// episodes on the next reconcile: the series counts as changed though no
    /// file moved, and what was watched as a special follows it to its new key.
    #[test]
    fn a_record_reading_moves_the_history_and_counts_as_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let series = store
            .tx(|tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                let r = reconcile_source(tx, 1, &[ova_folder()], &[], None, 10)?;
                Ok(r.added[0])
            })
            .unwrap();
        let first = "Girls und Panzer - OVA 1 [BD 1080p].mkv";
        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO completed (series_id, episode_key, at) VALUES (?1, ?2, 5)",
                    params![series as i64, first],
                )?;
                tx.execute(
                    "INSERT INTO anilist_media (id, format, episodes) VALUES (15811, 'OVA', 2)",
                    [],
                )?;
                tx.execute(
                    "UPDATE series SET provider = 'anilist', anilist_id = 15811 WHERE id = ?1",
                    params![series as i64],
                )?;
                Ok(())
            })
            .unwrap();
        let r = store
            .tx(|tx| reconcile_source(tx, 1, &[ova_folder()], &[], None, 20))
            .unwrap();
        assert_eq!(r.changed, vec![series]);
        let (kinds, completed): (Vec<(String, String)>, String) = store
            .read(|c| {
                let mut stmt = c.prepare("SELECT kind, episode_key FROM files ORDER BY path")?;
                let kinds = stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok((
                    kinds,
                    c.query_row("SELECT episode_key FROM completed", [], |r| r.get(0))?,
                ))
            })
            .unwrap();
        assert_eq!(
            kinds,
            vec![
                ("episode".into(), "1".into()),
                ("episode".into(), "2".into())
            ]
        );
        assert_eq!(completed, "1");
        // A reconcile with nothing new to say says nothing.
        let r = store
            .tx(|tx| reconcile_source(tx, 1, &[ova_folder()], &[], None, 30))
            .unwrap();
        assert!(r.changed.is_empty());
        store.close();
    }

    /// A film's folder whose one file reads as episode 63 by its name. Once
    /// the series is matched to a one-episode film record, that file is the
    /// film (#1479): the match asks for a scan, the scan reads it as
    /// episode 1, and then nothing more is asked.
    #[test]
    fn a_film_record_reads_its_one_file_as_episode_one() {
        fn film() -> ScannedSeries {
            let name = "[Fansub] Some Show - Dai 63-kai Taikai - Movie [1080p][HEVC].mkv";
            let classified = crate::classifier::classify(name);
            ScannedSeries {
                kind: SeriesKind::Show,
                path: "/lib/Some Film".into(),
                name: "Some Film".into(),
                season_hint: None,
                files: vec![walk::ScannedFile {
                    path: format!("/lib/Some Film/{name}"),
                    size: 1,
                    mtime: 1,
                    episode_key: crate::classifier::episode_key(&classified, name),
                    label: name.to_string(),
                    classified,
                    sidecars: Vec::new(),
                }],
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let series = store
            .tx(|tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                let r = reconcile_source(tx, 1, &[film()], &[], None, 10)?;
                Ok(r.added[0])
            })
            .unwrap();
        let reading = |store: &Store| -> (String, f64) {
            store
                .read(|c| {
                    Ok(
                        c.query_row("SELECT episode_key, number FROM files", [], |r| {
                            Ok((r.get(0)?, r.get(1)?))
                        })?,
                    )
                })
                .unwrap()
        };
        assert_eq!(reading(&store).1, 63.0, "unmatched, the name decides");
        let matters = |store: &Store| store.read(|c| readings::record_matters(c, series)).unwrap();
        assert!(!matters(&store));

        store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO anilist_media (id, format, episodes) VALUES (21000, 'MOVIE', 1)",
                    [],
                )?;
                tx.execute(
                    "UPDATE series SET provider = 'anilist', anilist_id = 21000 WHERE id = ?1",
                    params![series as i64],
                )?;
                Ok(())
            })
            .unwrap();
        assert!(matters(&store), "the new match asks for a scan");
        let r = store
            .tx(|tx| reconcile_source(tx, 1, &[film()], &[], None, 20))
            .unwrap();
        assert_eq!(r.changed, vec![series]);
        assert_eq!(reading(&store), ("1".to_string(), 1.0));
        assert!(!matters(&store));

        // Matched to a TV record instead, the name decides again.
        store
            .tx(move |tx| {
                tx.execute(
                    "UPDATE anilist_media SET format = 'TV', episodes = 12 WHERE id = 21000",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        assert!(matters(&store));
        store
            .tx(|tx| reconcile_source(tx, 1, &[film()], &[], None, 30))
            .unwrap();
        assert_eq!(reading(&store).1, 63.0);
        assert!(!matters(&store));

        // A film file the user fixed reads as its fix: back on the film
        // record, nothing asks for a scan.
        let path = film().files[0].path.clone();
        let fix = serde_json::to_string(&FileReading::Extra {
            kind: ExtraKind::Other,
            index: None,
        })
        .unwrap();
        store
            .tx(move |tx| {
                tx.execute(
                    "UPDATE anilist_media SET format = 'MOVIE', episodes = 1 WHERE id = 21000",
                    [],
                )?;
                tx.execute(
                    "INSERT INTO file_fixes (path, reading, was, fixed_at) VALUES (?1, ?2, ?2, 35)",
                    params![path, fix],
                )?;
                Ok(())
            })
            .unwrap();
        store
            .tx(|tx| reconcile_source(tx, 1, &[film()], &[], None, 40))
            .unwrap();
        assert!(!matters(&store), "a fixed film file asks for no scan");
        store.close();
    }

    /// A film the walk titles better than it used to is a change, so its card
    /// is drawn again, and a miss under the old name is searched again. A match
    /// the user cleared stays out of the auto-match (#1909).
    #[test]
    fn a_film_under_a_new_name_is_changed_and_searched_again() {
        let (_dir, store) = store_with_source();
        let film = |name| scanned(SeriesKind::Movie, "/lib/film.mkv", name, &["/lib/film.mkv"]);
        let scan = |name: &'static str| {
            store
                .tx(move |tx| reconcile_source(tx, 1, &[film(name)], &[], None, 20))
                .unwrap()
        };
        let id = scan("Some Film 1080p").added[0];
        let attempt = |version: Option<i64>| {
            store
                .tx(move |tx| {
                    tx.execute(
                        "UPDATE series SET attempted_at = 5, attempt_version = ?1",
                        params![version],
                    )?;
                    Ok(())
                })
                .unwrap();
        };
        let waiting = || store.read(|c| never_attempted(c, &[id])).unwrap();

        attempt(Some(3));
        assert!(scan("Some Film 1080p").changed.is_empty());
        assert!(waiting().is_empty(), "the same name keeps its miss");
        assert_eq!(scan("Some Film").changed, vec![id]);
        assert_eq!(waiting(), vec![id]);

        attempt(None);
        assert_eq!(scan("Some Film 1080p").changed, vec![id]);
        assert!(waiting().is_empty(), "a cleared match stays cleared");
        store.close();
    }

    /// A TMDB film match is a film record too: the same folder matched to
    /// a TMDB film reads its one file as episode 1, and a TMDB series leaves
    /// the name to decide (#1479, #1625).
    #[test]
    fn a_tmdb_film_match_reads_its_one_file_as_episode_one() {
        let name = "[Fansub] Some Show - Dai 63-kai Taikai - Movie [1080p][HEVC].mkv";
        let film = move || {
            let classified = crate::classifier::classify(name);
            ScannedSeries {
                kind: SeriesKind::Show,
                path: "/lib/Some Film".into(),
                name: "Some Film".into(),
                season_hint: None,
                files: vec![walk::ScannedFile {
                    path: format!("/lib/Some Film/{name}"),
                    size: 1,
                    mtime: 1,
                    episode_key: crate::classifier::episode_key(&classified, name),
                    label: name.to_string(),
                    classified,
                    sidecars: Vec::new(),
                }],
            }
        };
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let series = store
            .tx(move |tx| {
                tx.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                Ok(reconcile_source(tx, 1, &[film()], &[], None, 10)?.added[0])
            })
            .unwrap();
        let number = |store: &Store| -> f64 {
            store
                .read(|c| Ok(c.query_row("SELECT number FROM files", [], |r| r.get(0))?))
                .unwrap()
        };
        let matters = |store: &Store| store.read(|c| readings::record_matters(c, series)).unwrap();
        let match_to = |store: &Store, kind: &'static str| {
            store
                .tx(move |tx| {
                    tx.execute(
                        "INSERT OR REPLACE INTO tmdb_titles (kind, id, fetched_at) VALUES (?1, 4200, 0)",
                        params![kind],
                    )?;
                    tx.execute(
                        "UPDATE series SET provider = 'tmdb', tmdb_id = 4200, tmdb_kind = ?2 WHERE id = ?1",
                        params![series as i64, kind],
                    )?;
                    Ok(())
                })
                .unwrap();
        };
        assert_eq!(number(&store), 63.0);

        match_to(&store, "tv");
        assert!(!matters(&store), "a TMDB series is no film record");

        match_to(&store, "movie");
        assert!(matters(&store), "the TMDB film match asks for a scan");
        let r = store
            .tx(move |tx| reconcile_source(tx, 1, &[film()], &[], None, 20))
            .unwrap();
        assert_eq!(r.changed, vec![series]);
        assert_eq!(number(&store), 1.0);
        assert!(!matters(&store));
        store.close();
    }

    #[test]
    fn under_is_a_path_prefix_not_a_string_prefix() {
        assert!(under("/lib/Show A", "/lib"));
        assert!(under("/lib", "/lib"));
        assert!(under("/lib/Show A/ep.mkv", "/lib/Show A"));
        assert!(!under("/library/Show A", "/lib"));
        assert!(under("/lib/Show A", "/lib/"));
    }

    /// A library over `dir/lib`, which holds one episode of Show, with a
    /// watcher that reports to nobody: each test says what was seen.
    fn library_with_a_show(dir: &Path) -> (anibeam_foundation::testing::Running, Arc<Library>) {
        let http = anibeam_net::FakeHttp::new();
        let running = anibeam_foundation::testing::Running::open(dir, http);
        let services = running.services.clone();
        let net = Arc::new(anibeam_net::Net::new(services.clone(), cards::cards_for));
        let library = Arc::new(Library::new(services, net, Arc::default()));
        let watcher = crate::watcher::Watcher::new(std::sync::Weak::new()).unwrap();
        library.set_watcher(watcher);
        let lib = dir.join("lib");
        std::fs::create_dir_all(lib.join("Show")).unwrap();
        std::fs::write(lib.join("Show/Show - 01.mkv"), b"x").unwrap();
        add_source(&library, &lib.to_string_lossy()).unwrap();
        finish(&library);
        (running, library)
    }

    fn finish(library: &Library) {
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while library.services.jobs.running(JobKind::Scan).is_some() {
            assert!(std::time::Instant::now() < until, "the scan never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Only a scan of the whole source that a person asked for takes another
    /// folder at a source's path for the source.
    #[test]
    fn a_folder_without_the_shows_is_only_read_when_a_person_asks() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let store = running.services.store.clone();
        let path = dir.path().join("lib").to_string_lossy().into_owned();
        let show = shows(&store)[0].0;

        std::fs::rename(&path, dir.path().join("away")).unwrap();
        std::fs::create_dir_all(dir.path().join("lib/Stray")).unwrap();
        std::fs::write(dir.path().join("lib/Stray/Stray - 01.mkv"), b"x").unwrap();
        library.distrust(&path);
        let doubt = library.doubt(&path);
        start(&library, ScanScope::Series(show));
        finish(&library);
        assert_eq!(shows(&store).len(), 1, "after a rescan of one show");
        assert_eq!(library.doubt(&path), doubt, "the doubt is still open");

        library.on_watch_triggers(vec![crate::watcher::Trigger::Rescan]);
        finish(&library);
        assert_eq!(shows(&store).len(), 1, "after lost events");

        start(&library, ScanScope::Source(1));
        finish(&library);
        let paths: Vec<String> = shows(&store).into_iter().map(|s| s.1).collect();
        assert_eq!(paths, [format!("{path}/Stray")]);
        assert_eq!(library.doubt(&path), None);
        library.stop_watcher();
        running.shutdown();
    }

    #[test]
    fn a_doubt_raised_while_a_source_is_read_outlives_the_scan() {
        let watcher = crate::watcher::Watcher::new(std::sync::Weak::new()).unwrap();
        watcher.distrust("/lib");
        let first = watcher.doubt("/lib").unwrap();
        watcher.distrust("/lib");
        watcher.settle_doubt("/lib", first);
        let second = watcher.doubt("/lib").unwrap();
        assert_ne!(first, second);
        watcher.settle_doubt("/lib", second);
        assert_eq!(watcher.doubt("/lib"), None);
        watcher.stop();
    }

    /// A drive pulled under the walk: nothing is known of what it did not give.
    #[test]
    fn a_show_the_drive_did_not_give_is_left_as_it_was() {
        let (_dir, store) = store_with_source();
        for (path, file) in [
            ("/lib/Read", "/lib/Read/01.mkv"),
            ("/lib/Wrapper/Unread", "/lib/Wrapper/Unread/01.mkv"),
            ("/lib/Half", "/lib/Half/01.mkv"),
        ] {
            old_row(&store, path, Some(file), "");
        }
        // The folder that failed beside its one video says nothing about that video.
        let unknown = [
            "/lib/Wrapper",
            "/lib/Wrapper/Unread/01.mkv",
            "/lib/Half/Season 2",
        ]
        .map(String::from);
        let r = store
            .tx(move |tx| reconcile_source(tx, 1, &[], &unknown, None, 20))
            .unwrap();
        assert_eq!(r.forgotten.len(), 2);
        let left: Vec<String> = paths_of(&store).into_iter().map(|(_, p)| p).collect();
        assert_eq!(left, ["/lib/Wrapper/Unread"]);
    }

    fn unmounted(source: &str, at: impl Into<String>) -> Trigger {
        Trigger::Unmounted {
            source: source.to_string(),
            at: at.into(),
        }
    }

    fn files_of(store: &Store) -> Vec<(String, String)> {
        let sql = "SELECT s.path, f.path FROM series s JOIN files f ON f.series_id = s.id
                   ORDER BY s.path, f.path";
        let read = store.read(move |c| {
            let mut rows = c.prepare(sql)?;
            let rows = rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        });
        read.unwrap()
    }

    /// The walk reads a wrapper with one season folder unread as one show, which is not a
    /// reason to drop the season it did read.
    #[test]
    fn a_season_folder_that_fails_to_read_takes_no_other_season_with_it() {
        let (dir, store) = store_with_source();
        let lib = dir.path().join("lib");
        let show = lib.join("Show");
        for n in 1..=2 {
            let season = show.join(format!("Season {n}"));
            std::fs::create_dir_all(&season).unwrap();
            std::fs::write(season.join(format!("Show S{n} - 01.mkv")), b"x").unwrap();
        }
        let root = lib.to_string_lossy().into_owned();
        store
            .tx(move |tx| Ok(tx.execute("UPDATE sources SET path = ?1", params![root])?))
            .unwrap();
        let read = |known: &[(String, String)], alone: &[String]| {
            let known = known.iter().map(|(_, file)| file.clone()).collect();
            walk::read_source(&lib, known, alone.to_vec()).unwrap()
        };
        let walked = read(&[], &[]);
        store
            .tx(move |tx| reconcile_source(tx, 1, &walked.series, &[], None, 10))
            .unwrap();
        let before = files_of(&store);
        let rows = paths_of(&store);
        assert_eq!(rows.len(), 2);

        // One that is not looked in reads as one that fails does. It is gone altogether
        // here, as the mount point of a drive can be.
        let second = show.join("Season 2");
        std::fs::remove_dir_all(&second).unwrap();
        let unread = [second.to_string_lossy().into_owned()];
        let walked = read(&before, &unread);
        let r = store
            .tx(move |tx| reconcile_source(tx, 1, &walked.series, &walked.unknown, None, 20))
            .unwrap();
        assert_eq!(files_of(&store), before);
        assert_eq!(paths_of(&store), rows);
        let touched = [r.added, r.changed, r.removed, r.forgotten];
        assert!(touched.iter().all(Vec::is_empty), "{touched:?}");

        // A season added meanwhile is one, also beside a show that was read as a whole.
        let third = show.join("Season 3");
        std::fs::create_dir(&third).unwrap();
        std::fs::write(third.join("Show S3 - 01.mkv"), b"x").unwrap();
        let unread = [before[0].1.clone(), second.to_string_lossy().into_owned()];
        let walked = read(&before, &unread);
        let r = store
            .tx(move |tx| reconcile_source(tx, 1, &walked.series, &walked.unknown, None, 30))
            .unwrap();
        assert_eq!(r.added.len(), 1);
        assert_eq!(files_of(&store)[..2], before);
        assert_eq!(files_of(&store).len(), 3);
    }

    /// The damaged file is in the only season there was, which was read as the show.
    #[test]
    fn a_season_added_beside_a_damaged_file_splits_the_show_as_ever() {
        let (_dir, store) = store_with_source();
        old_row(&store, "/lib/Show", Some("/lib/Show/Season 1/03.mkv"), "");
        let walked = [
            scanned(
                SeriesKind::Show,
                "/lib/Show/Season 1",
                "Show",
                &["/lib/Show/Season 1/03.mkv"],
            ),
            scanned(
                SeriesKind::Show,
                "/lib/Show/Season 2",
                "Show",
                &["/lib/Show/Season 2/01.mkv"],
            ),
        ];
        let bad = ["/lib/Show/Season 1/03.mkv".to_string()];
        store
            .tx(move |tx| reconcile_source(tx, 1, &walked, &bad, None, 20))
            .unwrap();
        let want = [
            ("/lib/Show/Season 1", "/lib/Show/Season 1/03.mkv"),
            ("/lib/Show/Season 2", "/lib/Show/Season 2/01.mkv"),
        ];
        assert_eq!(files_of(&store), want.map(|(s, f)| (s.into(), f.into())));
        assert_eq!(paths_of(&store).len(), 2);
    }

    /// The video reads, and the subtitle beside it does not.
    #[test]
    fn a_subtitle_that_fails_to_read_stays_with_its_video() {
        let (_dir, store) = store_with_source();
        let subtitle = |path: &str| Sidecar {
            path: path.to_string(),
            language: None,
            title: None,
        };
        let on_record = ["/lib/Show/01.ass", "/lib/Show/01.srt"].map(subtitle);
        let on_record = serde_json::to_string(&on_record).unwrap();
        old_row(&store, "/lib/Show", Some("/lib/Show/01.mkv"), "");
        let walked = [scanned(
            SeriesKind::Show,
            "/lib/Show",
            "Show",
            &["/lib/Show/01.mkv"],
        )];
        let unknown = ["/lib/Show/01.srt".to_string()];
        let left: String = store
            .tx(move |tx| {
                tx.execute("UPDATE files SET sidecars = ?1", [on_record])?;
                reconcile_source(tx, 1, &walked, &unknown, None, 20)?;
                Ok(tx.query_row("SELECT sidecars FROM files", [], |r| r.get(0))?)
            })
            .unwrap();
        assert_eq!(sidecars_of(&left), [subtitle("/lib/Show/01.srt")]);
    }

    /// A drive that holds nothing but the folder a second one is mounted on, with
    /// both out at once: the bare mount point is not the source.
    #[test]
    fn a_source_whose_shows_are_all_on_a_drive_inside_it_is_out_with_both() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let store = running.services.store.clone();
        let path = dir.path().join("lib").to_string_lossy().into_owned();
        let inner = dir.path().join("lib/Show");
        let available = || {
            let row = store.read(|c| source_row(c, 1)).unwrap();
            row.unwrap().1
        };
        let before = files_of(&store);
        std::fs::remove_dir_all(&inner).unwrap();
        let gone = || {
            vec![
                unmounted(&path, inner.to_string_lossy()),
                Trigger::Source(path.clone()),
            ]
        };
        library.on_watch_triggers(gone());
        finish(&library);
        assert!(!available());
        start(&library, ScanScope::All);
        finish(&library);
        assert!(!available(), "also when a person asks");
        assert_eq!(files_of(&store), before);

        // The first drive is back, and the second is not.
        std::fs::create_dir(&inner).unwrap();
        library.on_watch_triggers(gone());
        finish(&library);
        assert!(available());
        assert_eq!(files_of(&store), before);
        library.stop_watcher();
        running.shutdown();
    }

    /// However the source is laid out: every show here is in one folder of it.
    #[test]
    fn a_show_deleted_beside_a_damaged_file_still_goes() {
        let (_dir, store) = store_with_source();
        old_row(&store, "/lib/Anime/A", Some("/lib/Anime/A/01.mkv"), "");
        old_row(&store, "/lib/Anime/B", Some("/lib/Anime/B/01.mkv"), "");
        let bad = ["/lib/Anime/A/01.mkv".to_string()];
        let r = store
            .tx(move |tx| reconcile_source(tx, 1, &[], &bad, None, 20))
            .unwrap();
        assert_eq!(r.forgotten.len(), 1);
        let left = (
            "/lib/Anime/A".to_string(),
            "/lib/Anime/A/01.mkv".to_string(),
        );
        assert_eq!(files_of(&store), [left]);
    }

    /// Anything left out of one pass is written by the next, whatever that is for.
    #[test]
    fn a_scan_of_one_show_reads_the_rest_while_something_is_owed() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let store = running.services.store.clone();
        let path = dir.path().join("lib").to_string_lossy().into_owned();
        let add = |name: &str| {
            let show = dir.path().join("lib").join(name);
            std::fs::create_dir_all(&show).unwrap();
            std::fs::write(show.join(format!("{name} - 01.mkv")), b"x").unwrap();
        };
        let rescan = || {
            start(&library, ScanScope::Series(1));
            finish(&library);
            shows(&store).len()
        };
        add("New");
        assert_eq!(rescan(), 1);
        ask_again(&library, 1, &path, &[format!("{path}/New")]);
        assert_eq!(rescan(), 2);
        add("Newer");
        assert_eq!(rescan(), 2);
        library.on_watch_triggers(vec![Trigger::Scratch(format!("{path}/docker/1/merged"))]);
        assert_eq!(rescan(), 2, "no part of the source was left out");
        library.on_watch_triggers(vec![unmounted(&path, format!("{path}/Newer"))]);
        assert_eq!(rescan(), 3);
        library.stop_watcher();
        running.shutdown();
    }

    /// Two drives in one source: the one that is out does not count against the
    /// other, and nothing takes its shows while there is nothing in its place.
    #[test]
    fn a_drive_that_is_out_keeps_its_shows_and_stops_no_other() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let store = running.services.store.clone();
        let lib = dir.path().join("lib");
        let path = lib.to_string_lossy().into_owned();
        let one = lib.join("One");
        std::fs::create_dir(&one).unwrap();
        for n in 1..=3 {
            std::fs::write(one.join(format!("One - 0{n}.mkv")), b"x").unwrap();
        }
        start(&library, ScanScope::Source(1));
        finish(&library);
        let before = files_of(&store);
        assert_eq!(before.len(), 4);

        std::fs::remove_dir_all(&one).unwrap();
        library.on_watch_triggers(vec![
            unmounted(&path, one.to_string_lossy()),
            Trigger::Source(path.clone()),
        ]);
        finish(&library);
        assert_eq!(library.doubt(&path), None, "the source was read");
        assert_eq!(files_of(&store), before);
        assert!(recover(&library.state.refused).is_empty());

        std::fs::create_dir(&one).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let lock = |to| {
                std::fs::set_permissions(&one, std::fs::Permissions::from_mode(to)).unwrap();
            };
            lock(0o000);
            // Not so for root.
            if std::fs::read_dir(&one).is_err() {
                library.on_watch_triggers(vec![Trigger::NewDirectory(path.clone())]);
                finish(&library);
                assert_eq!(files_of(&store), before);
                let at = one.to_string_lossy();
                let why = recover(&library.state.refused).get(&*at).copied();
                assert_eq!(why, Some(Without::Unreadable));
            }
            lock(0o755);
        }
        std::fs::write(one.join("mount a drive here.txt"), b"x").unwrap();
        start(&library, ScanScope::All);
        finish(&library);
        assert_eq!(files_of(&store), before, "nothing is in its place");
        std::fs::write(one.join("One - 09.mkv"), b"xyz").unwrap();
        start(&library, ScanScope::All);
        finish(&library);
        assert_eq!(files_of(&store).len(), 2);
        library.stop_watcher();
        running.shutdown();
    }

    #[test]
    fn a_rescan_of_a_show_does_not_answer_for_the_folder_it_is_in() {
        let plan = Plan {
            targets: vec![Target {
                id: 1,
                path: "/lib".into(),
                available: true,
            }],
            only_under: Some(vec!["/lib/Other/Old".into()]),
            reply_source: None,
        };
        assert!(covered_by(&plan, "/lib/Other/Old/Season 1"));
        assert!(!covered_by(&plan, "/lib/Other"));
    }

    #[test]
    fn one_damaged_file_holds_back_nothing_else() {
        let (_dir, store) = store_with_source();
        old_row(&store, "/lib/Show", Some("/lib/Show/03.mkv"), "");
        old_row(&store, "/lib/Gone", Some("/lib/Gone/01.mkv"), "");
        let walked = [
            scanned(
                SeriesKind::Show,
                "/lib/Show",
                "Show",
                &["/lib/Show/03.mkv", "/lib/Show/13.mkv"],
            ),
            scanned(
                SeriesKind::Show,
                "/lib/New",
                "New",
                &["/lib/New/01.mkv", "/lib/New/02.mkv"],
            ),
        ];
        let unread = ["/lib/Show/03.mkv", "/lib/New/02.mkv"].map(String::from);
        let r = store
            .tx(move |tx| reconcile_source(tx, 1, &walked, &unread, None, 20))
            .unwrap();
        assert_eq!(
            (r.added.len(), r.changed.len(), r.forgotten.len()),
            (1, 1, 1)
        );
        let want = [
            ("/lib/New", "/lib/New/01.mkv"),
            ("/lib/Show", "/lib/Show/03.mkv"),
            ("/lib/Show", "/lib/Show/13.mkv"),
        ];
        assert_eq!(files_of(&store), want.map(|(s, f)| (s.into(), f.into())));
    }

    /// A desktop mounts a drive under another name when its old mount point is still
    /// there. Its shows are not listed twice, and those of another drive stay.
    #[test]
    fn a_drive_back_under_another_name_takes_its_shows_along() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let store = running.services.store.clone();
        let lib = dir.path().join("lib");
        let path = lib.to_string_lossy().into_owned();
        let add = |drive: &str, n: u8, size: usize| {
            let show = lib.join(drive).join(format!("Show {n}"));
            std::fs::create_dir_all(&show).unwrap();
            std::fs::write(show.join(format!("Show {n} - 01.mkv")), vec![0; size]).unwrap();
        };
        add("Drive", 1, 10);
        add("Drive", 2, 20);
        add("Other", 3, 30);
        start(&library, ScanScope::Source(1));
        finish(&library);
        assert_eq!(files_of(&store).len(), 4);

        std::fs::rename(lib.join("Drive"), lib.join("Drive1")).unwrap();
        std::fs::rename(lib.join("Other"), dir.path().join("Other")).unwrap();
        std::fs::create_dir(lib.join("Drive")).unwrap();
        library.on_watch_triggers(vec![
            unmounted(&path, format!("{path}/Drive")),
            unmounted(&path, format!("{path}/Other")),
            Trigger::Mounted {
                source: path.clone(),
                at: format!("{path}/Drive1"),
            },
        ]);
        finish(&library);
        let files: Vec<String> = files_of(&store).into_iter().map(|(_, f)| f).collect();
        let want = [
            "Drive1/Show 1/Show 1 - 01.mkv",
            "Drive1/Show 2/Show 2 - 01.mkv",
            "Other/Show 3/Show 3 - 01.mkv",
            "Show/Show - 01.mkv",
        ];
        assert_eq!(files, want.map(|f| format!("{path}/{f}")));
        let doubts = library.doubts_inside(&path);
        assert_eq!(doubts.len(), 1, "only the drive that is out: {doubts:?}");
        library.stop_watcher();
        running.shutdown();
    }

    /// Something is mounted and unmounted in a source all the time, as by containers.
    #[test]
    fn only_a_folder_with_shows_in_it_ends_a_pass() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let path = dir.path().join("lib").to_string_lossy().into_owned();
        let target = Target {
            id: 1,
            path: path.clone(),
            available: true,
        };
        let file = format!("{path}/New/New - 01.mkv");
        let new = scanned(SeriesKind::Show, &format!("{path}/New"), "New", &[&file]);
        let moved = |at: &str| {
            let before = library.doubts_inside(&path);
            library.on_watch_triggers(vec![Trigger::Scratch(format!("{path}/{at}"))]);
            let read = std::slice::from_ref(&new);
            let asked = moved_inside(&library, &target, &before, read);
            running.services.handle.block_on(asked).unwrap()
        };
        assert!(!moved("docker/overlay2/1/merged"));
        assert!(moved("Show"), "on record");
        assert!(moved("New"), "read by this pass");
        let pending = library.state.take_pending();
        assert!(pending.is_empty(), "nothing asks for a scan: {pending:?}");
        library.stop_watcher();
        running.shutdown();
    }

    #[test]
    fn a_movies_folder_on_a_drive_that_is_out_still_counts() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let other = dir.path().join("lib/Other");
        let path = dir.path().join("lib").to_string_lossy().into_owned();
        std::fs::create_dir_all(other.join("Movies")).unwrap();
        std::fs::write(other.join("Movies/Some Film.mkv"), b"x").unwrap();
        start(&library, ScanScope::Source(1));
        finish(&library);
        let movies = [format!("{path}/Other/Movies")];
        assert_eq!(library.state.movie_folders_for(1), movies);
        std::fs::remove_dir_all(other.join("Movies")).unwrap();
        library.on_watch_triggers(vec![unmounted(&path, format!("{path}/Other"))]);
        start(&library, ScanScope::All);
        finish(&library);
        assert_eq!(library.state.movie_folders_for(1), movies);
        library.stop_watcher();
        running.shutdown();
    }

    /// The drive was mounted in its new place first, and only then let go of the old one.
    #[test]
    fn a_drive_read_in_both_places_leaves_the_old_one_when_its_source_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let store = running.services.store.clone();
        let lib = dir.path().join("lib");
        let path = lib.to_string_lossy().into_owned();
        for drive in ["Old", "New"] {
            let show = lib.join(drive).join("Two");
            std::fs::create_dir_all(&show).unwrap();
            let file = std::fs::File::create(show.join("Two - 01.mkv")).unwrap();
            file.set_len(10).unwrap();
            let at = std::time::UNIX_EPOCH + Duration::from_secs(1_000);
            file.set_modified(at).unwrap();
        }
        start(&library, ScanScope::Source(1));
        finish(&library);
        assert_eq!(files_of(&store).len(), 3);
        std::fs::remove_dir_all(lib.join("Old/Two")).unwrap();
        library.on_watch_triggers(vec![unmounted(&path, format!("{path}/Old"))]);
        // It could be a copy, and the drive only unplugged.
        scan(&library, None).unwrap();
        finish(&library);
        assert_eq!(files_of(&store).len(), 3);
        scan(&library, Some(1)).unwrap();
        finish(&library);
        let files: Vec<String> = files_of(&store).into_iter().map(|(_, f)| f).collect();
        let want = ["New/Two/Two - 01.mkv", "Show/Show - 01.mkv"];
        assert_eq!(files, want.map(|f| format!("{path}/{f}")));
        library.stop_watcher();
        running.shutdown();
    }

    /// The folder beside a film is not on record, so without it the film would be
    /// named after its own folder.
    #[test]
    fn a_film_on_a_drive_that_is_out_keeps_its_name() {
        let (_dir, store) = store_with_source();
        let film = "/lib/Movies/Some Film (2012)/some.film.mkv";
        let read = |name: &str| [scanned(SeriesKind::Movie, film, name, &[film])];
        let named = |walked: [ScannedSeries; 1], unknown: Vec<String>| -> (usize, String) {
            store
                .tx(move |tx| {
                    let r = reconcile_source(tx, 1, &walked, &unknown, None, 20)?;
                    let name = tx.query_row("SELECT folder_name FROM series", [], |r| r.get(0))?;
                    Ok((r.changed.len(), name))
                })
                .unwrap()
        };
        assert_eq!(named(read("some film"), vec![]).1, "some film");
        let out = named(read("Some Film"), vec![film.to_string()]);
        assert_eq!(out, (0, "some film".to_string()));
        assert_eq!(named(read("Some Film"), vec![]).1, "Some Film");
    }

    /// The same as for a source, for a drive mounted on a folder inside one.
    #[test]
    fn another_drive_inside_a_source_takes_no_shows_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let store = running.services.store.clone();
        let path = dir.path().join("lib").to_string_lossy().into_owned();
        let at = format!("{path}/Show");
        std::fs::remove_file(dir.path().join("lib/Show/Show - 01.mkv")).unwrap();
        std::fs::write(dir.path().join("lib/Show/Stray - 07.mkv"), b"xyz").unwrap();
        let before = files_of(&store);
        let mounted = crate::watcher::Trigger::Mounted {
            source: path.clone(),
            at: at.clone(),
        };
        library.on_watch_triggers(vec![mounted]);
        finish(&library);
        assert_eq!(files_of(&store), before);
        assert_eq!(library.doubts_inside(&path).len(), 1);

        start(&library, ScanScope::Source(1));
        finish(&library);
        let stray = format!("{path}/Show/Stray - 07.mkv");
        assert_eq!(files_of(&store), [(at, stray)]);
        assert!(library.doubts_inside(&path).is_empty());
        library.stop_watcher();
        running.shutdown();
    }

    #[test]
    fn what_a_drive_never_gives_is_asked_for_a_few_times() {
        let dir = tempfile::tempdir().unwrap();
        let (running, library) = library_with_a_show(dir.path());
        let (bad, other) = (["/lib/bad".to_string()], ["/lib/other".to_string()]);
        let fired = || {
            let mut all = recover(&library.state.owed);
            all.get_mut(&1).unwrap().timer = None;
        };
        let ask = |unread: &[String]| {
            let news = ask_again(&library, 1, "/lib", unread);
            (recover(&library.state.owed)[&1].timer.is_some(), news)
        };
        // A failing disk fails somewhere else each time
        assert_eq!(ask(&bad), (true, true));
        assert_eq!(ask(&bad), (true, false), "while it waits");
        fired();
        assert_eq!(ask(&other), (true, true));
        fired();
        assert_eq!(ask(&bad), (true, false));
        fired();
        assert_eq!(ask(&other), (false, false));

        // One that gave up is asked for again, but not without end.
        let mut set = 0;
        loop {
            recover(&library.state.owed).get_mut(&1).unwrap().due = true;
            drop(Asking(library.clone()));
            if recover(&library.state.owed)[&1].timer.is_none() {
                break;
            }
            fired();
            set += 1;
        }
        assert_eq!(set, ASKS);
        start(&library, ScanScope::Series(1));
        finish(&library);
        assert!(
            recover(&library.state.owed).is_empty(),
            "all of it was read"
        );
        assert_eq!(ask(&bad), (true, true), "from the start again");
        library.stop_watcher();
        running.shutdown();
    }

    #[test]
    fn a_scan_a_person_asked_for_covers_the_launch_and_not_the_reverse() {
        let state = LibraryState::default();
        state.remember_scope(ScanScope::Launch);
        state.remember_scope(ScanScope::Source(1));
        assert!(matches!(state.take_next_scope(), Some(ScanScope::Launch)));
        assert!(matches!(
            state.take_next_scope(),
            Some(ScanScope::Source(1))
        ));
        state.remember_scope(ScanScope::All);
        state.remember_scope(ScanScope::Launch);
        assert!(matches!(state.take_next_scope(), Some(ScanScope::All)));
        assert!(state.take_next_scope().is_none());
    }
}
