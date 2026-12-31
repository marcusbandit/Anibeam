//! What happens to a download after qBittorrent has it: download in order,
//! and replacing episodes the library already has.
//!
//! A torrent is added the same way whatever it is for, so anything that has
//! to be true of a new torrent is applied after the add. Each such wish is a
//! `Followup`, one per new torrent, saved in the settings table so it
//! survives a restart. Every torrent read (and a short burst of reads right
//! after the add) binds a followup to its torrent once the client lists it,
//! by info-hash when the link was a magnet and by name otherwise, and then:
//!
//! - turns on download in order, once (the client only has a toggle, so
//!   `QbtClient::set_sequential` reads the state first);
//! - for each episode the torrent replaces, waits until that episode's file
//!   has finished, then moves the old files to the trash.
//!
//! Replacing is conservative on purpose. The old files are the ones the
//! library listed for that series and episode when the download was asked
//! for, checked against the library again at the moment of trashing; a
//! path the new torrent itself wrote is never one of them; and the trash
//! module's own checks (inside a library source, not the home folder)
//! apply. A refusal drops that replacement and leaves everything in place.
//! A followup whose torrent the user removed (one that waits in `arrivals`:
//! removed with its files), or that nothing bound to in
//! time (an hour for a magnet, three days for a name), is dropped without
//! touching a file.
//!
//! A client on another machine finishes a file there, which says nothing
//! about this one. The replacement then waits for the file to be here too
//! (`arrivals`), whatever becomes of the torrent there (#2199).
//!
//! A download that has to be something Anibeam plays (a pasted magnet link,
//! #1391) is checked once the client knows its files: with no video file
//! anywhere in it, a notice says it is nothing Anibeam plays, and when the
//! client keeps its files on this machine they move to the person's
//! Downloads folder, out of the library.
//!
//! Old torrents follow their files: one whose every file was trashed leaves
//! the client (without the client deleting anything); one that keeps other
//! files has the trashed ones set to "do not download", so a recheck does
//! not fetch them again. An unfinished torrent being replaced is cancelled
//! the same way when every episode it still fetches is being replaced, and
//! only has those files skipped otherwise.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use regex::Regex;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::qbt::QbtClient;
use crate::Downloads;
use anibeam_contract::*;
use anibeam_foundation::magnet;
use anibeam_foundation::names::{is_video, title_key};
use anibeam_foundation::services::Services;
use anibeam_foundation::store::{Store, settings};
use anibeam_foundation::time::now_secs;
use anibeam_library::classifier::classify;
use anibeam_library::trash;
use anibeam_library::walk::{Part, is_part_folder, is_sample_dir, is_sample_video, part_named};
use anibeam_releases::facts;

/// Followups still to do, as JSON in the settings table.
pub const FOLLOWUPS: &str = "download_followups";
/// Which endpoint each release came from, so Activity can say where a
/// download comes from; qBittorrent keeps nothing of the kind.
pub const SOURCES: &str = "download_sources";

const MAX_AGE_SECS: i64 = 30 * 24 * 3600;
const UNBOUND_AGE_SECS: i64 = 3 * 24 * 3600;
/// How long the client may take to add a magnet's torrent. One added later
/// under the same hash is another download, so it never trashes the files
/// an earlier one was to replace.
const MAGNET_AGE_SECS: i64 = 3600;
/// A torrent counts as added by this followup if the client stamped it up
/// to this long before the followup was made (clock skew on a remote host).
pub(crate) const BIND_SLACK_SECS: i64 = 300;
const MAX_SOURCES: usize = 400;
/// How long after it finished a torrent outside its own folder still counts as one the
/// client is about to move there.
const MOVE_SECS: i64 = 3600;

/// One episode a new torrent replaces, and the files it replaces.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Replacement {
    pub episode: u32,
    /// The library's files for the episode as they were when asked.
    pub old: Vec<String>,
    /// When each was modified, by path, as the library had it then.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub modified: BTreeMap<String, i64>,
    /// Set once a client on another machine has finished the new file, which the library
    /// here may not list yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elsewhere: Option<Elsewhere>,
}

/// The new file as a client on another machine finished it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Elsewhere {
    /// Its path there, which names nothing here unless the library lists the same one.
    pub path: String,
    pub size: u64,
    /// When this core saw it finished, and then its torrent.
    pub at: i64,
    /// Its torrent still downloads other files, and some copy a torrent over only once all
    /// of it is there.
    #[serde(default)]
    pub loading: bool,
    /// The client's name, as the person knows it.
    #[serde(default)]
    pub client: String,
    /// Its id among the saved ones.
    #[serde(default)]
    pub client_id: String,
    /// The library's files of any series with its episode and size by then: the same release
    /// in another folder, unless one is written later.
    #[serde(default)]
    pub others: Vec<String>,
    /// The person was told it is not here.
    #[serde(default)]
    pub told: bool,
}

/// What to do to one new torrent once the client has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Followup {
    pub id: u64,
    pub created_at: i64,
    /// The release title, to find the torrent by when the link gave no hash.
    pub title: String,
    /// The info-hash to find the torrent by, lowercase; empty when only the
    /// title is known.
    #[serde(default)]
    pub magnet: String,
    /// The torrent's info-hash, lowercase; empty until the client lists it.
    #[serde(default)]
    pub hash: String,
    /// Download in order is still to be turned on.
    #[serde(default)]
    pub sequential: bool,
    #[serde(default)]
    pub series: Option<u64>,
    #[serde(default)]
    pub replace: Vec<Replacement>,
    /// The torrent is still to be checked for a video file (#1391).
    #[serde(default)]
    pub needs_video: bool,
}

impl Followup {
    pub(crate) fn is_done(&self) -> bool {
        !self.sequential && self.replace.is_empty() && !self.needs_video
    }

    /// Too old to go on with, counted from the last file finished on another machine.
    pub(crate) fn is_expired(&self, now: i64) -> bool {
        let finished = self.replace.iter().filter_map(|r| r.elsewhere.as_ref());
        let since = finished.map(|e| e.at).fold(self.created_at, i64::max);
        now - since > MAX_AGE_SECS
    }

    /// All that is left is to wait for files that another machine finished, which asks
    /// nothing more of its torrent.
    fn only_waits(&self) -> bool {
        !self.sequential
            && !self.needs_video
            && !self.replace.is_empty()
            && self.replace.iter().all(|r| r.elsewhere.is_some())
    }

    /// Its torrent left the client: only what the other machine finished goes on. Whether
    /// that is waited for from `now`.
    fn torrent_gone(&mut self, now: i64) -> bool {
        self.sequential = false;
        self.needs_video = false;
        self.replace.retain(|r| r.elsewhere.is_some());
        self.torrent_done(now)
    }

    fn loading(&self) -> bool {
        let mut there = self.replace.iter().filter_map(|r| r.elsewhere.as_ref());
        there.any(|e| e.loading)
    }

    /// Nothing more of its torrent comes: what is waited for starts over at `now`.
    fn torrent_done(&mut self, now: i64) -> bool {
        let there = self.replace.iter_mut().filter_map(|r| r.elsewhere.as_mut());
        let mut any = false;
        for e in there.filter(|e| e.loading) {
            (e.loading, e.told, e.at) = (false, false, now);
            any = true;
        }
        any
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub key: String,
    pub endpoint: String,
    pub at: i64,
}

/// One tick at a time: the page's poll and the burst after an add both
/// run it.
pub(crate) static TICK: LazyLock<tokio::sync::Mutex<()>> =
    LazyLock::new(|| tokio::sync::Mutex::new(()));

// Reading names -----------------------------------------------------------------

/// The torrent's name is the release's title, give or take an extension or
/// punctuation. A containment counts only for names long enough to be
/// specific.
pub fn names_match(torrent_name: &str, title: &str) -> bool {
    let (a, b) = (title_key(torrent_name), title_key(title));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a == b || (a.len() >= 16 && b.len() >= 16 && (a.contains(&b) || b.contains(&a)))
}

fn read_name(name: &str) -> ReleaseFacts {
    facts::read_name(name)
}

/// The whole-number episode a file or torrent name carries.
pub fn episode_of(name: &str) -> Option<u32> {
    let f = read_name(name);
    if f.batch {
        return None;
    }
    f.episode
        .filter(|n| *n >= 0.0 && n.fract() == 0.0)
        .map(|n| n as u32)
}

// Binding and readiness ---------------------------------------------------------------

/// Binds each unbound followup to the torrent that is its own: the one with
/// its magnet's hash, else the earliest one added since the followup was made
/// whose name matches the title and that no other followup holds. Returns
/// whether anything bound.
pub fn bind(followups: &mut [Followup], torrents: &[Torrent], now: i64) -> bool {
    let mut taken: HashSet<String> = followups
        .iter()
        .filter(|f| !f.only_waits())
        .flat_map(|f| [&f.hash, &f.magnet])
        .filter(|h| !h.is_empty())
        .map(|h| h.to_lowercase())
        .collect();
    let mut changed = false;
    for f in followups.iter_mut().filter(|f| f.hash.is_empty()) {
        if !f.magnet.is_empty() {
            // One listed within the hour was added within it, whatever the client's clock says
            let limit = f.created_at + MAGNET_AGE_SECS;
            if torrents.iter().any(|t| {
                t.hash.eq_ignore_ascii_case(&f.magnet) && (now <= limit || t.added_on <= limit)
            }) {
                f.hash = f.magnet.clone();
                changed = true;
            }
            continue;
        }
        let found = torrents
            .iter()
            .filter(|t| {
                !taken.contains(&t.hash.to_lowercase())
                    && t.added_on >= f.created_at - BIND_SLACK_SECS
                    && names_match(&t.name, &f.title)
            })
            .min_by_key(|t| t.added_on);
        if let Some(t) = found {
            f.hash = t.hash.to_lowercase();
            taken.insert(f.hash.clone());
            changed = true;
        }
    }
    changed
}

/// The client keeps the torrent's files apart from where they are to end up, as one with a
/// folder for unfinished torrents does until all of the torrent is done. The paths are
/// another machine's, so either slash separates.
fn outside_its_folder(t: &Torrent) -> bool {
    let tidy = |p: &str| {
        let p = p.replace('\\', "/").to_lowercase();
        p.trim_end_matches('/').to_string()
    };
    let (content, save) = (tidy(&t.content_path), tidy(&t.save_path));
    !content.is_empty() && !save.is_empty() && !Path::new(&content).starts_with(&save)
}

/// The path of each file the torrent wrote, or its content path when the
/// client gave no file list.
pub fn written_paths(t: &Torrent, files: &[TorrentFile]) -> Vec<String> {
    if files.is_empty() {
        return if t.content_path.is_empty() {
            Vec::new()
        } else {
            vec![t.content_path.clone()]
        };
    }
    files
        .iter()
        .map(|f| {
            Path::new(&t.save_path)
                .join(&f.name)
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// This torrent has finished the file of `episode`. A single-file torrent is
/// its episode (unless its file name says another); a batch is read file
/// by file, and a skipped file never counts.
pub fn episode_ready(episode: u32, t: &Torrent, files: &[TorrentFile]) -> bool {
    if files.len() <= 1 {
        let name = files.first().map(|f| f.name.as_str()).unwrap_or(&t.name);
        let said = episode_of(name);
        return t.progress >= 1.0 && said.is_none_or(|n| n == episode);
    }
    files
        .iter()
        .any(|f| f.priority > 0 && f.progress >= 1.0 && episode_of(&f.name) == Some(episode))
}

/// The part of its show a file says it is of, by its name or the nearest of the two folders
/// above it.
fn part_of(path: &str) -> Option<Part> {
    let mut parts = path.rsplit(['/', '\\']);
    let name = parts.next().unwrap_or_default();
    let said = read_name(name).season.or_else(|| facts::season_word(name));
    let folder = |f: &str| part_named(f).filter(|_| !facts::spans_seasons(f));
    said.map(Part::of_season)
        .or_else(|| parts.take(2).find_map(folder))
}

/// A later part of a show, said in a way that gives no number of its season, or one that a
/// first season's code after it hides: `Show II S01E02`, `Show Final Season`.
fn hides_its_season(path: &str) -> bool {
    static SEQUEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:II|III|IV|VI|VII|VIII|IX|(?i:final|part|cour))\b").unwrap()
    });
    let path = path.replace('_', " ");
    path.rsplit(['/', '\\']).take(3).any(|p| SEQUEL.is_match(p))
}

/// Whether the library takes the video for something other than an episode.
fn is_side_video(path: &str) -> bool {
    let mut parts = path.rsplit(['/', '\\']);
    let name = parts.next().unwrap_or_default();
    is_sample_video(name)
        || classify(name).extra.is_some()
        || parts.any(|f| is_sample_dir(f) || (is_part_folder(f, "") && part_named(f).is_none()))
}

/// The one file of a torrent that is the entry's episode, done or not. None when that is in
/// doubt: a second download costs less than the wrong season's file.
fn file_of<'a>(entry: &Replacement, files: &'a [TorrentFile]) -> Option<&'a TorrentFile> {
    if let [one] = files {
        return Some(one);
    }
    let numbered: Vec<(Option<Part>, &TorrentFile)> = files
        .iter()
        .filter(|f| f.priority > 0 && is_video(&f.name))
        .filter(|f| episode_of(&f.name) == Some(entry.episode) && !is_side_video(&f.name))
        .map(|f| (part_of(&f.name), f))
        .collect();
    let side = |p: &Option<Part>| matches!(p, Some(Part::Ova | Part::Special));
    let old: BTreeSet<Option<Part>> = entry.old.iter().map(|p| part_of(p)).collect();
    let old = old.first().filter(|_| old.len() == 1);
    let in_seasons = numbered.iter().filter(|(p, _)| !side(p)).count();
    let mut mine = numbered.iter().filter(|(p, _)| match old {
        _ if numbered.len() == 1 && !side(p) => true,
        Some(old) if side(old) => p == old,
        // The only one that is no special
        Some(_) if in_seasons == 1 => !side(p),
        Some(Some(old)) => *p == Some(*old) && !entry.old.iter().any(|p| hides_its_season(p)),
        _ => false,
    });
    match (mine.next(), mine.next()) {
        (Some((_, one)), None) => Some(one),
        _ => None,
    }
}

/// The file as a client on another machine finished it.
fn finished_elsewhere(t: &Torrent, file: &TorrentFile, now: i64) -> Option<Elsewhere> {
    Some(Elsewhere {
        path: written_paths(t, std::slice::from_ref(file)).pop()?,
        size: file.size,
        at: now,
        loading: t.progress < 1.0,
        ..Default::default()
    })
}

/// What a torrent's files say about whether Anibeam can play it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoCheck {
    /// The client does not know the files yet: a magnet still fetching its
    /// metadata lists none.
    Unknown,
    Plays,
    NoVideo,
}

/// Whether any file of the torrent is a video, once the client knows them.
pub fn video_check(t: &Torrent, files: &[TorrentFile]) -> VideoCheck {
    if files.is_empty()
        || t.state.eq_ignore_ascii_case("metaDL")
        || t.state.eq_ignore_ascii_case("forcedMetaDL")
    {
        return VideoCheck::Unknown;
    }
    if files.iter().any(|f| is_video(&f.name)) {
        VideoCheck::Plays
    } else {
        VideoCheck::NoVideo
    }
}

/// The old files to trash: those the library listed, minus any path the new
/// torrent wrote.
pub fn old_to_trash(old: &[String], written: &[String]) -> Vec<String> {
    old.iter()
        .filter(|p| !written.iter().any(|w| same_file(p, w)))
        .cloned()
        .collect()
}

/// Two paths name one file: the same text once tidied, or the same device
/// and inode on disk (a symlinked library source, a hard link). A path that
/// cannot be read on disk is judged by its text alone.
pub(crate) fn same_file(a: &str, b: &str) -> bool {
    if Path::new(a) == Path::new(b) {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(a), std::fs::metadata(b)) {
            (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
            _ => false,
        }
    }
    // Windows: a symlink resolves to the same real path; hard links do not.
    #[cfg(not(unix))]
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

// The old torrents ------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Every file of the torrent was trashed: it leaves the client.
    Remove { hash: String },
    /// Some files were: they are set to "do not download".
    Skip { hash: String, ids: Vec<usize> },
}

/// What to do to the torrents that carried the trashed files. A torrent in
/// `keep` (the new ones) is never touched, and one whose files are not
/// all known stays as it is.
pub fn plan_old(
    trashed: &[PathBuf],
    torrents: &[(Torrent, Vec<TorrentFile>)],
    keep: &HashSet<String>,
) -> Vec<Effect> {
    let mut out = Vec::new();
    for (t, files) in torrents {
        if keep.contains(&t.hash.to_lowercase()) {
            continue;
        }
        let paths: Vec<PathBuf> = written_paths(t, files)
            .into_iter()
            .map(PathBuf::from)
            .collect();
        let hit: Vec<usize> = paths
            .iter()
            .enumerate()
            .filter(|(_, p)| trashed.contains(p))
            .map(|(i, _)| i)
            .collect();
        if hit.is_empty() {
            continue;
        }
        if hit.len() == paths.len() {
            out.push(Effect::Remove {
                hash: t.hash.clone(),
            });
        } else if !files.is_empty() {
            out.push(Effect::Skip {
                hash: t.hash.clone(),
                ids: hit,
            });
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum CancelPlan {
    /// Leave it alone.
    Nothing,
    /// Every episode it fetches is being replaced: it goes, with what it wrote.
    Whole,
    /// It also fetches other episodes: only these files stop.
    Skip(Vec<usize>),
}

/// How an unfinished torrent gives way to a replacement of `replace`. A
/// finished torrent is a file to replace, not a download to stop, and so is
/// a finished file inside an unfinished batch: the batch goes whole only
/// when none of its files is done. A file whose episode cannot be read
/// counts as one that is not being replaced.
pub fn cancel_plan(replace: &BTreeSet<u32>, t: &Torrent, files: &[TorrentFile]) -> CancelPlan {
    if t.progress >= 1.0 || replace.is_empty() {
        return CancelPlan::Nothing;
    }
    if files.len() <= 1 {
        let name = files.first().map(|f| f.name.as_str()).unwrap_or(&t.name);
        let ep = episode_of(name).or_else(|| episode_of(&t.name));
        return match ep {
            Some(e) if replace.contains(&e) => CancelPlan::Whole,
            _ => CancelPlan::Nothing,
        };
    }
    let wanted: Vec<(usize, Option<u32>)> = files
        .iter()
        .enumerate()
        .filter(|(_, f)| f.priority > 0)
        .map(|(i, f)| (i, episode_of(&f.name)))
        .collect();
    // Whole only while nothing of it is finished: a done episode is a playable file, which
    // goes to the trash once its replacement finishes, never before
    if !wanted.is_empty()
        && wanted
            .iter()
            .all(|(i, e)| files[*i].progress < 1.0 && e.is_some_and(|e| replace.contains(&e)))
    {
        return CancelPlan::Whole;
    }
    let skip: Vec<usize> = wanted
        .iter()
        .filter(|(i, e)| files[*i].progress < 1.0 && e.is_some_and(|e| replace.contains(&e)))
        .map(|(i, _)| *i)
        .collect();
    if skip.is_empty() {
        CancelPlan::Nothing
    } else {
        CancelPlan::Skip(skip)
    }
}

// The library -------------------------------------------------------------------

/// The library's files for one episode of a series, and when each was modified.
fn old_files(
    c: &rusqlite::Connection,
    series: u64,
    episode: u32,
) -> Result<BTreeMap<String, i64>, CoreError> {
    let mut stmt = c.prepare(
        "SELECT path, mtime FROM files WHERE series_id = ?1 AND kind = 'episode' AND number = ?2",
    )?;
    let rows = stmt.query_map(params![series as i64, episode as f64], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The library's files of `episode` and `size` in any series: a client on another machine
/// names the show's folder its own way.
pub(crate) fn files_of_size(
    c: &rusqlite::Connection,
    episode: u32,
    size: u64,
) -> Result<Vec<String>, CoreError> {
    let mut stmt = c.prepare_cached(
        "SELECT path FROM files WHERE kind = 'episode' AND number = ?1 AND size = ?2 ORDER BY path",
    )?;
    let rows = stmt.query_map(params![episode as f64, size as i64], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(crate) fn library_sources(c: &rusqlite::Connection) -> Result<Vec<String>, CoreError> {
    let mut stmt = c.prepare("SELECT path FROM sources")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Which of the entry's old files the library still lists as that episode, in any series: one
/// that a replacement before it brought can be in a folder of its own.
pub(crate) fn still_listed(
    c: &rusqlite::Connection,
    entry: &Replacement,
) -> Result<Vec<String>, CoreError> {
    let mut stmt = c.prepare_cached(
        "SELECT 1 FROM files WHERE path = ?1 AND kind = 'episode' AND number = ?2",
    )?;
    let mut out = Vec::new();
    for path in &entry.old {
        if stmt.exists(params![path, entry.episode as f64])? {
            out.push(path.clone());
        }
    }
    Ok(out)
}

/// What to trash for one replacement, out of the old files the library still lists: only
/// paths that the new torrent did not write and that are plain files. Reads the disk, so
/// never inside a store read.
pub fn trash_candidates(old: &[String], written: &[String]) -> Vec<String> {
    old_to_trash(old, written)
        .into_iter()
        .filter(|p| {
            std::fs::symlink_metadata(p)
                .map(|m| m.is_file())
                .unwrap_or(false)
        })
        .collect()
}

// Storage ----------------------------------------------------------------------

pub(crate) fn load(services: &Services) -> Result<Vec<Followup>, CoreError> {
    services
        .store
        .read(|c| Ok(settings::get::<Vec<Followup>>(c, FOLLOWUPS)?.unwrap_or_default()))
}

/// What a tick changed, by id: `None` is a followup it retired.
fn diff(before: &[Followup], after: &[Followup]) -> HashMap<u64, Option<Followup>> {
    let mut changes = HashMap::new();
    for b in before {
        match after.iter().find(|a| a.id == b.id) {
            None => {
                changes.insert(b.id, None);
            }
            Some(a) if a != b => {
                changes.insert(b.id, Some(a.clone()));
            }
            _ => {}
        }
    }
    changes
}

/// The stored followups with a tick's changes applied by id: one added
/// while the tick ran is kept as it is.
fn merge(cur: Vec<Followup>, changes: &HashMap<u64, Option<Followup>>) -> Vec<Followup> {
    cur.into_iter()
        .filter_map(|f| match changes.get(&f.id) {
            None => Some(f),
            Some(None) => None,
            Some(Some(new)) => Some(new.clone()),
        })
        .collect()
}

pub(crate) fn save_changes(
    services: &Services,
    before: &[Followup],
    after: &[Followup],
) -> Result<(), CoreError> {
    let changes = diff(before, after);
    if changes.is_empty() {
        return Ok(());
    }
    services.store.write(move |c| {
        let cur = settings::get::<Vec<Followup>>(c, FOLLOWUPS)?.unwrap_or_default();
        settings::set(c, FOLLOWUPS, &merge(cur, &changes))
    })
}

// Asking for a download -------------------------------------------------------------

/// The followups a download asks for: one per item that is to be read in
/// order or that replaces episodes. The old files are read from the
/// library here, before anything is added, and an item index that is not
/// one of the items is refused.
pub fn prepare(
    store: &Store,
    items: &[Release],
    options: &DownloadOptions,
) -> Result<Vec<Followup>, CoreError> {
    let mut replace: HashMap<usize, Vec<u32>> = HashMap::new();
    for r in &options.replace {
        if r.item as usize >= items.len() {
            return Err(CoreError::invalid(
                "options",
                anibeam_contract::i18n::tr(
                    "core-downloads-replace-bad-item",
                    &[("item", r.item.into()), ("count", items.len().into())],
                ),
            ));
        }
        replace
            .entry(r.item as usize)
            .or_default()
            .extend(r.episodes.iter().copied());
    }
    let now = now_secs();
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let mut episodes = replace.remove(&i).unwrap_or_default();
        episodes.sort_unstable();
        episodes.dedup();
        let mut entries = Vec::new();
        if let Some(series) = options.series {
            for e in episodes {
                let modified = store.read(|c| old_files(c, series, e))?;
                if !modified.is_empty() {
                    entries.push(Replacement {
                        episode: e,
                        old: modified.keys().cloned().collect(),
                        modified,
                        elsewhere: None,
                    });
                }
            }
        }
        if !options.sequential && entries.is_empty() && !options.needs_video {
            continue;
        }
        out.push(Followup {
            id: 0,
            created_at: now,
            title: item.title.clone(),
            magnet: magnet::hash(&item.link).unwrap_or_default(),
            hash: String::new(),
            sequential: options.sequential,
            series: options.series,
            replace: entries,
            needs_video: options.needs_video,
        });
    }
    Ok(out)
}

/// The followup that checks a film for a video file (`DownloadMovie` with
/// `needs_video`): found by the magnet's hash, else by the hash the client
/// gave back. None when neither names the torrent, which then goes
/// unchecked.
pub fn video_followup(link: &str, added: &AddedTorrents) -> Option<Followup> {
    let magnet = magnet::hash(link)
        .or_else(|| added.hashes.first().map(|h| h.trim().to_lowercase()))
        .filter(|h| !h.is_empty())?;
    Some(Followup {
        id: 0,
        created_at: now_secs(),
        title: magnet::name(link).unwrap_or_default(),
        magnet,
        hash: String::new(),
        sequential: false,
        series: None,
        replace: Vec::new(),
        needs_video: true,
    })
}

/// The episode of the followup `id` was just replaced by `new`, the files of its new one here
/// (none when a client on this machine wrote them). A replacement asked for before it waits
/// for nothing the person still wants, and one asked for after it has `new` to replace too,
/// or is done when the same file is what it waits for.
pub(crate) fn pass_on(
    fus: &mut [Followup],
    id: u64,
    series: u64,
    done: &Replacement,
    new: &[String],
) {
    for f in fus.iter_mut().filter(|f| f.series == Some(series)) {
        let before = f.id < id;
        f.replace.retain_mut(|r| {
            if f.id == id || r.episode != done.episode {
                return true;
            }
            if before {
                return r.elsewhere.is_none();
            }
            let size = |r: &Replacement| r.elsewhere.as_ref().map(|e| e.size);
            if !new.is_empty() && size(r).is_some() && size(r) == size(done) {
                return false;
            }
            let more = new.iter().filter(|p| !r.old.contains(p));
            let more: Vec<String> = more.cloned().collect();
            r.old.extend(more);
            true
        });
    }
}

/// A line for the job's message: what the download will also do. `here` is whether the client
/// saves on this machine.
pub fn describe(options: &DownloadOptions, followups: &[Followup], here: bool) -> String {
    let mut bits = Vec::new();
    if options.sequential {
        bits.push("in order".to_string());
    }
    let n: usize = followups.iter().map(|f| f.replace.len()).sum();
    if n > 0 {
        bits.push(format!(
            "replacing {n} {} once the new files {}",
            anibeam_foundation::words::pick(n, "episode", "episodes"),
            if here {
                "finish"
            } else {
                "are in the library here"
            }
        ));
    }
    if bits.is_empty() {
        String::new()
    } else {
        format!(", {}", bits.join(", "))
    }
}

/// After the torrents were added: save the followups and where the releases
/// came from, stop the torrents being replaced, and keep reading the client
/// for a while so a followup binds without waiting for the page. Failures
/// are logged; the add already happened and must not read as failed.
pub async fn after_add(
    downloads: &Arc<Downloads>,
    client: &Arc<QbtClient>,
    items: &[Release],
    options: &DownloadOptions,
    followups: Vec<Followup>,
) {
    let now = now_secs();
    let sources: Vec<Source> = if options.provider.trim().is_empty() {
        Vec::new()
    } else {
        items
            .iter()
            .map(|i| Source {
                key: title_key(&i.title),
                endpoint: options.provider.trim().to_string(),
                at: now,
            })
            .collect()
    };
    let new_hashes: HashSet<String> = followups
        .iter()
        .filter(|f| !f.magnet.is_empty())
        .map(|f| f.magnet.clone())
        .collect();
    let saved = downloads.services.store.write_async(move |c| {
        let mut cur = settings::get::<Vec<Followup>>(c, FOLLOWUPS)?.unwrap_or_default();
        let mut next = cur.iter().map(|f| f.id).max().unwrap_or(0);
        let mut ids = Vec::new();
        for mut f in followups {
            next += 1;
            f.id = next;
            ids.push(next);
            cur.push(f);
        }
        settings::set(c, FOLLOWUPS, &cur)?;
        if !sources.is_empty() {
            let mut all = settings::get::<Vec<Source>>(c, SOURCES)?.unwrap_or_default();
            all.retain(|s| !sources.iter().any(|n| n.key == s.key));
            all.extend(sources);
            let over = all.len().saturating_sub(MAX_SOURCES);
            all.drain(..over);
            settings::set(c, SOURCES, &all)?;
        }
        Ok(ids)
    });
    let ours = match saved.await {
        Ok(ids) => ids,
        Err(e) => {
            tracing::warn!("download followups not saved: {e}");
            return;
        }
    };
    let replacing: BTreeSet<u32> = options
        .replace
        .iter()
        .flat_map(|r| r.episodes.iter().copied())
        .collect();
    if !options.cancel.is_empty() && !replacing.is_empty() {
        cancel_in_flight(
            &downloads.services,
            client,
            &options.cancel,
            &replacing,
            &new_hashes,
        )
        .await;
    }
    let (downloads, client) = (downloads.clone(), client.clone());
    let wants_ticks = options.sequential || !replacing.is_empty() || options.needs_video;
    if wants_ticks && !ours.is_empty() {
        let needs_video = options.needs_video;
        let handle = downloads.services.handle.clone();
        handle.spawn(async move {
            // The client may take a moment to list a torrent it was just given, and a
            // magnet fetches its file list from peers first, which can take hours on a
            // release few people seed; the page's own reads tick too while it is open
            let mut round = 0;
            while let Some(wait) = burst_wait(round, needs_video) {
                round += 1;
                tokio::time::sleep(wait).await;
                match client.torrents().await {
                    Ok(torrents) => {
                        tick(&downloads, &client, &torrents).await;
                    }
                    Err(e) => tracing::debug!("followup read failed: {e}"),
                }
                match load(&downloads.services) {
                    Ok(f) if settled(&f, &ours) => break,
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        });
    }
}

/// How long the reads after an add wait before read `round`, or None once they stop: every
/// 3 s for 45 s, and for a download still to be checked for a video, every 3 s for two
/// minutes and then every 30 s for six hours more.
pub fn burst_wait(round: u32, needs_video: bool) -> Option<Duration> {
    match (round, needs_video) {
        (0..15, _) | (15..40, true) => Some(Duration::from_secs(3)),
        (40..760, true) => Some(Duration::from_secs(30)),
        _ => None,
    }
}

/// Whether the followups an add made (`ours`, by id) need no more reads: each is bound to
/// its torrent and checked for a video, or gone (done, or dropped by a tick).
pub fn settled(all: &[Followup], ours: &[u64]) -> bool {
    all.iter()
        .filter(|f| ours.contains(&f.id))
        .all(|f| !f.hash.is_empty() && !f.needs_video)
}

/// Stops the unfinished torrents the new ones stand in for, as far as
/// `cancel_plan` allows.
async fn cancel_in_flight(
    services: &Services,
    client: &QbtClient,
    hashes: &[String],
    replacing: &BTreeSet<u32>,
    keep: &HashSet<String>,
) {
    let wanted: Vec<String> = hashes
        .iter()
        .map(|h| h.trim().to_lowercase())
        .filter(|h| !h.is_empty() && !keep.contains(h))
        .collect();
    let known = match client.torrents_named(&wanted).await {
        Ok(k) => k,
        Err(e) => {
            tracing::warn!("torrents to cancel not read: {e}");
            return;
        }
    };
    for t in known {
        let files = client.files(&t.hash).await.unwrap_or_default();
        let plan = cancel_plan(replacing, &t, &files);
        let done = match &plan {
            CancelPlan::Nothing => continue,
            CancelPlan::Skip(ids) => client
                .set_file_priority(&t.hash, ids, 0)
                .await
                .map(|_| format!("Skipped {} in {}", plural_files(ids.len()), t.name)),
            CancelPlan::Whole => cancel_whole(services, client, &t).await,
        };
        match done {
            Ok(msg) => {
                services.bus.info(Stage::Downloads, msg, EventBody::Notice);
            }
            Err(e) => tracing::warn!("{} not cancelled: {e}", t.name),
        }
    }
}

fn plural_files(n: usize) -> String {
    if n == 1 {
        "1 file".to_string()
    } else {
        format!("{n} files")
    }
}

/// Takes the torrent out of the client and what it wrote to the trash. The
/// trash targets are checked first; if they are refused the torrent stays. A
/// client on another machine deletes its files itself.
async fn cancel_whole(
    services: &Services,
    client: &QbtClient,
    t: &Torrent,
) -> Result<String, CoreError> {
    let name = if t.name.is_empty() {
        "a download"
    } else {
        &t.name
    };
    if !crate::settings::files_here(&crate::settings::read(services)?) {
        client.delete(std::slice::from_ref(&t.hash), true).await?;
        return Ok(format!(
            "Cancelled {name}, its files deleted on the torrent client"
        ));
    }
    let sources = services.store.read(library_sources)?;
    let home = std::env::home_dir();
    let targets = trash::targets(
        &[trash::Candidate::Torrent {
            content: t.content_path.clone(),
            save_path: t.save_path.clone(),
        }],
        &sources,
        home.as_deref(),
    )?;
    client.delete(std::slice::from_ref(&t.hash), false).await?;
    let n = targets.len();
    if !targets.is_empty() {
        tokio::task::spawn_blocking(move || trash::move_to_trash(&targets))
            .await
            .map_err(|e| CoreError::Internal {
                message: format!("trash: {e}"),
            })??;
    }
    Ok(format!("Cancelled {name}, {n} {}", trash::WHERE))
}

// The tick ---------------------------------------------------------------------

/// One pass over the stored followups against a fresh torrent read. True when the client is
/// still moving a finished file, so the torrents are read again soon.
pub async fn tick(downloads: &Arc<Downloads>, client: &QbtClient, torrents: &[Torrent]) -> bool {
    let services: &Services = &downloads.services;
    let _one = TICK.lock().await;
    let before = match load(services) {
        Ok(f) if !f.is_empty() => f,
        Ok(_) => return false,
        Err(e) => {
            tracing::warn!("download followups not read: {e}");
            return false;
        }
    };
    let mut fus = before.clone();
    let now = now_secs();
    bind(&mut fus, torrents, now);
    // A client on another machine finished a file in this pass
    let mut finished_there = false;
    let mut moving = false;
    let mut replaced = Vec::new();
    let mut live: HashSet<String> = torrents.iter().map(|t| t.hash.to_lowercase()).collect();
    let new_hashes: HashSet<String> = fus
        .iter()
        .filter(|f| !f.hash.is_empty())
        .map(|f| f.hash.clone())
        .collect();
    for f in fus.iter_mut() {
        if f.hash.is_empty() {
            continue;
        }
        let Some(t) = torrents
            .iter()
            .find(|t| t.hash.eq_ignore_ascii_case(&f.hash))
        else {
            continue;
        };
        if f.sequential {
            match client
                .set_sequential(std::slice::from_ref(&t.hash), true)
                .await
            {
                Ok(()) => f.sequential = false,
                Err(e) => tracing::warn!("{} not set to download in order: {e}", t.name),
            }
        }
        if f.needs_video {
            let files = if t.files.is_empty() {
                client.files(&t.hash).await.unwrap_or_default()
            } else {
                t.files.clone()
            };
            match video_check(t, &files) {
                VideoCheck::Unknown => {}
                VideoCheck::Plays => f.needs_video = false,
                VideoCheck::NoVideo => {
                    f.needs_video = false;
                    no_video(services, client, t).await;
                }
            }
        }
        if t.progress >= 1.0 {
            finished_there |= f.torrent_done(now);
        }
        if f.replace.iter().all(|r| r.elsewhere.is_some()) {
            continue;
        }
        let files = if t.files.is_empty() {
            client.files(&t.hash).await.unwrap_or_default()
        } else {
            t.files.clone()
        };
        let written = written_paths(t, &files);
        let mut waiting = Vec::new();
        for mut entry in std::mem::take(&mut f.replace) {
            if entry.elsewhere.is_some() || !episode_ready(entry.episode, t, &files) {
                waiting.push(entry);
                continue;
            }
            let set = crate::settings::read(services).ok();
            if !set.as_ref().is_some_and(crate::settings::files_here) {
                // Done, and still to leave the client's folder for unfinished ones
                let whole = t.progress >= 1.0;
                let apart = outside_its_folder(t) && (!whole || now - t.completion_on < MOVE_SECS);
                let soon = files.is_empty() || t.state.eq_ignore_ascii_case("moving");
                if apart || soon {
                    moving |= soon || whole;
                    waiting.push(entry);
                    continue;
                }
                let Some(file) = file_of(&entry, &files) else {
                    let why = "which file is its new one is in doubt";
                    say_not_replaced(services, entry.episode, why);
                    continue;
                };
                // A sample or another season's is done before it
                if file.progress < 1.0 {
                    waiting.push(entry);
                    continue;
                }
                entry.elsewhere = finished_elsewhere(t, file, now);
                if let Some(there) = &mut entry.elsewhere {
                    let (episode, size) = (entry.episode, there.size);
                    let others = services
                        .store
                        .read(move |c| files_of_size(c, episode, size));
                    match others {
                        Ok(others) => there.others = others,
                        Err(e) => {
                            tracing::warn!("files like the new one not read: {e}");
                            entry.elsewhere = None;
                            waiting.push(entry);
                            continue;
                        }
                    }
                    if let Some(set) = &set {
                        there.client = client_name(set);
                        there.client_id = set.active_client.clone();
                    }
                }
                finished_there |= entry.elsewhere.is_some();
                waiting.push(entry);
                continue;
            }
            // Ready: done with this entry whatever comes of it
            if let Some(series) = f.series {
                replace_or_say(
                    services,
                    Some((client, torrents)),
                    &entry,
                    &written,
                    &new_hashes,
                )
                .await;
                replaced.push((f.id, series, entry));
            }
        }
        f.replace = waiting;
    }
    for (id, series, entry) in &replaced {
        pass_on(&mut fus, *id, *series, entry, &[]);
    }
    // `torrents` may have been read before another tick bound a followup, so one it misses is
    // asked for again before it counts as removed
    let missing: Vec<String> = fus
        .iter()
        // One that waits for no more than its file asks nothing of the torrent
        .filter(|f| !f.only_waits() || f.loading())
        .map(|f| f.hash.to_lowercase())
        .filter(|h| !h.is_empty() && !live.contains(h))
        .collect();
    match client.torrents_named(&missing).await {
        Ok(found) => live.extend(found.iter().map(|t| t.hash.to_lowercase())),
        Err(e) => {
            tracing::debug!("followup torrents not read again: {e}");
            live.extend(missing);
        }
    }
    for f in fus.iter_mut() {
        if !f.hash.is_empty() && !live.contains(&f.hash.to_lowercase()) {
            finished_there |= f.torrent_gone(now);
        }
    }
    fus.retain(|f| {
        if f.is_done() || f.is_expired(now) {
            return false;
        }
        if f.hash.is_empty() {
            let limit = if f.magnet.is_empty() {
                UNBOUND_AGE_SECS
            } else {
                MAGNET_AGE_SECS
            };
            return now - f.created_at <= limit;
        }
        true
    });
    if let Err(e) = save_changes(services, &before, &fus) {
        tracing::warn!("download followups not saved: {e}");
    }
    if finished_there {
        crate::arrivals::look(downloads);
    }
    moving
}

/// The name of the client in use, as the person gave it.
fn client_name(s: &DownloadSettings) -> String {
    let saved = s.saved_clients.iter().find(|c| c.id == s.active_client);
    saved
        .map(|c| c.name.clone())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| TorrentClient::Qbittorrent.as_str().to_string())
}

/// The torrents left the client with their files: nothing comes of what was asked of them.
pub(crate) async fn forget(services: &Services, hashes: &[String]) {
    let gone: Vec<String> = hashes.iter().map(|h| h.trim().to_lowercase()).collect();
    let forgotten = services.store.write_async(move |c| {
        let mut cur = settings::get::<Vec<Followup>>(c, FOLLOWUPS)?.unwrap_or_default();
        let had = cur.len();
        cur.retain(|f| f.hash.is_empty() || !gone.contains(&f.hash.to_lowercase()));
        if cur.len() < had {
            settings::set(c, FOLLOWUPS, &cur)?;
        }
        Ok(())
    });
    if let Err(e) = forgotten.await {
        tracing::warn!("download followups not dropped: {e}");
    }
}

/// A torrent with no video in it: says so, and moves it to the person's
/// Downloads folder when the client keeps its files on this machine. A
/// client elsewhere keeps it where it is, since its paths are its own.
async fn no_video(services: &Services, client: &QbtClient, t: &Torrent) {
    let name = if t.name.trim().is_empty() {
        t.hash.clone()
    } else {
        t.name.clone()
    };
    let here = crate::settings::read(services).is_ok_and(|s| crate::settings::files_here(&s));
    let target = here
        .then(|| crate::home::AnirssHome::of(&services.paths).downloads_dir())
        .flatten();
    let moved = match &target {
        Some(dir) => {
            let folder = dir.to_string_lossy().into_owned();
            let _ = std::fs::create_dir_all(dir);
            let already = Path::new(t.save_path.trim_end_matches(['/', '\\'])) == dir.as_path();
            if already {
                Some(folder)
            } else {
                match client
                    .set_location(std::slice::from_ref(&t.hash), &folder)
                    .await
                {
                    Ok(()) => Some(folder),
                    Err(e) => {
                        tracing::warn!("{name} not moved to {folder}: {e}");
                        None
                    }
                }
            }
        }
        None => None,
    };
    match moved {
        Some(folder) => services.bus.say(
            Level::Warn,
            Stage::Downloads,
            anibeam_contract::words!(
                "core-downloads-no-video-moved",
                name = name.as_str(),
                folder = folder.as_str()
            ),
            format!("{name} has no video in it, so Anibeam cannot play it; moved to {folder}"),
            EventBody::Notice,
        ),
        None => services.bus.say(
            Level::Warn,
            Stage::Downloads,
            anibeam_contract::words!("core-downloads-no-video", name = name.as_str()),
            format!("{name} has no video in it, so Anibeam cannot play it"),
            EventBody::Notice,
        ),
    };
}

/// `replace_episode`, a failure said to the person.
pub(crate) async fn replace_or_say(
    services: &Services,
    client: Option<(&QbtClient, &[Torrent])>,
    entry: &Replacement,
    written: &[String],
    new_hashes: &HashSet<String>,
) {
    if let Err(e) = replace_episode(services, client, entry, written, new_hashes).await {
        say_not_replaced(services, entry.episode, &e.to_string());
    }
}

fn say_not_replaced(services: &Services, episode: u32, why: &str) {
    tracing::warn!("episode {episode} not replaced: {why}");
    services.bus.say(
        Level::Warn,
        Stage::Downloads,
        anibeam_contract::words!("core-downloads-not-replaced", episode = episode),
        format!("Episode {episode} was not replaced: {why}"),
        EventBody::Notice,
    );
}

/// Trashes the old files of one episode and tidies the old torrents. `written` is where the
/// new file is on this machine, and `client` the torrent client and its torrents while their
/// paths are this machine's.
async fn replace_episode(
    services: &Services,
    client: Option<(&QbtClient, &[Torrent])>,
    entry: &Replacement,
    written: &[String],
    new_hashes: &HashSet<String>,
) -> Result<(), CoreError> {
    let entry_c = entry.clone();
    let (old, sources) = services
        .store
        .read(move |c| Ok((still_listed(c, &entry_c)?, library_sources(c)?)))?;
    let written_c = written.to_vec();
    let targets = tokio::task::spawn_blocking(move || {
        let cands: Vec<trash::Candidate> = trash_candidates(&old, &written_c)
            .into_iter()
            .map(|path| trash::Candidate::Series { path })
            .collect();
        if cands.is_empty() {
            return Ok(Vec::new());
        }
        let home = std::env::home_dir();
        let targets = trash::targets(&cands, &sources, home.as_deref())?;
        trash::move_to_trash(&targets)?;
        Ok::<_, CoreError>(targets)
    })
    .await
    .map_err(|e| CoreError::Internal {
        message: format!("trash: {e}"),
    })??;
    if targets.is_empty() {
        return Ok(());
    }
    services.bus.say(
        Level::Info,
        Stage::Downloads,
        anibeam_contract::words!("core-downloads-replaced", episode = entry.episode),
        format!(
            "Replaced episode {}: {} {}",
            entry.episode,
            plural_files(targets.len()),
            trash::WHERE
        ),
        EventBody::Notice,
    );
    let Some((client, torrents)) = client else {
        return Ok(());
    };
    // The torrents that carried those files
    let mut carriers = Vec::new();
    for t in torrents {
        if new_hashes.contains(&t.hash.to_lowercase()) {
            continue;
        }
        let content = Path::new(&t.content_path);
        if !t.content_path.is_empty() && targets.iter().any(|p| p.starts_with(content)) {
            let files = client.files(&t.hash).await.unwrap_or_default();
            carriers.push((t.clone(), files));
        }
    }
    for effect in plan_old(&targets, &carriers, new_hashes) {
        let outcome = match &effect {
            Effect::Remove { hash } => client.delete(std::slice::from_ref(hash), false).await,
            Effect::Skip { hash, ids } => client.set_file_priority(hash, ids, 0).await,
        };
        if let Err(e) = outcome {
            tracing::warn!("old torrent not tidied: {e}");
        }
    }
    Ok(())
}

// Reading ------------------------------------------------------------------------

/// Fills what the torrents' names and the saved sources say: the group and
/// resolution of the release, and the endpoint it was picked on.
pub fn annotate(services: &Services, torrents: &mut [Torrent]) {
    let sources: HashMap<String, String> = services
        .store
        .read(|c| Ok(settings::get::<Vec<Source>>(c, SOURCES)?.unwrap_or_default()))
        .unwrap_or_default()
        .into_iter()
        .map(|s| (s.key, s.endpoint))
        .collect();
    for t in torrents.iter_mut() {
        let f = read_name(&t.name);
        t.group = f.group;
        t.resolution = f.resolution;
        if !sources.is_empty()
            && let Some(e) = sources.get(&title_key(&t.name))
        {
            t.provider = e.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qbt::tests_torrent;
    use anibeam_foundation::store::Store;

    fn torrent(hash: &str, name: &str, added_on: i64) -> Torrent {
        let mut t = tests_torrent();
        t.hash = hash.into();
        t.name = name.into();
        t.added_on = added_on;
        t
    }

    fn file(name: &str, progress: f64, priority: i64) -> TorrentFile {
        TorrentFile {
            name: name.into(),
            size: 100,
            progress,
            priority,
            episode: None,
        }
    }

    fn followup(title: &str, created_at: i64) -> Followup {
        Followup {
            id: 1,
            created_at,
            title: title.into(),
            magnet: String::new(),
            hash: String::new(),
            sequential: false,
            series: Some(1),
            replace: Vec::new(),
            needs_video: false,
        }
    }

    /// A device that waits for the list gets it while a pass runs, instead of giving up on
    /// a client that is fine (#1978).
    #[test]
    fn a_read_for_another_device_waits_for_no_pass() {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = crate::testing::Teams::open(dir.path(), http.clone());
        let settings = DownloadSettings {
            torrent_client: TorrentClient::Qbittorrent,
            torrent_mode: TorrentMode::Existing,
            torrent_url: "http://localhost:9090".into(),
            torrent_username: "me".into(),
            has_torrent_password: false,
            saved_clients: Vec::new(),
            active_client: String::new(),
            prune_finished_feeds: true,
            rolling: Default::default(),
            seed_rooms: false,
        };
        crate::set_settings(&teams.downloads, settings, Some("pw")).unwrap();
        for _ in 0..2 {
            http.push_for("torrents/info", 200, "[]");
            http.push_for("transfer/info", 200, "{}");
        }
        teams.services.handle.block_on(async {
            let _running = TICK.lock().await;
            let soon = std::time::Duration::from_secs(1);
            let read =
                |tend| tokio::time::timeout(soon, crate::read_torrents(&teams.downloads, tend));
            assert!(read(true).await.is_err(), "the page's own read tends");
            let now = read(false).await.expect("no wait").expect("the list");
            assert!(now.torrents.is_empty());
        });
        teams.shutdown();
    }

    #[test]
    fn a_name_matches_its_title_through_extension_and_punctuation() {
        let title = "[Lumen] Kino no Tabi - 03 (1080p) [ABCD1234].mkv";
        assert!(names_match(
            "[Lumen] Kino no Tabi - 03 (1080p) [ABCD1234]",
            title
        ));
        assert!(names_match(
            "[Lumen]_Kino_no_Tabi_-_03_(1080p)_[ABCD1234].mkv",
            title
        ));
        assert!(!names_match(
            "[Lumen] Kino no Tabi - 04 (1080p) [ABCD1234]",
            title
        ));
        assert!(!names_match("", title));
        // Containment needs a long name: "a" is in everything
        assert!(!names_match("Kino", title));
        assert!(names_match(&format!("{title} extra"), title));
    }

    #[test]
    fn binding_takes_the_earliest_new_torrent_with_the_name_and_never_twice() {
        let title = "[Kumo-Subs] Show - 03 [1080p][Multiple Subtitle]";
        let mut fus = vec![followup(title, 1000), {
            let mut f = followup(title, 1000);
            f.id = 2;
            f
        }];
        let ts = vec![
            torrent("old", title, 100),
            torrent("a", title, 1010),
            torrent("b", title, 1020),
            torrent("c", "something else entirely", 1030),
        ];
        assert!(bind(&mut fus, &ts, 1000));
        assert_eq!(
            fus[0].hash, "a",
            "an older torrent of that name is not ours"
        );
        assert_eq!(fus[1].hash, "b", "each torrent binds once");
        assert!(!bind(&mut fus, &ts, 1000), "nothing left to bind");
    }

    #[test]
    fn a_magnet_binds_by_its_hash_once_listed_and_never_to_a_later_add() {
        let magnet = Followup {
            magnet: "aa".into(),
            ..followup("Example Show - 01", 1000)
        };
        let named = Followup {
            id: 2,
            ..followup("Example Show - 01", 1000)
        };
        let mut fus = vec![named, magnet];
        assert!(!bind(&mut fus, &[], 1010), "not listed yet");
        // The magnet's torrent is its own, even for a followup with the same title
        assert!(bind(
            &mut fus,
            &[torrent("AA", "Example Show - 01", 1010)],
            1010
        ));
        assert_eq!((fus[0].hash.as_str(), fus[1].hash.as_str()), ("", "aa"));

        fus[1].hash.clear();
        let later = 1000 + MAGNET_AGE_SECS + 1;
        assert!(!bind(
            &mut fus,
            &[torrent("aa", "Example Show - 01", later)],
            later
        ));
        // A client whose clock runs ahead, read within the hour
        assert!(bind(
            &mut fus,
            &[torrent("aa", "Example Show - 01", later)],
            1010
        ));
    }

    #[test]
    fn episodes_are_read_off_file_names() {
        assert_eq!(
            episode_of("Kino/[G] Kino no Tabi - 03 (1080p).mkv"),
            Some(3)
        );
        assert_eq!(episode_of("[G] Kino no Tabi (01-12) [Batch]"), None);
        assert_eq!(episode_of("[G] Kino no Tabi - 03.5 (1080p).mkv"), None);
        assert_eq!(episode_of("random.mkv"), None);
    }

    #[test]
    fn a_batch_episode_is_ready_when_its_own_file_is_done_and_wanted() {
        let t = torrent("h", "[G] Show (01-03)", 0);
        let files = vec![
            file("Show/[G] Show - 01 (1080p).mkv", 1.0, 1),
            file("Show/[G] Show - 02 (1080p).mkv", 0.4, 1),
            file("Show/[G] Show - 03 (1080p).mkv", 1.0, 0),
        ];
        assert!(episode_ready(1, &t, &files));
        assert!(!episode_ready(2, &t, &files), "still downloading");
        assert!(!episode_ready(3, &t, &files), "skipped files never count");
        assert!(!episode_ready(4, &t, &files), "not in the batch");
    }

    #[test]
    fn a_single_file_is_ready_only_when_the_torrent_is_whole_and_the_name_agrees() {
        let mut t = torrent("h", "[G] Show - 02 (1080p).mkv", 0);
        t.progress = 0.99;
        assert!(!episode_ready(2, &t, &[]));
        t.progress = 1.0;
        assert!(episode_ready(2, &t, &[]));
        assert!(episode_ready(
            2,
            &t,
            &[file("[G] Show - 02 (1080p).mkv", 1.0, 1)]
        ));
        assert!(!episode_ready(
            3,
            &t,
            &[file("[G] Show - 02 (1080p).mkv", 1.0, 1)]
        ));
    }

    #[test]
    fn an_old_torrent_whose_files_all_went_leaves_and_one_with_others_skips_them() {
        let mut single = torrent("single", "[G] Show - 02 (1080p).mkv", 0);
        single.save_path = "/dl".into();
        single.content_path = "/dl/[G] Show - 02 (1080p).mkv".into();
        let mut batch = torrent("batch", "[G] Show (01-03)", 0);
        batch.save_path = "/dl".into();
        batch.content_path = "/dl/Show".into();
        let batch_files = vec![
            file("Show/e01.mkv", 1.0, 1),
            file("Show/e02.mkv", 1.0, 1),
            file("Show/e03.mkv", 1.0, 1),
        ];
        let mut fresh = torrent("fresh", "[H] Show - 02", 0);
        fresh.save_path = "/dl".into();
        fresh.content_path = "/dl/[H] Show - 02.mkv".into();
        let trashed = vec![
            PathBuf::from("/dl/[G] Show - 02 (1080p).mkv"),
            PathBuf::from("/dl/Show/e02.mkv"),
            PathBuf::from("/dl/[H] Show - 02.mkv"),
        ];
        let pairs = vec![
            (single, Vec::new()),
            (batch, batch_files),
            (fresh, Vec::new()),
        ];
        let keep: HashSet<String> = ["fresh".to_string()].into();
        let plan = plan_old(&trashed, &pairs, &keep);
        assert_eq!(
            plan,
            vec![
                Effect::Remove {
                    hash: "single".into()
                },
                Effect::Skip {
                    hash: "batch".into(),
                    ids: vec![1]
                },
            ],
            "the new torrent is never touched, the batch only loses episode 2"
        );
    }

    fn eps(list: &[u32]) -> BTreeSet<u32> {
        list.iter().copied().collect()
    }

    #[test]
    #[cfg(unix)]
    fn the_new_file_is_never_old_whatever_path_reaches_it() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("media");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("e02.mkv"), b"x").unwrap();
        std::os::unix::fs::symlink(&real, dir.path().join("lib")).unwrap();
        let via_link = dir.path().join("lib/e02.mkv").display().to_string();
        let written = real.join("e02.mkv").display().to_string();
        assert!(
            old_to_trash(
                std::slice::from_ref(&via_link),
                std::slice::from_ref(&written)
            )
            .is_empty()
        );
        let doubled = written.replace("/media/", "/media//");
        assert!(old_to_trash(&[doubled], &[written]).is_empty());
    }

    #[test]
    fn cancelling_takes_a_torrent_only_when_every_episode_it_fetches_is_replaced() {
        let mut t = torrent("h", "[G] Show (01-03)", 0);
        t.progress = 0.3;
        let files = [
            file("S/e01.mkv", 1.0, 1),
            file("S/[G] Show - 02.mkv", 0.2, 1),
            file("S/[G] Show - 03.mkv", 0.0, 0),
        ];
        // Episodes 1 and 2 are fetched (3 is skipped) and both are replaced, but 1 is
        // already done: it stays on disk until its replacement finishes, only 2 stops
        assert_eq!(
            cancel_plan(
                &eps(&[1, 2]),
                &t,
                &[
                    file("S/[G] Show - 01.mkv", 1.0, 1),
                    files[1].clone(),
                    files[2].clone()
                ]
            ),
            CancelPlan::Skip(vec![1])
        );
        // Nothing of it done yet: the whole torrent gives way
        assert_eq!(
            cancel_plan(
                &eps(&[1, 2]),
                &t,
                &[
                    file("S/[G] Show - 01.mkv", 0.4, 1),
                    files[1].clone(),
                    files[2].clone()
                ]
            ),
            CancelPlan::Whole
        );
        // Replacing only 2: the rest of the batch goes on, file 2 stops
        let files = vec![
            file("S/[G] Show - 01.mkv", 1.0, 1),
            file("S/[G] Show - 02.mkv", 0.2, 1),
        ];
        assert_eq!(
            cancel_plan(&eps(&[2]), &t, &files),
            CancelPlan::Skip(vec![1])
        );
        // Nothing of it is being replaced
        assert_eq!(cancel_plan(&eps(&[7]), &t, &files), CancelPlan::Nothing);
        // A file whose episode cannot be read keeps the whole torrent
        let odd = vec![
            file("S/[G] Show - 02.mkv", 0.2, 1),
            file("S/extras.mkv", 0.2, 1),
        ];
        assert_eq!(cancel_plan(&eps(&[2]), &t, &odd), CancelPlan::Skip(vec![0]));
    }

    #[test]
    fn cancelling_a_single_episode_torrent_and_never_a_finished_one() {
        let mut t = torrent("h", "[G] Show - 05 (1080p).mkv", 0);
        t.progress = 0.5;
        assert_eq!(cancel_plan(&eps(&[5]), &t, &[]), CancelPlan::Whole);
        assert_eq!(cancel_plan(&eps(&[4]), &t, &[]), CancelPlan::Nothing);
        assert_eq!(cancel_plan(&eps(&[]), &t, &[]), CancelPlan::Nothing);
        t.progress = 1.0;
        assert_eq!(cancel_plan(&eps(&[5]), &t, &[]), CancelPlan::Nothing);
        // A name that says no episode is never cancelled
        let mut u = torrent("u", "Some Film (2020)", 0);
        u.progress = 0.1;
        assert_eq!(cancel_plan(&eps(&[1]), &u, &[]), CancelPlan::Nothing);
    }

    /// A library with one series, a file per episode, and an extra, in a
    /// real directory so the file checks run.
    fn library() -> (tempfile::TempDir, std::sync::Arc<Store>, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Anime");
        let show = root.join("Show");
        std::fs::create_dir_all(&show).unwrap();
        let store = Store::open(&dir.path().join("a.db")).unwrap();
        let mut paths = Vec::new();
        for n in 1..=3 {
            let p = show.join(format!("[Old] Show - 0{n}.mkv"));
            std::fs::write(&p, b"x").unwrap();
            paths.push(p.to_string_lossy().into_owned());
        }
        let extra = show.join("NCOP.mkv");
        std::fs::write(&extra, b"x").unwrap();
        paths.push(extra.to_string_lossy().into_owned());
        let (r, s, ps) = (
            root.to_string_lossy().into_owned(),
            show.to_string_lossy().into_owned(),
            paths.clone(),
        );
        store
            .write(move |c| {
                c.execute("INSERT INTO sources (id, path, added_at) VALUES (1, ?1, 0)", [&r])?;
                c.execute(
                    "INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES (1, 1, 'show', ?1, 'Show', 0)",
                    [&s],
                )?;
                for (i, p) in ps.iter().enumerate() {
                    let (kind, number): (&str, Option<f64>) =
                        if i < 3 { ("episode", Some(i as f64 + 1.0)) } else { ("extra", None) };
                    c.execute(
                        "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, seen_at) VALUES (1, ?1, 1, 0, ?2, ?3, 'l', 'k', 0)",
                        params![p, kind, number],
                    )?;
                }
                Ok(())
            })
            .unwrap();
        (dir, store, paths)
    }

    #[test]
    fn only_the_listed_episode_files_are_candidates() {
        let (_d, store, paths) = library();
        // The request names episode 2's file and, wrongly, an extra and a stranger
        let entry = Replacement {
            episode: 2,
            old: vec![paths[1].clone(), paths[3].clone(), "/etc/passwd".into()],
            ..Default::default()
        };
        let old = store.read(move |c| still_listed(c, &entry)).unwrap();
        let got = trash_candidates(&old, &[]);
        assert_eq!(
            got,
            vec![paths[1].clone()],
            "an extra and a stranger are not episode 2"
        );
    }

    fn finished(name: &str, progress: f64, priority: i64, size: u64) -> TorrentFile {
        TorrentFile {
            size,
            ..file(name, progress, priority)
        }
    }

    #[test]
    fn the_file_another_machine_finished_is_the_episodes_own_video() {
        let mut t = torrent("a", "[Kumo] Show (01-03)", 1);
        t.save_path = "/srv/TV".into();
        let files = [
            finished("Show/Show - 02.mkv", 1.0, 1, 900),
            finished("Show/Show - 02.ass", 1.0, 1, 9),
            finished("Show/Show - 03.mkv", 0.5, 1, 800),
        ];
        t.progress = 0.7;
        let two = finished_elsewhere(&t, &files[0], 7).unwrap();
        assert_eq!(
            (two.path.as_str(), two.size, two.at, two.loading),
            ("/srv/TV/Show/Show - 02.mkv", 900, 7, true)
        );
    }

    #[test]
    fn a_batch_names_the_new_file_or_leaves_it_in_doubt() {
        let of = |old: &[&str], names: &[&str]| {
            let files: Vec<TorrentFile> = names.iter().map(|n| file(n, 1.0, 1)).collect();
            let entry = Replacement {
                episode: 2,
                old: old.iter().map(|p| format!("/lib/{p}")).collect(),
                ..Default::default()
            };
            file_of(&entry, &files).map(|f| f.name.clone())
        };
        let plain = "Show/Show - 02.mkv";
        let first = "Show/Season 1/Show S01E02.mkv";
        let second = "Show/Season 2/Show - 02.mkv";
        let ova = "Show/OVA/Show - 02.mkv";
        let is = |got: Option<String>, want: &str| assert_eq!(got.as_deref(), Some(want));

        let beside = [
            "Show/Sample/show.s01e02.sample.mkv",
            "Show/show.s01e02-sample.mkv",
            "Show/Show OVA - 02.mkv",
            "Show/Extras/Show - 02.mkv",
            "Show/Show - 02.ass",
            "Show/Show - 03.mkv",
            plain,
        ];
        is(of(&[plain], &beside), plain);
        is(of(&[plain], &[ova, plain]), plain);
        is(of(&["Show OVA/Show - 02.mkv"], &[ova, plain]), ova);
        assert_eq!(of(&[plain], &[ova, "Show/Show - 03.mkv"]), None);

        is(of(&[first], &[first, second, ova]), first);
        is(of(&["Show/Season 2/02.mkv"], &[first, second]), second);
        assert_eq!(of(&["Show/Season 3/02.mkv"], &[first, second]), None);
        assert_eq!(of(&[first, second], &[first, second]), None);
        for old in [
            "Show II/Show II - 02.mkv",
            "Show II/Show II S01E02.mkv",
            "Show Final Season/Show - 02.mkv",
        ] {
            assert_eq!(of(&[old], &[first, second]), None, "{old}");
        }
        let sequel = "Show/Show II - 02.mkv";
        assert_eq!(of(&[sequel], &[plain, sequel]), None);
        is(of(&[sequel], &[sequel, "Show/Show II - 03.mkv"]), sequel);
    }

    fn elsewhere(at: i64) -> Option<Elsewhere> {
        Some(Elsewhere {
            path: "/srv/TV/Show - 02.mkv".into(),
            size: 900,
            at,
            ..Default::default()
        })
    }

    #[test]
    fn a_wait_starts_over_with_the_last_file_and_an_old_save_still_reads() {
        let old = r#"{"episode":2,"old":["/lib/a.mkv"]}"#;
        let entry: Replacement = serde_json::from_str(old).unwrap();
        assert_eq!(entry.elsewhere, None);
        let mut f = followup("Show", 0);
        f.replace = vec![entry];
        assert!(f.is_expired(MAX_AGE_SECS + 1));
        f.replace[0].elsewhere = elsewhere(MAX_AGE_SECS);
        assert!(!f.is_expired(MAX_AGE_SECS + 1));
    }

    /// With the client on another machine: a finished file still being moved there is not
    /// done, and a batch that leaves the client keeps waiting for the episodes it finished.
    #[test]
    fn what_another_machine_finished_outlives_its_torrent_and_a_move_is_waited_out() {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = crate::testing::Teams::open(dir.path(), http.clone());
        let store = &teams.services.store;
        let remote = DownloadSettings {
            torrent_client: TorrentClient::Qbittorrent,
            torrent_mode: TorrentMode::Existing,
            torrent_url: "http://192.0.2.10:8080".into(),
            torrent_username: "me".into(),
            has_torrent_password: false,
            saved_clients: Vec::new(),
            active_client: String::new(),
            prune_finished_feeds: true,
            rolling: Default::default(),
            seed_rooms: false,
        };
        crate::set_settings(&teams.downloads, remote, None).unwrap();
        let entry = |episode| Replacement {
            episode,
            old: vec![format!("/lib/{episode}.mkv")],
            ..Default::default()
        };
        let mut f = followup("[Kumo] Show (01-03)", now_secs());
        f.hash = "aa".into();
        f.replace = vec![entry(2), entry(3)];
        store
            .write(move |c| settings::set(c, FOLLOWUPS, &vec![f]))
            .unwrap();
        let client = QbtClient::new("http://192.0.2.10:8080", "me", "", http.clone());
        let mut t = torrent("aa", "[Kumo] Show (01-03)", now_secs());
        t.files = vec![
            finished("Show/Show - 02.mkv", 1.0, 1, 900),
            finished("Show/Show - 03.mkv", 0.5, 1, 800),
        ];
        let run = |list: Vec<Torrent>| {
            http.push_for("torrents/info", 200, "[]");
            teams
                .services
                .handle
                .block_on(tick(&teams.downloads, &client, &list))
        };
        let left = || {
            let all = load(&teams.services).unwrap();
            let entries = all.into_iter().flat_map(|f| f.replace);
            entries
                .map(|e| (e.episode, e.elsewhere.is_some()))
                .collect::<Vec<_>>()
        };
        t.state = "moving".into();
        assert!(run(vec![t.clone()]), "read again soon");
        assert_eq!(left(), [(2, false), (3, false)]);
        t.state = "downloading".into();
        (t.progress, t.save_path) = (0.7, "/srv/TV".into());
        t.content_path = "/srv/unfinished/Show".into();
        run(vec![t.clone()]);
        assert_eq!(left(), [(2, false), (3, false)], "the batch is not done");
        t.content_path = "/srv/TV/Show".into();
        assert!(!run(vec![t.clone()]));
        assert_eq!(left(), [(2, true), (3, false)]);
        let loading = || load(&teams.services).unwrap()[0].loading();
        assert!(loading(), "the hour starts with the whole torrent");
        run(Vec::new());
        assert_eq!(left(), [(2, true)], "the torrent is gone");
        assert!(!loading());
        let asked = http.requests().len();
        run(Vec::new());
        assert_eq!(http.requests().len(), asked, "and not asked for again");
        let gone = ["AA".into()];
        teams
            .services
            .handle
            .block_on(forget(&teams.services, &gone));
        assert!(left().is_empty(), "removed with its files");
        teams.shutdown();
    }

    #[test]
    fn a_torrent_is_outside_its_folder_by_whole_names_with_either_slash() {
        let outside = |content: &str, save: &str| {
            let mut t = torrent("a", "Show", 1);
            (t.content_path, t.save_path) = (content.into(), save.into());
            outside_its_folder(&t)
        };
        assert!(outside("/srv/unfinished/Show", "/srv/TV"));
        assert!(outside("/srv/TV-new/Show", "/srv/TV"));
        assert!(!outside("/srv/TV/Show", "/srv/TV/"));
        assert!(!outside("D:\\TV\\Show\\02.mkv", "D:/TV/Show"));
        assert!(!outside("", "/srv/TV"), "not said");
    }

    /// The same release again, after a batch left the client half done.
    #[test]
    fn a_followup_that_only_waits_leaves_its_torrent_to_the_next() {
        let mut before = followup("[Kumo] Show (01-03)", 100);
        before.hash = "aa".into();
        before.replace = vec![Replacement {
            episode: 2,
            old: vec!["/lib/a.mkv".into()],
            elsewhere: elsewhere(100),
            ..Default::default()
        }];
        let mut again = followup("[Kumo] Show (01-03)", 1000);
        again.sequential = true;
        let list = [torrent("AA", "[Kumo] Show (01-03)", 1001)];
        let mut all = [before, again];
        assert!(bind(&mut all, &list, 1002));
        assert_eq!(all[1].hash, "aa");
    }

    #[test]
    fn what_one_replacement_brought_is_the_next_ones_to_replace() {
        let entry = |episode, elsewhere| Replacement {
            episode,
            old: vec![format!("/lib/{episode}.mkv")],
            elsewhere,
            ..Default::default()
        };
        let asked = |id, series, replace| Followup {
            id,
            series: Some(series),
            replace,
            ..followup("[Kumo] Show", 0)
        };
        let sized = |size| elsewhere(5).map(|e| Elsewhere { size, ..e });
        let all = || {
            vec![
                asked(1, 1, vec![entry(1, elsewhere(5)), entry(2, elsewhere(5))]),
                asked(2, 2, vec![entry(2, elsewhere(5))]),
                asked(3, 1, vec![entry(2, None)]),
                asked(4, 1, vec![entry(2, sized(700))]),
            ]
        };
        let new = ["/lib/new.mkv".to_string()];
        let had = |f: &Followup| f.replace.iter().map(|r| r.old.len()).collect::<Vec<_>>();

        let mut fus = all();
        fus[0].replace.pop();
        pass_on(&mut fus, 1, 1, &entry(2, elsewhere(5)), &new);
        let left: Vec<_> = fus.iter().map(had).collect();
        assert_eq!(left, [vec![1], vec![1], vec![2], vec![2]]);

        let mut fus = all();
        fus[2].replace.pop();
        pass_on(&mut fus, 3, 1, &entry(2, sized(700)), &new);
        let left: Vec<_> = fus.iter().map(had).collect();
        assert_eq!(
            left,
            [vec![1], vec![1], vec![], vec![]],
            "one file for both"
        );
    }

    #[test]
    fn a_directory_in_a_listed_path_is_never_trashed() {
        let (_d, store, paths) = library();
        std::fs::remove_file(&paths[2]).unwrap();
        std::fs::create_dir(&paths[2]).unwrap();
        let entry = Replacement {
            episode: 3,
            old: vec![paths[2].clone()],
            ..Default::default()
        };
        let old = store.read(move |c| still_listed(c, &entry)).unwrap();
        assert_eq!(old, [paths[2].clone()]);
        assert!(trash_candidates(&old, &[]).is_empty());
    }

    fn release(title: &str, link: &str) -> Release {
        Release {
            title: title.into(),
            link: link.into(),
            seeders: None,
            leechers: None,
            downloads: None,
            size: String::new(),
            category: String::new(),
            page: String::new(),
            source: String::new(),
            resolution: String::new(),
            infomkv: String::new(),
            linktype: String::new(),
        }
    }

    #[test]
    fn prepare_reads_the_old_files_once_per_item_and_skips_what_asks_for_nothing() {
        let (_d, store, paths) = library();
        let hex = "0123456789abcdef0123456789abcdef01234567";
        let items = vec![
            release("[New] Show - 02", &format!("magnet:?xt=urn:btih:{hex}")),
            release("[New] Show (01-03)", "https://x/y.torrent"),
            release("[New] Show - 09", "https://x/z.torrent"),
        ];
        let options = DownloadOptions {
            sequential: false,
            provider: "keyed".into(),
            series: Some(1),
            replace: vec![
                ReplaceItem {
                    item: 0,
                    episodes: vec![2],
                },
                // Episodes 1, 3 and 7 (the library has no 7), repeated
                ReplaceItem {
                    item: 1,
                    episodes: vec![3, 1, 7, 1],
                },
            ],
            cancel: Vec::new(),
            rolling: None,
            needs_video: false,
            to: Vec::new(),
        };
        let got = prepare(&store, &items, &options).unwrap();
        assert_eq!(got.len(), 2, "item 2 asks for nothing");
        assert_eq!((got[0].magnet.as_str(), got[0].hash.as_str()), (hex, ""));
        assert_eq!(
            got[0].replace,
            vec![Replacement {
                episode: 2,
                old: vec![paths[1].clone()],
                modified: BTreeMap::from([(paths[1].clone(), 0)]),
                elsewhere: None
            }]
        );
        assert_eq!(got[1].magnet, "");
        assert_eq!(
            got[1].replace,
            vec![
                Replacement {
                    episode: 1,
                    old: vec![paths[0].clone()],
                    modified: BTreeMap::from([(paths[0].clone(), 0)]),
                    elsewhere: None
                },
                Replacement {
                    episode: 3,
                    old: vec![paths[2].clone()],
                    modified: BTreeMap::from([(paths[2].clone(), 0)]),
                    elsewhere: None
                },
            ],
            "sorted, deduplicated, and an episode with no file is no replacement"
        );
    }

    #[test]
    fn changes_merge_by_id_and_leave_a_followup_added_meanwhile() {
        let a = Followup {
            id: 1,
            ..followup("a", 1)
        };
        let b = Followup {
            id: 2,
            ..followup("b", 1)
        };
        let c = Followup {
            id: 3,
            ..followup("c", 2)
        };
        // The tick bound a and retired b; c arrived while it ran
        let bound = Followup {
            hash: "h".into(),
            ..a.clone()
        };
        let changes = diff(&[a.clone(), b.clone()], std::slice::from_ref(&bound));
        assert_eq!(changes.len(), 2);
        let got = merge(vec![a, b, c.clone()], &changes);
        assert_eq!(got, vec![bound, c]);
        // A tick that changed nothing changes nothing
        assert!(diff(&[followup("x", 1)], &[followup("x", 1)]).is_empty());
    }

    #[test]
    fn a_torrent_plays_when_any_file_is_a_video_once_the_client_knows_its_files() {
        let mut t = torrent("aa", "Example Show - 03 [1080p]", 1);
        t.state = "metaDL".into();
        // A magnet still fetching its metadata knows no files yet
        assert_eq!(video_check(&t, &[]), VideoCheck::Unknown);
        assert_eq!(
            video_check(&t, &[file("Example Show - 03.mkv", 0.0, 1)]),
            VideoCheck::Unknown
        );
        t.state = "downloading".into();
        assert_eq!(video_check(&t, &[]), VideoCheck::Unknown);
        assert_eq!(
            video_check(
                &t,
                &[
                    file("Extras/cover.jpg", 0.0, 1),
                    file("Season 1/Example Show - 03.MKV", 0.0, 1)
                ]
            ),
            VideoCheck::Plays
        );
        assert_eq!(
            video_check(
                &t,
                &[
                    file("Example Album/01 Opening.flac", 0.0, 1),
                    file("Example Album/booklet.pdf", 0.0, 1),
                    file("Example Album/readme.txt", 0.0, 1)
                ]
            ),
            VideoCheck::NoVideo
        );
    }

    #[test]
    fn an_add_is_settled_once_its_own_followups_are_bound_and_checked() {
        let bound = |id: u64, needs_video: bool| Followup {
            id,
            hash: format!("{id:040}"),
            needs_video,
            ..followup("x", 0)
        };
        let unbound = Followup {
            id: 3,
            ..followup("y", 0)
        };
        assert!(settled(&[bound(1, false)], &[1]));
        assert!(!settled(&[bound(1, true)], &[1]), "files not known yet");
        assert!(
            !settled(std::slice::from_ref(&unbound), &[3]),
            "not listed yet"
        );
        // Another add's followup waits on its own reads, not these
        assert!(settled(&[bound(1, false), unbound], &[1]));
        // Gone: done, or dropped by a tick
        assert!(settled(&[], &[1, 2]));
    }
}
