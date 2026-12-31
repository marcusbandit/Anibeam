use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};

use anibeam_contract::CoreError;

pub const PREFERENCES: &str = "preferences";
pub const SUBTITLE_DEFAULTS: &str = "subtitle_defaults";
pub const AUTO_SKIP: &str = "auto_skip";
pub const MAIN_TRACKER: &str = "main_tracker";
pub const AUTO_MATCH_VERSION: &str = "auto_match_version";
pub const WATCHING_FETCHED_AT: &str = "watching_fetched_at";
pub const PROVIDER_ORDER: &str = "provider_order";
/// The Anibeams this one is paired with, by public key (`host::keys`). Per
/// machine, like the Tailscale switches: an export never carries it.
pub const PAIRED_DEVICES: &str = "paired_devices";
/// The Tailscale user this machine belonged to when the tailnet last said, by id; empty
/// when it was tagged with nobody picked (#558). Per machine: an export never carries it.
pub const TAILNET_OWNER_SEEN: &str = "tailnet_owner_seen";
/// Unix seconds: every followed episode that aired up to here has been said (#212).
pub const EPISODES_OUT_AT: &str = "episodes_out_at";
/// When the IMDb dump was last fetched or confirmed unchanged, in Unix
/// seconds, and the `Last-Modified` it came with, sent back as
/// `If-Modified-Since` so an unchanged dump costs a 304 rather than 8 MB.
pub const IMDB_RATINGS_FETCHED_AT: &str = "imdb_ratings_fetched_at";
pub const IMDB_RATINGS_LAST_MODIFIED: &str = "imdb_ratings_last_modified";
/// When the dump was last asked for ahead of its week, for a title matched since, or could
/// not be read.
pub const IMDB_RATINGS_TRIED_AT: &str = "imdb_ratings_tried_at";
/// When Wikidata's AniList and MAL to IMDb links were last fetched.
pub const IMDB_LINKS_FETCHED_AT: &str = "imdb_links_fetched_at";
/// The downloads settings (`downloads::settings`), secrets left out.
pub const DOWNLOADS: &str = "downloads";
/// Set once the phone's subscriptions kept before #149 have had their secrets swapped for
/// placeholders (`repos::rekeep_old_rules`), so the rewrite runs once.
pub const PHONE_RULES_REKEPT: &str = "phone_rules_rekept";
/// The bracketed exclusions still to be escaped, by subscription under their torrent
/// client's address, normalized (`downloads::native`, #1341). An empty map is a client that
/// is done, so the rewrite runs once on each.
pub const EXCLUSIONS_OWED: &str = "exclusions_owed";
/// Where the core's own downloads engine saves (`downloads::paths`): the
/// folder each show's own goes under, the films' folder and the tags. Absent
/// until something sets it.
pub const DOWNLOAD_PATHS: &str = "download_paths";
/// By source, the folders in it that were on another drive when it was last scanned,
/// each with that drive's mount point (`library::inner_drives`, #2142). Per machine.
pub const DRIVES_INSIDE: &str = "drives_inside";
/// The save folders picked in Settings, the newest last, each with the mount point it was on
/// (`downloads::paths`, #1690). Per machine.
pub const SAVE_FOLDERS_PICKED: &str = "save_folders_picked";
/// The mount point each library folder was on at its last full scan (`library::drives`,
/// #1690). Per machine.
pub const LIBRARY_DRIVES: &str = "library_drives";
/// The installed endpoints whose downloads seed (#2286), a JSON list of install ids.
pub const SEEDING_ENDPOINTS: &str = "seeding_endpoints";
/// Each file's watch together offset in seconds, by file id (#846). Per machine.
pub const ROOM_OFFSETS: &str = "room_offsets";
/// The people told no when they asked on Discord to join (#966), newest first.
pub const DISCORD_BLOCKED: &str = "discord_blocked";
/// The AniList ids whose last fetch went out while Jikan was down, so their
/// episode titles are still owed (#1065): asked for again at launch and on
/// the first Jikan reply after an outage. A JSON list of ids.
pub const JIKAN_OWED: &str = "jikan_owed";
/// The marks a tracker could not be told of (#2082), sent when it answers again
/// (`trackers::owed`). Per machine, like the accounts they go to.
pub const TRACKER_OWED: &str = "tracker_owed";
/// The MyAnimeList account a launch signed the owner out of because it used
/// 2.5.0's app id (#1416), until they close the notice about it, sign in
/// again or sign out on purpose (`trackers::accounts`). Per machine.
pub const MAL_SIGN_IN_AGAIN: &str = "mal_sign_in_again";
/// The secrets of that account the keyring may still hold
/// (`trackers::accounts`): never read from it, and deleted at launch. Per
/// machine.
pub const MAL_RETIRED_SECRETS: &str = "mal_retired_secrets";

pub fn get<T: DeserializeOwned>(conn: &Connection, key: &str) -> Result<Option<T>, CoreError> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()?;
    match raw {
        Some(s) => Ok(Some(serde_json::from_str(&s)?)),
        None => Ok(None),
    }
}

pub fn set<T: Serialize>(conn: &Connection, key: &str, value: &T) -> Result<(), CoreError> {
    let json = serde_json::to_string(value)?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, json],
    )?;
    Ok(())
}

pub fn remove(conn: &Connection, key: &str) -> Result<(), CoreError> {
    conn.execute("DELETE FROM settings WHERE key = ?1", params![key])?;
    Ok(())
}

pub fn get_or_default<T: DeserializeOwned + Default>(
    conn: &Connection,
    key: &str,
) -> Result<T, CoreError> {
    Ok(get(conn, key)?.unwrap_or_default())
}
