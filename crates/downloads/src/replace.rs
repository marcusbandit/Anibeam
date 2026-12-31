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
//! A followup whose torrent the user removed, or that nothing bound to in
//! time (an hour for a magnet, three days for a name), is dropped without
//! touching a file.
//!
//! A client on another machine finishes a file there, which says nothing
//! about this one. The replacement then waits for the library to list a
//! file of the episode with the finished one's exact size, whether the
//! client writes into a shared folder or something copies it over, and only
//! then do the old files go. One that has not come within the hour is said
//! once, and the old files stay (#2199).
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

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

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
use anibeam_library::trash;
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
const BIND_SLACK_SECS: i64 = 300;
const MAX_SOURCES: usize = 400;
/// How long a file finished on another machine has to turn up in the library before the
/// person is told it has not.
const TELL_AFTER_SECS: i64 = 3600;

/// One episode a new torrent replaces, and the files it replaces.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Replacement {
    pub episode: u32,
    /// The library's files for the episode as they were when asked.
    pub old: Vec<String>,
    /// Set once a client on another machine has finished the new file, which the library
    /// here may not list yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elsewhere: Option<Elsewhere>,
}

/// The new file as a client on another machine finished it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Elsewhere {
    /// Its path there, which names nothing here unless the library lists the same one.
    pub path: String,
    pub size: u64,
    /// When this core saw it finished.
    pub at: i64,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub key: String,
    pub endpoint: String,
    pub at: i64,
}

/// One tick at a time: the page's poll and the burst after an add both
/// run it.
static TICK: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));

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

/// The new file of `episode` as a client on another machine finished it. None while the
/// client has not said which file that is.
fn finished_elsewhere(
    episode: u32,
    t: &Torrent,
    files: &[TorrentFile],
    now: i64,
) -> Option<Elsewhere> {
    let file = match files {
        [one] => one,
        many => many
            .iter()
            .filter(|f| {
                f.priority > 0
                    && f.progress >= 1.0
                    && is_video(&f.name)
                    && episode_of(&f.name) == Some(episode)
            })
            .max_by_key(|f| f.size)?,
    };
    Some(Elsewhere {
        path: written_paths(t, std::slice::from_ref(file)).pop()?,
        size: file.size,
        at: now,
        told: false,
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
fn same_file(a: &str, b: &str) -> bool {
    let tidy = |p: &str| PathBuf::from(p).components().collect::<PathBuf>();
    if tidy(a) == tidy(b) {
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

/// The library's files for one episode of a series.
fn library_files(
    c: &rusqlite::Connection,
    series: u64,
    episode: u32,
) -> Result<Vec<String>, CoreError> {
    let mut stmt = c.prepare(
        "SELECT path FROM files WHERE series_id = ?1 AND kind = 'episode' AND number = ?2 ORDER BY path",
    )?;
    let rows = stmt.query_map(params![series as i64, episode as f64], |r| {
        r.get::<_, String>(0)
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// The library's whole files of `episode` that are `size` bytes, in any series: a client on
/// another machine names the show's folder its own way, so the new file can land in one of
/// its own. A copy still on its way is smaller, on disk or as the last scan saw it.
fn arrived_files(
    c: &rusqlite::Connection,
    episode: u32,
    size: u64,
) -> Result<Vec<String>, CoreError> {
    let mut stmt = c.prepare(
        "SELECT path FROM files WHERE kind = 'episode' AND number = ?1 AND size = ?2 ORDER BY path",
    )?;
    let rows = stmt.query_map(params![episode as f64, size as i64], |r| {
        r.get::<_, String>(0)
    })?;
    let mut out = Vec::new();
    for r in rows {
        let path = r?;
        if std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == size) {
            out.push(path);
        }
    }
    Ok(out)
}

fn library_sources(c: &rusqlite::Connection) -> Result<Vec<String>, CoreError> {
    let mut stmt = c.prepare("SELECT path FROM sources")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// What to trash for one replacement, decided against the library as it is
/// now: only paths the library still lists for this series and episode,
/// that were asked for, that the new torrent did not write, and that are
/// plain files. Returns the paths and the library sources for the checks.
pub fn trash_candidates(
    c: &rusqlite::Connection,
    series: u64,
    entry: &Replacement,
    written: &[String],
) -> Result<(Vec<String>, Vec<String>), CoreError> {
    let listed = library_files(c, series, entry.episode)?;
    let asked: Vec<String> = entry
        .old
        .iter()
        .filter(|p| listed.contains(p))
        .cloned()
        .collect();
    let paths: Vec<String> = old_to_trash(&asked, written)
        .into_iter()
        .filter(|p| {
            std::fs::symlink_metadata(p)
                .map(|m| m.is_file())
                .unwrap_or(false)
        })
        .collect();
    Ok((paths, library_sources(c)?))
}

// Storage ----------------------------------------------------------------------

fn load(services: &Services) -> Result<Vec<Followup>, CoreError> {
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

fn save_changes(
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
                let old = store.read(|c| library_files(c, series, e))?;
                if !old.is_empty() {
                    entries.push(Replacement {
                        episode: e,
                        old,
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

/// A line for the job's message: what the download will also do.
pub fn describe(options: &DownloadOptions, followups: &[Followup]) -> String {
    let mut bits = Vec::new();
    if options.sequential {
        bits.push("in order".to_string());
    }
    let n: usize = followups.iter().map(|f| f.replace.len()).sum();
    if n > 0 {
        bits.push(format!(
            "replacing {n} {} once the new files finish",
            anibeam_foundation::words::pick(n, "episode", "episodes")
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
                    Ok(torrents) => tick(&downloads, &client, &torrents).await,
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

/// One pass over the stored followups against a fresh torrent read.
pub async fn tick(downloads: &Arc<Downloads>, client: &QbtClient, torrents: &[Torrent]) {
    let services: &Services = &downloads.services;
    let _one = TICK.lock().await;
    let before = match load(services) {
        Ok(f) if !f.is_empty() => f,
        Ok(_) => return,
        Err(e) => {
            tracing::warn!("download followups not read: {e}");
            return;
        }
    };
    let mut fus = before.clone();
    let now = now_secs();
    bind(&mut fus, torrents, now);
    // A client on another machine finished a file in this pass
    let mut finished_there = false;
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
        if f.replace.is_empty() {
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
            if !crate::settings::read(services).is_ok_and(|s| crate::settings::files_here(&s)) {
                entry.elsewhere = finished_elsewhere(entry.episode, t, &files, now);
                finished_there |= entry.elsewhere.is_some();
                waiting.push(entry);
                continue;
            }
            // Ready: done with this entry whatever comes of it
            if let Some(series) = f.series {
                replace_or_say(
                    services,
                    client,
                    series,
                    &entry,
                    &written,
                    torrents,
                    &new_hashes,
                )
                .await;
            }
        }
        f.replace = waiting;
    }
    // What another machine finished, also for a torrent its client no longer lists
    for f in fus.iter_mut() {
        let Some(series) = f.series else { continue };
        let mut waiting = Vec::new();
        for mut entry in std::mem::take(&mut f.replace) {
            let Some(there) = entry.elsewhere.clone() else {
                waiting.push(entry);
                continue;
            };
            let episode = entry.episode;
            let here = match services
                .store
                .read(move |c| arrived_files(c, episode, there.size))
            {
                Ok(paths) => paths,
                Err(e) => {
                    tracing::warn!("new file of episode {episode} not looked for: {e}");
                    Vec::new()
                }
            };
            if here.is_empty() {
                if !there.told && now - there.at >= TELL_AFTER_SECS {
                    say_not_here(services, episode);
                    entry.elsewhere = Some(Elsewhere {
                        told: true,
                        ..there
                    });
                }
                waiting.push(entry);
                continue;
            }
            // The client's paths are this machine's only when its new file is at the very
            // path the library lists; otherwise the old torrents are not looked for by path
            let shared = here.contains(&there.path);
            let carriers = if shared { torrents } else { &[] };
            replace_or_say(
                services,
                client,
                series,
                &entry,
                &here,
                carriers,
                &new_hashes,
            )
            .await;
        }
        f.replace = waiting;
    }
    // `torrents` may have been read before another tick bound a followup, so one it misses is
    // asked for again before it counts as removed
    let missing: Vec<String> = fus
        .iter()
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
    fus.retain(|f| {
        if !f.sequential && f.replace.is_empty() && !f.needs_video {
            return false;
        }
        if now - f.created_at > MAX_AGE_SECS {
            return false;
        }
        // All that is left happens here, whatever becomes of the torrent
        if !f.sequential && !f.needs_video && f.replace.iter().all(|e| e.elsewhere.is_some()) {
            return true;
        }
        if f.hash.is_empty() {
            let limit = if f.magnet.is_empty() {
                UNBOUND_AGE_SECS
            } else {
                MAGNET_AGE_SECS
            };
            return now - f.created_at <= limit;
        }
        live.contains(&f.hash.to_lowercase())
    });
    if let Err(e) = save_changes(services, &before, &fus) {
        tracing::warn!("download followups not saved: {e}");
    }
    if finished_there && fus.iter().any(|f| f.replace.iter().any(not_told)) {
        // A share says nothing here when another machine writes to it
        downloads.scan_library();
        look_again_in(downloads, TELL_AFTER_SECS);
    }
}

fn not_told(entry: &Replacement) -> bool {
    entry.elsewhere.as_ref().is_some_and(|e| !e.told)
}

/// One torrent read, and with it a pass over the replacements, `secs` from now.
fn look_again_in(downloads: &Arc<Downloads>, secs: i64) {
    let later = Arc::downgrade(downloads);
    downloads.services.handle.spawn(async move {
        tokio::time::sleep(Duration::from_secs(secs.max(0) as u64)).await;
        if let Some(downloads) = later.upgrade() {
            let _ = crate::list_torrents(&downloads);
        }
    });
}

/// The library took in files: the replacements that wait for one from another machine look
/// again.
pub fn look_for_arrivals(downloads: &Arc<Downloads>) {
    if !downloads.unattended_allowed() {
        return;
    }
    let waits = load(&downloads.services)
        .unwrap_or_default()
        .iter()
        .any(|f| f.replace.iter().any(|e| e.elsewhere.is_some()));
    if waits {
        let _ = crate::list_torrents(downloads);
    }
}

/// `look_for_arrivals` at launch, and the timers an earlier run took with it.
pub fn resume(downloads: &Arc<Downloads>) {
    look_for_arrivals(downloads);
    let now = now_secs();
    let owed = load(&downloads.services)
        .unwrap_or_default()
        .iter()
        .flat_map(|f| &f.replace)
        .filter_map(|r| r.elsewhere.as_ref())
        .filter(|e| !e.told)
        .map(|e| e.at + TELL_AFTER_SECS - now)
        .filter(|left| *left > 0)
        .collect::<BTreeSet<i64>>();
    for left in owed {
        look_again_in(downloads, left);
    }
}

/// Says once that a file finished on another machine is not in the library here.
fn say_not_here(services: &Services, episode: u32) {
    let client = crate::settings::read(services)
        .ok()
        .and_then(|s| {
            let active = s.active_client;
            s.saved_clients.into_iter().find(|c| c.id == active)
        })
        .map(|c| c.name)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| TorrentClient::Qbittorrent.as_str().to_string());
    services.bus.say(
        Level::Warn,
        Stage::Downloads,
        anibeam_contract::words!(
            "core-downloads-replace-not-here",
            episode = episode,
            client = client.as_str()
        ),
        format!(
            "Episode {episode} finished on {client} but is not in the library here, so the old file stays"
        ),
        EventBody::Notice,
    );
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
async fn replace_or_say(
    services: &Services,
    client: &QbtClient,
    series: u64,
    entry: &Replacement,
    written: &[String],
    torrents: &[Torrent],
    new_hashes: &HashSet<String>,
) {
    if let Err(e) = replace_episode(
        services, client, series, entry, written, torrents, new_hashes,
    )
    .await
    {
        tracing::warn!("episode {} not replaced: {e}", entry.episode);
        services.bus.say(
            Level::Warn,
            Stage::Downloads,
            anibeam_contract::words!("core-downloads-not-replaced", episode = entry.episode),
            format!("Episode {} was not replaced: {e}", entry.episode),
            EventBody::Notice,
        );
    }
}

/// Trashes the old files of one episode and tidies the old torrents. `written` is where the
/// new file is on this machine, and `torrents` those whose paths are this machine's.
async fn replace_episode(
    services: &Services,
    client: &QbtClient,
    series: u64,
    entry: &Replacement,
    written: &[String],
    torrents: &[Torrent],
    new_hashes: &HashSet<String>,
) -> Result<(), CoreError> {
    let entry_c = entry.clone();
    let written_c = written.to_vec();
    let (paths, sources) = services
        .store
        .read(move |c| trash_candidates(c, series, &entry_c, &written_c))?;
    if paths.is_empty() {
        return Ok(());
    }
    let cands: Vec<trash::Candidate> = paths
        .iter()
        .map(|p| trash::Candidate::Series { path: p.clone() })
        .collect();
    let home = std::env::home_dir();
    let targets = trash::targets(&cands, &sources, home.as_deref())?;
    if targets.is_empty() {
        return Ok(());
    }
    let moved = targets.clone();
    tokio::task::spawn_blocking(move || trash::move_to_trash(&moved))
        .await
        .map_err(|e| CoreError::Internal {
            message: format!("trash: {e}"),
        })??;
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
            elsewhere: None,
        };
        let (got, sources) = store.read(|c| trash_candidates(c, 1, &entry, &[])).unwrap();
        assert_eq!(
            got,
            vec![paths[1].clone()],
            "an extra and a stranger are not episode 2"
        );
        assert_eq!(sources.len(), 1);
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
        let two = finished_elsewhere(2, &t, &files, 7).unwrap();
        assert_eq!(
            (two.path.as_str(), two.size, two.at, two.told),
            ("/srv/TV/Show/Show - 02.mkv", 900, 7, false)
        );
        assert_eq!(finished_elsewhere(3, &t, &files, 7), None, "not done");
        assert_eq!(finished_elsewhere(2, &t, &[], 7), None, "no list yet");
    }

    #[test]
    fn a_new_file_has_arrived_once_it_is_listed_and_whole() {
        let (_d, store, paths) = library();
        let arrived = |episode, size| {
            store
                .read(move |c| arrived_files(c, episode, size))
                .unwrap()
        };
        assert_eq!(arrived(2, 1), [paths[1].clone()]);
        assert!(arrived(2, 900).is_empty(), "another release");
        assert!(arrived(4, 1).is_empty(), "another episode");
        // Listed whole once, and cut short on disk since
        std::fs::write(&paths[1], b"").unwrap();
        assert!(arrived(2, 1).is_empty());
    }

    /// A replacement saved before the update still reads, and one whose file has not come
    /// within the hour is said once and goes on waiting, with the old file in place.
    #[test]
    fn a_file_that_never_comes_is_said_once_and_the_old_one_stays() {
        let old: Replacement =
            serde_json::from_str(r#"{"episode":2,"old":["/lib/a.mkv"]}"#).unwrap();
        assert_eq!(old.elsewhere, None);

        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = crate::testing::Teams::open(dir.path(), http.clone());
        let heard = Arc::new(anibeam_foundation::events::Collector::default());
        let _sub = teams.services.bus.subscribe(heard.clone());
        let kept = dir.path().join("Show - 02.mkv");
        std::fs::write(&kept, b"x").unwrap();
        let mut f = followup("Show - 02", now_secs() - 2 * TELL_AFTER_SECS);
        f.hash = "aa".into();
        f.replace = vec![Replacement {
            episode: 2,
            old: vec![kept.to_string_lossy().into_owned()],
            elsewhere: Some(Elsewhere {
                path: "/srv/TV/Show - 02.mkv".into(),
                size: 900,
                at: now_secs() - TELL_AFTER_SECS,
                told: false,
            }),
        }];
        teams
            .services
            .store
            .write(move |c| settings::set(c, FOLLOWUPS, &vec![f]))
            .unwrap();
        let client = QbtClient::new("http://192.0.2.10:8080", "me", "", http.clone());
        teams.services.handle.block_on(async {
            for _ in 0..2 {
                http.push_for("torrents/info", 200, "[]");
                tick(&teams.downloads, &client, &[]).await;
            }
        });
        let said = heard
            .events()
            .iter()
            .filter(|e| e.level == Level::Warn && e.message.contains("Episode 2"))
            .count();
        assert_eq!(said, 1);
        assert!(kept.exists());
        let left = load(&teams.services).unwrap();
        assert!(left[0].replace[0].elsewhere.as_ref().unwrap().told);
        teams.shutdown();
    }

    #[test]
    fn a_directory_in_a_listed_path_is_never_trashed() {
        let (_d, store, paths) = library();
        std::fs::remove_file(&paths[2]).unwrap();
        std::fs::create_dir(&paths[2]).unwrap();
        let entry = Replacement {
            episode: 3,
            old: vec![paths[2].clone()],
            elsewhere: None,
        };
        let (got, _) = store.read(|c| trash_candidates(c, 1, &entry, &[])).unwrap();
        assert!(got.is_empty());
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
                    elsewhere: None
                },
                Replacement {
                    episode: 3,
                    old: vec![paths[2].clone()],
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
