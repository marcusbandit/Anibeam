//! Keeps the library small (#2137): at the start, what an older build stored whole is cut
//! down to what is used, and the disk gets the space back.
//!
//! All of it is a cache, and none of it is worth a failed start. Each step is a transaction
//! of its own that either lands or leaves everything as it was, says so, and is tried again
//! at the next start. With nothing left to do they only look. A library an older build
//! wrote to in between is put right the same way. Another process that writes is waited for,
//! and one that keeps writing leaves the rest to the next start.

use std::time::Duration;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, ErrorCode, Row, Transaction, TransactionBehavior, params};

use super::files::BUSY_WAIT;
use super::packed::pack;

/// The fewest empty bytes worth writing the library out again for.
const WORTH_SHRINKING: i64 = 4 * 1024 * 1024;

/// More ratings than this is IMDb's whole dump, so a wanted title it lacks has no rating.
const WHOLE_DUMP: i64 = 100_000;

type Step = fn(&Transaction) -> rusqlite::Result<()>;

pub(super) fn tidy(conn: &mut Connection) {
    let steps: [(&str, &str, Step); 4] = [
        (
            "IMDb's ratings",
            "SELECT 1 FROM imdb_ratings WHERE id NOT IN (SELECT id FROM imdb_wanted)",
            ratings,
        ),
        ("the shows For You read", "SELECT 1 FROM rec_shows", shows),
        ("the lists For You read", "SELECT 1 FROM rec_users", lists),
        (
            "the replies kept with the shows",
            "SELECT 1 FROM anilist_media WHERE raw IS NOT NULL",
            raw,
        ),
    ];
    for (what, work, step) in steps {
        if let Err(e) = one(conn, work, step) {
            eprintln!("store: {what} stay as they are: {e}");
            // It was waited for once already. The other steps would each wait as long.
            if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) {
                return;
            }
        }
    }
    if let Err(e) = shrink(conn) {
        eprintln!("store: the library keeps its size: {e}");
    }
}

/// `step`, when `work` finds a row for it. The lock is taken at the start: SQLite does not
/// wait for another writer once a transaction has read.
fn one(conn: &mut Connection, work: &str, step: Step) -> rusqlite::Result<()> {
    if !conn.prepare(work)?.exists([])? {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    step(&tx)?;
    tx.commit()
}

/// Drops the ratings of titles nothing leads to.
fn ratings(tx: &Transaction) -> rusqlite::Result<()> {
    let held: i64 = tx.query_row("SELECT count(*) FROM imdb_ratings", [], |r| r.get(0))?;
    if held > WHOLE_DUMP {
        tx.execute_batch(
            "DELETE FROM imdb_unrated;
             INSERT INTO imdb_unrated (id)
                SELECT id FROM imdb_wanted WHERE id NOT IN (SELECT id FROM imdb_ratings);",
        )?;
    }
    // Emptied and filled again, which is far quicker than taking 1.7 million rows out.
    let kept: Vec<(i64, i64, i64)> = tx
        .prepare(
            "SELECT id, rating, votes FROM imdb_ratings WHERE id IN (SELECT id FROM imdb_wanted)",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    tx.execute("DELETE FROM imdb_ratings", [])?;
    let mut insert =
        tx.prepare("INSERT INTO imdb_ratings (id, rating, votes) VALUES (?1, ?2, ?3)")?;
    for (id, rating, votes) in kept {
        insert.execute(params![id, rating, votes])?;
    }
    Ok(())
}

/// A stored text. `Err` is one that does not read: not text at all, or not UTF-8.
fn text(r: &Row, column: usize) -> Result<Option<String>, ()> {
    match r.get_ref(column) {
        Ok(ValueRef::Null) => Ok(None),
        Ok(ValueRef::Text(t)) => std::str::from_utf8(t)
            .map(|t| Some(t.into()))
            .map_err(|_| ()),
        _ => Err(()),
    }
}

fn number(r: &Row, column: usize) -> Option<i64> {
    r.get_ref(column).ok()?.as_i64().ok()
}

/// A row that does not read is left behind: the next run asks AniList again.
fn shows(tx: &Transaction) -> rusqlite::Result<()> {
    let mut old =
        tx.prepare("SELECT anilist_id, media, fetched_at, page, page_fetched_at FROM rec_shows")?;
    let mut insert = tx.prepare(
        "INSERT INTO rec_media (anilist_id, mal_id, media, fetched_at, page, page_fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(anilist_id) DO UPDATE SET mal_id = excluded.mal_id, media = excluded.media,
            fetched_at = excluded.fetched_at, page = excluded.page,
            page_fetched_at = excluded.page_fetched_at
          WHERE excluded.media IS NOT NULL AND excluded.fetched_at > rec_media.fetched_at",
    )?;
    let mut rows = old.query([])?;
    while let Some(r) = rows.next()? {
        let (Some(id), Ok(media), Some(at)) = (number(r, 0), text(r, 1), number(r, 2)) else {
            continue;
        };
        let mal = media
            .as_deref()
            .and_then(|m| serde_json::from_str::<serde_json::Value>(m).ok())
            .and_then(|m| m["idMal"].as_i64());
        let page = text(r, 3).ok().flatten();
        let page_at = page.as_ref().and_then(|_| number(r, 4));
        insert.execute(params![
            id,
            mal,
            media.map(|t| pack(&t)),
            at,
            page.map(|t| pack(&t)),
            page_at
        ])?;
    }
    drop(rows);
    tx.execute("DELETE FROM rec_shows", [])?;
    Ok(())
}

fn lists(tx: &Transaction) -> rusqlite::Result<()> {
    let mut old = tx.prepare("SELECT user_id, entries, fetched_at FROM rec_users")?;
    let mut insert = tx.prepare(
        "INSERT INTO rec_lists (user_id, entries, fetched_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(user_id) DO UPDATE SET entries = excluded.entries,
            fetched_at = excluded.fetched_at
          WHERE excluded.fetched_at > rec_lists.fetched_at",
    )?;
    let mut rows = old.query([])?;
    while let Some(r) = rows.next()? {
        if let (Some(id), Ok(entries), Some(at)) = (number(r, 0), text(r, 1), number(r, 2)) {
            insert.execute(params![id, entries.map(|t| pack(&t)), at])?;
        }
    }
    drop(rows);
    tx.execute("DELETE FROM rec_users", [])?;
    Ok(())
}

fn raw(tx: &Transaction) -> rusqlite::Result<()> {
    let ids: Vec<i64> = tx
        .prepare("SELECT id FROM anilist_media WHERE raw IS NOT NULL")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut read = tx.prepare("SELECT raw FROM anilist_media WHERE id = ?1")?;
    let mut write =
        tx.prepare("UPDATE anilist_media SET raw = NULL, raw_packed = ?2 WHERE id = ?1")?;
    for id in ids {
        let reply = read.query_row([id], |r| Ok(text(r, 0).ok().flatten()))?;
        write.execute(params![id, reply.map(|t| pack(&t))])?;
    }
    Ok(())
}

/// SQLite keeps the pages a delete frees inside the file. Only when most of it is empty, so
/// an ordinary start does nothing.
fn shrink(conn: &Connection) -> rusqlite::Result<()> {
    let pages = |name: &str| conn.pragma_query_value(Some("main"), name, |r| r.get::<_, i64>(0));
    let free = pages("freelist_count")?;
    if free * pages("page_size")? < WORTH_SHRINKING || free * 2 < pages("page_count")? {
        return Ok(());
    }
    conn.execute_batch("VACUUM main")?;
    // Somebody still reading keeps the file long until SQLite's own checkpoint gets to it.
    // That is no reason to hold up the start.
    conn.busy_timeout(Duration::ZERO)?;
    let cut = conn.execute_batch("PRAGMA main.wal_checkpoint(TRUNCATE)");
    conn.busy_timeout(BUSY_WAIT)?;
    cut
}

#[cfg(test)]
mod tests;
