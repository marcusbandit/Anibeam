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
use anibeam_foundation::store::sql::{as_u64, placeholders};

/// AniList's formats that are a season rather than a film or a special.
const SEASON_FORMATS: [&str; 3] = ["TV", "TV_SHORT", "ONA"];

/// Series id to the series that is its next season, over the whole library.
/// Only a show with an episode on disk counts on either side, and a hidden or
/// missing one never does. Only a season that has ended with its finale on disk
/// leads on, and a folder holding several seasons never does: its AniList entry
/// names the season after its first. A season whose first episode is not on
/// disk is not one to go on with.
pub fn load(conn: &Connection) -> Result<HashMap<u64, u64>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.anilist_id, COUNT(DISTINCT COALESCE(f.season, 1)) = 1
                AND MAX(f.number) >= COALESCE(m.episodes, 0)
                AND COALESCE(m.status, '') <> 'RELEASING',
                MIN(CASE WHEN f.number >= 1 THEN f.number END), MAX(f.number)
         FROM series s
         LEFT JOIN anilist_media m ON m.id = s.anilist_id
         JOIN files f ON f.series_id = s.id AND f.kind = 'episode' AND f.number IS NOT NULL
                     AND COALESCE(f.season, 1) > 0
         WHERE s.kind = 'show' AND s.anilist_id IS NOT NULL AND s.hidden = 0 AND s.missing_since IS NULL
         GROUP BY s.id ORDER BY s.id",
    )?;
    let owned: Vec<Owned> = stmt
        .query_map([], |r| {
            Ok(Owned {
                series: as_u64(r.get(0)?),
                entry: as_u64(r.get(1)?),
                leads: r.get(2)?,
                first: r.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
                last: r.get(4)?,
            })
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

/// A series with episodes on disk: whether it leads on, and the first and the
/// last number it holds.
struct Owned {
    series: u64,
    entry: u64,
    leads: bool,
    first: f64,
    last: f64,
}

/// The pure half. `between` holds the entries that are no season.
fn link(
    owned: &[Owned],
    sequels: &HashMap<u64, BTreeSet<u64>>,
    between: &HashSet<u64>,
) -> HashMap<u64, u64> {
    // Two folders of one season: the first the library saw
    let mut by_entry: HashMap<u64, &Owned> = HashMap::new();
    for o in owned {
        by_entry.entry(o.entry).or_insert(o);
    }
    let mut out = HashMap::new();
    for o in owned {
        if !o.leads {
            continue;
        }
        let mut seen = HashSet::from([o.entry]);
        let mut at = vec![o.entry];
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
                // Numbered from 1, or on from where this season stopped
                let mut next = seasons.iter().filter_map(|id| by_entry.get(id));
                if let Some(next) = next.find(|n| n.first == 1.0 || n.first == o.last + 1.0) {
                    out.insert(o.series, next.series);
                }
                break;
            }
            at = films;
        }
    }
    out
}

/// For every next season, when the season before it was finished here: its
/// last episode on disk, played to the end by `profile`. One statement for
/// every pair, never one a series.
pub fn led_into(
    conn: &Connection,
    profile: u64,
    next: &HashMap<u64, u64>,
) -> Result<HashMap<u64, i64>, CoreError> {
    let mut out: HashMap<u64, i64> = HashMap::new();
    if next.is_empty() {
        return Ok(out);
    }
    let sql = format!(
        "WITH last AS (
             SELECT series_id, MAX(number) AS n FROM files
             WHERE series_id IN ({}) AND kind = 'episode'
               AND COALESCE(season, 1) > 0 AND number = CAST(number AS INTEGER)
             GROUP BY series_id)
         SELECT f.series_id, MAX(c.at) FROM last
         JOIN files f ON f.series_id = last.series_id AND f.kind = 'episode' AND f.number = last.n
         JOIN completed c ON c.series_id = f.series_id AND c.episode_key = f.episode_key AND c.profile_id = ?
         GROUP BY f.series_id",
        placeholders(next.len())
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut args: Vec<i64> = next.keys().map(|s| *s as i64).collect();
    args.push(profile as i64);
    let rows = stmt.query_map(rusqlite::params_from_iter(args), |r| {
        Ok((as_u64(r.get(0)?), r.get::<_, i64>(1)?))
    })?;
    for row in rows {
        let (series, at) = row?;
        let Some(following) = next.get(&series) else {
            continue;
        };
        let newest = out.entry(*following).or_insert(at);
        *newest = at.max(*newest);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(series: u64, entry: u64, leads: bool) -> Owned {
        Owned {
            series,
            entry,
            leads,
            first: 1.0,
            last: 12.0,
        }
    }

    fn chain(edges: &[(u64, u64)]) -> HashMap<u64, BTreeSet<u64>> {
        let mut out: HashMap<u64, BTreeSet<u64>> = HashMap::new();
        for (a, b) in edges {
            out.entry(*a).or_default().insert(*b);
        }
        out
    }

    #[test]
    fn a_missing_season_is_never_skipped() {
        let owned = [own(1, 10, true), own(3, 30, true)];
        let got = link(&owned, &chain(&[(10, 20), (20, 30)]), &HashSet::new());
        assert!(got.is_empty());
    }

    #[test]
    fn a_film_between_two_seasons_is_walked_through() {
        let owned = [own(1, 10, true), own(3, 30, true)];
        let got = link(&owned, &chain(&[(10, 20), (20, 30)]), &HashSet::from([20]));
        assert_eq!(got, HashMap::from([(1, 3)]));
    }

    #[test]
    fn a_folder_of_several_seasons_and_a_loop_lead_nowhere() {
        let owned = [own(1, 10, false), own(2, 20, true)];
        let got = link(&owned, &chain(&[(10, 20), (20, 20)]), &HashSet::new());
        assert!(got.is_empty());
    }

    #[test]
    fn a_season_without_its_start_is_no_next_one() {
        let mut two = own(2, 20, true);
        two.first = 5.0;
        let edges = chain(&[(10, 20)]);
        assert!(link(&[own(1, 10, true), two], &edges, &HashSet::new()).is_empty());
        // Numbered on from the season before
        let mut two = own(2, 20, true);
        two.first = 13.0;
        let got = link(&[own(1, 10, true), two], &edges, &HashSet::new());
        assert_eq!(got, HashMap::from([(1, 2)]));
    }

    /// The last whole episode on disk, played by this profile, in one read for every pair:
    /// a second copy of it counts, a later special and another profile do not.
    #[test]
    fn a_season_played_to_its_end_leads_into_the_next() {
        let c = anibeam_foundation::store::testing::conn();
        c.execute_batch(
            "INSERT INTO sources (id, path, added_at) VALUES (1, '/l', 0);
             INSERT INTO profiles (id, created_at) VALUES (2, 0);
             INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES
                 (1, 1, 'show', '/l/a', 'a', 0), (2, 1, 'show', '/l/b', 'b', 0),
                 (3, 1, 'show', '/l/c', 'c', 0), (4, 1, 'show', '/l/d', 'd', 0);
             INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, seen_at) VALUES
                 (1, '/l/a/1', 1, 0, 'episode', 1, '1', '1', 0),
                 (1, '/l/a/2', 1, 0, 'episode', 2, '2', '2', 0),
                 (1, '/l/a/2b', 1, 0, 'episode', 2, '2', '2', 0),
                 (1, '/l/a/2.5', 1, 0, 'episode', 2.5, '2.5', '2.5', 0),
                 (3, '/l/c/1', 1, 0, 'episode', 1, '1', '1', 0);
             INSERT INTO completed (profile_id, series_id, episode_key, at) VALUES
                 (1, 1, '1', 10), (1, 1, '2', 20), (1, 1, '2.5', 90), (2, 3, '1', 30);",
        )
        .unwrap();
        let next = HashMap::from([(1, 2), (3, 4)]);
        assert_eq!(led_into(&c, 1, &next).unwrap(), HashMap::from([(2, 20)]));
        assert_eq!(led_into(&c, 2, &next).unwrap(), HashMap::from([(4, 30)]));
        assert!(led_into(&c, 1, &HashMap::new()).unwrap().is_empty());
    }
}
