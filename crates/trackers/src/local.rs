//! The list kept on this device (#213): a series' list status and score
//! for whoever has no tracker account, or for a series no connected tracker
//! carries (a TVmaze show, an unmatched folder). The status menu and the
//! score picker write here instead of refusing, and a card reads it where
//! no tracker entry says otherwise. Connecting a tracker later offers to
//! move it up; until the person confirms, nothing here leaves the device.
//! The snapshot and the export read the table with their own queries.
//! Each person keeps their own (#632): the owner's rows are `local_entries`,
//! another person's `profile_local_entries`, and `local_lists` reads both.

use rusqlite::{Connection, OptionalExtension, params};

use anibeam_contract::*;
use anibeam_foundation::trust::OWNER;
use anibeam_library::classifier::parse_episode_key;
use anibeam_library::readings::specials_are_episodes;

/// A status on the list kept here. The score stays as it was.
pub fn set_status(
    conn: &Connection,
    profile: u64,
    series: u64,
    status: ListStatus,
    now: i64,
) -> Result<(), CoreError> {
    if profile == OWNER {
        conn.execute(
            "INSERT INTO local_entries (series_id, status, score, updated_at) VALUES (?1, ?2, NULL, ?3)
             ON CONFLICT(series_id) DO UPDATE SET status = excluded.status, updated_at = excluded.updated_at",
            params![series as i64, status.as_str(), now],
        )?;
    } else {
        conn.execute(
            "INSERT INTO profile_local_entries (profile_id, series_id, status, score, updated_at) VALUES (?4, ?1, ?2, NULL, ?3)
             ON CONFLICT(series_id, profile_id) DO UPDATE SET status = excluded.status, updated_at = excluded.updated_at",
            params![series as i64, status.as_str(), now, profile as i64],
        )?;
    }
    Ok(())
}

/// Notes where a rewatch begins: the episodes of `season` up to `progress`,
/// and every season before it, count as seen again (#1915). The list kept here
/// has no count of its own, so what is finished from now on comes on top.
pub fn begin_rewatch(
    conn: &Connection,
    profile: u64,
    series: u64,
    season: Option<u32>,
    progress: u32,
    now: i64,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO rewatches (profile_id, series_id, began_at, season, progress) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(series_id, profile_id) DO UPDATE SET
             began_at = excluded.began_at, season = excluded.season, progress = excluded.progress",
        params![profile as i64, series as i64, now, season, progress],
    )?;
    Ok(())
}

/// The count a tracker had a show completed at before a rewatch lowered it.
pub(crate) fn keep_total(
    conn: &Connection,
    profile: u64,
    series: u64,
    total: u32,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO rewatches (profile_id, series_id, total) VALUES (?1, ?2, ?3)
         ON CONFLICT(series_id, profile_id) DO UPDATE SET total = excluded.total",
        params![profile as i64, series as i64, total],
    )?;
    Ok(())
}

/// [`keep_total`]'s count, None when there is none.
pub(crate) fn kept_total(
    conn: &Connection,
    profile: u64,
    series: u64,
) -> Result<Option<u32>, CoreError> {
    Ok(conn
        .query_row(
            "SELECT total FROM rewatches WHERE series_id = ?1 AND profile_id = ?2",
            params![series as i64, profile as i64],
            |r| r.get::<_, Option<u32>>(0),
        )
        .optional()?
        .flatten()
        .filter(|total| *total > 0))
}

/// Whether a count within `season` is also the one a match's list entry holds:
/// it is for the first season on disk, and for a later one whose numbers run
/// on from the seasons before it. Specials are only in a folder of nothing
/// else, matched to a special's own entry. The rule of `counted_seasons` in
/// the library crate, which decides what a count ticks.
pub fn counts_the_entry(conn: &Connection, series: u64, season: u32) -> Result<bool, CoreError> {
    if season == 0 {
        let (alone, format) = conn.query_row(
            "SELECT NOT EXISTS (SELECT 1 FROM files
                 WHERE series_id = ?1 AND kind = 'episode' AND number > 0
                   AND COALESCE(season, 1) > 0),
               (SELECT m.format FROM series s JOIN anilist_media m ON m.id = s.anilist_id
                WHERE s.id = ?1)",
            params![series as i64],
            |r| Ok((r.get::<_, bool>(0)?, r.get::<_, Option<String>>(1)?)),
        )?;
        return Ok(alone && specials_are_episodes(format.as_deref()));
    }
    Ok(conn.query_row(
        "SELECT NOT EXISTS (
             SELECT 1 FROM files
             WHERE series_id = ?1 AND kind = 'episode' AND number > 0
               AND COALESCE(season, 1) > 0 AND COALESCE(season, 1) < ?2
               AND number >= (SELECT COALESCE(MIN(number), 0) FROM files
                              WHERE series_id = ?1 AND kind = 'episode' AND number > 0
                                AND COALESCE(season, 1) = ?2))",
        params![series as i64, season],
        |r| r.get(0),
    )?)
}

/// How many episodes of the first season on disk the rewatch on the list kept
/// here has seen again: the count a tracker's entry would hold.
pub fn rewatched(conn: &Connection, profile: u64, series: u64) -> Result<u32, CoreError> {
    let whole = |sql: &str| -> Result<Option<f64>, CoreError> {
        Ok(conn.query_row(sql, params![series as i64, profile as i64], |r| r.get(0))?)
    };
    let seen = whole(
        "WITH first AS (
             SELECT MIN(COALESCE(season, 1)) AS season FROM files
             WHERE series_id = ?1 AND kind = 'episode' AND number > 0 AND COALESCE(season, 1) > 0)
         SELECT MAX(f.number) FROM files f
         JOIN first ON COALESCE(f.season, 1) = first.season
         JOIN rewatches r ON r.series_id = f.series_id AND r.profile_id = ?2
         LEFT JOIN completed c ON c.series_id = f.series_id AND c.profile_id = ?2
              AND c.episode_key = f.episode_key AND c.at > r.began_at
         WHERE f.series_id = ?1 AND f.kind = 'episode' AND f.number >= 1
           AND (c.at IS NOT NULL OR first.season < COALESCE(r.season, first.season))",
    )?;
    let began = whole(
        "SELECT CASE WHEN r.season IS NULL OR r.season = (
                    SELECT MIN(COALESCE(season, 1)) FROM files
                    WHERE series_id = ?1 AND kind = 'episode' AND number > 0 AND COALESCE(season, 1) > 0)
                THEN CAST(r.progress AS REAL) END
         FROM (SELECT 1) LEFT JOIN rewatches r ON r.series_id = ?1 AND r.profile_id = ?2",
    )?;
    Ok(seen.unwrap_or(0.0).max(began.unwrap_or(0.0)) as u32)
}

/// The person is done rewatching: nothing played before now counts as a
/// rewatch any more.
pub fn stop_rewatch(
    conn: &Connection,
    profile: u64,
    series: u64,
    now: i64,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO rewatches (profile_id, series_id, stopped_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(series_id, profile_id) DO UPDATE SET stopped_at = excluded.stopped_at",
        params![profile as i64, series as i64, now],
    )?;
    Ok(())
}

/// The status on the list kept here.
pub fn status(
    conn: &Connection,
    profile: u64,
    series: u64,
) -> Result<Option<ListStatus>, CoreError> {
    Ok(conn
        .query_row(
            "SELECT status FROM local_lists WHERE series_id = ?1 AND profile_id = ?2",
            params![series as i64, profile as i64],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
        .and_then(|s| ListStatus::from_column(&s)))
}

/// Whether an episode is the show's last. A folder holding one season goes by
/// the provider's length where it has one, so one only partly on disk is not
/// over at its newest file; numbers that all run past it count a longer run.
/// Anything else goes by the last whole-numbered file.
pub fn is_last(
    conn: &Connection,
    series: u64,
    season: u32,
    number: f64,
) -> Result<bool, CoreError> {
    let total: Option<u32> = conn
        .query_row(
            "SELECT m.episodes FROM series s JOIN anilist_media m ON m.id = s.anilist_id WHERE s.id = ?1",
            params![series as i64],
            |r| r.get::<_, Option<u32>>(0),
        )
        .optional()?
        .flatten()
        .filter(|total| *total > 0);
    let mut stmt = conn.prepare(
        "SELECT DISTINCT COALESCE(season, 1), number FROM files
         WHERE series_id = ?1 AND kind = 'episode' AND COALESCE(season, 1) > 0
           AND number >= 1 AND number = CAST(number AS INTEGER)
         ORDER BY 1, 2",
    )?;
    let disk: Vec<(u32, f64)> = stmt
        .query_map(params![series as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let (Some(first), Some(last)) = (disk.first(), disk.last()) else {
        return Ok(false);
    };
    let one_season = first.0 == last.0;
    Ok(match total.map(f64::from) {
        Some(total) if one_season && first.1 <= total => season == last.0 && number == total,
        _ => (season, number) == *last,
    })
}

/// An episode was finished here. The show's last one ends a rewatch on the
/// list kept here, the way a mark ends one on a tracker.
pub fn finish_rewatch(
    conn: &Connection,
    profile: u64,
    series: u64,
    episode_key: &str,
    now: i64,
) -> Result<(), CoreError> {
    if status(conn, profile, series)? != Some(ListStatus::Repeating) {
        return Ok(());
    }
    let Some((season, number)) = parse_episode_key(episode_key) else {
        return Ok(());
    };
    if is_last(conn, series, season, number)? {
        set_status(conn, profile, series, ListStatus::Completed, now)?;
    }
    Ok(())
}

/// A score on the list kept here, None for unrated. The status stays.
pub fn set_score(
    conn: &Connection,
    profile: u64,
    series: u64,
    score: Option<f64>,
    now: i64,
) -> Result<(), CoreError> {
    if profile == OWNER {
        conn.execute(
            "INSERT INTO local_entries (series_id, status, score, updated_at) VALUES (?1, NULL, ?2, ?3)
             ON CONFLICT(series_id) DO UPDATE SET score = excluded.score, updated_at = excluded.updated_at",
            params![series as i64, score, now],
        )?;
    } else {
        conn.execute(
            "INSERT INTO profile_local_entries (profile_id, series_id, status, score, updated_at) VALUES (?4, ?1, NULL, ?2, ?3)
             ON CONFLICT(series_id, profile_id) DO UPDATE SET score = excluded.score, updated_at = excluded.updated_at",
            params![series as i64, score, now, profile as i64],
        )?;
    }
    Ok(())
}
