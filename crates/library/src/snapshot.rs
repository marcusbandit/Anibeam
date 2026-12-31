//! The handful of queries one read makes, and the rows they come back as.
//!
//! Everything a card or a detail is built from is loaded here, once, with
//! an optional scope so a job's batch never reads the whole library. The
//! two files beside this one turn these rows into the contract's records:
//! `cards` for a card, `detail` for a page.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::time::SystemTime;

use rusqlite::{Connection, params_from_iter};
use serde_json::Value;

use crate::cards::aired_and_scheduled;
use crate::classifier::parse_episode_key;
use crate::schedule::{self, NoteRow};
use crate::sidecar::sidecars_of;
use anibeam_contract::*;
use anibeam_foundation::prefs;
use anibeam_foundation::store::sql::placeholders;
use anibeam_net::{tmdb, tvmaze};

// ---------------------------------------------------------------------------
// The rows one read loads
// ---------------------------------------------------------------------------

/// Where the ids of the shows the library no longer holds start (`load_gone`): above any
/// row's own and below another device's (`overlay::REMOTE`).
pub const GONE: u64 = 1 << 51;

pub struct SeriesRow {
    pub id: u64,
    pub source_id: u64,
    pub kind: SeriesKind,
    pub path: String,
    pub folder_name: String,
    pub hidden: bool,
    pub missing: bool,
    pub added_at: i64,
    pub provider: Option<Provider>,
    pub anilist_id: Option<u64>,
    pub mal_id: Option<u64>,
    pub tmdb_id: Option<u64>,
    pub tmdb_kind: Option<TmdbKind>,
    pub tvmaze_id: Option<u64>,
    pub confirmed: bool,
    pub track_choice: Option<String>,
    /// The episode count the person set by hand (#239), in force or not.
    pub episodes_set: Option<u32>,
    /// Whether that count is in force (`apply_episodes_set`).
    pub episodes_set_applied: bool,
    /// The TVmaze season that count belongs to (#283); None for AniList.
    pub episodes_set_season: Option<u32>,
    /// The record behind the match: the AniList media, or for a TVmaze
    /// match the show, read into the same shape so every reader draws
    /// either without asking which it is.
    pub media: Option<MediaRow>,
    pub poster_path: Option<String>,
    pub banner_path: Option<String>,
}

impl SeriesRow {
    /// Whether the match numbers its episodes within seasons, a list per
    /// season: a TVmaze show, or a TMDB series (#1625). An AniList media
    /// and a TMDB film number theirs in one run.
    pub fn seasoned(&self) -> bool {
        self.show_key().is_some()
    }

    /// The show whose seasons `Snapshot::tv_seasons` holds for this match,
    /// keyed by its provider, since a TVmaze and a TMDB id may be the same
    /// number.
    pub fn show_key(&self) -> Option<(Provider, u64)> {
        match self.provider? {
            Provider::Tvmaze => self.tvmaze_id.map(|id| (Provider::Tvmaze, id)),
            Provider::Tmdb if self.tmdb_kind == Some(TmdbKind::Tv) && self.anilist_id.is_none() => {
                self.tmdb_id.map(|id| (Provider::Tmdb, id))
            }
            _ => None,
        }
    }
}

pub struct MediaRow {
    pub title_romaji: Option<String>,
    pub title_english: Option<String>,
    pub title_native: Option<String>,
    pub format: Option<String>,
    pub status: Option<String>,
    pub year: Option<u32>,
    /// AniList's raw season word (WINTER, SPRING, SUMMER, FALL); None for
    /// TVmaze, whose shows carry only a premiere date.
    pub season: Option<String>,
    /// The start date as `YYYY-MM-DD` (`format_date` fills a missing month
    /// or day with 01); TVmaze's `premiered` on the show path.
    pub start_date: Option<String>,
    pub episodes: Option<u32>,
    /// Minutes an episode runs (a film's runtime): AniList's `duration`,
    /// TVmaze's `averageRuntime` on the show path.
    pub duration: Option<u32>,
    pub description: Option<String>,
    /// Whether `description` is AniList's, which comes as HTML. TVmaze's
    /// summary is made plain when it is stored and TMDB's overview comes
    /// plain, so neither is read as markup a second time (#450). A TMDB
    /// match that keeps an AniList id reads AniList's, HTML and all (#1645),
    /// because `load_series` joins `tmdb_titles` only for a row with no
    /// AniList id; the flag follows whichever record that join leaves.
    pub description_html: bool,
    pub average_score: Option<u32>,
    pub genres: Vec<String>,
    pub studio: Option<String>,
    pub tags: Value,
    pub characters: Value,
    pub site_url: Option<String>,
    pub cover_url: Option<String>,
    pub banner_url: Option<String>,
}

pub struct FileRow {
    pub id: u64,
    pub series_id: u64,
    pub path: String,
    pub mtime: i64,
    pub is_episode: bool,
    pub number: f64,
    pub season: Option<u32>,
    pub extra_kind: Option<ExtraKind>,
    pub extra_index: Option<u32>,
    pub label: String,
    pub episode_key: String,
    pub sidecars: Vec<Sidecar>,
    /// Read this way by the user's quick fix (#170), not by its name.
    pub fixed: bool,
    /// The file's size in bytes, as the last scan found it.
    pub size: u64,
}

pub struct AiringRow {
    pub number: u32,
    pub title: Option<String>,
    pub aired_at: Option<i64>,
}

/// The earliest episode still to come. The season is TVmaze's, whose
/// numbers restart every season; an AniList schedule carries none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NextEpisode {
    pub season: Option<u32>,
    pub number: u32,
    pub at: i64,
}

pub struct TrackerRow {
    pub progress: u32,
    pub status: Option<ListStatus>,
    pub score: Option<f64>,
    pub repeat: u32,
    pub notes: Option<String>,
    /// When the tracker says the entry last changed, on its own clock.
    pub updated_at: Option<i64>,
}

/// What this device knows of one person's latest rewatch of a series (#1915).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RewatchRow {
    pub began_at: Option<i64>,
    /// How far counted as seen again when it began: the episodes of `season`
    /// up to `progress`, None for the first season on disk, and every season
    /// before it.
    pub season: Option<u32>,
    pub progress: u32,
    pub stopped_at: Option<i64>,
}

/// The rewatch a series on Rewatching is in: how far the list says it has got,
/// and since when a finish here comes on top of that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rerun {
    pub season: Option<u32>,
    pub progress: u32,
    pub since: i64,
    /// When it began, None when that was not here.
    pub began: Option<i64>,
}

/// The IMDb title a series' match resolves to, and its rating when IMDb's
/// dump has one: in tenths, the way the table holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImdbPick {
    pub id: u64,
    pub rating: Option<u32>,
    pub votes: Option<u64>,
}

/// Everything one read needs, in a handful of queries. `scope` restricts
/// every one of them to a set of series, so building the cards for a job's
/// batch never loads the whole library.
pub struct Snapshot {
    pub now: SystemTime,
    /// Whose progress and lists this snapshot holds (#631).
    pub profile: u64,
    pub lang: TitleLanguage,
    pub main_tracker: Tracker,
    pub series: Vec<SeriesRow>,
    /// Series id to its position in `series`.
    pub(super) index: HashMap<u64, usize>,
    pub files: HashMap<u64, Vec<FileRow>>,
    /// By AniList id.
    pub airing: HashMap<u64, Vec<AiringRow>>,
    /// By show (`SeriesRow::show_key`, a TVmaze show or a TMDB series),
    /// then by season. Both number their episodes within a season, so a
    /// file is looked up by both.
    pub tv_seasons: HashMap<(Provider, u64), BTreeMap<u32, Vec<AiringRow>>>,
    /// Schedule notes by series id, each with its season (#418).
    pub notes: HashMap<u64, Vec<(Option<u32>, NoteRow)>>,
    pub anilist_entries: HashMap<u64, TrackerRow>,
    pub mal_entries: HashMap<u64, TrackerRow>,
    /// The list kept on this device, by series id (#213): status and score.
    pub local_entries: HashMap<u64, (Option<ListStatus>, Option<f64>)>,
    /// When that list's entry last changed, by series id.
    pub local_updated: HashMap<u64, i64>,
    /// By series id.
    pub rewatches: HashMap<u64, RewatchRow>,
    pub views: HashMap<u64, (String, i64)>,
    pub completed: HashMap<u64, Vec<(String, i64)>>,
    /// Every finish of an episode, by series: the watch log (#593), which
    /// keeps the finishes `completed` overwrites.
    pub finishes: HashMap<u64, Vec<(String, i64)>>,
    pub resume: HashMap<(u64, String), (f64, f64)>,
    /// When each resume point was written.
    pub resume_at: HashMap<(u64, String), i64>,
    /// The outro's start by (series, episode key), for the episodes whose
    /// skip windows are cached and name one.
    pub outro: HashMap<(u64, String), f64>,
    /// AniList ids with at least one relation row.
    pub graph_seeds: HashSet<u64>,
    /// By series id, only for a series whose match leads to an IMDb title.
    pub imdb: HashMap<u64, ImdbPick>,
    /// MyAnimeList's community score by series id, only for a series whose
    /// MAL id has one in `mal_scores` (#1654).
    pub mal_scores: HashMap<u64, f64>,
    /// The franchise each grouped series belongs to, by series id. Always
    /// computed over the whole library, scoped load or not, so a job's
    /// `SeriesChanged` card carries the same tag a list does.
    pub franchises: HashMap<u64, FranchiseTag>,
    /// Series id to its next season in the library (#1697), and for a next
    /// season when the one before it was finished here. Both over the whole
    /// library too.
    pub next_seasons: HashMap<u64, u64>,
    pub led_into: HashMap<u64, i64>,
    pub images_dir: String,
    /// Series whose media names a cover the image cache has no row for.
    /// The read hands this to the cache, which decides whether it is worth
    /// a fill; the loader gets it free from the join it already makes.
    pub gaps: Vec<u64>,
}

fn ids_as_i64(ids: &[u64]) -> Vec<i64> {
    ids.iter().map(|i| *i as i64).collect()
}

fn json_strings(raw: &str) -> Vec<String> {
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Array(a)) => a
            .into_iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn json_value(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or(Value::Null)
}

/// A TVmaze show read into the media row every reader already draws:
/// columns 35 to 45, 49 and 66 of the series query. TVmaze's own status
/// becomes the AniList word for it, its 0 to 10 rating the 0 to 100 the
/// row stores, its network the studio and its average runtime the
/// duration.
fn show_media(r: &rusqlite::Row) -> rusqlite::Result<MediaRow> {
    let status: Option<String> = r.get(37)?;
    let premiered: Option<String> = r.get(38)?;
    let rating: Option<f64> = r.get(39)?;
    Ok(MediaRow {
        title_romaji: r.get(36)?,
        title_english: None,
        title_native: None,
        // TVmaze carries television and nothing else.
        format: Some("TV".to_string()),
        status: status
            .as_deref()
            .and_then(tvmaze::airing_status)
            .map(|s| s.anilist_word().to_string()),
        year: tvmaze::year_of(premiered.as_deref()),
        season: None,
        start_date: premiered,
        episodes: None,
        duration: r
            .get::<_, Option<i64>>(49)?
            .and_then(|v| u32::try_from(v).ok()),
        description: r.get(42)?,
        description_html: false,
        average_score: rating
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| (v * 10.0).round() as u32),
        genres: json_strings(&r.get::<_, String>(40)?),
        studio: r.get(41)?,
        tags: Value::Null,
        // The cast as `write_show` keeps it (#1651), in the shape AniList's
        // characters have; a show fetched before it has none.
        characters: r
            .get::<_, Option<String>>(66)?
            .as_deref()
            .map_or(Value::Null, json_value),
        site_url: r.get(43)?,
        cover_url: r.get(44)?,
        banner_url: r.get(45)?,
    })
}

/// A TMDB title read into the media row, the way `show_media` reads a
/// TVmaze show: columns 52 to 65 of the series query. A film is one
/// episode long and says so; a series' total is its seasons', filled in
/// like a TVmaze show's.
fn title_media(r: &rusqlite::Row) -> rusqlite::Result<MediaRow> {
    let kind: Option<String> = r.get(52)?;
    let film = kind.as_deref() == Some(TmdbKind::Movie.as_str());
    let status: Option<String> = r.get(56)?;
    let first: Option<String> = r.get(57)?;
    let rating: Option<f64> = r.get(59)?;
    Ok(MediaRow {
        title_romaji: r.get(54)?,
        title_english: None,
        title_native: r.get(55)?,
        format: Some(if film { "MOVIE" } else { "TV" }.to_string()),
        status: status
            .as_deref()
            .and_then(tmdb::airing_status)
            .map(|s| s.anilist_word().to_string()),
        year: tvmaze::year_of(first.as_deref()),
        season: None,
        start_date: first,
        episodes: film.then_some(1),
        duration: r
            .get::<_, Option<i64>>(58)?
            .and_then(|v| u32::try_from(v).ok()),
        description: r.get(62)?,
        description_html: false,
        average_score: rating
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| (v * 10.0).round() as u32),
        genres: json_strings(&r.get::<_, String>(60)?),
        studio: r.get(61)?,
        tags: Value::Null,
        characters: Value::Null,
        site_url: r.get(63)?,
        cover_url: r.get(64)?,
        banner_url: r.get(65)?,
    })
}

/// The IMDb title behind each series' current match, one row per series
/// that has one. A TVmaze show names its own. An AniList match goes
/// through Wikidata's links for its AniList id, and through its MAL id's
/// only when Wikidata links the AniList id to nothing; a MAL match takes
/// its MAL id's. A TMDB match takes its title's, and an unmatched series
/// has none. Where one id links to several titles the most voted wins, a
/// title with no rating counting as fewer votes than any rated one, and
/// the lower id breaks a tie so the pick never wavers between reads.
///
/// `{scope}` is the series filter, nothing when the whole library is read.
const IMDB_SQL: &str = "WITH scoped AS (
        SELECT id, provider, anilist_id, mal_id, tvmaze_id, tmdb_id, tmdb_kind FROM series {scope}
    ),
    candidates (series, fallback, imdb) AS (
        SELECT s.id, 0, CAST(substr(t.imdb, 3) AS INTEGER)
        FROM scoped s JOIN tvmaze_shows t ON t.id = s.tvmaze_id
        WHERE s.provider = 'tvmaze' AND t.imdb GLOB 'tt[0-9]*' AND substr(t.imdb, 3) NOT GLOB '*[^0-9]*'
        UNION ALL
        SELECT s.id, 0, CAST(substr(d.imdb, 3) AS INTEGER)
        FROM scoped s JOIN tmdb_titles d ON d.id = s.tmdb_id AND d.kind = s.tmdb_kind
        WHERE s.provider = 'tmdb' AND d.imdb GLOB 'tt[0-9]*' AND substr(d.imdb, 3) NOT GLOB '*[^0-9]*'
        UNION ALL
        SELECT s.id, 0, l.imdb
        FROM scoped s JOIN imdb_links l ON l.provider = 'anilist' AND l.provider_id = s.anilist_id
        WHERE s.provider = 'anilist'
        UNION ALL
        SELECT s.id, s.provider = 'anilist', l.imdb
        FROM scoped s JOIN imdb_links l ON l.provider = 'mal' AND l.provider_id = s.mal_id
        WHERE s.provider IN ('anilist', 'mal')
    )
    SELECT series, imdb, rating, votes FROM (
        SELECT c.series, c.imdb, r.rating, r.votes,
               row_number() OVER (
                   PARTITION BY c.series
                   ORDER BY c.fallback, coalesce(r.votes, -1) DESC, c.imdb
               ) AS pick
        FROM candidates c LEFT JOIN imdb_ratings r ON r.id = c.imdb
        WHERE c.imdb > 0
    )
    WHERE pick = 1";

/// `IMDB_SQL` over the whole library with `scope` None, or over exactly
/// the named series. The cards read it, and the IMDb refresh reads it
/// either side of a replace to learn which cards it changed.
pub fn imdb_picks(
    conn: &Connection,
    scope: Option<&[u64]>,
) -> Result<HashMap<u64, ImdbPick>, CoreError> {
    if scope.is_some_and(<[u64]>::is_empty) {
        return Ok(HashMap::new());
    }
    let filter = match scope {
        Some(ids) => format!("WHERE id IN ({})", placeholders(ids.len())),
        None => String::new(),
    };
    let mut stmt = conn.prepare(&IMDB_SQL.replace("{scope}", &filter))?;
    let rows = stmt.query_map(params_from_iter(ids_as_i64(scope.unwrap_or(&[]))), |r| {
        Ok((
            r.get::<_, i64>(0)? as u64,
            ImdbPick {
                id: r.get::<_, i64>(1)? as u64,
                rating: r.get::<_, Option<i64>>(2)?.map(|v| v as u32),
                votes: r.get::<_, Option<i64>>(3)?.map(|v| v as u64),
            },
        ))
    })?;
    Ok(rows.collect::<Result<HashMap<_, _>, _>>()?)
}

/// MyAnimeList's score for each series whose MAL id has one, over the whole
/// library with `scope` None or exactly the named series (#1654). The
/// series' own `mal_id` is the key, so a TVmaze or TMDB match, which clears
/// it, has none.
pub fn mal_scores(
    conn: &Connection,
    scope: Option<&[u64]>,
) -> Result<HashMap<u64, f64>, CoreError> {
    if scope.is_some_and(<[u64]>::is_empty) {
        return Ok(HashMap::new());
    }
    let filter = match scope {
        Some(ids) => format!(" AND s.id IN ({})", placeholders(ids.len())),
        None => String::new(),
    };
    let mut stmt = conn.prepare(&format!(
        "SELECT s.id, m.score FROM series s JOIN mal_scores m ON m.mal_id = s.mal_id
         WHERE m.score IS NOT NULL{filter}"
    ))?;
    let rows = stmt.query_map(params_from_iter(ids_as_i64(scope.unwrap_or(&[]))), |r| {
        Ok((r.get::<_, i64>(0)? as u64, r.get::<_, f64>(1)?))
    })?;
    Ok(rows.collect::<Result<HashMap<_, _>, _>>()?)
}

impl Snapshot {
    /// Loads the whole library with `scope` None, or exactly the named
    /// series with `scope` Some. An empty scope loads nothing at all.
    pub fn load(
        conn: &Connection,
        images_dir: &Path,
        now: SystemTime,
        scope: Option<&[u64]>,
    ) -> Result<Snapshot, CoreError> {
        Self::load_for(
            conn,
            anibeam_foundation::trust::OWNER,
            images_dir,
            now,
            scope,
        )
    }

    /// [`Snapshot::load`] with one profile's progress (#631): its history, resume
    /// points and tracker lists. The library and the metadata are everyone's.
    pub fn load_for(
        conn: &Connection,
        profile: u64,
        images_dir: &Path,
        now: SystemTime,
        scope: Option<&[u64]>,
    ) -> Result<Snapshot, CoreError> {
        let mut snap = Snapshot {
            now,
            profile,
            lang: prefs::load_preferences(conn)?.title_language,
            main_tracker: prefs::load_main_tracker(conn)?,
            series: Vec::new(),
            index: HashMap::new(),
            files: HashMap::new(),
            airing: HashMap::new(),
            tv_seasons: HashMap::new(),
            notes: HashMap::new(),
            anilist_entries: HashMap::new(),
            mal_entries: HashMap::new(),
            local_entries: HashMap::new(),
            local_updated: HashMap::new(),
            rewatches: HashMap::new(),
            views: HashMap::new(),
            completed: HashMap::new(),
            finishes: HashMap::new(),
            resume: HashMap::new(),
            resume_at: HashMap::new(),
            outro: HashMap::new(),
            graph_seeds: HashSet::new(),
            imdb: HashMap::new(),
            mal_scores: HashMap::new(),
            franchises: HashMap::new(),
            next_seasons: HashMap::new(),
            led_into: HashMap::new(),
            images_dir: images_dir.to_string_lossy().into_owned(),
            gaps: Vec::new(),
        };
        if scope.is_some_and(<[u64]>::is_empty) {
            return Ok(snap);
        }

        snap.load_series(conn, scope, images_dir)?;
        let series_ids: Vec<u64> = snap.series.iter().map(|r| r.id).collect();
        let anilist_ids: Vec<u64> = snap.series.iter().filter_map(|r| r.anilist_id).collect();
        let media_ids: Vec<u64> = snap
            .series
            .iter()
            .flat_map(|r| [r.anilist_id, r.mal_id])
            .flatten()
            .collect();
        let scoped_series = scope.map(|_| series_ids.as_slice());

        let show_ids: Vec<(Provider, u64)> =
            snap.series.iter().filter_map(SeriesRow::show_key).collect();
        snap.load_files(conn, scoped_series)?;
        snap.load_airing(conn, scope.map(|_| anilist_ids.as_slice()))?;
        snap.load_tv_episodes(conn, scope.map(|_| show_ids.as_slice()))?;
        for (series, season, note) in schedule::load(conn, scoped_series)? {
            snap.notes.entry(series).or_default().push((season, note));
        }
        snap.fill_tvmaze_totals();
        snap.apply_episodes_set();
        snap.load_tracker_entries(conn, profile, scope.map(|_| media_ids.as_slice()))?;
        snap.load_history(conn, profile, scoped_series)?;
        snap.load_local_entries(conn, profile, scoped_series)?;
        snap.load_rewatches(conn, profile, scoped_series)?;
        snap.load_graph_seeds(conn, scope.map(|_| anilist_ids.as_slice()))?;
        snap.imdb = imdb_picks(conn, scoped_series)?;
        snap.mal_scores = mal_scores(conn, scoped_series)?;
        snap.franchises = super::franchises::load(conn, snap.lang)?;
        snap.next_seasons = super::seasons::load(conn)?;
        snap.led_into = super::seasons::led_into(conn, profile, &snap.next_seasons)?;
        Ok(snap)
    }

    fn load_series(
        &mut self,
        conn: &Connection,
        scope: Option<&[u64]>,
        images_dir: &Path,
    ) -> Result<(), CoreError> {
        let where_sql = match scope {
            Some(ids) => format!(" WHERE s.id IN ({})", placeholders(ids.len())),
            None => String::new(),
        };
        let sql = format!(
            "SELECT s.id, s.source_id, s.kind, s.path, s.folder_name, s.hidden, s.missing_since, s.added_at,
                    s.provider, s.anilist_id, s.mal_id, s.tmdb_id, s.tmdb_kind, s.confirmed, s.track_choice,
                    m.id, m.title_romaji, m.title_english, m.title_native, m.format, m.status, m.year, m.episodes,
                    m.description, m.average_score, m.genres, m.studio, m.tags, m.characters, m.site_url,
                    m.cover_url, m.banner_url, ip.path, ib.path,
                    s.tvmaze_id, t.id, t.name, t.status, t.premiered, t.rating, t.genres, t.network, t.summary,
                    t.url, t.poster_url, t.background_url, m.season, m.start_date, m.duration,
                    t.average_runtime, s.episodes_set, s.episodes_set_season,
                    d.kind, d.id, d.name, d.original_name, d.status, d.first_date, d.runtime, d.rating,
                    d.genres, d.network, d.summary, d.url, d.poster_url, d.backdrop_url, t.characters
             FROM series s
             LEFT JOIN anilist_media m ON m.id = s.anilist_id
             LEFT JOIN tvmaze_shows t ON t.id = s.tvmaze_id AND s.provider = 'tvmaze'
             LEFT JOIN tmdb_titles d ON d.id = s.tmdb_id AND d.kind = s.tmdb_kind
                                    AND s.provider = 'tmdb' AND s.anilist_id IS NULL
             LEFT JOIN images ip ON ip.url = CASE WHEN t.id IS NOT NULL THEN t.poster_url
                                                  WHEN d.id IS NOT NULL THEN d.poster_url ELSE m.cover_url END
             LEFT JOIN images ib ON ib.url = CASE WHEN t.id IS NOT NULL THEN t.background_url
                                                  WHEN d.id IS NOT NULL THEN d.backdrop_url ELSE m.banner_url END
             {where_sql}
             ORDER BY s.id"
        );
        let local = |relative: Option<String>| {
            relative.map(|p| images_dir.join(p).to_string_lossy().into_owned())
        };
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(ids_as_i64(scope.unwrap_or(&[]))), |r| {
            let id: i64 = r.get(0)?;
            let kind_col: String = r.get(2)?;
            let Some(kind) = SeriesKind::from_column(&kind_col) else {
                tracing::warn!("skipping series {id}: unknown kind {kind_col:?}");
                return Ok(None);
            };
            let show = match (r.get::<_, Option<i64>>(35)?, r.get::<_, Option<i64>>(53)?) {
                (Some(_), _) => Some(show_media(r)?),
                (None, Some(_)) => Some(title_media(r)?),
                (None, None) => None,
            };
            let media = match r.get::<_, Option<i64>>(15)? {
                _ if show.is_some() => show,
                None => None,
                Some(_) => Some(MediaRow {
                    title_romaji: r.get(16)?,
                    title_english: r.get(17)?,
                    title_native: r.get(18)?,
                    format: r.get(19)?,
                    status: r.get(20)?,
                    year: r.get::<_, Option<i64>>(21)?.map(|v| v as u32),
                    season: r.get(46)?,
                    start_date: r.get(47)?,
                    episodes: r.get::<_, Option<i64>>(22)?.map(|v| v as u32),
                    duration: r
                        .get::<_, Option<i64>>(48)?
                        .and_then(|v| u32::try_from(v).ok()),
                    description: r.get(23)?,
                    description_html: true,
                    average_score: r.get::<_, Option<i64>>(24)?.map(|v| v as u32),
                    genres: json_strings(&r.get::<_, String>(25)?),
                    studio: r.get(26)?,
                    tags: json_value(&r.get::<_, String>(27)?),
                    characters: json_value(&r.get::<_, String>(28)?),
                    site_url: r.get(29)?,
                    cover_url: r.get(30)?,
                    banner_url: r.get(31)?,
                }),
            };
            Ok(Some(SeriesRow {
                id: id as u64,
                source_id: r.get::<_, i64>(1)? as u64,
                kind,
                path: r.get(3)?,
                folder_name: r.get(4)?,
                hidden: r.get::<_, i64>(5)? != 0,
                missing: r.get::<_, Option<i64>>(6)?.is_some(),
                added_at: r.get(7)?,
                provider: r
                    .get::<_, Option<String>>(8)?
                    .and_then(|s| Provider::from_column(&s)),
                anilist_id: r.get::<_, Option<i64>>(9)?.map(|v| v as u64),
                mal_id: r.get::<_, Option<i64>>(10)?.map(|v| v as u64),
                tmdb_id: r.get::<_, Option<i64>>(11)?.map(|v| v as u64),
                tmdb_kind: r
                    .get::<_, Option<String>>(12)?
                    .and_then(|s| TmdbKind::from_column(&s)),
                tvmaze_id: r.get::<_, Option<i64>>(34)?.map(|v| v as u64),
                confirmed: r.get::<_, i64>(13)? != 0,
                track_choice: r.get(14)?,
                episodes_set: r
                    .get::<_, Option<i64>>(50)?
                    .and_then(|v| u32::try_from(v).ok())
                    .filter(|n| *n > 0),
                episodes_set_applied: false,
                episodes_set_season: r
                    .get::<_, Option<i64>>(51)?
                    .and_then(|v| u32::try_from(v).ok()),
                media,
                poster_path: local(r.get(32)?),
                banner_path: local(r.get(33)?),
            }))
        })?;
        for row in rows {
            if let Some(row) = row? {
                // The LEFT JOIN above already answered this: a cover the
                // series names with no path beside it is an image nobody
                // has fetched yet.
                if row.poster_path.is_none()
                    && row.media.as_ref().is_some_and(|m| m.cover_url.is_some())
                {
                    self.gaps.push(row.id);
                }
                self.index.insert(row.id, self.series.len());
                self.series.push(row);
            }
        }
        Ok(())
    }

    fn load_files(&mut self, conn: &Connection, scope: Option<&[u64]>) -> Result<(), CoreError> {
        let where_sql = match scope {
            Some(ids) => format!(" WHERE series_id IN ({})", placeholders(ids.len())),
            None => String::new(),
        };
        let sql = format!(
            "SELECT id, series_id, path, mtime, kind, number, season, extra_kind, extra_index, label, episode_key, sidecars,
                    EXISTS (SELECT 1 FROM file_fixes x WHERE x.path = files.path), size
             FROM files{where_sql}
             ORDER BY series_id, season, number, path"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(ids_as_i64(scope.unwrap_or(&[]))), |r| {
            let kind: String = r.get(4)?;
            Ok(FileRow {
                id: r.get::<_, i64>(0)? as u64,
                series_id: r.get::<_, i64>(1)? as u64,
                path: r.get(2)?,
                mtime: r.get(3)?,
                // A row that is not marked an extra is a real episode, the
                // way Electron treated a file with no kind at all.
                is_episode: kind != "extra",
                number: r.get::<_, Option<f64>>(5)?.unwrap_or(0.0),
                season: r.get::<_, Option<i64>>(6)?.map(|v| v as u32),
                extra_kind: r
                    .get::<_, Option<String>>(7)?
                    .and_then(|s| ExtraKind::from_column(&s)),
                extra_index: r.get::<_, Option<i64>>(8)?.map(|v| v as u32),
                label: r.get(9)?,
                episode_key: r.get(10)?,
                sidecars: sidecars_of(&r.get::<_, String>(11)?),
                fixed: r.get(12)?,
                size: r.get::<_, i64>(13)?.max(0) as u64,
            })
        })?;
        for row in rows {
            let row = row?;
            self.files.entry(row.series_id).or_default().push(row);
        }
        Ok(())
    }

    fn load_airing(&mut self, conn: &Connection, scope: Option<&[u64]>) -> Result<(), CoreError> {
        if scope.is_some_and(<[u64]>::is_empty) {
            return Ok(());
        }
        let where_sql = match scope {
            Some(ids) => format!("anilist_id IN ({})", placeholders(ids.len())),
            None => "anilist_id IN (SELECT anilist_id FROM series WHERE anilist_id IS NOT NULL)"
                .to_string(),
        };
        let sql = format!(
            "SELECT anilist_id, number, title, aired_at FROM anilist_episodes WHERE {where_sql} ORDER BY number"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(ids_as_i64(scope.unwrap_or(&[]))), |r| {
            Ok((
                r.get::<_, i64>(0)? as u64,
                AiringRow {
                    number: r.get::<_, i64>(1)? as u32,
                    title: r.get(2)?,
                    aired_at: r.get(3)?,
                },
            ))
        })?;
        for row in rows {
            let (anilist_id, airing) = row?;
            self.airing.entry(anilist_id).or_default().push(airing);
        }
        Ok(())
    }

    /// The episodes of every TVmaze show and TMDB series the scope's series
    /// are matched to, grouped by season.
    fn load_tv_episodes(
        &mut self,
        conn: &Connection,
        scope: Option<&[(Provider, u64)]>,
    ) -> Result<(), CoreError> {
        let ids_of = |provider: Provider| -> Option<Vec<u64>> {
            scope.map(|keys| {
                keys.iter()
                    .filter(|(p, _)| *p == provider)
                    .map(|(_, id)| *id)
                    .collect()
            })
        };
        // TVmaze names an episode it knows nothing about yet "TBA", which
        // is a placeholder, not a title.
        let tables = [
            (
                Provider::Tvmaze,
                "SELECT show_id, season, number, NULLIF(name, 'TBA'), airstamp FROM tvmaze_episodes",
                "show_id",
                "show_id IN (SELECT tvmaze_id FROM series WHERE provider = 'tvmaze' AND tvmaze_id IS NOT NULL)",
            ),
            (
                Provider::Tmdb,
                "SELECT title_id, season, number, name, airstamp FROM tmdb_episodes",
                "title_id",
                "title_id IN (SELECT tmdb_id FROM series WHERE provider = 'tmdb' AND tmdb_kind = 'tv' AND tmdb_id IS NOT NULL)",
            ),
        ];
        for (provider, select, column, all) in tables {
            let ids = ids_of(provider);
            if ids.as_ref().is_some_and(Vec::is_empty) {
                continue;
            }
            let where_sql = match &ids {
                Some(ids) => format!("{column} IN ({})", placeholders(ids.len())),
                None => all.to_string(),
            };
            let sql = format!("{select} WHERE {where_sql} ORDER BY season, number");
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(
                params_from_iter(ids_as_i64(ids.as_deref().unwrap_or(&[]))),
                |r| {
                    Ok((
                        r.get::<_, i64>(0)? as u64,
                        r.get::<_, i64>(1)? as u32,
                        AiringRow {
                            number: r.get::<_, i64>(2)? as u32,
                            title: r.get(3)?,
                            aired_at: r.get(4)?,
                        },
                    ))
                },
            )?;
            for row in rows {
                let (show, season, airing) = row?;
                self.tv_seasons
                    .entry((provider, show))
                    .or_default()
                    .entry(season)
                    .or_default()
                    .push(airing);
            }
        }
        Ok(())
    }

    /// A TVmaze show publishes no episode count, and its list is the
    /// whole run rather than one season's. Once a show has ended, every
    /// season the folder holds is complete, so the total is their lengths
    /// added up, which is what the folder's own count is measured against;
    /// while it runs, the list is only what is announced so far, which is
    /// the aired estimate's job rather than a total's.
    fn fill_tvmaze_totals(&mut self) {
        let mut totals: Vec<(usize, u32)> = Vec::new();
        for (i, row) in self.series.iter().enumerate() {
            let finished = row.media.as_ref().is_some_and(|m| {
                m.status.as_deref().and_then(AiringStatus::from_provider)
                    == Some(AiringStatus::Finished)
            });
            if row.seasoned() && finished {
                let n = self.tv_span(row).count() as u32;
                if n > 0 {
                    totals.push((i, n));
                }
            }
        }
        for (i, n) in totals {
            if let Some(m) = self.series[i].media.as_mut() {
                m.episodes = Some(n);
            }
        }
    }

    /// A count the person set by hand (#239) stands in while the record names
    /// none of its own, so nothing past it is predicted or scheduled, until an
    /// episode past it airs or a file of one lands: then what really happened
    /// wins and the series reads as before. A record that publishes its own
    /// count always wins. A TVmaze match numbers within a season, so there the
    /// count is the length of the season it was set for (#283), in force only
    /// while that is still the card's season, and the folder's total is the
    /// seasons on disk before it plus that. The schedule itself is never
    /// edited, since other folders may share it: `clip` cuts it on read.
    fn apply_episodes_set(&mut self) {
        let now = anibeam_foundation::time::to_secs(self.now);
        let mut applied: Vec<(usize, u32)> = Vec::new();
        for (i, row) in self.series.iter().enumerate() {
            let Some(set) = row.episodes_set else {
                continue;
            };
            let own = row.media.as_ref().map(|m| m.episodes);
            if own != Some(None) {
                continue;
            }
            let seasons = row.seasoned().then(|| self.seasons_on_disk(row));
            let season = seasons.as_ref().map(|s| s.last().copied().unwrap_or(1));
            if season != row.episodes_set_season {
                continue;
            }
            let schedule = match season {
                Some(s) => self.tv_season(row, s).unwrap_or(&[]),
                None => self.airing_of(row),
            };
            // Only what really came out proves the count wrong: a date the
            // schedule names ahead is a plan, and plans run long
            let aired = schedule
                .iter()
                .filter(|a| a.aired_at.is_some_and(|at| at <= now))
                .map(|a| a.number)
                .max()
                .unwrap_or(0);
            let on_disk = self
                .files_of(row.id)
                .iter()
                .filter(|f| f.is_episode && f.number >= 1.0 && f.number.fract() == 0.0)
                .filter(|f| season.is_none_or(|s| f.season.unwrap_or(1) == s))
                .map(|f| f.number as u32)
                .max()
                .unwrap_or(0);
            if aired.max(on_disk) <= set {
                let before: u32 = seasons
                    .iter()
                    .flatten()
                    .filter(|x| season.is_some_and(|s| **x < s))
                    .filter_map(|x| self.tv_season(row, *x))
                    .map(|eps| eps.len() as u32)
                    .sum();
                applied.push((i, before + set));
            }
        }
        for (i, total) in applied {
            let row = &mut self.series[i];
            row.episodes_set_applied = true;
            if let Some(m) = row.media.as_mut() {
                m.episodes = Some(total);
            }
        }
    }

    /// A schedule as this row reads it: cut at the count set by hand while
    /// that count is in force for `season` (None for a record numbering
    /// without seasons), so nothing past it is scheduled. The list is in
    /// number order.
    fn clip<'a>(row: &SeriesRow, season: Option<u32>, list: &'a [AiringRow]) -> &'a [AiringRow] {
        match row.episodes_set {
            Some(n) if row.episodes_set_applied && row.episodes_set_season == season => {
                &list[..list.partition_point(|a| a.number <= n)]
            }
            _ => list,
        }
    }

    /// The count the card's own episode numbers run to, what guesses and
    /// the upcoming list stop at: the record's total, except a TVmaze match
    /// with a count set by hand, which counts within its season (#283).
    pub(crate) fn season_total(&self, row: &SeriesRow, total: Option<u32>) -> Option<u32> {
        if row.seasoned() && row.episodes_set_applied {
            row.episodes_set
        } else {
            total
        }
    }

    /// The count set by hand for a TVmaze season, while it is in force.
    fn season_set(&self, row: &SeriesRow, season: u32) -> Option<u32> {
        row.episodes_set
            .filter(|_| row.episodes_set_applied && row.episodes_set_season == Some(season))
    }

    fn load_tracker_entries(
        &mut self,
        conn: &Connection,
        profile: u64,
        scope: Option<&[u64]>,
    ) -> Result<(), CoreError> {
        if scope.is_some_and(<[u64]>::is_empty) {
            return Ok(());
        }
        // The profile is a row id of ours, never text from outside, so it goes in as a number.
        let where_sql = match scope {
            Some(ids) => format!(
                " WHERE profile_id = {profile} AND media_id IN ({})",
                placeholders(ids.len())
            ),
            None => format!(" WHERE profile_id = {profile}"),
        };
        let sql = format!(
            "SELECT tracker, media_id, progress, status, score, repeat, notes, updated_at FROM tracker_entries{where_sql}"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(ids_as_i64(scope.unwrap_or(&[]))), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)? as u64,
                TrackerRow {
                    progress: r.get::<_, i64>(2)? as u32,
                    status: r
                        .get::<_, Option<String>>(3)?
                        .and_then(|s| ListStatus::from_column(&s)),
                    score: r.get(4)?,
                    repeat: r.get::<_, i64>(5)? as u32,
                    notes: r.get(6)?,
                    updated_at: r.get(7)?,
                },
            ))
        })?;
        for row in rows {
            let (tracker, media_id, entry) = row?;
            match Tracker::from_column(&tracker) {
                Some(Tracker::Anilist) => {
                    self.anilist_entries.insert(media_id, entry);
                }
                Some(Tracker::Mal) => {
                    self.mal_entries.insert(media_id, entry);
                }
                None => tracing::warn!("skipping a tracker entry: unknown tracker {tracker:?}"),
            }
        }
        Ok(())
    }

    /// The list kept on this device for one person (#632): each profile's
    /// rows are its own.
    fn load_local_entries(
        &mut self,
        conn: &Connection,
        profile: u64,
        scope: Option<&[u64]>,
    ) -> Result<(), CoreError> {
        let scope_sql = match scope {
            Some(ids) => format!(" AND series_id IN ({})", placeholders(ids.len())),
            None => String::new(),
        };
        let mut stmt = conn.prepare(&format!(
            "SELECT series_id, status, score, updated_at FROM local_lists WHERE profile_id = ?{scope_sql}"
        ))?;
        let mut args = vec![profile as i64];
        args.extend(ids_as_i64(scope.unwrap_or(&[])));
        let rows = stmt.query_map(params_from_iter(args), |r| {
            Ok((
                r.get::<_, i64>(0)? as u64,
                r.get::<_, Option<String>>(1)?
                    .and_then(|s| ListStatus::from_column(&s)),
                r.get::<_, Option<f64>>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?;
        for row in rows {
            let (series, status, score, at) = row?;
            self.local_entries.insert(series, (status, score));
            self.local_updated.insert(series, at);
        }
        Ok(())
    }

    fn load_rewatches(
        &mut self,
        conn: &Connection,
        profile: u64,
        scope: Option<&[u64]>,
    ) -> Result<(), CoreError> {
        let scope_sql = match scope {
            Some(ids) => format!(" AND series_id IN ({})", placeholders(ids.len())),
            None => String::new(),
        };
        let mut stmt = conn.prepare(&format!(
            "SELECT series_id, began_at, season, progress, stopped_at FROM rewatches WHERE profile_id = ?{scope_sql}"
        ))?;
        let mut args = vec![profile as i64];
        args.extend(ids_as_i64(scope.unwrap_or(&[])));
        let rows = stmt.query_map(params_from_iter(args), |r| {
            Ok((
                r.get::<_, i64>(0)? as u64,
                RewatchRow {
                    began_at: r.get(1)?,
                    season: r.get(2)?,
                    progress: r.get(3)?,
                    stopped_at: r.get(4)?,
                },
            ))
        })?;
        for row in rows {
            let (series, rewatch) = row?;
            self.rewatches.insert(series, rewatch);
        }
        Ok(())
    }

    /// When the list entry [`Self::list_of`] reads last changed.
    pub(super) fn listed_at(&self, row: &SeriesRow) -> Option<i64> {
        match self.tracker(row) {
            Some(entry) => entry.updated_at,
            None => self.local_updated.get(&row.id).copied(),
        }
    }

    /// The rewatch of a series on Rewatching, None for any other. A tracker
    /// counts it, so only a finish it has not heard of yet comes on top; the
    /// list kept here has no count of its own and goes by where it began.
    pub fn rerun(&self, row: &SeriesRow) -> Option<Rerun> {
        if self.list_of(row).0 != Some(ListStatus::Repeating) {
            return None;
        }
        let listed = self.listed_at(row).unwrap_or(i64::MAX);
        let kept = self.rewatches.get(&row.id).copied().unwrap_or_default();
        Some(match self.tracker(row) {
            Some(entry) => Rerun {
                season: None,
                progress: entry.progress,
                since: listed,
                began: kept.began_at,
            },
            None => Rerun {
                season: kept.season,
                progress: kept.progress,
                since: kept.began_at.unwrap_or(listed),
                began: kept.began_at,
            },
        })
    }

    /// The first season on disk, the one a tracker's progress counts.
    pub(crate) fn first_season(&self, id: u64) -> u32 {
        let numbered = |f: &&FileRow| f.is_episode && f.number > 0.0 && season_of(f) > 0;
        self.files_of(id)
            .iter()
            .filter(numbered)
            .map(season_of)
            .min()
            .unwrap_or(1)
    }

    /// The episodes a rewatch counts as seen again before anything was
    /// finished in it. An episode 0 is in no count, and a special only in a
    /// rewatch of specials.
    pub(crate) fn seen_again<'a>(
        &'a self,
        row: &SeriesRow,
        r: Rerun,
    ) -> impl Iterator<Item = &'a FileRow> {
        let season = r.season.unwrap_or_else(|| self.first_season(row.id));
        let progress = f64::from(r.progress);
        self.files_of(row.id).iter().filter(move |f| {
            let at = season_of(f);
            f.is_episode
                && (at > 0 || season == 0)
                && f.number >= 1.0
                && (at < season || (at == season && f.number < progress + 1.0))
        })
    }

    /// The seasons a rewatch under way goes over, None with none under way. A
    /// tracker's is of the seasons its entry holds, and one kept here is of
    /// every season but the specials beside them (#2165).
    pub(crate) fn rerun_seasons(&self, row: &SeriesRow) -> Option<BTreeSet<u32>> {
        self.rerun(row)?;
        if self.tracker(row).is_some() {
            return Some(self.counted_seasons(row));
        }
        let files = self.files_of(row.id).iter();
        let numbered = files.filter(|f| f.is_episode && f.number > 0.0);
        let mut seasons: BTreeSet<u32> = numbered.map(season_of).collect();
        if seasons.len() > 1 {
            seasons.remove(&0);
        }
        Some(seasons)
    }

    /// The keys of the episodes finished here. On a rewatch only the ones
    /// it has got to: what an earlier watch finished is to be seen again. A
    /// finish in a season the rewatch does not go over stands.
    pub(crate) fn done_keys(&self, row: &SeriesRow) -> HashSet<&str> {
        let rerun = self.rerun(row);
        let seasons = self.rerun_seasons(row);
        let apart = |key: &str| {
            let season = parse_episode_key(key).map(|(season, _)| season);
            seasons
                .as_ref()
                .is_some_and(|held| season.is_some_and(|s| !held.contains(&s)))
        };
        let mut done: HashSet<&str> = self
            .completed
            .get(&row.id)
            .into_iter()
            .flatten()
            .filter(|(key, at)| rerun.is_none_or(|r| *at > r.since) || apart(key))
            .map(|(key, _)| key.as_str())
            .collect();
        if let Some(r) = rerun.filter(|_| self.tracker(row).is_none()) {
            done.extend(self.seen_again(row, r).map(|f| f.episode_key.as_str()));
        }
        done
    }

    /// The status and the score a card shows: the tracker's entry where
    /// there is one, otherwise the list kept on this device (#213).
    pub fn list_of(&self, row: &SeriesRow) -> (Option<ListStatus>, Option<f64>) {
        match self.tracker(row) {
            Some(entry) => (entry.status, entry.score),
            None => self.local_list(row),
        }
    }

    /// The list kept on this device alone, for a series no tracker entry
    /// covers.
    pub fn local_list(&self, row: &SeriesRow) -> (Option<ListStatus>, Option<f64>) {
        self.local_entries.get(&row.id).copied().unwrap_or_default()
    }

    /// Adds the shows this library no longer holds and that were watched here, each with
    /// the finishes it left as its history. For Stats alone: nothing else draws them.
    pub fn load_gone(
        &mut self,
        conn: &Connection,
        images_dir: &Path,
        profile: u64,
    ) -> Result<(), CoreError> {
        let mut stmt = conn.prepare(
            "SELECT g.id, g.kind, g.name, g.provider, g.anilist_id, g.mal_id, g.tvmaze_id, g.tmdb_id, g.tmdb_kind,
                    g.title_romaji, g.title_english, g.title_native, g.status, g.episodes, g.duration,
                    g.genres, g.studio, g.season, g.year, g.cover_url, i.path, g.gone_at
             FROM gone_shows g LEFT JOIN images i ON i.url = g.cover_url
             ORDER BY g.id",
        )?;
        let id = |v: Option<i64>| v.map(|v| v as u64);
        let count = |v: Option<i64>| v.and_then(|v| u32::try_from(v).ok());
        let rows = stmt.query_map([], |r| {
            Ok(SeriesRow {
                id: GONE + r.get::<_, i64>(0)? as u64,
                source_id: 0,
                kind: SeriesKind::from_column(&r.get::<_, String>(1)?).unwrap_or(SeriesKind::Show),
                path: String::new(),
                folder_name: r.get(2)?,
                hidden: false,
                missing: true,
                added_at: r.get(21)?,
                provider: r
                    .get::<_, Option<String>>(3)?
                    .and_then(|s| Provider::from_column(&s)),
                anilist_id: id(r.get(4)?),
                mal_id: id(r.get(5)?),
                tvmaze_id: id(r.get(6)?),
                tmdb_id: id(r.get(7)?),
                tmdb_kind: r
                    .get::<_, Option<String>>(8)?
                    .and_then(|s| TmdbKind::from_column(&s)),
                confirmed: true,
                track_choice: None,
                episodes_set: None,
                episodes_set_applied: false,
                episodes_set_season: None,
                media: Some(MediaRow {
                    title_romaji: r.get(9)?,
                    title_english: r.get(10)?,
                    title_native: r.get(11)?,
                    format: None,
                    status: r.get(12)?,
                    year: count(r.get(18)?),
                    season: r.get(17)?,
                    start_date: None,
                    episodes: count(r.get(13)?),
                    duration: count(r.get(14)?),
                    description: None,
                    description_html: false,
                    average_score: None,
                    genres: json_strings(&r.get::<_, String>(15)?),
                    studio: r.get(16)?,
                    tags: Default::default(),
                    characters: Default::default(),
                    site_url: None,
                    cover_url: r.get(19)?,
                    banner_url: None,
                }),
                poster_path: r
                    .get::<_, Option<String>>(20)?
                    .map(|p| images_dir.join(p).to_string_lossy().into_owned()),
                banner_path: None,
            })
        })?;
        for row in rows {
            let row = row?;
            self.index.insert(row.id, self.series.len());
            self.series.push(row);
        }
        let mut stmt = conn.prepare(
            "SELECT show_id, episode_key, max(at) FROM watch_log
             WHERE show_id IS NOT NULL AND profile_id = ?1 GROUP BY show_id, episode_key",
        )?;
        let rows = stmt.query_map([profile as i64], |r| {
            Ok((r.get::<_, i64>(0)? as u64, r.get(1)?, r.get(2)?))
        })?;
        for row in rows {
            let (show, key, at) = row?;
            self.completed
                .entry(GONE + show)
                .or_default()
                .push((key, at));
        }
        Ok(())
    }

    fn load_history(
        &mut self,
        conn: &Connection,
        profile: u64,
        scope: Option<&[u64]>,
    ) -> Result<(), CoreError> {
        let where_sql = match scope {
            Some(ids) => format!(" WHERE series_id IN ({})", placeholders(ids.len())),
            None => String::new(),
        };
        // The profile's own rows: a row id of ours, so it goes in as a number.
        let mine = match scope {
            Some(_) => format!("{where_sql} AND profile_id = {profile}"),
            None => format!(" WHERE profile_id = {profile}"),
        };
        let ids = ids_as_i64(scope.unwrap_or(&[]));

        let mut stmt = conn.prepare(&format!(
            "SELECT series_id, episode_key, at FROM views{mine}"
        ))?;
        let rows = stmt.query_map(params_from_iter(ids.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)? as u64,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (series_id, key, at) = row?;
            self.views.insert(series_id, (key, at));
        }

        let mut stmt = conn.prepare(&format!(
            "SELECT series_id, episode_key, at FROM completed{mine}"
        ))?;
        let rows = stmt.query_map(params_from_iter(ids.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)? as u64,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (series_id, key, at) = row?;
            self.completed.entry(series_id).or_default().push((key, at));
        }

        let mut stmt = conn.prepare(&format!(
            "SELECT series_id, episode_key, at FROM watch_log{mine} AND series_id IS NOT NULL"
        ))?;
        let rows = stmt.query_map(params_from_iter(ids.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)? as u64,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (series_id, key, at) = row?;
            self.finishes.entry(series_id).or_default().push((key, at));
        }

        let mut stmt = conn.prepare(&format!(
            "SELECT series_id, episode_key, position, duration, at FROM resume_points{mine}"
        ))?;
        let rows = stmt.query_map(params_from_iter(ids.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)? as u64,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?;
        for row in rows {
            let (series_id, key, position, duration, at) = row?;
            self.resume
                .insert((series_id, key.clone()), (position, duration));
            self.resume_at.insert((series_id, key), at);
        }

        let mut stmt = conn.prepare(&format!(
            "SELECT series_id, episode_key, windows FROM skip_windows{where_sql}"
        ))?;
        let rows = stmt.query_map(params_from_iter(ids.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)? as u64,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (series_id, key, windows) = row?;
            let windows: Vec<SkipWindow> = serde_json::from_str(&windows).unwrap_or_default();
            if let Some(o) = windows.iter().find(|w| w.kind == SkipKind::Outro) {
                self.outro.insert((series_id, key), o.start);
            }
        }
        Ok(())
    }

    fn load_graph_seeds(
        &mut self,
        conn: &Connection,
        scope: Option<&[u64]>,
    ) -> Result<(), CoreError> {
        if scope.is_some_and(<[u64]>::is_empty) {
            return Ok(());
        }
        let (sql, ids) = match scope {
            Some(ids) => {
                let list = placeholders(ids.len());
                (
                    format!(
                        "SELECT DISTINCT from_id FROM relations WHERE from_id IN ({list}) UNION SELECT DISTINCT to_id FROM relations WHERE to_id IN ({list})"
                    ),
                    [ids_as_i64(ids), ids_as_i64(ids)].concat(),
                )
            }
            None => (
                "SELECT DISTINCT from_id FROM relations UNION SELECT DISTINCT to_id FROM relations"
                    .to_string(),
                Vec::new(),
            ),
        };
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(ids.iter()), |r| {
            Ok(r.get::<_, i64>(0)? as u64)
        })?;
        for row in rows {
            self.graph_seeds.insert(row?);
        }
        Ok(())
    }
    // -----------------------------------------------------------------------
    // The assembly
    // -----------------------------------------------------------------------

    pub fn row(&self, id: u64) -> Option<&SeriesRow> {
        self.index.get(&id).and_then(|i| self.series.get(*i))
    }

    /// The main tracker's entry for this series, falling back to the other
    /// tracker's. The port of `TrackerProgressContext.lookupEntry`.
    pub fn tracker(&self, row: &SeriesRow) -> Option<&TrackerRow> {
        let (primary, primary_id, secondary, secondary_id) = match self.main_tracker {
            Tracker::Anilist => (
                &self.anilist_entries,
                row.anilist_id,
                &self.mal_entries,
                row.mal_id,
            ),
            Tracker::Mal => (
                &self.mal_entries,
                row.mal_id,
                &self.anilist_entries,
                row.anilist_id,
            ),
        };
        primary_id
            .and_then(|id| primary.get(&id))
            .or_else(|| secondary_id.and_then(|id| secondary.get(&id)))
    }

    pub(super) fn files_of(&self, id: u64) -> &[FileRow] {
        self.files.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The episodes a card matches its files against by number. For an
    /// AniList match that is the media's schedule; for a TVmaze match it is
    /// one season of the show, the one `card_season` names, since TVmaze
    /// numbers its episodes within a season.
    pub fn airing_of(&self, row: &SeriesRow) -> &[AiringRow] {
        if let Some(season) = self.card_season(row) {
            return self.tv_season(row, season).unwrap_or(&[]);
        }
        row.anilist_id
            .and_then(|id| self.airing.get(&id))
            .map(|list| Self::clip(row, None, list))
            .unwrap_or(&[])
    }

    /// The schedule notes of the season a card is about, in number order: a
    /// TVmaze card's own season, the season-less notes for any other.
    pub(crate) fn notes_of(&self, row: &SeriesRow) -> Vec<NoteRow> {
        let season = self.card_season(row);
        self.notes
            .get(&row.id)
            .map(|list| {
                list.iter()
                    .filter(|(s, _)| *s == season)
                    .map(|(_, n)| *n)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The season a TVmaze card is about: the highest one on disk, since
    /// that is the one being watched, with a file that names no season
    /// read as season 1, and season 1 for a folder with no episodes yet.
    /// None for every other provider, whose numbers carry no season.
    pub fn card_season(&self, row: &SeriesRow) -> Option<u32> {
        row.seasoned()
            .then(|| self.seasons_on_disk(row).last().copied().unwrap_or(1))
    }

    /// One season of a TVmaze match's show, as TVmaze lists it, cut at a
    /// count set by hand for it.
    fn tv_season(&self, row: &SeriesRow, season: u32) -> Option<&[AiringRow]> {
        row.show_key()
            .and_then(|key| self.tv_seasons.get(&key))
            .and_then(|seasons| seasons.get(&season))
            .map(|list| Self::clip(row, Some(season), list))
    }

    /// How long each season a TVmaze folder holds runs, by season: the
    /// lengths its total adds up (`fill_tvmaze_totals`, `apply_episodes_set`),
    /// so a file is counted against its own season's numbers rather than
    /// against every season pooled (#1091). A count set by hand stands for
    /// its season while it is in force. Empty for every other provider,
    /// whose numbers carry no season, and for an unknown series.
    pub fn season_lengths(&self, id: u64) -> BTreeMap<u32, u32> {
        let Some(row) = self.row(id) else {
            return BTreeMap::new();
        };
        if !row.seasoned() {
            return BTreeMap::new();
        }
        self.seasons_on_disk(row)
            .into_iter()
            .filter_map(|s| {
                let listed = self.tv_season(row, s).map(|eps| eps.len() as u32);
                self.season_set(row, s).or(listed).map(|n| (s, n))
            })
            .collect()
    }

    /// Every season of a TVmaze match's show, each as `tv_season` reads it.
    pub fn tv_seasons_of<'a>(
        &'a self,
        row: &'a SeriesRow,
    ) -> impl Iterator<Item = (u32, &'a [AiringRow])> + 'a {
        row.show_key()
            .and_then(|key| self.tv_seasons.get(&key))
            .into_iter()
            .flat_map(move |seasons| {
                seasons
                    .iter()
                    .map(move |(season, list)| (*season, Self::clip(row, Some(*season), list)))
            })
    }

    /// The seasons a TVmaze folder holds episodes of, a file naming no
    /// season read as season 1, and season 1 alone for a folder with no
    /// episodes yet.
    fn seasons_on_disk(&self, row: &SeriesRow) -> BTreeSet<u32> {
        let mut seasons: BTreeSet<u32> = self
            .files_of(row.id)
            .iter()
            .filter(|f| f.is_episode)
            .map(|f| f.season.unwrap_or(1))
            .collect();
        if seasons.is_empty() {
            seasons.insert(1);
        }
        seasons
    }

    /// Every episode of every season a TVmaze folder holds: what its count
    /// on disk is measured against.
    fn tv_span<'a>(&'a self, row: &'a SeriesRow) -> impl Iterator<Item = &'a AiringRow> + 'a {
        self.seasons_on_disk(row)
            .into_iter()
            .filter_map(move |s| self.tv_season(row, s))
            .flatten()
    }

    /// How far a series has aired, and the next episode still to come.
    ///
    /// For an AniList match, the highest episode aired and the earliest
    /// one scheduled. For a TVmaze match, the count aired across every
    /// season on disk, which is the number the folder's count is measured
    /// in, and the earliest episode still to come in any season, so an
    /// announced next season is what is next.
    pub fn aired_and_next(&self, row: &SeriesRow, now: i64) -> (u32, Option<NextEpisode>) {
        if !row.seasoned() {
            return aired_and_scheduled(self.airing_of(row), now);
        }
        let aired = self
            .tv_span(row)
            .filter(|a| a.aired_at.is_some_and(|at| at <= now))
            .count() as u32;
        let next = self
            .tv_seasons_of(row)
            .flat_map(|(season, eps)| eps.iter().map(move |a| (season, a)))
            .filter_map(|(season, a)| {
                a.aired_at.filter(|at| *at > now).map(|at| NextEpisode {
                    season: Some(season),
                    number: a.number,
                    at,
                })
            })
            .min_by_key(|n| n.at);
        (aired, next)
    }

    /// How many episodes the provider lists for what the folder holds: an
    /// AniList media's schedule, or every season on disk of a TVmaze show.
    pub(crate) fn episodes_listed(&self, row: &SeriesRow) -> usize {
        if row.seasoned() {
            return self.tv_span(row).count();
        }
        self.airing_of(row).len()
    }

    /// A file numbered past the end of the list it belongs to: almost
    /// always misnamed, a duplicate or a stray special. `total` is the
    /// series' known episode count. An AniList count is one season's, so
    /// only the main season is judged and a multi-season folder is never
    /// false-flagged; a TVmaze file is judged against its own season's
    /// length, when TVmaze lists that season at all.
    pub(crate) fn past_the_end(&self, row: &SeriesRow, file: &FileRow, total: u32) -> bool {
        if row.seasoned() {
            let season = file.season.unwrap_or(1);
            // A count set by hand is the season's length, however few TVmaze lists
            if let Some(n) = self.season_set(row, season) {
                return file.number > f64::from(n);
            }
            return self
                .tv_season(row, season)
                .is_some_and(|s| !s.is_empty() && file.number > s.len() as f64);
        }
        file.season.is_none_or(|s| s <= 1) && file.number > f64::from(total)
    }

    /// The episodes on disk a card matches against `airing_of` by number:
    /// every one, or for a TVmaze card the card's season alone.
    pub(crate) fn card_episodes<'a>(
        &self,
        row: &SeriesRow,
        episodes: &[&'a FileRow],
    ) -> Vec<&'a FileRow> {
        let season = self.card_season(row);
        episodes
            .iter()
            .copied()
            .filter(|f| season.is_none_or(|s| f.season.unwrap_or(1) == s))
            .collect()
    }

    /// One file's own episode in the provider's list: by number for an
    /// AniList match, by season and number for a TVmaze one.
    pub(crate) fn episode_airing(&self, row: &SeriesRow, file: &FileRow) -> Option<&AiringRow> {
        let rows: &[AiringRow] = if row.seasoned() {
            self.tv_season(row, file.season.unwrap_or(1)).unwrap_or(&[])
        } else {
            self.airing_of(row)
        };
        rows.iter().find(|a| f64::from(a.number) == file.number)
    }

    /// The episodes on disk in season then number order, a file naming no
    /// season read as season 1, so a folder holding S01E10 and S02E08 ends
    /// on S02E08 and the card's code, latest download and next up follow
    /// the latest season.
    pub(super) fn episodes_on_disk(&self, id: u64) -> Vec<&FileRow> {
        let mut eps: Vec<&FileRow> = self.files_of(id).iter().filter(|f| f.is_episode).collect();
        eps.sort_by(|a, b| {
            season_of(a)
                .cmp(&season_of(b))
                .then_with(|| a.number.partial_cmp(&b.number).unwrap_or(Ordering::Equal))
                .then_with(|| a.path.cmp(&b.path))
        });
        eps
    }
}

/// The season a file sorts and keys under: its own, else season 1.
pub(crate) fn season_of(f: &FileRow) -> u32 {
    f.season.unwrap_or(1)
}
