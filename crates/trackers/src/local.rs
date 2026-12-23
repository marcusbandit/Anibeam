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

/// Puts a series on Rewatching on the list kept here, with the episodes up
/// to `progress` counted as seen again: the list has no count of its own, so
/// what is finished here from now on comes on top (#1915).
pub fn start_rewatch(
    conn: &Connection,
    profile: u64,
    series: u64,
    progress: u32,
    now: i64,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO rewatches (profile_id, series_id, began_at, progress) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(series_id, profile_id) DO UPDATE SET began_at = excluded.began_at, progress = excluded.progress",
        params![profile as i64, series as i64, now, progress],
    )?;
    set_status(conn, profile, series, ListStatus::Repeating, now)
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

/// An episode was finished here. The last whole-numbered one on disk ends a
/// rewatch on the list kept here, the way a mark ends one on a tracker.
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
    let last: Option<String> = conn
        .query_row(
            "SELECT episode_key FROM files
             WHERE series_id = ?1 AND kind = 'episode' AND number = CAST(number AS INTEGER)
             ORDER BY COALESCE(season, 1) DESC, number DESC LIMIT 1",
            params![series as i64],
            |r| r.get(0),
        )
        .optional()?;
    if last.as_deref() == Some(episode_key) {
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
