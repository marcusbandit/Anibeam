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
//! library listed for that series, season and episode when the download was
//! asked for, checked against the library again at the moment of trashing; a
//! season is read off old files, new files and releases by one rule
//! (`releases::episode_season`), and one in doubt matches nothing, so season
//! 2's episode 3 never costs season 1 its own (#2197); a
//! path the new torrent itself wrote is never one of them; and the trash
//! module's own checks (inside a library source, not the home folder)
//! apply. A refusal drops that replacement and leaves everything in place.
//! A followup whose torrent the user removed, or that nothing bound to in
//! time (an hour for a magnet, three days for a name), is dropped without
//! touching a file.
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

use rusqlite::OptionalExtension;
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
use anibeam_library::walk::is_sample;
use anibeam_releases::episode_season::{OnDisk, Reader, Said, Season, Titles};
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

/// One episode a new torrent replaces, and the files it replaces.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Replacement {
    /// None in one saved before seasons were kept (#2197): `season_kept` settles it.
    #[serde(default)]
    pub season: Option<Season>,
    pub episode: u32,
    /// The library's files for the episode as they were when asked.
    pub old: Vec<String>,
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

/// What a release takes the place of: these episodes, of the seasons it brings, or of the
/// one the page named.
#[derive(Clone, Debug)]
pub struct Ask {
    brings: Said,
    only: Option<Season>,
    episodes: BTreeSet<u32>,
}

impl Ask {
    fn takes(&self, season: Season, episode: u32) -> bool {
        self.episodes.contains(&episode)
            && self.brings.brings(season)
            && self.only.is_none_or(|s| s.same(season))
    }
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

/// The file at `path` in this torrent is the video of `episode` in `season`. The one file
/// of a torrent is its episode unless its name says another; `show` cannot always tell the
/// season, and then it is no one's. `title` is the release the torrent came as.
fn carries(
    path: &str,
    (season, episode): (Season, u32),
    show: &Reader,
    title: &str,
    t: &Torrent,
    alone: bool,
) -> bool {
    let said = episode_of(path).or(alone.then_some(episode));
    said == Some(episode)
        && show
            .in_torrent(path, &t.name, Some(title))
            .is_some_and(|s| s.same(season))
}

/// An episode, and not its subtitle or a sample.
fn plays(path: &str) -> bool {
    is_video(path) && !is_sample(path)
}

/// This torrent has finished the video of an episode. A batch is read file by file, and a
/// skipped file never counts.
pub fn episode_ready(
    wanted: (Season, u32),
    show: &Reader,
    title: &str,
    t: &Torrent,
    files: &[TorrentFile],
) -> bool {
    match files {
        [] => t.progress >= 1.0 && carries(&t.name, wanted, show, title, t, true),
        [f] => {
            t.progress >= 1.0 && plays(&f.name) && carries(&f.name, wanted, show, title, t, true)
        }
        _ => files.iter().any(|f| {
            f.priority > 0
                && f.progress >= 1.0
                && plays(&f.name)
                && carries(&f.name, wanted, show, title, t, false)
        }),
    }
}

/// The torrent has the episode, but its file is set not to download.
fn left_out(
    wanted: (Season, u32),
    show: &Reader,
    title: &str,
    t: &Torrent,
    files: &[TorrentFile],
) -> bool {
    files.iter().any(|f| {
        f.priority == 0
            && plays(&f.name)
            && carries(&f.name, wanted, show, title, t, files.len() == 1)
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

/// How an unfinished torrent gives way to what `asks` replace. A
/// finished torrent is a file to replace, not a download to stop, and so is
/// a finished file inside an unfinished batch: the batch goes whole only
/// when none of its files is done. A file whose season or episode cannot be read
/// counts as one that is not being replaced.
pub fn cancel_plan(asks: &[Ask], show: &Reader, t: &Torrent, files: &[TorrentFile]) -> CancelPlan {
    let gives_way = |path: &str, episode: Option<u32>| {
        episode
            .zip(show.in_torrent(path, &t.name, None))
            .is_some_and(|(n, s)| asks.iter().any(|a| a.takes(s, n)))
    };
    if t.progress >= 1.0 || asks.is_empty() {
        return CancelPlan::Nothing;
    }
    if files.len() <= 1 {
        let name = files.first().map(|f| f.name.as_str()).unwrap_or(&t.name);
        return if gives_way(name, episode_of(name).or_else(|| episode_of(&t.name))) {
            CancelPlan::Whole
        } else {
            CancelPlan::Nothing
        };
    }
    let wanted: Vec<(usize, bool)> = files
        .iter()
        .enumerate()
        .filter(|(_, f)| f.priority > 0)
        .map(|(i, f)| (i, gives_way(&f.name, episode_of(&f.name))))
        .collect();
    // Whole only while nothing of it is finished: a done episode is a playable file, which
    // goes to the trash once its replacement finishes, never before
    if !wanted.is_empty()
        && wanted
            .iter()
            .all(|(i, gives)| files[*i].progress < 1.0 && *gives)
    {
        return CancelPlan::Whole;
    }
    let skip: Vec<usize> = wanted
        .iter()
        .filter(|(i, gives)| files[*i].progress < 1.0 && *gives)
        .map(|(i, _)| *i)
        .collect();
    if skip.is_empty() {
        CancelPlan::Nothing
    } else {
        CancelPlan::Skip(skip)
    }
}

// The library -------------------------------------------------------------------

/// One show as Replace sees it: how its names read, and its episodes on disk by season.
struct Show {
    reader: Reader,
    /// Number, season (None when in doubt) and path, by path.
    files: Vec<(f64, Option<Season>, String)>,
}

impl Show {
    /// The show the library has as `series`; one it does not have has no files. What a
    /// torrent has `written` is not learned from: the old files keep the seasons they had
    /// when its replacements were asked for.
    fn read(
        c: &rusqlite::Connection,
        series: Option<u64>,
        written: &[String],
    ) -> Result<Show, CoreError> {
        let known = series
            .map(|id| {
                c.query_row(
                    "SELECT s.path, s.anilist_id, v.name, d.name, d.original_name,
                            v.premiered, d.first_date FROM series s
                     LEFT JOIN tvmaze_shows v ON v.id = s.tvmaze_id AND s.provider = 'tvmaze'
                     LEFT JOIN tmdb_titles d ON d.id = s.tmdb_id AND d.kind = s.tmdb_kind
                          AND s.provider = 'tmdb'
                     WHERE s.id = ?1",
                    [id as i64],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, Option<i64>>(1)?,
                            [r.get::<_, Option<String>>(2)?, r.get(3)?, r.get(4)?],
                            [r.get::<_, Option<String>>(5)?, r.get(6)?],
                        ))
                    },
                )
                .optional()
            })
            .transpose()?
            .flatten();
        let (Some(id), Some((folder, anilist, others, dates))) = (series, known) else {
            return Ok(Show {
                reader: Reader::new_show(),
                files: Vec::new(),
            });
        };
        let mut titles = Titles {
            // These list every season under one name
            whole: others.into_iter().flatten().collect(),
            years: (dates.iter().flatten())
                .filter_map(|date| date.get(..4)?.parse().ok())
                .collect(),
            ..Titles::default()
        };
        if let Some(anilist) = anilist {
            titles.own = anilist_titles(c, "SELECT ?1", anilist)?;
            // The names of the season before it, past any film or OVA between, as
            // `anibeam_library::seasons` walks
            titles.before = anilist_titles(
                c,
                &format!("{BEFORE} SELECT id FROM before WHERE season AND id <> ?1"),
                anilist,
            )?;
            let mut stmt = c.prepare(&format!(
                "{ALL_BEFORE} SELECT m.year FROM anilist_media m JOIN before USING (id)
                 WHERE m.year IS NOT NULL"
            ))?;
            let years = stmt.query_map([anilist], |r| r.get(0))?;
            titles.years.extend(years.collect::<Result<Vec<u32>, _>>()?);
        }
        let mut stmt = c.prepare(
            "SELECT f.number, f.season, f.path, x.reading, x.was FROM files f
             LEFT JOIN file_fixes x ON x.path = f.path
             WHERE f.series_id = ?1 AND f.kind = 'episode' AND f.number IS NOT NULL ORDER BY f.path",
        )?;
        let rows = stmt
            .query_map([id as i64], |r| {
                Ok((
                    r.get::<_, f64>(0)?,
                    r.get::<_, Option<u32>>(1)?,
                    r.get::<_, String>(2)?,
                    fixes_season(r.get(3)?, r.get(4)?),
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let on_disk: Vec<OnDisk> = rows
            .iter()
            .map(|(_, stored, path, fixed)| OnDisk {
                path,
                stored: *stored,
                fixed: *fixed,
            })
            .collect();
        let real = |p: &str| std::fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p));
        let written: HashSet<PathBuf> = written.iter().map(|p| real(p)).collect();
        let old: Vec<OnDisk> = on_disk
            .iter()
            .filter(|f| written.is_empty() || !written.contains(&real(f.path)))
            .copied()
            .collect();
        let reader = Reader::of(&folder, &titles, &old);
        let files = rows
            .iter()
            .zip(&on_disk)
            .map(|((n, _, path, _), f)| (*n, reader.on_disk(f), path.clone()))
            .collect();
        Ok(Show { reader, files })
    }

    /// The files that carry this number, each with its season.
    fn numbered(&self, episode: u32) -> impl Iterator<Item = (Option<Season>, &String)> {
        self.files
            .iter()
            .filter(move |(n, ..)| *n == f64::from(episode))
            .map(|(_, season, path)| (*season, path))
    }

    /// The files of one episode of one season.
    fn episode(&self, season: Season, episode: u32) -> Vec<String> {
        self.numbered(episode)
            .filter(|(s, _)| s.is_some_and(|s| s.same(season)))
            .map(|(_, path)| path.clone())
            .collect()
    }
}

/// What AniList says an entry follows, by either end of the relation.
macro_rules! follows {
    () => {
        "(SELECT from_id AS at, to_id AS id FROM relations WHERE relation = 'PREQUEL'
          UNION SELECT to_id, from_id FROM relations WHERE relation = 'SEQUEL')"
    };
}
/// The entries before one, up to the nearest that are a season.
const BEFORE: &str = concat!(
    "WITH RECURSIVE before (id, season) AS (
        SELECT ?1, 0
        UNION
        SELECT p.id, COALESCE(p.format, 'TV') IN ('TV', 'TV_SHORT', 'ONA')
        FROM before b JOIN ",
    follows!(),
    " f ON f.at = b.id JOIN anilist_media p ON p.id = f.id WHERE NOT b.season
     )"
);
/// Every entry before one, and that one.
const ALL_BEFORE: &str = concat!(
    "WITH RECURSIVE before (id) AS (
        SELECT ?1
        UNION
        SELECT f.id FROM before b JOIN ",
    follows!(),
    " f ON f.at = b.id
     )"
);

/// Whether a quick fix gave a file its season. The sheet sends the one the scan read along
/// with a corrected number, which says nothing of the season.
fn fixes_season(reading: Option<String>, was: Option<String>) -> bool {
    let season = |json: Option<String>| match serde_json::from_str(&json?).ok()? {
        FileReading::Episode { season, .. } => season,
        FileReading::Extra { .. } => None,
    };
    let given = season(reading);
    given.is_some() && given != season(was)
}

/// Every name AniList has for the entries `which` finds from this one.
fn anilist_titles(
    c: &rusqlite::Connection,
    which: &str,
    anilist: i64,
) -> Result<Vec<String>, CoreError> {
    let mut stmt = c.prepare(&format!(
        "SELECT title_romaji, title_english, title_native, synonyms FROM anilist_media
         WHERE id IN ({which})"
    ))?;
    let rows = stmt
        .query_map([anilist], |r| {
            Ok([
                r.get::<_, Option<String>>(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
            ])
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .flat_map(|[romaji, english, native, synonyms]| {
            let synonyms: Vec<String> = synonyms
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            [romaji, english, native]
                .into_iter()
                .flatten()
                .chain(synonyms)
        })
        .collect())
}

/// What becomes of a replacement saved without its season (#2197).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept {
    /// The one season with that number: it replaces that one's.
    Season(Season),
    /// No file carries the number any more: nothing to say yet.
    Waits,
    /// Several seasons do, or one in doubt, so which was meant is not known: it replaces
    /// nothing.
    Dropped,
}

/// The season a replacement is for: its own, else the only one in the library
/// with that number.
fn season_kept(show: &Show, entry: &Replacement) -> Kept {
    if let Some(season) = entry.season {
        return Kept::Season(season);
    }
    let seasons: BTreeSet<Option<Season>> = show.numbered(entry.episode).map(|(s, _)| s).collect();
    match seasons.first() {
        None => Kept::Waits,
        Some(Some(first))
            if seasons
                .iter()
                .all(|a| a.is_some_and(|a| seasons.iter().flatten().all(|b| a.same(*b)))) =>
        {
            Kept::Season(*first)
        }
        _ => Kept::Dropped,
    }
}

/// `ReadSeasons`: the episodes on disk by season, the seasons each release
/// replaces, and that of each file a torrent carries, for the page that offers
/// Replace.
pub fn read_seasons(
    store: &Store,
    series: Option<u64>,
    titles: &[String],
    files: &[CarriedFile],
) -> Result<Reply, CoreError> {
    let show = store.read(|c| Show::read(c, series, &[]))?;
    let mut here: BTreeMap<Season, BTreeSet<u32>> = BTreeMap::new();
    for (number, season, _) in &show.files {
        if let Some(season) = season
            && *number >= 1.0
            && number.fract() == 0.0
        {
            here.entry(*season).or_default().insert(*number as u32);
        }
    }
    Ok(Reply::Seasons {
        here: here
            .into_iter()
            .map(|(season, episodes)| SeasonEpisodes {
                season: season.to_string(),
                episodes: episodes.into_iter().collect(),
            })
            .collect(),
        titles: titles
            .iter()
            .map(|t| {
                let seasons = show.reader.release(t).seasons()?;
                Some(seasons.iter().map(Season::to_string).collect())
            })
            .collect(),
        files: files
            .iter()
            .map(|f| {
                let season = show.reader.in_torrent(&f.path, &f.torrent, None)?;
                Some(season.to_string())
            })
            .collect(),
    })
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
/// now: only paths the library still lists for this series, season and
/// episode, that were asked for, that the new torrent did not write, and that
/// are plain files. Returns the paths and the library sources for the checks.
pub fn trash_candidates(
    c: &rusqlite::Connection,
    series: u64,
    entry: &Replacement,
    written: &[String],
) -> Result<(Vec<String>, Vec<String>), CoreError> {
    let show = Show::read(c, Some(series), written)?;
    let listed = match season_kept(&show, entry) {
        Kept::Season(season) => show.episode(season, entry.episode),
        Kept::Waits | Kept::Dropped => Vec::new(),
    };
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

/// What each item replaces, by its index. A pack of several seasons replaces the
/// episode in every one it brings, unless the page says which.
fn asked(
    show: &Show,
    items: &[Release],
    options: &DownloadOptions,
) -> Result<Vec<(usize, Ask)>, CoreError> {
    options
        .replace
        .iter()
        .map(|r| {
            let Some(item) = items.get(r.item as usize) else {
                return Err(CoreError::invalid(
                    "options",
                    anibeam_contract::i18n::tr(
                        "core-downloads-replace-bad-item",
                        &[("item", r.item.into()), ("count", items.len().into())],
                    ),
                ));
            };
            let ask = Ask {
                brings: show.reader.release(&item.title),
                only: r.season.as_deref().map(str::parse).transpose()?,
                episodes: r.episodes.iter().copied().collect(),
            };
            Ok((r.item as usize, ask))
        })
        .collect()
}

/// The followups a download asks for: one per item that is to be read in
/// order or that replaces episodes. The old files are read from the
/// library here, before anything is added, and an item index that is not
/// one of the items is refused.
pub fn prepare(
    store: &Store,
    items: &[Release],
    options: &DownloadOptions,
) -> Result<Vec<Followup>, CoreError> {
    let show = store.read(|c| Show::read(c, options.series, &[]))?;
    let asks = asked(&show, items, options)?;
    let now = now_secs();
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let mut old: BTreeMap<(Season, u32), Vec<String>> = BTreeMap::new();
        for (number, season, path) in &show.files {
            let (Some(season), episode) = (*season, *number as u32) else {
                continue;
            };
            if f64::from(episode) == *number
                && asks
                    .iter()
                    .any(|(at, a)| *at == i && a.takes(season, episode))
            {
                old.entry((season, episode)).or_default().push(path.clone());
            }
        }
        let entries: Vec<Replacement> = one_each(old)
            .into_iter()
            .map(|((season, episode), old)| Replacement {
                season: Some(season),
                episode,
                old,
            })
            .collect();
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

/// The old files by episode, one entry for the files of one season that some state as `S02`
/// and others by a `Season 2` folder. Where both `S02` and words do, a plain 2 is either's
/// and stays by itself.
fn one_each(mut old: BTreeMap<(Season, u32), Vec<String>>) -> BTreeMap<(Season, u32), Vec<String>> {
    let plain: Vec<(Season, u32)> = old.keys().copied().collect();
    for key @ (season, episode) in plain {
        let Season::Number(_) = season else { continue };
        let mut alike = old
            .keys()
            .filter(|(s, e)| *e == episode && *s != season && s.same(season));
        if let (Some(&into), None) = (alike.next(), alike.next())
            && let Some(paths) = old.remove(&key)
        {
            old.entry(into).or_default().extend(paths);
        }
    }
    old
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
    if !options.cancel.is_empty() && !options.replace.is_empty() {
        let read = downloads.services.store.read(|c| {
            let show = Show::read(c, options.series, &[])?;
            let asks = asked(&show, items, options)?;
            let asks: Vec<Ask> = asks.into_iter().map(|(_, a)| a).collect();
            Ok((show.reader, asks))
        });
        match read {
            Ok((show, asks)) => {
                let services = &downloads.services;
                cancel_in_flight(services, client, &options.cancel, &asks, &show, &new_hashes)
                    .await;
            }
            Err(e) => tracing::warn!("episodes to replace not read, nothing cancelled: {e}"),
        }
    }
    let (downloads, client) = (downloads.clone(), client.clone());
    let wants_ticks = options.sequential || !options.replace.is_empty() || options.needs_video;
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
                    Ok(torrents) => tick(&downloads.services, &client, &torrents).await,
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
    asks: &[Ask],
    show: &Reader,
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
        let files = match client.files(&t.hash).await {
            Ok(files) => files,
            Err(e) => {
                tracing::warn!("{} not cancelled, its files are not read: {e}", t.name);
                continue;
            }
        };
        let plan = cancel_plan(asks, show, &t, &files);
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
/// trash targets are checked first; if they are refused the torrent stays.
async fn cancel_whole(
    services: &Services,
    client: &QbtClient,
    t: &Torrent,
) -> Result<String, CoreError> {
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
    Ok(format!(
        "Cancelled {}, {n} {}",
        if t.name.is_empty() {
            "a download"
        } else {
            &t.name
        },
        trash::WHERE
    ))
}

// The tick ---------------------------------------------------------------------

/// One pass over the stored followups against a fresh torrent read.
pub async fn tick(services: &Services, client: &QbtClient, torrents: &[Torrent]) {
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
            match client.files(&t.hash).await {
                Ok(files) => files,
                // Without them its name would speak for every episode
                Err(e) => {
                    tracing::warn!("{} replaces nothing yet: {e}", t.name);
                    continue;
                }
            }
        } else {
            t.files.clone()
        };
        let written = written_paths(t, &files);
        let show = match services.store.read(|c| Show::read(c, f.series, &written)) {
            Ok(show) => show,
            Err(e) => {
                tracing::warn!("{} replaces nothing yet: {e}", t.name);
                continue;
            }
        };
        // Nothing more is coming, so an episode it turns out not to have is no replacement
        let whole = t.progress >= 1.0
            && !files.is_empty()
            && files.iter().all(|f| f.priority == 0 || f.progress >= 1.0);
        let mut waiting = Vec::new();
        for mut entry in std::mem::take(&mut f.replace) {
            // One saved before seasons were kept takes the only season it can mean
            match season_kept(&show, &entry) {
                Kept::Season(season) => entry.season = Some(season),
                Kept::Dropped => {
                    tracing::info!(
                        "episode {} is in several seasons, so {} replaces none",
                        entry.episode,
                        t.name
                    );
                    continue;
                }
                Kept::Waits => {}
            }
            let ready = entry.season.is_some_and(|s| {
                episode_ready((s, entry.episode), &show.reader, &f.title, t, &files)
            });
            if !ready {
                let left_out = entry.season.is_some_and(|s| {
                    left_out((s, entry.episode), &show.reader, &f.title, t, &files)
                });
                if whole && (entry.season.is_none() || left_out) {
                    // The library has no old file left either, or the person left it out
                } else if whole {
                    not_replaced(services, &entry, &format!("{} does not have it", t.name));
                } else {
                    waiting.push(entry);
                }
                continue;
            }
            // Ready: done with this entry whatever comes of it
            if let Some(series) = f.series
                && let Err(e) = replace_episode(
                    services,
                    client,
                    series,
                    &entry,
                    &written,
                    torrents,
                    &new_hashes,
                )
                .await
            {
                not_replaced(services, &entry, &e.to_string());
            }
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

/// Says that an episode keeps its old file.
fn not_replaced(services: &Services, entry: &Replacement, why: &str) {
    tracing::warn!("episode {} not replaced: {why}", entry.episode);
    services.bus.say(
        Level::Warn,
        Stage::Downloads,
        anibeam_contract::words!("core-downloads-not-replaced", episode = entry.episode),
        format!("Episode {} was not replaced: {why}", entry.episode),
        EventBody::Notice,
    );
}

/// Trashes the old files of one episode and tidies the old torrents.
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
    use anibeam_releases::episode_season::Season::{Code, Number};
    use rusqlite::params;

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
        let t = torrent("h", "[G] Example Show (01-03)", 0);
        let files = vec![
            file("Example Show/[G] Example Show - 01 (1080p).mkv", 1.0, 1),
            file("Example Show/[G] Example Show - 02 (1080p).mkv", 0.4, 1),
            file("Example Show/[G] Example Show - 03 (1080p).mkv", 1.0, 0),
        ];
        assert!(episode_ready((Number(1), 1), &plain(), "", &t, &files));
        assert!(
            !episode_ready((Number(1), 2), &plain(), "", &t, &files),
            "still downloading"
        );
        assert!(
            !episode_ready((Number(1), 3), &plain(), "", &t, &files),
            "skipped files never count"
        );
        assert!(
            !episode_ready((Number(1), 4), &plain(), "", &t, &files),
            "not in the batch"
        );
    }

    #[test]
    fn a_single_file_is_ready_only_when_the_torrent_is_whole_and_the_name_agrees() {
        let mut t = torrent("h", "[G] Example Show - 02 (1080p).mkv", 0);
        t.progress = 0.99;
        assert!(!episode_ready((Number(1), 2), &plain(), "", &t, &[]));
        t.progress = 1.0;
        assert!(episode_ready((Number(1), 2), &plain(), "", &t, &[]));
        assert!(episode_ready(
            (Number(1), 2),
            &plain(),
            "",
            &t,
            &[file("[G] Example Show - 02 (1080p).mkv", 1.0, 1)]
        ));
        assert!(!episode_ready(
            (Number(1), 3),
            &plain(),
            "",
            &t,
            &[file("[G] Example Show - 02 (1080p).mkv", 1.0, 1)]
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

    /// Replacing these episodes of `season`.
    fn asks(season: Season, list: &[u32]) -> Vec<Ask> {
        vec![Ask {
            brings: Said::One(season),
            only: None,
            episodes: list.iter().copied().collect(),
        }]
    }

    fn eps(list: &[u32]) -> Vec<Ask> {
        asks(Number(1), list)
    }

    /// The reader for a show named `Example Show`, with nothing on disk.
    fn plain() -> Reader {
        Reader::of("/lib/Example Show", &Titles::default(), &[])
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
        let mut t = torrent("h", "[G] Example Show (01-03)", 0);
        t.progress = 0.3;
        let files = [
            file("S/e01.mkv", 1.0, 1),
            file("S/[G] Example Show - 02.mkv", 0.2, 1),
            file("S/[G] Example Show - 03.mkv", 0.0, 0),
        ];
        // Episodes 1 and 2 are fetched (3 is skipped) and both are replaced, but 1 is
        // already done: it stays on disk until its replacement finishes, only 2 stops
        assert_eq!(
            cancel_plan(
                &eps(&[1, 2]),
                &plain(),
                &t,
                &[
                    file("S/[G] Example Show - 01.mkv", 1.0, 1),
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
                &plain(),
                &t,
                &[
                    file("S/[G] Example Show - 01.mkv", 0.4, 1),
                    files[1].clone(),
                    files[2].clone()
                ]
            ),
            CancelPlan::Whole
        );
        // Replacing only 2: the rest of the batch goes on, file 2 stops
        let files = vec![
            file("S/[G] Example Show - 01.mkv", 1.0, 1),
            file("S/[G] Example Show - 02.mkv", 0.2, 1),
        ];
        assert_eq!(
            cancel_plan(&eps(&[2]), &plain(), &t, &files),
            CancelPlan::Skip(vec![1])
        );
        // Nothing of it is being replaced
        assert_eq!(
            cancel_plan(&eps(&[7]), &plain(), &t, &files),
            CancelPlan::Nothing
        );
        // A file whose episode cannot be read keeps the whole torrent
        let odd = vec![
            file("S/[G] Example Show - 02.mkv", 0.2, 1),
            file("S/extras.mkv", 0.2, 1),
        ];
        assert_eq!(
            cancel_plan(&eps(&[2]), &plain(), &t, &odd),
            CancelPlan::Skip(vec![0])
        );
    }

    #[test]
    fn cancelling_a_single_episode_torrent_and_never_a_finished_one() {
        let mut t = torrent("h", "[G] Example Show - 05 (1080p).mkv", 0);
        t.progress = 0.5;
        assert_eq!(
            cancel_plan(&eps(&[5]), &plain(), &t, &[]),
            CancelPlan::Whole
        );
        assert_eq!(
            cancel_plan(&eps(&[4]), &plain(), &t, &[]),
            CancelPlan::Nothing
        );
        assert_eq!(
            cancel_plan(&eps(&[]), &plain(), &t, &[]),
            CancelPlan::Nothing
        );
        t.progress = 1.0;
        assert_eq!(
            cancel_plan(&eps(&[5]), &plain(), &t, &[]),
            CancelPlan::Nothing
        );
        // A name that says no episode is never cancelled
        let mut u = torrent("u", "Some Film (2020)", 0);
        u.progress = 0.1;
        assert_eq!(
            cancel_plan(&eps(&[1]), &plain(), &u, &[]),
            CancelPlan::Nothing
        );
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
            season: Some(Number(1)),
            episode: 2,
            old: vec![paths[1].clone(), paths[3].clone(), "/etc/passwd".into()],
        };
        let (got, sources) = store.read(|c| trash_candidates(c, 1, &entry, &[])).unwrap();
        assert_eq!(
            got,
            vec![paths[1].clone()],
            "an extra and a stranger are not episode 2"
        );
        assert_eq!(sources.len(), 1);
    }

    #[test]
    fn a_directory_in_a_listed_path_is_never_trashed() {
        let (_d, store, paths) = library();
        std::fs::remove_file(&paths[2]).unwrap();
        std::fs::create_dir(&paths[2]).unwrap();
        let entry = Replacement {
            season: Some(Number(1)),
            episode: 3,
            old: vec![paths[2].clone()],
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
                    season: None,
                    episodes: vec![2],
                },
                // Episodes 1, 3 and 7 (the library has no 7), repeated
                ReplaceItem {
                    item: 1,
                    season: None,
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
                season: Some(Number(1)),
                episode: 2,
                old: vec![paths[1].clone()]
            }]
        );
        assert_eq!(got[1].magnet, "");
        assert_eq!(
            got[1].replace,
            vec![
                Replacement {
                    season: Some(Number(1)),
                    episode: 1,
                    old: vec![paths[0].clone()]
                },
                Replacement {
                    season: Some(Number(1)),
                    episode: 3,
                    old: vec![paths[2].clone()]
                },
            ],
            "sorted, deduplicated, and an episode with no file is no replacement"
        );
    }

    /// The library with one show in `folder` and these files, each with the season the scan
    /// stores for it.
    fn holding(
        folder: &str,
        files: &[(&str, Option<u32>)],
    ) -> (tempfile::TempDir, std::sync::Arc<Store>, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Anime");
        let show = root.join(folder);
        let store = Store::open(&dir.path().join("a.db")).unwrap();
        let rows: Vec<(String, Option<u32>)> = files
            .iter()
            .map(|(name, season)| {
                let p = show.join(name);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(&p, b"x").unwrap();
                (p.to_string_lossy().into_owned(), *season)
            })
            .collect();
        let paths = rows.iter().map(|(p, _)| p.clone()).collect();
        let (r, s) = (
            root.to_string_lossy().into_owned(),
            show.to_string_lossy().into_owned(),
        );
        store
            .write(move |c| {
                c.execute("INSERT INTO sources (id, path, added_at) VALUES (1, ?1, 0)", [&r])?;
                c.execute(
                    "INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES (1, 1, 'show', ?1, 'Example Show', 0)",
                    [&s],
                )?;
                for (p, season) in &rows {
                    c.execute(
                        "INSERT INTO files (series_id, path, size, mtime, kind, number, season, label, episode_key, seen_at) VALUES (1, ?1, 1, 0, 'episode', 3, ?2, '', '3', 0)",
                        params![p, season],
                    )?;
                }
                Ok(())
            })
            .unwrap();
        (dir, store, paths)
    }

    /// One series with `S01E03` and `S02E03`, the second season also in a folder of its own
    /// with a file whose name states no season.
    fn two_seasons() -> (tempfile::TempDir, std::sync::Arc<Store>, Vec<String>) {
        holding(
            "Example Show",
            &[
                ("Example Show S01E03.mkv", Some(1)),
                ("Example Show S02E03.mkv", Some(2)),
                ("Season 2/Example Show - 03.mkv", Some(2)),
            ],
        )
    }

    fn replacing(title: &str, replace: Vec<ReplaceItem>, store: &Store) -> Vec<Replacement> {
        let options = DownloadOptions {
            series: Some(1),
            replace,
            ..DownloadOptions::default()
        };
        let mut got = prepare(store, &[release(title, "x")], &options).unwrap();
        assert!(got.len() <= 1);
        got.pop().map(|f| f.replace).unwrap_or_default()
    }

    fn third(season: Option<Season>) -> ReplaceItem {
        ReplaceItem {
            item: 0,
            season: season.map(|s| s.to_string()),
            episodes: vec![3],
        }
    }

    /// The old files that go to the trash once `title` has finished as `t` with `files`.
    fn trashed(title: &str, t: &Torrent, files: &[TorrentFile], store: &Store) -> Vec<String> {
        let show = store.read(|c| Show::read(c, Some(1), &[])).unwrap();
        let mut out: Vec<String> = replacing(title, vec![third(None)], store)
            .iter()
            .filter(|e| {
                episode_ready(
                    (e.season.unwrap(), e.episode),
                    &show.reader,
                    title,
                    t,
                    files,
                )
            })
            .flat_map(|e| store.read(|c| trash_candidates(c, 1, e, &[])).unwrap().0)
            .collect();
        out.sort();
        out
    }

    fn done(name: &str) -> Torrent {
        let mut t = torrent("h", name, 0);
        t.progress = 1.0;
        t
    }

    #[test]
    fn replacing_an_episode_takes_its_own_seasons_files_only() {
        let (_d, store, paths) = two_seasons();
        let [one, two, two_b] = [0, 1, 2].map(|i| paths[i].clone());
        for (title, old) in [
            ("Example Show S01E03", vec![one.clone()]),
            ("Example Show S02E03", vec![two.clone(), two_b.clone()]),
            (
                "[New] Example Show S2 - 03",
                vec![two.clone(), two_b.clone()],
            ),
            // One that names no season is read as the library reads it, season 1
            ("[New] Example Show - 03", vec![one.clone()]),
            ("Example Show S03E03", vec![]),
            // Words go by another count than the codes, so only the folder is surely theirs
            ("[New] Example Show Season 2 - 03", vec![two_b.clone()]),
            // Later seasons that cannot be told are none of these
            ("[New] Example Show II - 03", vec![two_b.clone()]),
            ("[New] Example Show Second Season - 03", vec![]),
            ("[New] Example Show Final Season - 03", vec![]),
        ] {
            assert_eq!(trashed(title, &done(title), &[], &store), old, "{title}");
        }
        // The page can name the one season it means
        let asked = replacing("Example Show S02E03", vec![third(Some(Number(1)))], &store);
        assert!(asked.is_empty());
        let mut bad = third(None);
        bad.season = Some("two".into());
        let options = DownloadOptions {
            series: Some(1),
            replace: vec![bad],
            ..DownloadOptions::default()
        };
        assert!(prepare(&store, &[release("Example Show S02E03", "x")], &options).is_err());
    }

    #[test]
    fn old_files_whose_season_is_in_doubt_stay() {
        // The scan gives every file of the pack's folder its first season
        let (_d, store, paths) = holding(
            "[Old] Example Show S01-S02 [BD]",
            &[
                ("Example Show S1 - 03.mkv", Some(1)),
                ("Example Show S2 - 03.mkv", Some(1)),
                ("Example Show - 03.mkv", Some(1)),
            ],
        );
        let title = "Example Show S01E03";
        assert_eq!(trashed(title, &done(title), &[], &store), paths[..1]);

        let (_d, store, paths) = holding(
            "Example Show",
            &[
                ("Example Show - 03.mkv", None),
                ("2nd Season/Example Show - 03.mkv", None),
                ("Example Show S03E03.mkv", Some(3)),
                ("Example Show The Final Season 03.mkv", None),
            ],
        );
        for (title, at) in [("Example Show S01E03", 0), ("Example Show S03E03", 2)] {
            assert_eq!(trashed(title, &done(title), &[], &store), paths[at..=at]);
        }
        assert!(
            replacing(
                "Example Show The Final Season 01-16",
                vec![third(None)],
                &store
            )
            .is_empty()
        );
    }

    #[test]
    fn a_sequel_in_a_folder_of_its_own_is_still_replaced() {
        let (_d, store, paths) =
            holding("Example Show II", &[("Example Show S02E03.mkv", Some(2))]);
        for title in ["[New] Example Show II - 03", "Example Show S02E03"] {
            assert_eq!(trashed(title, &done(title), &[], &store), paths, "{title}");
        }
        let title = "Example Show S01E03";
        assert!(trashed(title, &done(title), &[], &store).is_empty());
    }

    #[test]
    fn a_batch_of_both_seasons_replaces_each_by_its_own_file() {
        let (_d, store, paths) = two_seasons();
        let title = "Example Show S01-S02 (Batch)";
        let mut t = torrent("h", "Example Show (Batch)", 0);
        t.progress = 0.8;
        let mut files = vec![
            file("Example Show/Season 1/Example Show - 03.mkv", 0.5, 1),
            file("Example Show/Season 2/Example Show - 03.mkv", 1.0, 1),
        ];
        assert_eq!(
            trashed(title, &t, &files, &store),
            paths[1..],
            "season 1's still downloads"
        );
        files[0].name = "Example Show/Example Show S01E03.mkv".into();
        files[0].progress = 1.0;
        files[1].name = "Example Show/Example Show S02E03.mkv".into();
        files[1].progress = 0.5;
        assert_eq!(
            trashed(title, &t, &files, &store),
            paths[..1],
            "season 2's still downloads"
        );
        // A file that names neither season replaces neither
        for name in [
            "Example Show/Example Show - 03.mkv",
            "Example Show III/Example Show III - 03.mkv",
        ] {
            files[0].name = format!("Example Show S01-S02/{name}");
            assert!(trashed(title, &t, &files, &store).is_empty(), "{name}");
        }
        // Nor does a special with the number
        files[0].name = "Example Show S02/Specials/Example Show - 03.mkv".into();
        assert!(trashed(title, &t, &files, &store).is_empty());
    }

    #[test]
    fn a_pack_of_one_season_brings_that_one() {
        let (_d, store, paths) = two_seasons();
        let seasons = |title| -> Vec<_> {
            let got = replacing(title, vec![third(None)], &store);
            got.iter().flat_map(|r| r.old.clone()).collect()
        };
        assert_eq!(
            seasons("Example Show S02 Complete Series"),
            paths[1..].to_vec()
        );
        assert_eq!(seasons("Example Show Complete Series").len(), 3);
        let show = plain();
        let mut running = torrent("h", "Example Show S01E03.mkv", 0);
        running.progress = 0.5;
        let plan = |title: &str| {
            let asks = [Ask {
                brings: show.release(title),
                only: None,
                episodes: [3].into(),
            }];
            cancel_plan(&asks, &show, &running, &[])
        };
        assert_eq!(
            plan("Example Show S02 Complete Series"),
            CancelPlan::Nothing
        );
        assert_eq!(plan("Example Show S01-S02"), CancelPlan::Whole);
    }

    #[test]
    fn a_single_file_is_ready_for_its_own_season_only() {
        let t = done("Example Show S02E03.mkv");
        let ready = |season, title: &str, t: &Torrent, files: &[TorrentFile]| {
            episode_ready((season, 3), &plain(), title, t, files)
        };
        assert!(ready(Code(2), "", &t, &[]));
        assert!(!ready(Number(1), "", &t, &[]));
        // A file that states none goes by the torrent, then the release, then the show
        let bare = [file("03.mkv", 1.0, 1)];
        assert!(ready(Code(2), "", &t, &bare));
        assert!(ready(
            Code(2),
            "Example Show S02E03",
            &done("renamed"),
            &bare
        ));
        assert!(ready(
            Number(1),
            "",
            &done("[New] Example Show - 03.mkv"),
            &[]
        ));
        assert!(!ready(
            Code(2),
            "",
            &done("[New] Example Show - 03.mkv"),
            &[]
        ));
    }

    #[test]
    fn a_subtitle_beside_the_video_is_not_the_episode() {
        let mut t = torrent("h", "Example Show S02", 0);
        t.progress = 0.4;
        let ready = |video: f64, t: &Torrent| {
            let files = [
                file("Example Show S02/Example Show S02E03.ass", 1.0, 1),
                file("Example Show S02/Example Show S02E03.mkv", video, 1),
            ];
            episode_ready((Code(2), 3), &plain(), "", t, &files)
        };
        assert!(!ready(0.4, &t));
        assert!(ready(1.0, &t));
        // Nor is a sample
        for sample in [
            "Sample/example.show.s02e03.mkv",
            "Example Show S02E03-sample.mkv",
        ] {
            let files = [
                file(&format!("Example Show S02/{sample}"), 1.0, 1),
                file("Example Show S02/Example Show S02E03.mkv", 0.4, 1),
            ];
            assert!(!episode_ready((Code(2), 3), &plain(), "", &t, &files));
        }
        let only = [file("Example Show S02E03.ass", 1.0, 1)];
        let whole = done("Example Show S02E03.ass");
        assert!(!episode_ready((Code(2), 3), &plain(), "", &whole, &only));
    }

    #[test]
    fn an_episode_set_not_to_download_is_told_from_one_the_torrent_lacks() {
        let t = done("Example Show S02");
        let files = [
            file("Example Show S02/Example Show S02E03.mkv", 0.0, 0),
            file("Example Show S02/Example Show S02E04.mkv", 1.0, 1),
        ];
        let out = |season, n| left_out((season, n), &plain(), "", &t, &files);
        assert!(out(Code(2), 3));
        assert!(!out(Code(2), 4) && !out(Code(2), 5) && !out(Number(1), 3));
    }

    #[test]
    fn a_fix_of_the_number_alone_leaves_the_season_to_the_name() {
        let (_d, store, paths) = holding(
            "[Old] Example Show S01-S02 [BD]",
            &[("Example Show S2 - 03.mkv", Some(1))],
        );
        let fix = |season: u32| {
            let path = paths[0].clone();
            store
                .write(move |c| {
                    let json = |season: u32, number: f64| {
                        let season = Some(season);
                        serde_json::to_string(&FileReading::Episode { number, season }).unwrap()
                    };
                    c.execute(
                        "INSERT OR REPLACE INTO file_fixes (path, reading, was, fixed_at)
                         VALUES (?1, ?2, ?3, 0)",
                        params![path, json(season, 3.0), json(1, 2.0)],
                    )?;
                    c.execute("UPDATE files SET season = ?1", [season])?;
                    Ok(())
                })
                .unwrap();
            let show = store.read(|c| Show::read(c, Some(1), &[])).unwrap();
            show.files[0].1
        };
        assert_eq!(fix(1), Some(Code(2)));
        assert_eq!(fix(3), Some(Number(3)));
    }

    #[test]
    fn a_match_is_read_past_the_film_between_two_seasons() {
        let (_d, store, _) = holding("Example Show", &[("Example Show - 03.mkv", Some(1))]);
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO anilist_media (id, title_romaji, format, year) VALUES
                       (1, 'Example Show', 'TV', 2001), (2, 'Example Show the Film', 'MOVIE', 2003),
                       (3, 'Example Show: Harbour', 'TV', 2005);
                     INSERT INTO relations (from_id, to_id, relation) VALUES
                       (3, 2, 'PREQUEL'), (1, 2, 'SEQUEL');
                     UPDATE series SET anilist_id = 3;",
                )?;
                Ok(())
            })
            .unwrap();
        let show = store.read(|c| Show::read(c, Some(1), &[])).unwrap();
        // The first show's episode, by its name and its year
        let first = "[New] Example Show - 03 (1080p)";
        assert!(!show.reader.release(first).brings(show.files[0].1.unwrap()));
        assert_ne!(show.files[0].1, Some(Number(1)));
        // Its own can say the year the first came out
        let own = |year: u32| {
            let title = format!("Example Show Harbour ({year}) - 03");
            show.reader.release(&title)
        };
        assert_eq!(own(2001), Said::One(Season::Own));
        assert_eq!(own(2019), Said::Unclear);
    }

    #[test]
    fn a_tvmaze_match_says_the_shows_year() {
        let (_d, store, _) = holding("Example Show", &[("Example Show - S01E03.mkv", Some(1))]);
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO tvmaze_shows (id, name, premiered, fetched_at)
                       VALUES (7, 'Example Show', '2001-04-05', 0);
                     UPDATE series SET tvmaze_id = 7, provider = 'tvmaze';",
                )?;
                Ok(())
            })
            .unwrap();
        let show = store.read(|c| Show::read(c, Some(1), &[])).unwrap();
        let said = |title: &str| show.reader.release(title);
        assert_eq!(
            said("Example.Show.2019.S01E03.1080p.WEB.x264-GRP"),
            Said::Unclear
        );
        assert_eq!(
            said("Example.Show.2001.S01E03.1080p.WEB"),
            Said::One(Number(1))
        );
    }

    #[test]
    fn a_packs_own_files_never_change_what_the_old_ones_are() {
        let (_d, store, paths) = holding(
            "Example Show Final Season",
            &[
                ("Example Show Final Season - 03.mkv", Some(1)),
                ("Pack/Example Show S04E03.mkv", Some(4)),
            ],
        );
        let season = |written: &[String]| {
            let show = store.read(|c| Show::read(c, Some(1), written)).unwrap();
            let old = show.files.iter().find(|f| f.2 == paths[0]).unwrap();
            old.1
        };
        assert_eq!(season(&paths[1..]), Some(Season::Own));
        assert_ne!(season(&[]), Some(Season::Own));
    }

    #[test]
    fn a_season_kept_two_ways_is_one_replacement() {
        let (_d, store, paths) = holding(
            "Example Show",
            &[
                ("Example Show S02E03.mkv", Some(2)),
                ("Season 2/Example Show - 03.mkv", Some(2)),
            ],
        );
        let got = replacing("Example Show S02E03", vec![third(None)], &store);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].season, Some(Code(2)));
        assert_eq!(got[0].old.len(), paths.len());
        // A plain 2 beside a code and words is either's, so it joins neither
        let old = [(Number(2), "a"), (Code(2), "b"), (Season::Words(2), "c")]
            .map(|(s, p)| ((s, 3), vec![p.to_string()]));
        assert_eq!(one_each(old.clone().into()), old.into());
    }

    #[test]
    fn a_show_that_follows_another_season_is_not_the_first() {
        let (_d, store, paths) = holding("Harbour Arc", &[("Harbour Arc - 03.mkv", None)]);
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO anilist_media (id, title_romaji, format) VALUES
                        (1, 'Example Show', 'TV'), (2, 'Harbour Arc', 'TV'), (3, 'The Pier', 'MOVIE');
                     INSERT INTO relations (from_id, to_id, relation) VALUES (2, 3, 'PREQUEL');
                     UPDATE series SET anilist_id = 2;",
                )?;
                Ok(())
            })
            .unwrap();
        let season = || {
            let got = replacing("[New] Harbour Arc - 03", vec![third(None)], &store);
            assert_eq!(got[0].old, paths);
            got[0].season
        };
        assert_eq!(season(), Some(Number(1)), "a film came before it");
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO relations (from_id, to_id, relation) VALUES (2, 1, 'PREQUEL')",
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(season(), Some(Season::Own));
        assert!(replacing("[New] Example Show - 03", vec![third(None)], &store).is_empty());
    }

    #[test]
    fn cancelling_leaves_another_seasons_download_alone() {
        let season_two = asks(Code(2), &[3]);
        let plan =
            |t: &Torrent, files: &[TorrentFile]| cancel_plan(&season_two, &plain(), t, files);
        let mut t = torrent("h", "Example Show S01E03.mkv", 0);
        t.progress = 0.5;
        assert_eq!(plan(&t, &[]), CancelPlan::Nothing);
        t.name = "Example Show S02E03.mkv".into();
        assert_eq!(plan(&t, &[]), CancelPlan::Whole);
        t.name = "Example Show (Batch)".into();
        let files = [
            file("Example Show/Example Show S01E03.mkv", 0.2, 1),
            file("Example Show/Example Show S02E03.mkv", 0.2, 1),
        ];
        assert_eq!(plan(&t, &files), CancelPlan::Skip(vec![1]));
        // The torrent's name speaks for files that state no season
        t.name = "Example Show S02 [1080p]".into();
        let bare = [
            file("Example Show - 03.mkv", 0.2, 1),
            file("Example Show - 04.mkv", 0.2, 1),
        ];
        assert_eq!(plan(&t, &bare), CancelPlan::Skip(vec![0]));
    }

    #[test]
    fn a_replacement_saved_without_a_season_never_guesses_between_two() {
        let (_d, store, paths) = two_seasons();
        // As a build before #2197 wrote it
        let saved: Followup = serde_json::from_value(serde_json::json!({
            "id": 1, "created_at": 5, "title": "Example Show S02E03", "magnet": "", "hash": "h",
            "sequential": false, "series": 1, "replace": [{"episode": 3, "old": paths}]
        }))
        .unwrap();
        let entry = &saved.replace[0];
        assert_eq!(entry.season, None);
        let read = || {
            store
                .read(|c| {
                    let kept = season_kept(&Show::read(c, Some(1), &[])?, entry);
                    Ok((kept, trash_candidates(c, 1, entry, &[])?.0))
                })
                .unwrap()
        };
        assert_eq!(read(), (Kept::Dropped, vec![]));
        let forget = |sql: &'static str| {
            store
                .write(move |c| {
                    c.execute(sql, [])?;
                    Ok(())
                })
                .unwrap()
        };
        forget("DELETE FROM files WHERE season = 1");
        assert_eq!(read(), (Kept::Season(Number(2)), paths[1..].to_vec()));
        forget("DELETE FROM files");
        assert_eq!(read(), (Kept::Waits, vec![]));
        // One saved with its season comes back as it was
        let kept = Replacement {
            season: Some(Code(2)),
            episode: 3,
            old: Vec::new(),
        };
        let json = serde_json::to_value(&kept).unwrap();
        assert_eq!(json["season"], "s2");
        assert_eq!(serde_json::from_value::<Replacement>(json).unwrap(), kept);
    }

    #[test]
    fn the_page_reads_what_is_here_season_by_season() {
        let (_d, store, _) = two_seasons();
        let titles = [
            "Example Show S02E03",
            "[New] Example Show - 03",
            "Example Show S01-S02",
            "Example Show Complete Series",
            "Example Show Final Season - 03",
        ]
        .map(String::from);
        let carried = |path: &str, torrent: &str| CarriedFile {
            path: path.into(),
            torrent: torrent.into(),
        };
        let files = [
            carried("Example Show/Season 2/03.mkv", "Example Show"),
            carried("", "Example Show - 03.mkv"),
            carried("Example Show - 03.mkv", "Example Show S02 [1080p]"),
            carried("Example Show - 03.mkv", "Example Show S01+S02"),
        ];
        let of = |season: &str| SeasonEpisodes {
            season: season.into(),
            episodes: vec![3],
        };
        let keys = |list: &[&str]| Some(list.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            read_seasons(&store, Some(1), &titles, &files).unwrap(),
            Reply::Seasons {
                here: vec![of("1"), of("2"), of("s2")],
                titles: vec![
                    keys(&["2", "s2"]),
                    keys(&["1"]),
                    keys(&["1", "2", "s2"]),
                    None,
                    keys(&[]),
                ],
                files: ["2", "1", "s2"]
                    .map(|k| Some(k.to_string()))
                    .into_iter()
                    .chain([None])
                    .collect(),
            }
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
