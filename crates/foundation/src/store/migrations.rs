use rusqlite::{Connection, TransactionBehavior};
use rusqlite_migration::{M, Migrations};
use std::sync::LazyLock;

use anibeam_contract::CoreError;

/// Each migration is one SQL file under sql/, listed in order. A migration
/// that has reached main is never edited; a fix is the next migration.
///
/// The schema version is the position in this list, not the number in a
/// file's name, so the list only ever grows at the end. Two branches that
/// each add a migration land in either order: the one that lands second
/// goes after the other, whatever its file is numbered, because a database
/// already at the first one's version would otherwise skip the one put
/// before it. `the_mal_scores_keep_their_version` pins one such case.
pub static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| {
    Migrations::new(vec![
        M::up(include_str!("sql/0001_initial.sql")).foreign_key_check(),
        M::up(include_str!("sql/0002_tvmaze.sql")).foreign_key_check(),
        M::up(include_str!("sql/0003_season_keys.sql")).foreign_key_check(),
        M::up(include_str!("sql/0004_imdb.sql")).foreign_key_check(),
        M::up(include_str!("sql/0005_events_without_keys.sql")).foreign_key_check(),
        M::up(include_str!("sql/0006_unmatch_imported_shorts.sql")).foreign_key_check(),
        M::up(include_str!("sql/0007_endpoint_repos.sql")).foreign_key_check(),
        M::up(include_str!("sql/0008_file_fixes.sql")).foreign_key_check(),
        M::up(include_str!("sql/0009_airing_now.sql")).foreign_key_check(),
        M::up(include_str!("sql/0010_episodes_set.sql")).foreign_key_check(),
        M::up(include_str!("sql/0011_episodes_set_season.sql")).foreign_key_check(),
        M::up(include_str!("sql/0012_event_plain.sql")).foreign_key_check(),
        M::up(include_str!("sql/0013_skip_chapters_reread.sql")).foreign_key_check(),
        M::up(include_str!("sql/0014_season_banners.sql")).foreign_key_check(),
        M::up(include_str!("sql/0015_schedule_notes.sql")).foreign_key_check(),
        M::up(include_str!("sql/0016_tracker_notes.sql")).foreign_key_check(),
        M::up(include_str!("sql/0017_file_origins.sql")).foreign_key_check(),
        M::up(include_str!("sql/0018_follows.sql")).foreign_key_check(),
        M::up(include_str!("sql/0019_local_lists.sql")).foreign_key_check(),
        M::up(include_str!("sql/0020_watch_log.sql")).foreign_key_check(),
        M::up(include_str!("sql/0021_profiles.sql")).foreign_key_check(),
        M::up(include_str!("sql/0022_season_sort_fields.sql")).foreign_key_check(),
        M::up(include_str!("sql/0023_recommended.sql")).foreign_key_check(),
        M::up(include_str!("sql/0024_event_words.sql")).foreign_key_check(),
        M::up(include_str!("sql/0025_mal_lookups.sql")).foreign_key_check(),
        M::up(include_str!("sql/0026_anizip.sql")).foreign_key_check(),
        M::up(include_str!("sql/0027_episode_fallback.sql")).foreign_key_check(),
        M::up(include_str!("sql/0028_real_logos.sql")).foreign_key_check(),
        M::up(include_str!("sql/0029_logo_languages.sql")).foreign_key_check(),
        M::up(include_str!("sql/0030_logo_wanted_languages.sql")).foreign_key_check(),
        M::up(include_str!("sql/0031_fanart_logos.sql")).foreign_key_check(),
        M::up(include_str!("sql/0032_tmdb.sql")).foreign_key_check(),
        M::up(include_str!("sql/0033_tvmaze_stills_cast.sql")).foreign_key_check(),
        M::up(include_str!("sql/0034_mal_scores.sql")).foreign_key_check(),
        M::up(include_str!("sql/0035_history_removed.sql")).foreign_key_check(),
        M::up(include_str!("sql/0036_local_entries_profiles.sql")).foreign_key_check(),
        M::up(include_str!("sql/0037_rewatches.sql")).foreign_key_check(),
        M::up(include_str!("sql/0038_databases_of_their_own.sql")).foreign_key_check(),
        // Adds places and touches no row, so there is no key to check.
        M::up(include_str!("sql/0039_only_what_is_used.sql")),
        // Changes no key either.
        M::up(include_str!("sql/0040_tmdb_match_with_anilist_id.sql")),
        // Adds two columns and marks rows with the first.
        M::up(include_str!("sql/0041_awaits_files.sql")),
    ])
});

/// The count. Private to the crate so this `usize` never crosses the
/// contract boundary (constraint 10 forbids `usize` in any exported type).
pub(crate) const SCHEMA_VERSION: usize = 41;

/// The last version of the one database everything used to be in, `library.db` (#2026).
/// `one_file` brings an old file up to it before it takes the stats and the settings out.
pub(crate) const ONE_FILE: usize = 37;

/// What the version after `ONE_FILE` runs, for a file a newer build wrote.
pub(crate) const OWN_DATABASES_SQL: &str = include_str!("sql/0038_databases_of_their_own.sql");

/// The version that adds the watch log (#593), for the test that migrates the
/// one before it.
#[cfg(test)]
pub(crate) const WATCH_LOG: usize = 20;

/// The version that gives history, resume points and tracker accounts a profile (#630).
#[cfg(test)]
pub(crate) const PROFILES: usize = 21;

/// The version that adds MyAnimeList's scores (#1654). Once it is on main a
/// nightly has run it, so it never changes again: a migration that lands
/// later goes after it in the list, never before.
#[cfg(test)]
pub(crate) const MAL_SCORES: usize = 34;

/// The version that records finishes taken back (#651).
#[cfg(test)]
pub(crate) const HISTORY_REMOVED: usize = 35;

/// The version that gives the list kept here a profile (#632).
#[cfg(test)]
pub(crate) const LOCAL_ENTRIES_PROFILES: usize = 36;

/// The version that makes a TMDB match with an AniList id the AniList match (#1683).
#[cfg(test)]
pub(crate) const TMDB_WITH_ANILIST: usize = 40;

/// The version that marks the shows an import stored without their files (#2238).
#[cfg(test)]
pub(crate) const AWAITS_FILES: usize = 41;

/// Brings a copy of the old one database up to its own last version, and no further.
pub(crate) fn apply_one_file(conn: &mut Connection) -> Result<(), CoreError> {
    if user_version(conn, "main")? as usize <= ONE_FILE {
        MIGRATIONS.to_version(conn, ONE_FILE)?;
    }
    Ok(())
}

/// The migrations of a database attached beside the library. rusqlite_migration only knows
/// the main one, so these are counted here, by the same rules: the list only grows at the
/// end, and a file that has reached main is never edited.
pub(crate) struct Attached {
    /// The name it is attached under, which every statement in its files carries.
    pub schema: &'static str,
    sql: &'static [&'static str],
}

pub(crate) const STATS: Attached = Attached {
    schema: "stats",
    sql: &[include_str!("sql/stats/0001_initial.sql")],
};

pub(crate) const SETTINGS: Attached = Attached {
    schema: "settings",
    sql: &[include_str!("sql/settings/0001_initial.sql")],
};

impl Attached {
    /// Applies what is pending, each file in a transaction with its version. A newer
    /// database is left as it is, like the library's, and its version returned.
    pub fn apply(&self, conn: &mut Connection) -> Result<Option<i64>, CoreError> {
        let last = self.sql.len();
        while user_version(conn, self.schema)? as usize != last {
            // Read again with the write lock held: another process may have been first.
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let found = user_version(&tx, self.schema)?;
            if found as usize > last {
                return Ok(Some(found));
            }
            if let Some(sql) = self.sql.get(found as usize) {
                tx.execute_batch(sql)?;
                tx.pragma_update(Some(self.schema), "user_version", found + 1)?;
                tx.commit()?;
            }
        }
        Ok(None)
    }
}

pub(crate) fn user_version(conn: &Connection, schema: &str) -> Result<i64, CoreError> {
    Ok(conn.pragma_query_value(Some(schema), "user_version", |r| r.get(0))?)
}

/// Applies what is pending inside rusqlite_migration's own transaction. A database written by
/// a newer build, after a switch from a nightly back to a release, is opened as it is: newer
/// migrations only add to the schema or drop caches, so an older build runs on it, and
/// refusing would lock the person out of their own library. Nothing is migrated down and the
/// version stays, so going forward again applies nothing twice. Returns the newer version
/// found, for the caller to back the file up and say so.
pub fn apply(conn: &mut Connection) -> Result<Option<i64>, CoreError> {
    let found = user_version(conn, "main")?;
    if found as usize > SCHEMA_VERSION {
        return Ok(Some(found));
    }
    MIGRATIONS.to_latest(conn)?;
    Ok(None)
}
