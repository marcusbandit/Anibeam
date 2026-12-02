//! MyAnimeList's community score (#1654): asked of Jikan by MAL id when a
//! series' metadata is fetched, and kept as received in `mal_scores`, where
//! the cards read it as `mal_score`. No timer asks for it; a match, a
//! refresh and a MAL-only match are the only fetches.

use rusqlite::{Connection, params};

use anibeam_contract::CoreError;
use anibeam_foundation::store::sql::as_i64;
use anibeam_net::jikan::MalScore;

/// Keeps `score` for `mal_id`, replacing what an earlier fetch kept. An
/// answer with no score is kept too, so a score MyAnimeList took away is
/// not shown from an older fetch.
pub fn write(conn: &Connection, mal_id: u64, score: &MalScore, now: i64) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO mal_scores (mal_id, score, votes, fetched_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(mal_id) DO UPDATE SET
            score = excluded.score, votes = excluded.votes, fetched_at = excluded.fetched_at",
        params![as_i64(mal_id), score.score, score.votes.map(as_i64), now],
    )?;
    Ok(())
}
