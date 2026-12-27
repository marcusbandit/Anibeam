use rusqlite::Connection;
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
    ])
});

/// The count. Private to the crate so this `usize` never crosses the
/// contract boundary (constraint 10 forbids `usize` in any exported type).
pub(crate) const SCHEMA_VERSION: usize = 37;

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

/// Applies what is pending inside rusqlite_migration's own transaction. A database written by
/// a newer build, after a switch from a nightly back to a release, is opened as it is: newer
/// migrations only add to the schema or drop caches, so an older build runs on it, and
/// refusing would lock the person out of their own library. Nothing is migrated down and the
/// version stays, so going forward again applies nothing twice. Returns the newer version
/// found, for the caller to back the file up and say so.
pub fn apply(conn: &mut Connection) -> Result<Option<i64>, CoreError> {
    let found: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if found as usize > SCHEMA_VERSION {
        return Ok(Some(found));
    }
    MIGRATIONS.to_latest(conn)?;
    Ok(None)
}
