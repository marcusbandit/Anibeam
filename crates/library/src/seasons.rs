//! Which library series is the next season of another (#1697).
//!
//! A season kept as its own series ends where its files do, and what follows
//! it is the sequel AniList names, when the library has it. Films and
//! specials between two seasons are walked through, a season is not: with
//! season 2 missing, season 3 never follows season 1. Nothing here fetches
//! anything.

use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::Connection;

use anibeam_contract::CoreError;
use anibeam_foundation::store::sql::as_u64;

/// AniList's formats that are a season rather than a film or a special.
const SEASON_FORMATS: [&str; 3] = ["TV", "TV_SHORT", "ONA"];

/// Series id to the series that is its next season, over the whole library.
/// Only a show with an episode on disk counts on either side, and a hidden or
/// missing one never does. Only a season that has ended with its finale on disk
/// leads on, and a folder holding several seasons never does: its AniList entry
/// names the season after its first.
pub fn load(conn: &Connection) -> Result<HashMap<u64, u64>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.anilist_id, COUNT(DISTINCT COALESCE(f.season, 1)) = 1
                AND MAX(f.number) >= COALESCE(m.episodes, 0)
                AND COALESCE(m.status, '') <> 'RELEASING'
         FROM series s
         LEFT JOIN anilist_media m ON m.id = s.anilist_id
         JOIN files f ON f.series_id = s.id AND f.kind = 'episode' AND f.number IS NOT NULL
                     AND COALESCE(f.season, 1) > 0
         WHERE s.kind = 'show' AND s.anilist_id IS NOT NULL AND s.hidden = 0 AND s.missing_since IS NULL
         GROUP BY s.id ORDER BY s.id",
    )?;
    let owned: Vec<(u64, u64, bool)> = stmt
        .query_map([], |r| {
            Ok((as_u64(r.get(0)?), as_u64(r.get(1)?), r.get(2)?))
        })?
        .collect::<Result<_, _>>()?;
    if owned.len() < 2 {
        return Ok(HashMap::new());
    }

    let mut sequels: HashMap<u64, BTreeSet<u64>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT from_id, to_id FROM relations WHERE relation = 'SEQUEL'
         UNION SELECT to_id, from_id FROM relations WHERE relation = 'PREQUEL'",
    )?;
    for edge in stmt.query_map([], |r| Ok((as_u64(r.get(0)?), as_u64(r.get(1)?))))? {
        let (from, to) = edge?;
        sequels.entry(from).or_default().insert(to);
    }
    let mut stmt = conn.prepare("SELECT id, format FROM anilist_media WHERE format IS NOT NULL")?;
    let between: HashSet<u64> = stmt
        .query_map([], |r| Ok((as_u64(r.get(0)?), r.get::<_, String>(1)?)))?
        .filter_map(|row| match row {
            Ok((_, f)) if SEASON_FORMATS.contains(&f.as_str()) => None,
            Ok((id, _)) => Some(Ok(id)),
            Err(e) => Some(Err(e)),
        })
        .collect::<Result<_, _>>()?;
    Ok(link(&owned, &sequels, &between))
}

/// The pure half. `owned` is (series, AniList id, whether it leads on);
/// `between` holds the entries that are no season.
fn link(
    owned: &[(u64, u64, bool)],
    sequels: &HashMap<u64, BTreeSet<u64>>,
    between: &HashSet<u64>,
) -> HashMap<u64, u64> {
    // Two folders of one season: the first the library saw
    let mut by_entry: HashMap<u64, u64> = HashMap::new();
    for (series, entry, _) in owned {
        by_entry.entry(*entry).or_insert(*series);
    }
    let mut out = HashMap::new();
    for (series, entry, leads) in owned {
        if !leads {
            continue;
        }
        let mut seen = HashSet::from([*entry]);
        let mut at = vec![*entry];
        while !at.is_empty() {
            let step: BTreeSet<u64> = at
                .iter()
                .filter_map(|id| sequels.get(id))
                .flatten()
                .copied()
                .filter(|id| seen.insert(*id))
                .collect();
            let (films, seasons): (Vec<u64>, Vec<u64>) =
                step.into_iter().partition(|id| between.contains(id));
            if !seasons.is_empty() {
                if let Some(next) = seasons.iter().find_map(|id| by_entry.get(id)) {
                    out.insert(*series, *next);
                }
                break;
            }
            at = films;
        }
    }
    out
}

/// For every next season, when the season before it was finished here: its
/// last episode on disk, played to the end by `profile`.
pub fn led_into(
    conn: &Connection,
    profile: u64,
    next: &HashMap<u64, u64>,
) -> Result<HashMap<u64, i64>, CoreError> {
    let mut stmt = conn.prepare_cached(
        "SELECT c.at FROM files f
         JOIN completed c ON c.series_id = f.series_id AND c.episode_key = f.episode_key AND c.profile_id = ?2
         WHERE f.series_id = ?1 AND f.kind = 'episode'
           AND f.number = (SELECT MAX(number) FROM files WHERE series_id = ?1 AND kind = 'episode'
                             AND COALESCE(season, 1) > 0 AND number = CAST(number AS INTEGER))
         ORDER BY c.at DESC LIMIT 1",
    )?;
    let mut out: HashMap<u64, i64> = HashMap::new();
    for (series, following) in next {
        let mut rows = stmt.query(rusqlite::params![*series as i64, profile as i64])?;
        if let Some(row) = rows.next()? {
            let at: i64 = row.get(0)?;
            let newest = out.entry(*following).or_insert(at);
            *newest = at.max(*newest);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(edges: &[(u64, u64)]) -> HashMap<u64, BTreeSet<u64>> {
        let mut out: HashMap<u64, BTreeSet<u64>> = HashMap::new();
        for (a, b) in edges {
            out.entry(*a).or_default().insert(*b);
        }
        out
    }

    #[test]
    fn the_next_season_on_disk_follows() {
        let owned = [(1, 10, true), (2, 20, true)];
        let got = link(&owned, &chain(&[(10, 20)]), &HashSet::new());
        assert_eq!(got, HashMap::from([(1, 2)]));
    }

    #[test]
    fn a_missing_season_is_never_skipped() {
        let owned = [(1, 10, true), (3, 30, true)];
        let got = link(&owned, &chain(&[(10, 20), (20, 30)]), &HashSet::new());
        assert!(got.is_empty());
    }

    #[test]
    fn a_film_between_two_seasons_is_walked_through() {
        let owned = [(1, 10, true), (3, 30, true)];
        let got = link(&owned, &chain(&[(10, 20), (20, 30)]), &HashSet::from([20]));
        assert_eq!(got, HashMap::from([(1, 3)]));
    }

    #[test]
    fn a_folder_of_several_seasons_and_a_loop_lead_nowhere() {
        let owned = [(1, 10, false), (2, 20, true)];
        let got = link(&owned, &chain(&[(10, 20), (20, 20)]), &HashSet::new());
        assert!(got.is_empty());
    }
}
