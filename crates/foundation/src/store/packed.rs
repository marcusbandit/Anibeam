//! Text kept compressed in a column: the replies held for later, which are long, repeat
//! themselves and are only ever read whole (#2137).

use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use rusqlite::{Transaction, params};
use rusqlite_migration::HookResult;

pub fn pack(text: &str) -> Vec<u8> {
    let mut out = ZlibEncoder::new(Vec::new(), Compression::default());
    // Writing into memory has no way to fail.
    let _ = out.write_all(text.as_bytes());
    out.finish().unwrap_or_default()
}

/// None for what is not a packed text. All of it is a cache, so a damaged one reads as
/// not there.
pub fn unpack(bytes: &[u8]) -> Option<String> {
    let mut out = String::new();
    ZlibDecoder::new(bytes).read_to_string(&mut out).ok()?;
    Some(out)
}

/// The second half of migration 0039: what the old tables hold goes into the new ones.
pub(super) fn pack_what_is_there(tx: &Transaction) -> HookResult {
    {
        let mut shows = tx.prepare(
            "SELECT anilist_id, media, fetched_at, page, page_fetched_at,
                    CASE WHEN json_valid(media) THEN json_extract(media, '$.idMal') END
               FROM rec_shows",
        )?;
        let mut insert = tx.prepare(
            "INSERT INTO rec_media (anilist_id, media, fetched_at, page, page_fetched_at, mal_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        let mut rows = shows.query([])?;
        while let Some(r) = rows.next()? {
            insert.execute(params![
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1)?.map(|t| pack(&t)),
                r.get::<_, i64>(2)?,
                r.get::<_, Option<String>>(3)?.map(|t| pack(&t)),
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<i64>>(5)?,
            ])?;
        }

        let mut lists = tx.prepare("SELECT user_id, entries, fetched_at FROM rec_users")?;
        let mut insert =
            tx.prepare("INSERT INTO rec_lists (user_id, entries, fetched_at) VALUES (?1, ?2, ?3)")?;
        let mut rows = lists.query([])?;
        while let Some(r) = rows.next()? {
            insert.execute(params![
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1)?.map(|t| pack(&t)),
                r.get::<_, i64>(2)?,
            ])?;
        }

        let raw: Vec<i64> = tx
            .prepare("SELECT id FROM anilist_media WHERE raw IS NOT NULL")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut read = tx.prepare("SELECT raw FROM anilist_media WHERE id = ?1")?;
        let mut write =
            tx.prepare("UPDATE anilist_media SET raw = NULL, raw_packed = ?2 WHERE id = ?1")?;
        for id in raw {
            let text: String = read.query_row([id], |r| r.get(0))?;
            write.execute(params![id, pack(&text)])?;
        }
    }
    tx.execute_batch("DELETE FROM rec_shows; DELETE FROM rec_users;")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_comes_back_as_it_was_and_damage_reads_as_nothing() {
        for text in ["", "{}", "[\"æ \u{1F3AC}\"]", &"{\"a\":1}".repeat(5_000)] {
            assert_eq!(unpack(&pack(text)).as_deref(), Some(text));
        }
        assert!(pack(&"{\"a\":1}".repeat(5_000)).len() < 1_000);
        assert_eq!(unpack(b"{}"), None);
        let whole = pack("something longer than nothing");
        assert_eq!(unpack(&whole[..whole.len() / 2]), None);
    }
}
