//! The airing refresh: the cheapest fetch the core makes, and the only
//! one that runs on its own schedule.
//!
//! A releasing series' next broadcast moves. A full refresh would answer
//! that with four provider calls and a rewrite of the whole record; this
//! job asks AniList for the schedule alone, and Jikan for the titles when
//! there is a MAL id to ask about. That makes it cheap enough to run over
//! the library at launch, and it is why nothing it writes may replace a
//! title: the schedule carries none at all, so a title already in the
//! table is the best one there will ever be. `write_episodes`'
//! `keep_titles` is that rule.
//!
//! Jikan is asked through `Metadata::jikan_episodes`, which warns at most
//! once every `metadata::OUTAGE_WINDOW` and skips Jikan for the rest of it.
//! The window lives beside the module rather than here because the full
//! fetch shares it: a launch sweep through an outage must write one line,
//! not one line per series, and must not wait on Jikan once per series
//! either. A refresh without Jikan's half deletes no future row, since the
//! one the schedule leaves out may be an episode only Jikan knew of.
//!
//! Jikan is a request per hundred episodes, so this job asks only from the
//! page that holds the first episode it can still learn about
//! (`jikan_from`, #1105); a long show costs a page or two, not all of them.
//!
//! Electron's `airingRefreshCandidate`, `refreshAiringForSeries` and
//! `AIRING_REFRESH_TTL_MS`, carried over.
//!
//! A TVmaze match takes the same window and the same rules, but there is
//! no cheaper TVmaze request than the whole show: its refresh is the full
//! fetch, one call with the episodes embedded, and `fetched_at` is its
//! clock. A TMDB series is the same again (#1625): its title fetch
//! carries every season, and the title's `fetched_at` is the clock.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::Metadata;
use crate::apply::{cards_for_all, provider_stopped};
use crate::fetch::{self, message_of};
use crate::record;
use anibeam_contract::*;
use anibeam_foundation::events::Signal;
use anibeam_foundation::jobs::{Finished, JobCtx};
use anibeam_foundation::services::Services;
use anibeam_foundation::time;
use anibeam_net::jikan::JikanEpisodes;
use anibeam_net::{tmdb, tvmaze};

/// How long a series' schedule is taken to be current. Electron's
/// `AIRING_REFRESH_TTL_MS`: a broadcast slot does not move by the hour,
/// and a library of releasing series would otherwise cost a request each
/// every time a page is opened.
pub const TTL: Duration = Duration::from_secs(6 * 60 * 60);

/// One show worth asking about. `series` is every folder matched to it,
/// so two folders on one show are one fetch and both their cards are told
/// (#1326). The first is the one the candidate is named by, `folder_name`
/// in the log lines: the series asked about for a single refresh, the
/// lowest id for the sweep. The rest follow in id order.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub series: Vec<u64>,
    pub behind: Behind,
    pub folder_name: String,
}

/// The record a candidate's schedule lives in. `mal_id` decides whether
/// Jikan is asked at all.
#[derive(Clone, Debug)]
pub enum Behind {
    Anilist {
        anilist_id: u64,
        mal_id: Option<u64>,
    },
    Tvmaze {
        show_id: u64,
    },
    Tmdb {
        kind: TmdbKind,
        id: u64,
    },
}

/// The join a candidate is decided from. The `anilist_media`, the
/// `tvmaze_shows` and the `tmdb_titles` joins are what make an unmatched
/// series and a MAL-only match disappear from it: a NULL id matches no
/// row. The TVmaze and the TMDB halves read the record's last fetch as
/// its refresh stamp. A TMDB match that keeps an AniList id is an AniList
/// match the way the series page, the refresh and the player take it, so
/// only the AniList half has it (#1645). The id's foreign key means its
/// record is always there for that half to find.
const ELIGIBILITY_SQL: &str = "SELECT * FROM (
    SELECT s.id AS id, s.anilist_id,
           coalesce(s.mal_id, (SELECT z.mal_id FROM anizip_shows z WHERE z.anilist_id = s.anilist_id)) AS mal_id,
           NULL AS show_id, s.folder_name, m.status, m.airing_refreshed_at,
           EXISTS (SELECT 1 FROM files f WHERE f.series_id = s.id) AS has_files,
           NULL AS tmdb_kind, NULL AS tmdb_id
    FROM series s JOIN anilist_media m ON m.id = s.anilist_id
    UNION ALL
    SELECT s.id, NULL, NULL, t.id, s.folder_name, t.status, t.fetched_at,
           EXISTS (SELECT 1 FROM files f WHERE f.series_id = s.id), NULL, NULL
    FROM series s JOIN tvmaze_shows t ON t.id = s.tvmaze_id AND s.provider = 'tvmaze'
    UNION ALL
    SELECT s.id, NULL, NULL, NULL, s.folder_name, d.status, d.fetched_at,
           EXISTS (SELECT 1 FROM files f WHERE f.series_id = s.id), d.kind, d.id
    FROM series s JOIN tmdb_titles d ON d.kind = s.tmdb_kind AND d.id = s.tmdb_id AND s.provider = 'tmdb'
                                        AND s.anilist_id IS NULL
)";

/// One row of that query, before the tests below have been applied. A
/// row is one series; `candidates` and `candidate` fold the rows of one
/// show into one `Candidate`.
struct Row {
    series: u64,
    behind: Behind,
    folder_name: String,
    status: Option<String>,
    refreshed_at: Option<i64>,
    has_files: bool,
}

fn read_row(r: &rusqlite::Row) -> rusqlite::Result<Row> {
    let status: Option<String> = r.get(5)?;
    let tmdb_kind = r
        .get::<_, Option<String>>(8)?
        .as_deref()
        .and_then(TmdbKind::from_column);
    let (behind, status) = match (r.get::<_, Option<i64>>(3)?, tmdb_kind) {
        // TMDB's status in AniList's words, the way TVmaze's is below.
        (_, Some(kind)) => (
            Behind::Tmdb {
                kind,
                id: r.get::<_, i64>(9)? as u64,
            },
            status
                .as_deref()
                .and_then(tmdb::airing_status)
                .map(|s| s.anilist_word().to_string()),
        ),
        // TVmaze's status in AniList's words, which is what `eligible`
        // and every other reader speak.
        (Some(show_id), None) => (
            Behind::Tvmaze {
                show_id: show_id as u64,
            },
            status
                .as_deref()
                .and_then(tvmaze::airing_status)
                .map(|s| s.anilist_word().to_string()),
        ),
        (None, None) => (
            Behind::Anilist {
                anilist_id: r.get::<_, i64>(1)? as u64,
                mal_id: r.get::<_, Option<i64>>(2)?.map(|v| v as u64),
            },
            status,
        ),
    };
    Ok(Row {
        series: r.get::<_, i64>(0)? as u64,
        behind,
        folder_name: r.get(4)?,
        status,
        refreshed_at: r.get(6)?,
        has_files: r.get::<_, i64>(7)? == 1,
    })
}

/// Only a series that is actually still airing has a next episode, and
/// only one with files on disk is worth a request. `force` waives the six
/// hour window and nothing else: a finished series stays finished however
/// hard it is asked for.
fn eligible(row: &Row, now: i64, force: bool) -> bool {
    if !row.has_files {
        return false;
    }
    if row.status.as_deref().and_then(AiringStatus::from_provider) != Some(AiringStatus::Releasing)
    {
        return false;
    }
    force
        || row
            .refreshed_at
            .is_none_or(|at| now.saturating_sub(at) >= ttl_secs())
}

fn ttl_secs() -> i64 {
    i64::try_from(TTL.as_secs()).unwrap_or(i64::MAX)
}

impl Behind {
    /// The record itself, without the MAL id a row may or may not carry:
    /// two rows with the same key are one show. The first half says which
    /// provider's id the second is, and for TMDB of which kind.
    fn key(&self) -> (u8, u64) {
        match *self {
            Behind::Anilist { anilist_id, .. } => (0, anilist_id),
            Behind::Tvmaze { show_id } => (1, show_id),
            Behind::Tmdb {
                kind: TmdbKind::Tv,
                id,
            } => (2, id),
            Behind::Tmdb {
                kind: TmdbKind::Movie,
                id,
            } => (3, id),
        }
    }
}

/// Folds one show's rows, in id order, into its candidate. The first row
/// names it; a MAL id any of them knows is the show's.
fn fold(rows: Vec<Row>) -> Option<Candidate> {
    let first = rows.first()?;
    let mut behind = first.behind.clone();
    let folder_name = first.folder_name.clone();
    if let Behind::Anilist { mal_id, .. } = &mut behind
        && mal_id.is_none()
    {
        *mal_id = rows.iter().find_map(|r| match r.behind {
            Behind::Anilist { mal_id, .. } => mal_id,
            Behind::Tvmaze { .. } | Behind::Tmdb { .. } => None,
        });
    }
    Some(Candidate {
        series: rows.iter().map(|r| r.series).collect(),
        behind,
        folder_name,
    })
}

/// Every row matched to the same show as `behind`, in id order.
fn rows_of(conn: &Connection, behind: &Behind) -> Result<Vec<Row>, CoreError> {
    let (column, id, kind) = match *behind {
        Behind::Anilist { anilist_id, .. } => ("anilist_id", anilist_id, None),
        Behind::Tvmaze { show_id } => ("show_id", show_id, None),
        Behind::Tmdb { kind, id } => ("tmdb_id", id, Some(kind.as_str())),
    };
    let sql = format!("{ELIGIBILITY_SQL} WHERE {column} = ?1 AND tmdb_kind IS ?2 ORDER BY id");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![id as i64, kind], read_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Whether this one series is worth a fetch right now, and if it is, the
/// show behind it with every other folder matched to that show. The
/// series asked about names the candidate.
pub fn candidate(
    conn: &Connection,
    series: u64,
    now: i64,
    force: bool,
) -> Result<Option<Candidate>, CoreError> {
    let sql = format!("{ELIGIBILITY_SQL} WHERE id = ?1");
    let row = conn
        .query_row(&sql, params![series as i64], read_row)
        .optional()?;
    let Some(row) = row.filter(|row| eligible(row, now, force)) else {
        return Ok(None);
    };
    let mut rows = rows_of(conn, &row.behind)?;
    rows.retain(|r| r.series != series);
    rows.insert(0, row);
    Ok(fold(rows))
}

/// Every show worth a fetch right now, one candidate per show however
/// many folders are matched to it, in the order of its lowest series id,
/// which is what the launch sweep walks. A show is due when any of its
/// folders is: the status and the stamp are the show's, only the files
/// are the folder's.
pub fn candidates(conn: &Connection, now: i64) -> Result<Vec<Candidate>, CoreError> {
    let sql = format!("{ELIGIBILITY_SQL} ORDER BY id");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map([], read_row)?
        .collect::<Result<Vec<_>, _>>()?;
    // Groups in the order of their first row, which is the lowest id.
    let mut shows: Vec<Vec<Row>> = Vec::new();
    let mut at: HashMap<(u8, u64), usize> = HashMap::new();
    for row in rows {
        match at.get(&row.behind.key()) {
            Some(&i) => shows[i].push(row),
            None => {
                at.insert(row.behind.key(), shows.len());
                shows.push(vec![row]);
            }
        }
    }
    Ok(shows
        .into_iter()
        .filter(|group| group.iter().any(|row| eligible(row, now, false)))
        .filter_map(fold)
        .collect())
}

/// Whether this build can fetch the record behind `cand`. A TMDB match in
/// a data folder a build with the key wrote stays matched in one without
/// it, but that build asks TMDB nothing, so the airing jobs skip it rather
/// than fail and stamp it on every turn.
fn askable(metadata: &Metadata, cand: &Candidate) -> bool {
    !matches!(cand.behind, Behind::Tmdb { .. }) || metadata.net.tmdb.enabled()
}

/// One series' fetch and write. The schedule is the point of it; Jikan
/// rides along for the titles of episodes the table has none for, and its
/// failure costs those titles rather than the whole refresh.
///
/// Returns whether any row actually changed. `write_episodes` cannot say,
/// so the rows are read either side of it inside the one transaction and
/// compared: the same numbers with the same titles and the same dates is
/// a refresh nobody needs to hear about.
pub async fn refresh_one(
    metadata: &Metadata,
    cand: &Candidate,
    now: i64,
) -> Result<bool, CoreError> {
    match cand.behind {
        Behind::Anilist { anilist_id, mal_id } => {
            refresh_anilist(metadata, anilist_id, mal_id, now).await
        }
        Behind::Tvmaze { show_id } => refresh_tvmaze(metadata, show_id, now).await,
        Behind::Tmdb { kind, id } => refresh_tmdb(metadata, kind, id, now).await,
    }
}

async fn refresh_anilist(
    metadata: &Metadata,
    anilist_id: u64,
    mal_id: Option<u64>,
    now: i64,
) -> Result<bool, CoreError> {
    let schedule = metadata.net.anilist.schedule(anilist_id).await?;
    let from = match mal_id {
        Some(_) => metadata
            .services
            .store
            .read(move |c| jikan_from(c, anilist_id, now))?,
        None => 1,
    };
    let jikan = match mal_id {
        Some(mal_id) => metadata.jikan_episodes_from(mal_id, from).await,
        None => JikanEpisodes::whole(Vec::new()),
    };
    let whole = jikan.whole;
    // Only a refresh that asked Jikan has a say in what is still owed. One
    // that read from a later page may write a series owed, but never cross
    // one off: the holes an outage left may sit before its first page, and
    // the owed walk's whole read is what fills them.
    let owed = mal_id.and_then(|_| {
        let owes = crate::team::owes_titles(&jikan);
        (owes || from == 1).then_some(owes)
    });
    let jikan = jikan.episodes;
    // No streaming titles: this job never fetches the enrichment they come
    // from, and an empty list is not an instruction to clear anything.
    let rows = record::merge_episodes(Some(&schedule), &[], &jikan);
    let status = schedule.status.clone();
    // ani.zip's answer goes stale as the season airs: TheTVDB gains the new
    // episodes, their titles and their stills after broadcast (#1036). A
    // show it answered for is asked again once that answer is older than
    // this window; one it was never asked about is the launch walk's.
    let anizip_due = metadata
        .services
        .store
        .read(move |c| crate::anizip::due(c, anilist_id, now))
        .unwrap_or(false);
    let anizip = if anizip_due {
        metadata.anizip_show(anilist_id).await
    } else {
        crate::anizip::AniZipRead::Failed
    };
    let changed = metadata
        .services
        .store
        .tx_async(move |tx| {
            let before = stored(tx, anilist_id)?;
            let details_before = crate::anizip::fingerprint(tx, anilist_id)?;
            crate::anizip::write(tx, anilist_id, &anizip, now)?;
            let details_changed = details_before != crate::anizip::fingerprint(tx, anilist_id)?;
            if whole {
                record::write_episodes(tx, anilist_id, &rows, true, now)?;
            } else {
                record::upsert_episodes(tx, anilist_id, &rows, true)?;
            }
            if let Some(owed) = owed {
                crate::owed::mark(tx, anilist_id, owed)?;
            }
            let status_changed = write_status(tx, anilist_id, status.as_deref())?;
            stamp(tx, anilist_id, now)?;
            Ok(status_changed || details_changed || before != stored(tx, anilist_id)?)
        })
        .await?;
    // A season ani.zip still has no episodes for walks its franchise again
    // on the same clock (#1461).
    let fallback_due = metadata
        .services
        .store
        .read(move |c| crate::fallback::due(c, anilist_id, now))
        .unwrap_or(false);
    let fell_back = fallback_due
        && crate::fallback::run(metadata, anilist_id, now, None)
            .await
            .unwrap_or(false);
    let changed = changed || fell_back;
    // A fresh ani.zip answer may map the show to a TheTVDB series whose logos
    // fanart.tv or TheTVDB have not been asked about (#1470, #1576).
    if anizip_due {
        crate::logos::follow_up(metadata, crate::logos::Show::Anilist(anilist_id));
    }
    if anizip_due || fallback_due {
        let urls = metadata
            .services
            .store
            .write_async(move |c| crate::anizip::image_urls(c, anilist_id))
            .await
            .unwrap_or_default();
        metadata.net.images.ensure(&urls).await;
    }
    Ok(changed)
}

/// How far back an untitled episode is still worth asking Jikan about.
/// Jikan often lists a new episode before it has a title and adds the
/// title days later, sometimes after the next episode's.
const LATE_TITLE: i64 = 30 * 86_400;

/// The first episode Jikan can still tell this refresh anything about
/// (#1105). `keep_titles` means a stored title never changes here, so
/// nothing up to the highest titled row is worth asking for again, with
/// two exceptions the read must reach: a row still in the future, since
/// Jikan's silence about one is what drops it, and an untitled row that
/// aired inside `LATE_TITLE`, whose title may still come. An older
/// untitled row below the highest titled one is left to the full fetch
/// and the owed walk, which read every page. With no rows at all the
/// read starts at episode one.
fn jikan_from(conn: &Connection, anilist_id: u64, now: i64) -> Result<u32, CoreError> {
    let (titled, future, late): (Option<i64>, Option<i64>, Option<i64>) = conn.query_row(
        "SELECT max(CASE WHEN title IS NOT NULL THEN number END),
                min(CASE WHEN aired_at > ?2 THEN number END),
                min(CASE WHEN title IS NULL AND aired_at > ?3 THEN number END)
         FROM anilist_episodes WHERE anilist_id = ?1",
        params![anilist_id as i64, now, now.saturating_sub(LATE_TITLE)],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let after_titled = titled.map_or(1, |n| n.saturating_add(1));
    let from = [future, late]
        .into_iter()
        .flatten()
        .fold(after_titled, i64::min);
    Ok(u32::try_from(from.max(1)).unwrap_or(1))
}

/// A TVmaze show's turn: the whole show fetched again and written whole,
/// compared either side the way the AniList half compares its rows. A
/// new poster comes in with it, and the stills of new episodes on disk. A
/// show owed a logo ask gets one, the way an AniList show does when ani.zip
/// answers again (#1651).
async fn refresh_tvmaze(metadata: &Metadata, show_id: u64, now: i64) -> Result<bool, CoreError> {
    let show = fetch::fetch_show(metadata, show_id).await?;
    let mut urls = fetch::show_image_urls(&show);
    let changed = metadata
        .services
        .store
        .tx_async(move |tx| {
            let before = stored_show(tx, show_id)?;
            fetch::write_show(tx, &show, now)?;
            Ok(before != stored_show(tx, show_id)?)
        })
        .await?;
    crate::logos::follow_up(metadata, crate::logos::Show::Tvmaze(show_id));
    urls.extend(
        metadata
            .services
            .store
            .read(move |c| fetch::tvmaze_image_urls(c, show_id))
            .unwrap_or_default(),
    );
    metadata.net.images.ensure(&urls).await;
    Ok(changed)
}

/// A TMDB title's turn, the TVmaze show's again: the whole title fetched
/// and written, the match left as it is, compared either side.
async fn refresh_tmdb(
    metadata: &Metadata,
    kind: TmdbKind,
    id: u64,
    now: i64,
) -> Result<bool, CoreError> {
    let title = fetch::fetch_tmdb_title(metadata, kind, id).await?;
    let urls = title.image_urls();
    let changed = metadata
        .services
        .store
        .tx_async(move |tx| {
            let before = stored_title(tx, kind, id)?;
            fetch::write_title(tx, &title, now)?;
            Ok(before != stored_title(tx, kind, id)?)
        })
        .await?;
    metadata.net.images.ensure(&urls).await;
    Ok(changed)
}

/// A title's status and its episodes, the part of it a card draws from.
type StoredTitle = (Option<String>, Vec<(i64, i64, Option<String>, Option<i64>)>);

fn stored_title(tx: &Transaction, kind: TmdbKind, id: u64) -> Result<StoredTitle, CoreError> {
    let status: Option<String> = tx
        .query_row(
            "SELECT status FROM tmdb_titles WHERE kind = ?1 AND id = ?2",
            params![kind.as_str(), id as i64],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let mut stmt = tx.prepare(
        "SELECT season, number, name, airstamp FROM tmdb_episodes WHERE title_id = ?1 AND kind = ?2 ORDER BY season, number",
    )?;
    let rows = stmt.query_map(params![id as i64, kind.as_str()], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })?;
    Ok((status, rows.collect::<Result<Vec<_>, _>>()?))
}

/// A show's status, its cast and its episodes with their stills, the part
/// of it a card and the series page draw from (#1651).
type StoredShow = (Option<(Option<String>, Option<String>)>, Vec<StoredEpisode>);

/// One TVmaze episode as the comparison sees it: season, number, name,
/// airstamp and still.
type StoredEpisode = (i64, i64, Option<String>, Option<i64>, Option<String>);

fn stored_show(tx: &Transaction, show_id: u64) -> Result<StoredShow, CoreError> {
    let show: Option<(Option<String>, Option<String>)> = tx
        .query_row(
            "SELECT status, characters FROM tvmaze_shows WHERE id = ?1",
            params![show_id as i64],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let mut stmt = tx.prepare(
        "SELECT season, number, name, airstamp, still_url FROM tvmaze_episodes WHERE show_id = ?1 ORDER BY season, number",
    )?;
    let rows = stmt.query_map(params![show_id as i64], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
    })?;
    Ok((show, rows.collect::<Result<Vec<_>, _>>()?))
}

/// One stored row as the comparison sees it: the number, the title and
/// the date, which is every column this job can write.
type StoredRow = (i64, Option<String>, Option<i64>);

/// The rows behind one media id, in episode order.
fn stored(tx: &Transaction, anilist_id: u64) -> Result<Vec<StoredRow>, CoreError> {
    let mut stmt = tx.prepare("SELECT number, title, aired_at FROM anilist_episodes WHERE anilist_id = ?1 ORDER BY number")?;
    let rows = stmt.query_map(params![anilist_id as i64], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// The series had its turn, whether or not anything came back. Without
/// this a series AniList holds no schedule for would be asked about again
/// every time the sweep runs.
fn stamp(tx: &Transaction, anilist_id: u64, now: i64) -> Result<(), CoreError> {
    tx.execute(
        "UPDATE anilist_media SET airing_refreshed_at = ?2 WHERE id = ?1",
        params![anilist_id as i64, now],
    )?;
    Ok(())
}

/// The one field this cheap fetch may write besides episodes: the media's
/// own status, which is how a series that stopped airing ever leaves the
/// airing rail: the full fetch that would normally carry it ran once,
/// when the series was matched, and never runs again on its own. Only a
/// status AniList actually sent and the row's state disagrees with is
/// written, and nothing here may clear one.
fn write_status(
    tx: &Transaction,
    anilist_id: u64,
    status: Option<&str>,
) -> Result<bool, CoreError> {
    let Some(s) = status.filter(|s| AiringStatus::from_provider(s).is_some()) else {
        return Ok(false);
    };
    let current: Option<String> = tx
        .query_row(
            "SELECT status FROM anilist_media WHERE id = ?1",
            params![anilist_id as i64],
            |r| r.get(0),
        )
        .optional()?;
    if current.as_deref().and_then(AiringStatus::from_provider) == AiringStatus::from_provider(s) {
        return Ok(false);
    }
    tx.execute(
        "UPDATE anilist_media SET status = ?2 WHERE id = ?1",
        params![anilist_id as i64, s],
    )?;
    Ok(true)
}

async fn stamp_async(services: &Services, behind: Behind, now: i64) -> Result<(), CoreError> {
    services
        .store
        .tx_async(move |tx| match behind {
            Behind::Anilist { anilist_id, .. } => stamp(tx, anilist_id, now),
            // The show's fetch is its clock, so a failed turn moves it on
            // the same way a failed AniList turn moves its stamp.
            Behind::Tvmaze { show_id } => {
                tx.execute(
                    "UPDATE tvmaze_shows SET fetched_at = ?2 WHERE id = ?1",
                    params![show_id as i64, now],
                )?;
                Ok(())
            }
            Behind::Tmdb { kind, id } => {
                tx.execute(
                    "UPDATE tmdb_titles SET fetched_at = ?3 WHERE kind = ?1 AND id = ?2",
                    params![kind.as_str(), id as i64, now],
                )?;
                Ok(())
            }
        })
        .await
}

/// What one series' turn produced. A failure that is the provider's rather
/// than the core's still counts as the turn having happened.
async fn refresh_reported(
    metadata: &Metadata,
    ctx: &JobCtx,
    cand: &Candidate,
    now: i64,
) -> Result<bool, CoreError> {
    match refresh_one(metadata, cand, now).await {
        Ok(updated) => Ok(updated),
        // A rate limit the limiter could not ride out, or nothing
        // answering at all, is the provider saying stop rather than this
        // series failing. The job ends and the series keeps its old stamp, so the
        // next run asks again.
        Err(e) if provider_stopped(&e) => Err(e),
        Err(e) => {
            ctx.emit(
                Level::Warn,
                format!(
                    "airing refresh failed for {}: {}",
                    cand.folder_name,
                    message_of(&e)
                ),
                EventBody::Notice,
            );
            stamp_async(&metadata.services, cand.behind.clone(), now).await?;
            Ok(false)
        }
    }
}

/// Starts the RefreshAiring job for one series. A series that is not a
/// candidate ends the job at once rather than refusing the call: the shell
/// asks for this on its way into a page, and "nothing to do" is an answer
/// rather than an error.
pub fn start_refresh(metadata: &Arc<Metadata>, series: u64) -> Result<u64, CoreError> {
    let known: Option<i64> = metadata.services.store.read(|c| {
        Ok(c.query_row(
            "SELECT 1 FROM series WHERE id = ?1",
            params![series as i64],
            |r| r.get(0),
        )
        .optional()?)
    })?;
    if known.is_none() {
        return Err(CoreError::NotFound {
            what: Entity::Series,
            id: series,
        });
    }
    let owner = metadata.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::RefreshAiring, move |ctx| async move {
            let now = time::now_secs();
            let cand = owner
                .services
                .store
                .write_async(move |c| candidate(c, series, now, false))
                .await?;
            let Some(cand) = cand.filter(|cand| askable(&owner, cand)) else {
                return Ok(Finished {
                    plain: None,
                    level: Level::Debug,
                    message: format!("Airing: series {series} needs no refresh"),
                    body: EventBody::AiringRefreshed {
                        series,
                        updated: false,
                    },
                });
            };
            let updated = refresh_reported(&owner, &ctx, &cand, now).await?;
            // The refresh wrote the show, so every folder matched to it
            // changed, not only the one asked about.
            if updated {
                ctx.changed_all(cards_for_all(&owner.services, cand.series.clone()).await?);
            }
            // A new date for a followed show's next episode is a new timer (#215)
            if updated {
                owner.services.bus.signal(Signal::SchedulesMoved);
            }
            Ok(Finished {
                plain: None,
                level: Level::Debug,
                message: if updated {
                    format!("Airing refreshed for {}", cand.folder_name)
                } else {
                    format!("Airing unchanged for {}", cand.folder_name)
                },
                body: EventBody::AiringRefreshed { series, updated },
            })
        }))
}

/// Starts the launch sweep: every releasing show whose schedule is older
/// than the window, one at a time, paced by the limiter. Electron's
/// `refreshAiringForLibrary`.
///
/// The list is read once, up front, so the loop is finite whatever the
/// fetches write back.
pub fn start_refresh_library(metadata: &Arc<Metadata>) -> u64 {
    let owner = metadata.clone();
    metadata
        .services
        .jobs
        .clone()
        .start(JobKind::RefreshAiring, move |ctx| async move {
            let now = time::now_secs();
            let mut work = owner
                .services
                .store
                .write_async(move |c| candidates(c, now))
                .await?;
            work.retain(|cand| askable(&owner, cand));
            let total = work.len() as u64;
            // Folders whose card the sweep pushed, and whether any show
            // changed at all, which a show whose folders all went away
            // mid-sweep still did.
            let mut updated = 0u64;
            let mut moved = false;
            for (done, cand) in work.into_iter().enumerate() {
                ctx.checkpoint()?;
                ctx.progress(done as u64, Some(total), &cand.folder_name);
                // Each series is stamped with the time its own turn came, not
                // the time the sweep started: a long walk would otherwise
                // stamp the last series hours before it was actually fetched.
                if refresh_reported(&owner, &ctx, &cand, time::now_secs()).await? {
                    moved = true;
                    let cards = cards_for_all(&owner.services, cand.series).await?;
                    updated += cards.len() as u64;
                    ctx.changed_all(cards);
                }
            }
            if moved {
                owner.services.bus.signal(Signal::SchedulesMoved);
            }
            Ok(Finished {
                plain: None,
                // The launch runs this whether anything was due or not, so
                // a sweep that changed nothing is trace rather than log.
                level: if updated == 0 {
                    Level::Debug
                } else {
                    Level::Info
                },
                message: format!("Airing refreshed for {updated} series"),
                body: EventBody::Notice,
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_foundation::store::testing;
    use serde_json::json;

    fn show(cast: serde_json::Value, still: serde_json::Value) -> tvmaze::Show {
        serde_json::from_value(json!({
            "id": 9,
            "name": "Quiet Harbour",
            "status": "Running",
            "_embedded": {
                "episodes": [ { "season": 1, "number": 1, "name": "Arrival", "image": still } ],
                "cast": cast,
            },
        }))
        .unwrap()
    }

    /// A TMDB match that keeps an AniList id is asked about once per sweep,
    /// as the AniList match every read takes it for, never a second time as
    /// TMDB (#1645). A TMDB match with no AniList id is still TMDB's.
    #[test]
    fn a_tmdb_match_that_keeps_an_anilist_id_refreshes_once_as_anilist() {
        let c = testing::conn();
        c.execute_batch(
            "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
             INSERT INTO anilist_media (id, media_type, title_romaji, status, airing_refreshed_at)
                 VALUES (10, 'ANIME', 'Quiet Harbour', 'RELEASING', 0);
             INSERT INTO tmdb_titles (kind, id, name, status, fetched_at) VALUES
                 ('tv', 20, 'Quiet Harbour', 'Returning Series', 0),
                 ('tv', 30, 'Low Tide', 'Returning Series', 0);
             INSERT INTO series (id, source_id, kind, path, folder_name, added_at, provider, anilist_id, tmdb_kind, tmdb_id)
                 VALUES (1, 1, 'show', '/tv/Quiet Harbour', 'Quiet Harbour', 0, 'tmdb', 10, 'tv', 20),
                        (2, 1, 'show', '/tv/Low Tide', 'Low Tide', 0, 'tmdb', NULL, 'tv', 30);
             INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, seen_at) VALUES
                 (1, '/tv/Quiet Harbour/01.mkv', 1, 0, 'episode', 1, '01', '1', 0),
                 (2, '/tv/Low Tide/01.mkv', 1, 0, 'episode', 1, '01', '1', 0);",
        )
        .unwrap();
        let now = ttl_secs() * 2;
        let behind: Vec<(Vec<u64>, (u8, u64))> = candidates(&c, now)
            .unwrap()
            .into_iter()
            .map(|cand| (cand.series, cand.behind.key()))
            .collect();
        assert_eq!(behind, [(vec![1], (0, 10)), (vec![2], (2, 30))]);
        let one = candidate(&c, 1, now, false).unwrap().unwrap();
        assert_eq!((one.series, one.behind.key()), (vec![1], (0, 10)));
    }

    /// A refresh that only brings a new cast or a new still counts as a
    /// change, so the open series page is drawn again (#1651).
    #[test]
    fn a_new_cast_or_still_counts_as_a_change() {
        let mut c = testing::conn();
        let tx = c.transaction().unwrap();
        fetch::write_show(&tx, &show(json!([]), json!(null)), 100).unwrap();
        let first = stored_show(&tx, 9).unwrap();
        fetch::write_show(&tx, &show(json!([]), json!(null)), 200).unwrap();
        assert_eq!(first, stored_show(&tx, 9).unwrap());

        let cast = json!([{ "person": { "name": "Alex Example" },
                            "character": { "name": "Mira Quill" },
                            "self": false, "voice": false }]);
        fetch::write_show(&tx, &show(cast.clone(), json!(null)), 300).unwrap();
        let recast = stored_show(&tx, 9).unwrap();
        assert_ne!(first, recast);

        let still = json!({ "original": "https://static.example.com/still/1-1.jpg" });
        fetch::write_show(&tx, &show(cast, still), 400).unwrap();
        assert_ne!(recast, stored_show(&tx, 9).unwrap());
    }
}
