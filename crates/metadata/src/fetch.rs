//! "Everything behind an AniList id, written down." One routine, used by
//! every path that gives a series an identity: the auto-match, the manual
//! match, and the refresh. Its TVmaze twin sits below it and keeps the same
//! promises with one request instead of four.
//!
//! The shape is deliberate. All four provider calls happen first and the
//! whole record lands in one immediate transaction, so a series is never
//! half fetched: a failure halfway through leaves the row exactly as it
//! was rather than with recommendations and no relations. The images come
//! last and are waited for, so by the time the job reports the match the
//! record draws correctly with the network unplugged. ani.zip's episode
//! details ride along as a side-fetch the way Jikan's titles do (#1036).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::Metadata;
use crate::automatch::AUTO_MATCH_VERSION;
use crate::record;
use anibeam_contract::{CoreError, Provider, TmdbKind};
use anibeam_foundation::store::sql::as_i64;
use anibeam_foundation::sync::recover;
use anibeam_net::anilist::{Enrichment, Media};
use anibeam_net::jikan::JikanEpisodes;
use anibeam_net::tmdb::Title;
use anibeam_net::tvmaze::Show;

/// Why a series is given a match. The record takes several requests to fetch,
/// and the series can change under them, so it is asked again before the write
/// (#2238).
#[derive(Clone, Debug)]
pub enum Claim {
    /// The user picked it: written, and confirmed, unless another they picked since is
    /// written, or they cleared the match.
    Picked(Pick),
    /// A room plays the show by it: written the same, but never over a match the user
    /// confirmed, nor once they have picked or cleared one since.
    Offered(Pick),
    /// A search for this folder name found it: written while the series goes by
    /// that name and has no match, unless the user picked or cleared one since.
    Found(String, Pick),
    /// A refresh of the match the series has: written while it still has it,
    /// confirmed or not as it is.
    Kept,
}

/// What the user said of the match of each series since the app started.
#[derive(Clone, Debug, Default)]
pub(crate) struct Picks(Arc<Mutex<HashMap<u64, Said>>>);

#[derive(Clone, Copy, Debug, Default)]
struct Said {
    /// How often they picked a match or cleared it.
    times: u64,
    /// The last of those that is in the library. One that failed never is, so an earlier
    /// one still comes in.
    written: u64,
    /// How many matches are being fetched for it.
    under_way: usize,
}

impl Picks {
    /// The user picks a match for the series.
    pub(crate) fn next(&self, series: u64) -> Pick {
        self.of(series, |said| said.times += 1);
        self.last(series)
    }

    /// The user clears the match: nothing they picked before is written any more.
    pub(crate) fn clear(&self, series: u64) {
        self.of(series, |said| {
            said.times += 1;
            said.written = said.times;
        });
    }

    pub(crate) fn last(&self, series: u64) -> Pick {
        Pick {
            picks: self.clone(),
            nth: self.of(series, |said| said.times),
        }
    }

    /// Notes that a match is being fetched for the series, for as long as the guard lives.
    pub(crate) fn begin(&self, series: u64) -> UnderWay {
        self.of(series, |said| said.under_way += 1);
        UnderWay {
            picks: self.clone(),
            series,
        }
    }

    pub(crate) fn is_under_way(&self, series: u64) -> bool {
        self.of(series, |said| said.under_way > 0)
    }

    /// Every series a match is being fetched for.
    pub(crate) fn under_way(&self) -> Vec<u64> {
        let all = recover(&self.0);
        let busy = all.iter().filter(|(_, said)| said.under_way > 0);
        busy.map(|(series, _)| *series).collect()
    }

    fn of<T>(&self, series: u64, f: impl FnOnce(&mut Said) -> T) -> T {
        f(recover(&self.0).entry(series).or_default())
    }
}

pub(crate) struct UnderWay {
    picks: Picks,
    series: u64,
}

impl Drop for UnderWay {
    fn drop(&mut self) {
        self.picks.of(self.series, |said| said.under_way -= 1);
    }
}

/// The user's last word on a series' match when a job started.
#[derive(Clone, Debug)]
pub struct Pick {
    picks: Picks,
    nth: u64,
}

impl Pick {
    /// Whether they have said nothing of it since.
    pub fn is_last(&self, series: u64) -> bool {
        self.picks.of(series, |said| said.times == self.nth)
    }

    /// Whether nothing they said later is written.
    fn stands(&self, series: u64) -> bool {
        self.picks.of(series, |said| said.written <= self.nth)
    }

    fn is_written(&self, series: u64) {
        self.picks.of(series, |said| said.written = self.nth);
    }
}

/// Whether the match is confirmed, or None when the claim no longer holds.
/// `column` is where the series keeps the provider's `id`.
pub(crate) fn holds(
    tx: &Transaction,
    series: u64,
    claim: &Claim,
    column: &str,
    id: u64,
) -> Result<Option<bool>, CoreError> {
    if let Claim::Picked(pick) | Claim::Offered(pick) = claim {
        let is_free = matches!(claim, Claim::Picked(_));
        let is_in_time = if is_free {
            pick.stands(series)
        } else {
            pick.is_last(series)
        };
        let stands = is_in_time
            && tx.query_row(
                &format!(
                    "SELECT EXISTS (SELECT 1 FROM series WHERE id = ?1
                                     AND (?3 OR confirmed = 0 OR {column} = ?2))"
                ),
                params![as_i64(series), as_i64(id), is_free],
                |r| r.get(0),
            )?;
        if stands {
            if is_free {
                pick.is_written(series);
            }
            made_for_what_is_there(tx, as_i64(series))?;
        }
        return Ok(stands.then_some(true));
    }
    Ok(match claim {
        Claim::Picked(_) | Claim::Offered(_) => None,
        Claim::Found(_, pick) if !pick.is_last(series) => None,
        Claim::Found(name, _) => tx
            .query_row(
                "SELECT 0 FROM series WHERE id = ?1 AND folder_name = ?2 AND provider IS NULL",
                params![as_i64(series), name],
                |r| r.get(0),
            )
            .optional()?,
        Claim::Kept => tx
            .query_row(
                &format!("SELECT confirmed FROM series WHERE id = ?1 AND {column} = ?2"),
                params![as_i64(series), as_i64(id)],
                |r| r.get(0),
            )
            .optional()?,
    })
}

/// The match the user picks is of the files the show has now, so the next scan takes the
/// folder they are in for the one the match was made with, and an imported show waits for no
/// other (#2238). A missing show has none and keeps the folder it had.
fn made_for_what_is_there(tx: &Transaction, series: i64) -> Result<(), CoreError> {
    tx.execute(
        "UPDATE series SET files_folder = NULL WHERE id = ?1 AND missing_since IS NULL",
        params![series],
    )?;
    tx.execute(
        "UPDATE series SET awaits_files = 0
         WHERE id = ?1 AND EXISTS (SELECT 1 FROM files WHERE series_id = ?1)",
        params![series],
    )?;
    Ok(())
}

/// The whole record behind `anilist_id`, written against `series`.
///
/// `media` is the search reply when the caller already has it, which the
/// auto-match does: AniList's search answers with everything
/// `MEDIA_BY_ID_QUERY` would, so asking again would be a wasted request
/// against an 800 ms gap. The cost is that the `media` half of the `raw`
/// bundle is null in that case, because `Media` is a deserialise-only
/// struct and there is no JSON of it to keep; the enrichment and the
/// schedule halves are always real.
///
/// A Jikan failure is not a failure of the match: AniList carries no
/// episode titles and Jikan is the side-fetch that fills them in, so an
/// outage costs the series its titles and nothing else. It goes through
/// the core's outage window, which warns at most once every ten minutes
/// and skips Jikan until the window has passed. Without Jikan's half the
/// list is AniList's alone, so the future rows it leaves out stay rather
/// than going: one of them may be an episode only Jikan knew of. A series
/// whose titles the outage cost is written down as owed them (`owed`), so a
/// finished series, which no airing refresh comes back for, gets them once
/// Jikan answers again (#1065).
///
/// The enrichment is the exception. `write_media` replaces the relations
/// and the recommendations unconditionally, so writing a build that has no
/// enrichment would empty both tables for this series; an enrichment that
/// cannot be had fails the whole call instead.
///
/// False, with nothing written, when `claim` no longer holds.
pub async fn fetch_and_write(
    metadata: &Metadata,
    series: u64,
    anilist_id: u64,
    media: Option<Media>,
    claim: Claim,
    now: i64,
) -> Result<bool, CoreError> {
    let (media, media_raw) = match media {
        Some(media) => (media, None),
        None => {
            let (media, raw) = metadata.net.anilist.media_by_id_raw(anilist_id).await?;
            (media.ok_or_else(|| no_such_media(anilist_id))?, Some(raw))
        }
    };
    let (enrichment, enrichment_raw) = metadata.net.anilist.enrichment_raw(anilist_id).await?;
    let enrichment: Enrichment = enrichment.ok_or_else(|| no_such_media(anilist_id))?;
    let (schedule, schedule_raw) = metadata.net.anilist.schedule_raw(anilist_id).await?;

    // ani.zip's mapping names a MAL id AniList has none for (#1036), so it
    // is asked first then, and Jikan can be asked with what it found; an
    // ani.zip that cannot answer now leaves the id an earlier answer kept.
    // That id is for Jikan alone: it never reaches the record or the
    // series, which MAL list writes go through.
    let mut mal_id = media.id_mal.or(enrichment.id_mal);
    let mut anizip = None;
    if mal_id.is_none() {
        let read = metadata.anizip_show(anilist_id).await;
        mal_id = match read.mal_id() {
            Some(found) => Some(found),
            None => metadata
                .services
                .store
                .read(move |c| crate::anizip::kept_mal(c, anilist_id))
                .unwrap_or(None),
        };
        anizip = Some(read);
    }
    let jikan = match mal_id {
        Some(mal_id) => metadata.jikan_episodes(mal_id).await,
        None => JikanEpisodes::whole(Vec::new()),
    };
    let whole = jikan.whole;
    let owed = mal_id.is_some() && crate::team::owes_titles(&jikan);
    let jikan = jikan.episodes;
    let anizip = match anizip {
        Some(read) => read,
        None => metadata.anizip_show(anilist_id).await,
    };

    let write = record::build(&media, Some(&enrichment));
    let titles = record::streaming_titles(&enrichment.streaming_episodes);
    let episodes = record::merge_episodes(Some(&schedule), &titles, &jikan);
    let raw = record::raw_bundle(
        media_raw.as_ref(),
        Some(&enrichment_raw),
        Some(&schedule_raw),
        None,
    );
    let urls = record::image_urls(&write);
    let row_mal_id = write.mal_id;
    // MyAnimeList's score (#1654), asked by the MAL id the series will
    // carry, since that is what the card reads it by. A score fetched in
    // the last day is not asked again. No answer keeps the score an earlier
    // fetch wrote, and the score walk asks again later: after the outage
    // for one that met it, after a backoff for one that failed on its own.
    let fresh = match row_mal_id {
        Some(id) => metadata
            .services
            .store
            .read(move |c| crate::mal_score::is_fresh(c, id, now))?,
        None => true,
    };
    let mal_score = match row_mal_id {
        Some(id) if !fresh => Some((id, metadata.jikan_score(id).await)),
        _ => None,
    };

    let written = metadata
        .services
        .store
        .tx_async(move |tx| {
            let Some(confirmed) = holds(tx, series, &claim, "anilist_id", anilist_id)? else {
                return Ok(false);
            };
            record::write_media(tx, &write, &raw, now)?;
            // The schedule was just fetched, so the airing refresh has
            // nothing left to owe this row either.
            tx.execute(
                "UPDATE anilist_media SET airing_refreshed_at = ?2 WHERE id = ?1",
                params![as_i64(anilist_id), now],
            )?;
            if whole {
                record::write_episodes(tx, anilist_id, &episodes, false, now)?;
            } else {
                record::upsert_episodes(tx, anilist_id, &episodes, false)?;
            }
            crate::owed::mark(tx, anilist_id, owed)?;
            crate::anizip::write(tx, anilist_id, &anizip, now)?;
            if let Some((id, ask)) = &mal_score {
                crate::mal_score::settle(tx, *id, ask, now)?;
            }
            write_match_only(
                tx,
                series,
                Provider::Anilist,
                Some(anilist_id),
                row_mal_id,
                confirmed,
                now,
            )?;
            Ok(true)
        })
        .await?;
    if !written {
        return Ok(false);
    }

    // And its logos from fanart.tv or TheTVDB (#1470, #1576), the same way.
    crate::logos::follow_up(metadata, crate::logos::Show::Anilist(anilist_id));

    // Waited for rather than fired off: a card that reports a match and
    // then draws a blank poster for the next few seconds is worse than a
    // match that takes those seconds to report. The clear logo and the
    // stills of the episodes on disk come with them.
    let mut urls = urls;
    urls.extend(
        metadata
            .services
            .store
            .write_async(move |c| crate::anizip::image_urls(c, anilist_id))
            .await
            .unwrap_or_default(),
    );
    metadata.net.images.ensure(&urls).await;

    // A season ani.zip has not mapped yet takes its episode details and its
    // logo from the franchise around it (#1461), in a job of its own, so the
    // match never waits on the walk. It starts once the images are in, so a
    // logo of its own the image cache turned away as a card counts as none
    // (#1470).
    crate::fallback::follow_up(metadata, anilist_id);
    reread_after_record(metadata, series).await;
    Ok(true)
}

/// A record of specials or OVAs reads a series' numbered specials as its
/// episodes, and any other record, or none, reads them as specials (#167).
/// When the series' rows disagree with the record it has now, it is scanned.
pub(crate) async fn reread_after_record(metadata: &Metadata, series: u64) {
    let reread = metadata
        .services
        .store
        .write_async(move |c| anibeam_library::readings::record_matters(c, series))
        .await
        .unwrap_or(false);
    if reread {
        // A source that is away right now gets its scan when it is back.
        let _ = anibeam_library::scan::rescan_series(&metadata.library, series);
    }
}

/// The series' match columns and nothing else: what `ApplyMatch` writes
/// before it goes and fetches, and the whole of a MAL-only match, which
/// has no media row to write.
///
/// `attempted_at` is stamped along with `matched_at`, so a match that is
/// later cleared does not put the series straight back in front of the
/// auto-match: the user cleared it because the answer was wrong, and the
/// same search would find the same wrong answer again.
///
/// The TMDB id an old row carries beside its AniList id (#1683) stays while the
/// AniList id does. Clearing it is a changed id, which drops the show's schedule notes.
pub fn write_match_only(
    tx: &Transaction,
    series: u64,
    provider: Provider,
    anilist_id: Option<u64>,
    mal_id: Option<u64>,
    confirmed: bool,
    now: i64,
) -> Result<(), CoreError> {
    tx.execute(
        "UPDATE series SET provider = ?2, anilist_id = ?3, mal_id = ?4, tvmaze_id = NULL,
                tmdb_id = CASE WHEN anilist_id = ?3 THEN tmdb_id END,
                tmdb_kind = CASE WHEN anilist_id = ?3 THEN tmdb_kind END,
                confirmed = ?5, matched_at = ?6, attempted_at = ?6, attempt_version = ?7,
                episodes_set = CASE WHEN anilist_id IS ?3 AND mal_id IS ?4 THEN episodes_set END,
                logo_choice = CASE WHEN anilist_id IS ?3 THEN logo_choice END
         WHERE id = ?1",
        params![
            as_i64(series),
            provider.as_str(),
            anilist_id.map(as_i64),
            mal_id.map(as_i64),
            i64::from(confirmed),
            now,
            i64::from(AUTO_MATCH_VERSION),
        ],
    )?;
    Ok(())
}

// TVmaze ----------------------------------------------------------------------

/// The whole record behind a TVmaze show id, written against `series`: the
/// show, its numbered episodes, its cast, the match columns, and the
/// pictures waited for: the poster, the background, the cast's portraits
/// and the stills of the episodes on disk. One fetch with the episodes, the
/// images and the cast embedded, so there is no half-fetched shape to guard
/// against; the show and the match land in one transaction all the same.
/// Its clear logo is asked for after, the way an AniList match's is (#1651).
pub async fn fetch_and_write_tvmaze(
    metadata: &Metadata,
    series: u64,
    show_id: u64,
    claim: Claim,
    now: i64,
) -> Result<bool, CoreError> {
    let show = match fetch_show(metadata, show_id).await {
        Ok(show) => show,
        Err(e) => {
            // The stamp is a courtesy to the next launch; the 404 is what
            // the caller is owed either way.
            if is_no_such_show(&e) {
                let _ = metadata
                    .services
                    .store
                    .write_async(move |c| settle_dropped_show(c, show_id))
                    .await;
            }
            return Err(e);
        }
    };
    let urls = show_image_urls(&show);
    let written = metadata
        .services
        .store
        .tx_async(move |tx| {
            let Some(confirmed) = holds(
                tx,
                series,
                &claim,
                "provider = 'tvmaze' AND tvmaze_id",
                show_id,
            )?
            else {
                return Ok(false);
            };
            write_show(tx, &show, now)?;
            write_tvmaze_match(tx, series, show_id, confirmed, now)?;
            Ok(true)
        })
        .await?;
    if !written {
        return Ok(false);
    }
    crate::logos::follow_up(metadata, crate::logos::Show::Tvmaze(show_id));
    let mut urls = urls;
    urls.extend(
        metadata
            .services
            .store
            .read(move |c| tvmaze_image_urls(c, show_id))
            .unwrap_or_default(),
    );
    metadata.net.images.ensure(&urls).await;
    reread_after_record(metadata, series).await;
    Ok(true)
}

/// The show behind an id, or the provider's 404 when TVmaze has none.
pub async fn fetch_show(metadata: &Metadata, show_id: u64) -> Result<Show, CoreError> {
    metadata
        .net
        .tvmaze
        .show(show_id)
        .await?
        .ok_or_else(|| no_such_show(show_id))
}

/// The two pictures a TVmaze series draws: the poster and the banner.
pub fn show_image_urls(show: &Show) -> Vec<String> {
    [show.poster_url(), show.background_url()]
        .into_iter()
        .flatten()
        .collect()
}

/// The pictures of a TVmaze show the page draws beyond its poster and its
/// background, the way `anizip::image_urls` lists an AniList series': the
/// cast's portraits, the still of every episode a series matched to it has
/// a file of, and its clear logos (`tvmaze_logo_wanted`). The stills of
/// episodes not on disk wait until something asks for them.
pub fn tvmaze_image_urls(conn: &Connection, show_id: u64) -> Result<Vec<String>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT j.value ->> 'image_url' FROM tvmaze_shows t, json_each(t.characters) j
         WHERE t.id = ?1 AND t.characters IS NOT NULL AND j.value ->> 'image_url' IS NOT NULL
         UNION
         SELECT e.still_url FROM tvmaze_episodes e
            JOIN series s ON s.tvmaze_id = e.show_id AND s.provider = 'tvmaze'
            JOIN files f ON f.series_id = s.id AND f.kind != 'extra'
                        AND coalesce(f.season, 1) = e.season AND f.number = e.number
         WHERE e.show_id = ?1 AND e.still_url IS NOT NULL
         UNION
         SELECT w.url FROM tvmaze_logo_wanted w WHERE w.tvmaze_id = ?1",
    )?;
    let rows = stmt.query_map(params![as_i64(show_id)], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// The cast as `tvmaze_shows.characters` keeps it: the shape
/// `anilist_media.characters` has, with who plays or voices each one.
fn characters_json(show: &Show) -> Result<String, CoreError> {
    let cast: Vec<serde_json::Value> = show
        .cast()
        .into_iter()
        .map(|c| {
            serde_json::json!({
                "name": c.name,
                "image_url": c.image,
                "actor": c.actor,
                "voice": c.voice,
            })
        })
        .collect();
    Ok(serde_json::to_string(&cast)?)
}

/// The show row and its episodes, replaced whole. TVmaze answers with the
/// complete episode list every time, so the old rows go rather than being
/// merged: an episode TVmaze renumbered must not linger under its old key.
pub fn write_show(tx: &Transaction, show: &Show, now: i64) -> Result<(), CoreError> {
    let genres = serde_json::to_string(&show.genres)?;
    let summary = show
        .summary
        .as_deref()
        .map(anibeam_foundation::html::plain_text)
        .filter(|s| !s.is_empty());
    tx.execute(
        "INSERT INTO tvmaze_shows (id, name, url, type, language, genres, status, premiered, ended, average_runtime,
                                   rating, network, summary, poster_url, background_url, imdb, thetvdb, fetched_at,
                                   characters)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)
         ON CONFLICT(id) DO UPDATE SET
            name = excluded.name, url = excluded.url, type = excluded.type, language = excluded.language,
            genres = excluded.genres, status = excluded.status, premiered = excluded.premiered,
            ended = excluded.ended, average_runtime = excluded.average_runtime, rating = excluded.rating,
            network = excluded.network, summary = excluded.summary, poster_url = excluded.poster_url,
            background_url = excluded.background_url, imdb = excluded.imdb, thetvdb = excluded.thetvdb,
            fetched_at = excluded.fetched_at, characters = excluded.characters",
        params![
            as_i64(show.id),
            show.name,
            show.url,
            show.kind,
            show.language,
            genres,
            show.status,
            show.premiered,
            show.ended,
            show.average_runtime,
            show.rating.average,
            show.network_name(),
            summary,
            show.poster_url(),
            show.background_url(),
            show.externals.imdb,
            show.externals.thetvdb.map(as_i64),
            now,
            characters_json(show)?,
        ],
    )?;
    tx.execute(
        "DELETE FROM tvmaze_episodes WHERE show_id = ?1",
        params![as_i64(show.id)],
    )?;
    let mut insert = tx.prepare(
        // TVmaze names an episode it knows nothing about yet "TBA", which is
        // a placeholder, not a title.
        "INSERT INTO tvmaze_episodes (show_id, season, number, name, airstamp, runtime, still_url)
         VALUES (?1, ?2, ?3, NULLIF(?4, 'TBA'), ?5, ?6, ?7)",
    )?;
    for e in show.episodes() {
        insert.execute(params![
            as_i64(show.id),
            e.season,
            e.number,
            e.name,
            e.airstamp,
            e.runtime,
            e.image
        ])?;
    }
    Ok(())
}

/// The match columns of a TVmaze match: the show id and nothing else. A
/// TVmaze series carries no AniList or MAL id, which is what keeps every
/// tracker write away from it. `attempted_at` is stamped for the same
/// reason `write_match_only` stamps it.
pub fn write_tvmaze_match(
    tx: &Transaction,
    series: u64,
    show_id: u64,
    confirmed: bool,
    now: i64,
) -> Result<(), CoreError> {
    tx.execute(
        "UPDATE series SET provider = 'tvmaze', anilist_id = NULL, mal_id = NULL, tmdb_id = NULL, tmdb_kind = NULL,
                tvmaze_id = ?2, confirmed = ?3, matched_at = ?4, attempted_at = ?4, attempt_version = ?5,
                episodes_set = CASE WHEN tvmaze_id IS ?2 THEN episodes_set END,
                logo_choice = CASE WHEN tvmaze_id IS ?2 THEN logo_choice END
         WHERE id = ?1",
        params![
            as_i64(series),
            as_i64(show_id),
            i64::from(confirmed),
            now,
            i64::from(AUTO_MATCH_VERSION),
        ],
    )?;
    Ok(())
}

// TMDB ------------------------------------------------------------------------

/// The whole record behind a TMDB film or series, written against `series`
/// the way `fetch_and_write_tvmaze` writes a show: the title, a series'
/// numbered episodes, the match columns, and the poster and the backdrop
/// waited for. The title and the match land in one transaction.
pub async fn fetch_and_write_tmdb(
    metadata: &Metadata,
    series: u64,
    kind: TmdbKind,
    id: u64,
    claim: Claim,
    now: i64,
) -> Result<bool, CoreError> {
    let title = fetch_tmdb_title(metadata, kind, id).await?;
    let urls = title.image_urls();
    let written = metadata
        .services
        .store
        .tx_async(move |tx| {
            let Some(confirmed) = holds(
                tx,
                series,
                &claim,
                match kind {
                    TmdbKind::Movie => "tmdb_kind = 'movie' AND tmdb_id",
                    TmdbKind::Tv => "tmdb_kind = 'tv' AND tmdb_id",
                },
                id,
            )?
            else {
                return Ok(false);
            };
            write_title(tx, &title, now)?;
            write_tmdb_match(tx, series, kind, id, confirmed, now)?;
            Ok(true)
        })
        .await?;
    if !written {
        return Ok(false);
    }
    metadata.net.images.ensure(&urls).await;
    reread_after_record(metadata, series).await;
    Ok(true)
}

/// A TMDB film or series with every season, or the provider error saying
/// there is no such title. The fetch the match and the airing refresh share.
pub async fn fetch_tmdb_title(
    metadata: &Metadata,
    kind: TmdbKind,
    id: u64,
) -> Result<Title, CoreError> {
    metadata
        .net
        .tmdb
        .title(kind, id)
        .await?
        .ok_or_else(|| no_such_title(id))
}

/// The title row and a series' episodes, replaced whole, for the same
/// reason a TVmaze show's are: TMDB answers with every season each time.
pub fn write_title(tx: &Transaction, title: &Title, now: i64) -> Result<(), CoreError> {
    let genres = serde_json::to_string(&title.genres)?;
    let kind = title.kind.as_str();
    tx.execute(
        "INSERT INTO tmdb_titles (kind, id, name, original_name, url, type, language, genres, status, first_date,
                                  last_date, runtime, rating, network, summary, poster_url, backdrop_url, imdb, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)
         ON CONFLICT(kind, id) DO UPDATE SET
            name = excluded.name, original_name = excluded.original_name, url = excluded.url,
            type = excluded.type, language = excluded.language, genres = excluded.genres,
            status = excluded.status, first_date = excluded.first_date, last_date = excluded.last_date,
            runtime = excluded.runtime, rating = excluded.rating, network = excluded.network,
            summary = excluded.summary, poster_url = excluded.poster_url,
            backdrop_url = excluded.backdrop_url, imdb = excluded.imdb, fetched_at = excluded.fetched_at",
        params![
            kind,
            as_i64(title.id),
            title.name,
            title.original_name,
            title.url(),
            title.series_type,
            title.language,
            genres,
            title.status,
            title.first_date,
            title.last_date,
            title.runtime,
            title.rating,
            title.network,
            title.summary,
            title.poster_url,
            title.backdrop_url,
            title.imdb,
            now,
        ],
    )?;
    if title.kind != TmdbKind::Tv {
        return Ok(());
    }
    tx.execute(
        "DELETE FROM tmdb_episodes WHERE title_id = ?1",
        params![as_i64(title.id)],
    )?;
    let mut insert = tx.prepare(
        "INSERT INTO tmdb_episodes (kind, title_id, season, number, name, airstamp, runtime)
         VALUES ('tv', ?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for e in &title.episodes {
        insert.execute(params![
            as_i64(title.id),
            e.season,
            e.number,
            e.name,
            e.airstamp,
            e.runtime
        ])?;
    }
    Ok(())
}

/// The match columns of a TMDB match: the kind and the id and nothing
/// else, which keeps every tracker write away from it as it does a TVmaze
/// one's.
pub fn write_tmdb_match(
    tx: &Transaction,
    series: u64,
    kind: TmdbKind,
    id: u64,
    confirmed: bool,
    now: i64,
) -> Result<(), CoreError> {
    tx.execute(
        "UPDATE series SET provider = 'tmdb', anilist_id = NULL, mal_id = NULL, tvmaze_id = NULL,
                tmdb_id = ?2, tmdb_kind = ?3, confirmed = ?4, matched_at = ?5, attempted_at = ?5,
                attempt_version = ?6,
                episodes_set = CASE WHEN tmdb_id IS ?2 AND tmdb_kind IS ?3 THEN episodes_set END,
                logo_choice = CASE WHEN tmdb_id IS ?2 AND tmdb_kind IS ?3 THEN logo_choice END
         WHERE id = ?1",
        params![
            as_i64(series),
            as_i64(id),
            kind.as_str(),
            i64::from(confirmed),
            now,
            i64::from(AUTO_MATCH_VERSION),
        ],
    )?;
    Ok(())
}

/// TMDB answered that there is no such title.
fn no_such_title(id: u64) -> CoreError {
    CoreError::provider(
        Provider::Tmdb,
        Some(404),
        anibeam_contract::i18n::tr(
            "core-metadata-no-such-tmdb-title",
            &[("id", id.to_string().into())],
        ),
    )
}

/// TVmaze answered that there is no such show: an attempt that was made.
/// TVmaze answered that it has no show behind the id.
fn is_no_such_show(e: &CoreError) -> bool {
    matches!(
        e,
        CoreError::Provider {
            provider: Provider::Tvmaze,
            status: Some(404),
            ..
        }
    )
}

/// A show TVmaze has dropped keeps the row it had, with its cast settled
/// as none, so the launch's backfill, which asks again for every show with
/// no cast yet, stops asking for this one at every launch (#1651).
fn settle_dropped_show(conn: &Connection, show_id: u64) -> Result<(), CoreError> {
    conn.execute(
        "UPDATE tvmaze_shows SET characters = '[]' WHERE id = ?1 AND characters IS NULL",
        params![as_i64(show_id)],
    )?;
    Ok(())
}

fn no_such_show(show_id: u64) -> CoreError {
    CoreError::provider(
        Provider::Tvmaze,
        Some(404),
        anibeam_contract::i18n::tr(
            "core-metadata-no-such-show",
            &[("id", show_id.to_string().into())],
        ),
    )
}

/// AniList answered, and what it said is that there is no such media. That
/// is the provider's answer rather than a transport failure, so it carries
/// a status and the caller treats it as an attempt that was made.
fn no_such_media(anilist_id: u64) -> CoreError {
    CoreError::provider(
        Provider::Anilist,
        Some(404),
        anibeam_contract::i18n::tr(
            "core-metadata-no-such-media",
            &[("id", anilist_id.to_string().into())],
        ),
    )
}

/// A provider error's own message, without the `Provider:` prefix Display
/// adds: the log lines are Electron's and they carry the bare message.
pub fn message_of(e: &CoreError) -> String {
    match e {
        CoreError::Provider { message, .. } => message.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_foundation::store::testing;
    use serde_json::json;

    /// A show in TVmaze's shape, every name invented: two episodes of
    /// season 1 with stills and one of season 2 without, and a cast of two.
    fn show() -> Show {
        serde_json::from_value(json!({
            "id": 7,
            "name": "Harbour Lights",
            "externals": { "thetvdb": 555 },
            "_embedded": {
                "episodes": [
                    { "season": 1, "number": 1, "name": "Arrival", "image": { "original": "https://static.example.com/still/1-1.jpg" } },
                    { "season": 1, "number": 2, "name": "Low Tide", "image": { "original": "https://static.example.com/still/1-2.jpg" } },
                    { "season": 2, "number": 1, "name": "Return", "image": null },
                ],
                "cast": [
                    { "person": { "name": "Alex Example", "image": { "medium": "https://static.example.com/person/1.jpg" } },
                      "character": { "name": "Captain Tidewell", "image": { "medium": "https://static.example.com/character/1.jpg" } },
                      "self": false, "voice": true },
                    { "person": { "name": "Sam Sample", "image": null },
                      "character": { "name": "Mira Quill", "image": null },
                      "self": false, "voice": false },
                ],
            },
        }))
        .unwrap()
    }

    /// #1683: a refresh writes the match a row already has. A TMDB id beside its AniList
    /// id stays through that, and the schedule notes with it; another match takes both.
    #[test]
    fn a_refresh_keeps_the_tmdb_id_beside_an_anilist_id_and_the_notes() {
        let mut c = testing::conn();
        c.execute_batch(
            "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
             INSERT INTO anilist_media (id, fetched_at, raw) VALUES (10, 0, '{}'), (11, 0, '{}');
             INSERT INTO series (id, source_id, kind, path, folder_name, added_at, provider, anilist_id, mal_id, tmdb_id, tmdb_kind) VALUES
                 (1, 1, 'show', '/tv/Quiet Harbour', 'Quiet Harbour', 0, 'anilist', 10, 100, 20, 'tv'),
                 (2, 1, 'show', '/tv/Low Tide', 'Low Tide', 0, 'tmdb', NULL, NULL, 21, 'tv');
             INSERT INTO schedule_notes (series_id, first, last, at, set_at) VALUES (1, 3, 3, 900, 1), (2, 3, 3, 900, 1);",
        )
        .unwrap();
        let tx = c.transaction().unwrap();
        let row = |series: i64| -> (Option<i64>, Option<String>, i64) {
            tx.query_row(
                "SELECT tmdb_id, tmdb_kind, (SELECT count(*) FROM schedule_notes n WHERE n.series_id = s.id)
                 FROM series s WHERE id = ?1",
                [series],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
        };
        let write = |series, provider, anilist, mal| {
            write_match_only(&tx, series, provider, anilist, mal, true, 5).unwrap();
        };
        write(1, Provider::Anilist, Some(10), Some(100));
        assert_eq!(row(1), (Some(20), Some("tv".into()), 1));
        write(1, Provider::Anilist, Some(11), Some(100));
        assert_eq!(row(1), (None, None, 0));
        // No AniList id before or after is no match kept.
        write(2, Provider::Mal, None, Some(200));
        assert_eq!(row(2), (None, None, 0));
    }

    /// #2238: a match picked by hand is of the files that are there, one that was found or is
    /// refreshed of those the show had first. A missing show keeps the folder it had.
    #[test]
    fn a_picked_match_is_of_the_files_the_show_has_now() {
        let mut c = testing::conn();
        c.execute_batch(
            "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
             INSERT INTO series (id, source_id, kind, path, folder_name, added_at, missing_since, files_folder) VALUES
                 (1, 1, 'show', '/tv/A', 'A', 0, NULL, '/tv/A/First'),
                 (2, 1, 'show', '/tv/B', 'B', 0, 5, '/tv/B/First');",
        )
        .unwrap();
        let tx = c.transaction().unwrap();
        let folder = |series: i64| -> Option<String> {
            tx.query_row(
                "SELECT files_folder FROM series WHERE id = ?1",
                [series],
                |r| r.get(0),
            )
            .unwrap()
        };
        for claim in [
            Claim::Found("A".to_string(), Picks::default().last(1)),
            Claim::Kept,
        ] {
            holds(&tx, 1, &claim, "anilist_id", 10).unwrap();
            assert_eq!(folder(1).as_deref(), Some("/tv/A/First"));
        }
        for series in [1, 2] {
            let picked = Claim::Picked(Picks::default().next(series));
            assert_eq!(
                holds(&tx, series, &picked, "anilist_id", 10).unwrap(),
                Some(true)
            );
        }
        assert_eq!(folder(1), None);
        assert_eq!(folder(2).as_deref(), Some("/tv/B/First"));
    }

    #[test]
    fn a_tvmaze_show_keeps_its_stills_and_cast_and_lists_the_pictures_to_fetch() {
        let mut c = testing::conn();
        let tx = c.transaction().unwrap();
        write_show(&tx, &show(), 100).unwrap();
        tx.execute_batch(
            "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
             INSERT INTO series (id, source_id, kind, path, folder_name, added_at, provider, tvmaze_id)
                 VALUES (1, 1, 'show', '/tv/Harbour Lights', 'Harbour Lights', 0, 'tvmaze', 7);
             INSERT INTO files (id, series_id, path, size, mtime, kind, number, season, label, episode_key, seen_at) VALUES
                 (1, 1, '/tv/Harbour Lights/S01E01.mkv', 1, 0, 'episode', 1, 1, 'S01E01', 's1e1', 0),
                 (2, 1, '/tv/Harbour Lights/S02E01.mkv', 1, 0, 'episode', 1, 2, 'S02E01', 's2e1', 0);
             INSERT INTO show_logos (tvdb_id, source, url, lang, rank) VALUES
                 (555, 'fanart', 'https://logos.example.com/en.png', 'en', 0),
                 (555, 'fanart', 'https://logos.example.com/en-2.png', 'en', 1),
                 (555, 'tvdb', 'https://logos.example.com/tvdb.png', 'en', 0);",
        )
        .unwrap();
        tx.commit().unwrap();

        let mut stmt = c
            .prepare(
                "SELECT season, number, still_url FROM tvmaze_episodes WHERE show_id = 7 ORDER BY season, number",
            )
            .unwrap();
        let stills: Vec<(i64, i64, Option<String>)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            stills,
            [
                (
                    1,
                    1,
                    Some("https://static.example.com/still/1-1.jpg".into())
                ),
                (
                    1,
                    2,
                    Some("https://static.example.com/still/1-2.jpg".into())
                ),
                (2, 1, None),
            ]
        );

        let characters: String = c
            .query_row(
                "SELECT characters FROM tvmaze_shows WHERE id = 7",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let characters: serde_json::Value = serde_json::from_str(&characters).unwrap();
        assert_eq!(
            characters,
            json!([
                { "name": "Captain Tidewell", "image_url": "https://static.example.com/character/1.jpg", "actor": "Alex Example", "voice": true },
                { "name": "Mira Quill", "image_url": null, "actor": "Sam Sample", "voice": false },
            ])
        );

        // The portrait, the still of the one season 1 episode on disk (season
        // 2's has none), and fanart.tv's first English logo; TheTVDB's waits
        // while fanart.tv has one.
        let mut urls = tvmaze_image_urls(&c, 7).unwrap();
        urls.sort();
        assert_eq!(
            urls,
            [
                "https://logos.example.com/en.png",
                "https://static.example.com/character/1.jpg",
                "https://static.example.com/still/1-1.jpg",
            ]
        );
    }
}
