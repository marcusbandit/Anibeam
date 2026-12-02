//! MyAnimeList's community score (#1654): asked of Jikan by MAL id when a
//! series' metadata is fetched, and kept as received in `mal_scores`, where
//! the cards read it as `mal_score`.
//!
//! A fetch is not the only chance a series gets. A score Jikan's outage kept
//! from being asked, one that failed on its own, one for a series matched
//! before scores existed, and a MAL-only match's, which no AniList refresh
//! ever reaches, are all asked by the walk here. Nothing runs on a timer:
//! the walk runs at launch, on the first Jikan answer after an outage
//! window, and beside a Refresh all, paced by the shared limiter. A walk
//! that finds Jikan down stops and leaves the rest for next time, and an id
//! whose ask failed waits out a backoff that doubles with each miss.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use rusqlite::{Connection, OptionalExtension, params};

use crate::Metadata;
use crate::apply::card_for;
use crate::team::ScoreAsk;
use anibeam_contract::*;
use anibeam_foundation::jobs::{Finished, JobCtx};
use anibeam_foundation::store::sql::as_i64;
use anibeam_foundation::time;
use anibeam_net::jikan::MalScore;

/// How young a score is that a fetch leaves alone: a refresh or a walk
/// minutes after the last one costs Jikan nothing for it.
pub const FRESH_SECS: i64 = 86_400;

/// How old a MAL-only match's score gets before the launch walk asks again.
/// An AniList match is asked on its own refreshes; a MAL-only one has only
/// this and its own Refresh.
pub const MAL_ONLY_STALE_SECS: i64 = 30 * 86_400;

/// The wait after an id's first miss, doubled with each one after it up to
/// `MISS_WAIT_MAX`.
const MISS_WAIT_FIRST: i64 = 3_600;
const MISS_WAIT_MAX: i64 = 7 * 86_400;

/// Keeps `score` for `mal_id`, replacing what an earlier fetch kept, and
/// forgets any miss. An answer with no score is kept too, so a score
/// MyAnimeList took away is not shown from an older fetch.
pub fn write(conn: &Connection, mal_id: u64, score: &MalScore, now: i64) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO mal_scores (mal_id, score, votes, fetched_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(mal_id) DO UPDATE SET
            score = excluded.score, votes = excluded.votes, fetched_at = excluded.fetched_at",
        params![as_i64(mal_id), score.score, score.votes.map(as_i64), now],
    )?;
    conn.execute(
        "DELETE FROM mal_score_misses WHERE mal_id = ?1",
        params![as_i64(mal_id)],
    )?;
    Ok(())
}

/// Writes down one more miss for `mal_id` and when the walk may ask again.
fn missed(conn: &Connection, mal_id: u64, now: i64) -> Result<(), CoreError> {
    let tries: i64 = conn
        .query_row(
            "SELECT tries FROM mal_score_misses WHERE mal_id = ?1",
            params![as_i64(mal_id)],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0)
        + 1;
    conn.execute(
        "INSERT INTO mal_score_misses (mal_id, tries, retry_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(mal_id) DO UPDATE SET tries = excluded.tries, retry_at = excluded.retry_at",
        params![as_i64(mal_id), tries, now + miss_wait(tries)],
    )?;
    Ok(())
}

/// The wait before asking again after `tries` misses in a row.
fn miss_wait(tries: i64) -> i64 {
    let doublings = (tries - 1).clamp(0, 16) as u32;
    MISS_WAIT_FIRST
        .saturating_mul(1 << doublings)
        .min(MISS_WAIT_MAX)
}

/// Writes what one ask came to: an answer is kept, a failure is written
/// down as a miss with its backoff, and an ask the outage window skipped
/// writes nothing, since the walk after the window asks anyway. A failure
/// that looked like an outage is a miss too: Jikan often answers one
/// anime with a 500 for days, and that id must not stop every walk.
pub(crate) fn settle(
    conn: &Connection,
    mal_id: u64,
    ask: &ScoreAsk,
    now: i64,
) -> Result<(), CoreError> {
    match ask {
        ScoreAsk::Answer(score) => write(conn, mal_id, score, now),
        ScoreAsk::Failed { .. } => missed(conn, mal_id, now),
        ScoreAsk::Down => Ok(()),
    }
}

/// Whether `mal_id` has a score younger than `FRESH_SECS`, which a fetch
/// does not ask for again.
pub fn is_fresh(conn: &Connection, mal_id: u64, now: i64) -> Result<bool, CoreError> {
    let at: Option<i64> = conn
        .query_row(
            "SELECT fetched_at FROM mal_scores WHERE mal_id = ?1",
            params![as_i64(mal_id)],
            |r| r.get(0),
        )
        .optional()?;
    Ok(at.is_some_and(|at| now - at < FRESH_SECS))
}

/// One MAL id the walk asks about: the series that carry it, whose cards
/// are drawn again, and the name the progress line shows.
struct Due {
    mal_id: u64,
    series: Vec<u64>,
    name: String,
}

/// The ids the walk asks about: every series' MAL id with no score yet,
/// and every MAL-only match's whose score is older than
/// `MAL_ONLY_STALE_SECS`, each unless a miss is still waiting out its
/// backoff. With `mal_only` every MAL-only match's id is due, whatever its
/// age or misses: that is a Refresh all asking.
fn due(conn: &Connection, now: i64, mal_only: bool) -> Result<Vec<Due>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT s.mal_id, s.id, s.folder_name FROM series s
         LEFT JOIN mal_scores m ON m.mal_id = s.mal_id
         LEFT JOIN mal_score_misses x ON x.mal_id = s.mal_id
         WHERE s.mal_id IS NOT NULL AND (
            (?3 AND s.provider = 'mal' AND s.anilist_id IS NULL)
            OR ((x.mal_id IS NULL OR x.retry_at <= ?1) AND (
                m.mal_id IS NULL
                OR (s.provider = 'mal' AND s.anilist_id IS NULL AND m.fetched_at <= ?2))))
         ORDER BY s.mal_id, s.id",
    )?;
    let rows = stmt.query_map(params![now, now - MAL_ONLY_STALE_SECS, mal_only], |r| {
        Ok((
            r.get::<_, i64>(0)? as u64,
            r.get::<_, i64>(1)? as u64,
            r.get::<_, String>(2)?,
        ))
    })?;
    let mut by_id: BTreeMap<u64, Due> = BTreeMap::new();
    for row in rows {
        let (mal_id, series, name) = row?;
        by_id
            .entry(mal_id)
            .or_insert_with(|| Due {
                mal_id,
                series: Vec::new(),
                name,
            })
            .series
            .push(series);
    }
    Ok(by_id.into_values().collect())
}

/// Starts the walk when any score is due and no walk is running: at
/// launch, and on the first Jikan answer after an outage.
pub fn start(metadata: &Arc<Metadata>) -> Option<u64> {
    start_with(metadata, false)
}

/// The walk a Refresh all starts beside its own: every MAL-only match's
/// score too, which the AniList walk cannot reach.
pub fn start_refresh(metadata: &Arc<Metadata>) -> Option<u64> {
    start_with(metadata, true)
}

fn start_with(metadata: &Arc<Metadata>, mal_only: bool) -> Option<u64> {
    let now = time::now_secs();
    let any = metadata
        .services
        .store
        .read(move |c| Ok(!due(c, now, mal_only)?.is_empty()))
        .unwrap_or(false);
    if !any || metadata.score_walking.swap(true, Ordering::SeqCst) {
        return None;
    }
    // Lowered when the job body is dropped, however it ends.
    let walking = Walking(metadata.clone());
    let owner = metadata.clone();
    Some(
        metadata
            .services
            .jobs
            .clone()
            .start(JobKind::RefreshAiring, move |ctx| async move {
                let _walking = walking;
                let read = walk(&owner, &ctx, mal_only).await?;
                Ok(Finished {
                    plain: None,
                    level: if read == 0 { Level::Debug } else { Level::Info },
                    message: format!("MyAnimeList scores read for {read} series"),
                    body: EventBody::Notice,
                })
            }),
    )
}

/// Holds `score_walking` up for as long as the walk's job body lives.
struct Walking(Arc<Metadata>);

impl Drop for Walking {
    fn drop(&mut self) {
        self.0.score_walking.store(false, Ordering::SeqCst);
    }
}

/// Every due id, one at a time, paced by the limiter. Returns how many
/// Jikan answered for. The list is read once, up front, so the walk ends
/// however the answers come out.
async fn walk(metadata: &Metadata, ctx: &Arc<JobCtx>, mal_only: bool) -> Result<u64, CoreError> {
    let now = time::now_secs();
    let work = metadata
        .services
        .store
        .write_async(move |c| due(c, now, mal_only))
        .await?;
    let total = work.len() as u64;
    let mut read = 0u64;
    for (done, item) in work.into_iter().enumerate() {
        ctx.checkpoint()?;
        ctx.progress(done as u64, Some(total), &item.name);
        let mal_id = item.mal_id;
        // A match or a refresh beside the walk may have asked already.
        let fresh = metadata
            .services
            .store
            .read(move |c| is_fresh(c, mal_id, time::now_secs()))?;
        if fresh && !mal_only {
            continue;
        }
        let ask = metadata.jikan_score(mal_id).await;
        // Inside the window: this id and the rest wait for Jikan to come back.
        if ask == ScoreAsk::Down {
            break;
        }
        let changed = metadata
            .services
            .store
            .tx_async(move |tx| {
                let before = score_of(tx, mal_id)?;
                settle(tx, mal_id, &ask, time::now_secs())?;
                Ok(score_of(tx, mal_id)? != before)
            })
            .await?;
        if matches!(ask, ScoreAsk::Answer(_)) {
            read += 1;
        }
        if changed {
            for series in item.series {
                if let Some(card) = card_for(&metadata.services, series).await? {
                    ctx.changed(card);
                }
            }
        }
        // Down by the look of it: this id waits out its backoff, and the
        // rest are asked at the next launch or once Jikan answers again.
        if ask == (ScoreAsk::Failed { outage: true }) {
            break;
        }
    }
    Ok(read)
}

/// The score the cards show for `mal_id`, if any.
fn score_of(conn: &Connection, mal_id: u64) -> Result<Option<f64>, CoreError> {
    Ok(conn
        .query_row(
            "SELECT score FROM mal_scores WHERE mal_id = ?1",
            params![as_i64(mal_id)],
            |r| r.get::<_, Option<f64>>(0),
        )
        .optional()?
        .flatten())
}

/// Starts the Refresh job for a MAL-only match: its score is all it has to
/// refresh, so that is asked, fresh or not.
pub fn refresh_one(metadata: &Arc<Metadata>, series: u64, mal_id: u64, folder: String) -> u64 {
    let owner = metadata.clone();
    metadata
        .services
        .jobs
        .clone()
        .start(JobKind::Refresh, move |ctx| async move {
            let ask = owner.jikan_score(mal_id).await;
            owner
                .services
                .store
                .tx_async(move |tx| settle(tx, mal_id, &ask, time::now_secs()))
                .await?;
            if let Some(card) = card_for(&owner.services, series).await? {
                ctx.changed(card);
            }
            let ok = matches!(ask, ScoreAsk::Answer(_));
            Ok(Finished {
                plain: Some(if ok {
                    anibeam_contract::words!("core-metadata-updated", show = &folder)
                } else {
                    anibeam_contract::words!("core-metadata-update-failed", show = &folder)
                }),
                level: if ok { Level::Info } else { Level::Warn },
                message: if ok {
                    format!("refreshed {folder}")
                } else {
                    format!("refresh failed for {folder}")
                },
                body: EventBody::RefreshFinished {
                    refreshed: u64::from(ok),
                    failed: u64::from(!ok),
                },
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_miss_waits_an_hour_then_doubles_up_to_a_week() {
        assert_eq!(miss_wait(1), 3_600);
        assert_eq!(miss_wait(2), 7_200);
        assert_eq!(miss_wait(4), 28_800);
        assert_eq!(miss_wait(9), MISS_WAIT_MAX);
        assert_eq!(miss_wait(1_000), MISS_WAIT_MAX);
    }
}
