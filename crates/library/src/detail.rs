//! One series page: the episodes, the extras, the characters and the
//! recommendations. Built off the same `Snapshot` a card is, so a page and
//! the card behind it can never disagree.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde_json::Value;

use crate::cards::{is_film, next_up, upcoming};
use crate::classifier;
use crate::labels;
use crate::snapshot::{FileRow, MediaRow, Rerun, SeriesRow, Snapshot, season_of};
use anibeam_contract::i18n::tr;
use anibeam_contract::*;
use anibeam_foundation::store::sql::{as_i64, placeholders};
use anibeam_foundation::time;
use anibeam_foundation::titles;
use anibeam_foundation::watch::MARK_FRACTION;

/// One regular episode as ani.zip keeps it, filled in where it is silent
/// by the franchise fallback (#1461), for the series page.
#[derive(Default)]
struct AniZipEpisodeView {
    title: Option<String>,
    still: Option<String>,
    /// A still url is known for the episode, cached yet or not.
    has_still_url: bool,
    synopsis: Option<String>,
    aired_at: Option<i64>,
}

/// What the series page reads off ani.zip's tables and the fallback's, or
/// off TVmaze's for a TVmaze match (#1651).
#[derive(Default)]
struct AniZipView {
    /// By season and number. ani.zip numbers without seasons, so its
    /// episodes all sit under season 0; TVmaze's under their own.
    episodes: HashMap<(u32, i64), AniZipEpisodeView>,
    /// The episodes are TVmaze's, keyed by their season.
    seasoned: bool,
    logo: Option<String>,
    artwork: Vec<Artwork>,
    /// The first background in ani.zip's order, the one the image cache
    /// fetches and pins, once it is on disk (#1475).
    fanart: Option<String>,
}

impl AniZipView {
    /// The episode with this number, a whole number only, in `season` (a
    /// file naming none is in season 1) when the view is seasoned.
    fn episode(&self, season: Option<u32>, number: f64) -> Option<&AniZipEpisodeView> {
        let season = if self.seasoned {
            season.unwrap_or(1)
        } else {
            0
        };
        (number.fract() == 0.0 && number >= 1.0)
            .then(|| self.episodes.get(&(season, number as i64)))
            .flatten()
    }
}

/// How much of a series a read fills in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// Everything the series page draws.
    Full,
    /// What plays next and the picture behind it, for a page that shows several series
    /// at once (Continue): the episodes and the backdrop. The characters, the
    /// recommendations, the logo and the torrents behind the files stay empty.
    Play,
}

/// One ani.zip or fallback episode row, as read.
#[derive(Clone)]
struct ZipEpisode {
    number: i64,
    title: Option<String>,
    still: Option<String>,
    aired_at: Option<i64>,
    synopsis: Option<String>,
    has_still_url: bool,
}

/// One ani.zip image row, as read.
#[derive(Clone)]
struct ZipImage {
    kind: String,
    url: String,
    lang: Option<String>,
    path: Option<String>,
    not_a_logo: bool,
}

/// ani.zip's rows and the franchise fallback's for a set of AniList ids, read in one
/// statement a table however many series a read names.
#[derive(Default)]
pub struct Zips {
    episodes: HashMap<u64, Vec<ZipEpisode>>,
    fallback: HashMap<u64, Vec<ZipEpisode>>,
    images: HashMap<u64, Vec<ZipImage>>,
}

impl Zips {
    pub fn read(conn: &Connection, anilist: &[u64]) -> Result<Zips, CoreError> {
        let mut zips = Zips::default();
        if anilist.is_empty() {
            return Ok(zips);
        }
        let ids = || params_from_iter(anilist.iter().map(|a| as_i64(*a)));
        let list = placeholders(anilist.len());
        let mut stmt = conn.prepare(&format!(
            "SELECT z.anilist_id, z.number, z.title, i.path, z.aired_at, z.air_date, z.synopsis,
                    z.still_url IS NOT NULL
             FROM anizip_episodes z LEFT JOIN images i ON i.url = z.still_url
             WHERE z.anilist_id IN ({list}) AND z.number IS NOT NULL"
        ))?;
        let rows = stmt.query_map(ids(), |r| {
            let air_date: Option<String> = r.get(5)?;
            Ok((
                r.get::<_, i64>(0)?,
                ZipEpisode {
                    number: r.get(1)?,
                    title: r.get(2)?,
                    still: r.get(3)?,
                    aired_at: r
                        .get::<_, Option<i64>>(4)?
                        .or_else(|| air_date.as_deref().and_then(day_start)),
                    synopsis: r.get(6)?,
                    has_still_url: r.get(7)?,
                },
            ))
        })?;
        for row in rows {
            let (id, e) = row?;
            zips.episodes.entry(id as u64).or_default().push(e);
        }
        let mut stmt = conn.prepare(&format!(
            "SELECT e.anilist_id, e.number, e.title, i.path, e.aired_at, e.synopsis,
                    e.still_url IS NOT NULL
             FROM fallback_episodes e LEFT JOIN images i ON i.url = e.still_url
             WHERE e.anilist_id IN ({list})"
        ))?;
        let rows = stmt.query_map(ids(), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                ZipEpisode {
                    number: r.get(1)?,
                    title: r.get(2)?,
                    still: r.get(3)?,
                    aired_at: r.get(4)?,
                    synopsis: r.get(5)?,
                    has_still_url: r.get(6)?,
                },
            ))
        })?;
        for row in rows {
            let (id, e) = row?;
            zips.fallback.entry(id as u64).or_default().push(e);
        }
        let mut stmt = conn.prepare(&format!(
            "SELECT a.anilist_id, a.kind, a.url, a.lang, i.path,
                    EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = a.url AND v.verdict = 0)
             FROM anizip_images a LEFT JOIN images i ON i.url = a.url
             WHERE a.anilist_id IN ({list}) ORDER BY a.anilist_id, a.rank"
        ))?;
        let rows = stmt.query_map(ids(), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                ZipImage {
                    kind: r.get(1)?,
                    url: r.get(2)?,
                    lang: r.get(3)?,
                    path: r.get(4)?,
                    not_a_logo: r.get::<_, Option<bool>>(5)?.unwrap_or(false),
                },
            ))
        })?;
        for row in rows {
            let (id, image) = row?;
            zips.images.entry(id as u64).or_default().push(image);
        }
        Ok(zips)
    }
}

/// The wide picture behind the hero and the series head (#1475): of
/// ani.zip's first background and the banner, whichever are on disk, the
/// one with more pixels across. A width the header does not give away loses
/// to one it does, and a tie goes to the background. None only when neither
/// is there, and the shells wash the poster in. No minimum: a narrow banner
/// still beats the blurred poster.
fn backdrop(
    fanart: Option<String>,
    banner: Option<&str>,
    width_of: impl Fn(&Path) -> Option<u32>,
) -> Option<String> {
    let on_disk = |p: &str| Path::new(p).is_file();
    let fanart = fanart.filter(|f| on_disk(f));
    let banner = banner.filter(|b| on_disk(b));
    match (fanart, banner) {
        (Some(f), Some(b)) => {
            // None sorts below any width, so an unread width loses.
            if width_of(Path::new(b)) > width_of(Path::new(&f)) {
                Some(b.to_string())
            } else {
                Some(f)
            }
        }
        (Some(f), None) => Some(f),
        (None, b) => b.map(str::to_string),
    }
}

/// The logo and the wide picture for an AniList show the library may not
/// have (#1745), the show page's: ani.zip's clear logos with fanart.tv's and
/// TheTVDB's, picked by language as a series page picks them, and the wider
/// of ani.zip's first background and `banner`. Files the image cache holds
/// only, as full paths under `images_dir`.
pub fn anilist_art(
    conn: &Connection,
    images_dir: &Path,
    anilist_id: u64,
    banner: Option<&str>,
) -> Result<(Option<String>, Option<String>), CoreError> {
    let local = |p: Option<String>| p.map(|p| images_dir.join(p).to_string_lossy().into_owned());
    let mut stmt = conn.prepare(
        "SELECT a.kind, a.lang, i.path FROM anizip_images a
         LEFT JOIN images i ON i.url = a.url
         WHERE a.anilist_id = ?1 AND a.kind IN ('Clearlogo', 'Fanart')
           AND NOT EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = a.url AND v.verdict = 0)
         ORDER BY a.rank",
    )?;
    let rows = stmt.query_map([as_i64(anilist_id)], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })?;
    let mut logos: Vec<(Option<String>, Option<String>)> = Vec::new();
    let mut fanart: Option<Option<String>> = None;
    for row in rows {
        let (kind, lang, path) = row?;
        if kind == "Clearlogo" {
            logos.push((lang, local(path)));
        } else if fanart.is_none() {
            fanart = Some(local(path));
        }
    }
    let tvdb_id: Option<i64> = conn
        .query_row(
            "SELECT tvdb_id FROM anizip_shows WHERE anilist_id = ?1 AND found = 1",
            [as_i64(anilist_id)],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let logo = pick_logo(conn, tvdb_id, &logos, local)?;
    let wide = backdrop(fanart.flatten(), banner, anibeam_net::dimensions::width_of);
    Ok((logo, wide))
}

/// Midnight UTC of a `YYYY-MM-DD`.
fn day_start(day: &str) -> Option<i64> {
    let mut parts = day.splitn(3, '-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    let date =
        ::time::Date::from_calendar_date(year, ::time::Month::try_from(month).ok()?, day).ok()?;
    Some(date.midnight().assume_utc().unix_timestamp())
}

/// A TheTVDB series' logos from `source` (#1470, #1576), fanart.tv's or
/// TheTVDB's: (language, file) of those the image cache holds and did not
/// turn away, in the source's order.
fn show_logos(
    conn: &Connection,
    tvdb_id: i64,
    source: &str,
) -> Result<Vec<(Option<String>, String)>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT l.lang, i.path FROM show_logos l
         JOIN images i ON i.url = l.url
         WHERE l.tvdb_id = ?1 AND l.source = ?2
           AND NOT EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = l.url AND v.verdict = 0)
         ORDER BY l.rank",
    )?;
    let rows = stmt.query_map(rusqlite::params![tvdb_id, source], |r| {
        Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// The logo the series page draws, the logo language setting picking
/// across every source (#1576): the wanted language, then the other of
/// English and Japanese, then any. Between two that fit as well,
/// fanart.tv's come first, then TheTVDB's, whose pages name their
/// languages (#1470), then `own`, the provider's own as (language, file)
/// (ani.zip's, whose tags are cut to their base: `en-US` is `en`). Only
/// files on disk are offered, so a page never goes without while a usable
/// file is there.
fn pick_logo(
    conn: &Connection,
    tvdb_id: Option<i64>,
    own: &[(Option<String>, Option<String>)],
    local: impl Fn(Option<String>) -> Option<String>,
) -> Result<Option<String>, CoreError> {
    let prefs = anibeam_foundation::prefs::load_preferences(conn).unwrap_or_default();
    let want = crate::logo::wanted(prefs.logo_language, prefs.title_language);
    let mut every: Vec<(Option<String>, String)> = Vec::new();
    if let Some(tvdb_id) = tvdb_id {
        for source in ["fanart", "tvdb"] {
            let found = show_logos(conn, tvdb_id, source)?.into_iter();
            every.extend(found.filter_map(|(lang, path)| Some((lang, local(Some(path))?))));
        }
    }
    every.extend(own.iter().filter_map(|(lang, path)| {
        let lang = lang.as_deref().and_then(|l| l.split(['-', '_']).next());
        Some((lang.map(str::to_string), path.clone()?))
    }));
    let langs: Vec<Option<&str>> = every.iter().map(|(l, _)| l.as_deref()).collect();
    Ok(crate::logo::pick(&langs, want).map(|at| every[at].1.clone()))
}

/// The torrent each of these files came from, by name, keyed by path: the
/// current origins the downloads team records once the torrent client lists
/// a file (`file_origins`, #241). A file it never listed, or one replaced
/// since, is absent.
fn torrents_of(conn: &Connection, files: &[FileRow]) -> Result<HashMap<String, String>, CoreError> {
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    Ok(anibeam_foundation::store::origins::of(conn, &paths)?
        .into_iter()
        .map(|(path, origin)| (path, origin.name))
        .collect())
}

impl Snapshot {
    /// The series page. Takes the connection because the character images
    /// and the recommendations are one query each, and neither belongs in a
    /// whole-library snapshot.
    pub fn detail(&self, conn: &Connection, id: u64) -> Result<Option<SeriesDetail>, CoreError> {
        Ok(self.detail_and_stills(conn, id)?.map(|(d, _)| d))
    }

    /// [`Self::detail`], and the files whose episode has a still url the
    /// image cache has not fetched yet: a still is on its way for those, so
    /// nothing stands in for it (#1469).
    pub fn detail_and_stills(
        &self,
        conn: &Connection,
        id: u64,
    ) -> Result<Option<(SeriesDetail, HashSet<u64>)>, CoreError> {
        self.detail_filled(conn, id, Fill::Full, None)
    }

    /// The AniList ids whose ani.zip rows the series page of each of `ids` reads, for
    /// [`Zips::read`].
    pub fn zip_ids(&self, ids: &[u64]) -> Vec<u64> {
        ids.iter()
            .filter_map(|id| self.row(*id))
            .filter(|r| r.provider == Some(Provider::Anilist))
            .filter_map(|r| r.anilist_id)
            .collect()
    }

    /// [`Self::detail_and_stills`] filled as far as `fill` says, with the ani.zip rows
    /// read beforehand for several series when `zips` holds them.
    pub fn detail_filled(
        &self,
        conn: &Connection,
        id: u64,
        fill: Fill,
        zips: Option<&Zips>,
    ) -> Result<Option<(SeriesDetail, HashSet<u64>)>, CoreError> {
        let full = fill == Fill::Full;
        let Some(row) = self.row(id) else {
            return Ok(None);
        };
        let card = self.card_of(row);
        let media = row.media.as_ref();
        let now = time::to_secs(self.now);
        let (latest_aired, next_scheduled) = self.aired_and_next(row, now);
        let files = self.files_of(id);
        let episodes = self.episodes_on_disk(id);
        let entry = self.tracker(row);

        let total = media.and_then(|m| m.episodes).filter(|t| *t > 0);
        let on_disk = episodes.len() as u64;
        let (progress_total, estimate) = match total {
            Some(t) => (Some(t), false),
            None if latest_aired > 0 => (Some(latest_aired.max(card.watched.unwrap_or(0))), true),
            None => (Some(on_disk as u32), false),
        };

        let disk: Vec<(u64, u32, f64)> = episodes
            .iter()
            .map(|f| (f.id, season_of(f), f.number))
            .collect();
        // A rewatch goes on from what it finished itself: the tracker's count
        // already sits at the end, and what the first watch finished here is
        // where the first watch got to (#1677). Before it finishes anything,
        // it starts at the first episode above zero, as a started entry does.
        let rewatch = self.rewatch_since(row);
        // One the list says is under way goes on from the list's own count.
        let rerun = self.rerun(row);
        let (last, progress) = match (rewatch, rerun) {
            (Some(r), _) => (self.last_completed_after(id, r.after), Some(0)),
            (None, Some(r)) => {
                let finished = self.last_completed_after(id, r.since);
                match self.tracker(row) {
                    Some(_) => (finished, Some(r.progress)),
                    None => (self.furthest_seen_again(row, r, finished), Some(0)),
                }
            }
            (None, None) => (self.last_completed(id), card.watched),
        };
        let next = next_up(&disk, last, progress);

        // Files numbered past a known episode count are almost always
        // misnamed, duplicates or stray specials; `past_the_end` decides
        // which list each file is judged against.
        let unmatched: HashSet<u64> = match (row.kind, total) {
            (SeriesKind::Show, Some(t)) => episodes
                .iter()
                .filter(|f| self.past_the_end(row, f, t))
                .map(|f| f.id)
                .collect(),
            _ => HashSet::new(),
        };

        let completed_keys = self.done_keys(row);
        let versions = episode_versions(&episodes);
        let zip = self.anizip_of(conn, row, fill, zips)?;
        // The torrent's name is a nicety: a read that fails leaves it out
        // rather than failing the page.
        let torrents = if full {
            torrents_of(conn, files).unwrap_or_else(|e| {
                tracing::debug!("series {id}: file origins not read: {e}");
                HashMap::new()
            })
        } else {
            HashMap::new()
        };
        let torrent = |f: &FileRow| torrents.get(&f.path).cloned();
        let episode = |f: &FileRow| {
            let air = self.episode_airing(row, f);
            let detail = zip.episode(f.season, f.number);
            let tracked = card.watched.is_some_and(|w| f.number <= f64::from(w));
            let here = completed_keys.contains(f.episode_key.as_str());
            Episode {
                places: Vec::new(),
                file: f.id,
                number: f.number,
                season: f.season,
                code: labels::episode_code(f.season, f.number),
                // ani.zip's title, else the provider's, else whatever the
                // release name carries after its episode token.
                title: detail
                    .and_then(|d| d.title.clone())
                    .or_else(|| air.and_then(|a| a.title.clone()))
                    .or_else(|| {
                        Path::new(&f.path)
                            .file_name()
                            .and_then(|n| classifier::file_episode_title(&n.to_string_lossy()))
                    }),
                air_date: air
                    .and_then(|a| a.aired_at)
                    .or_else(|| detail.and_then(|d| d.aired_at))
                    .map(time::from_secs),
                path: f.path.clone(),
                sidecars: f.sidecars.clone(),
                resume: self.resume_of(id, &f.episode_key),
                // During a rewatch, a watched episode's resume point counts
                // only when the rewatch wrote it: one left from before is stale
                stopped_short: self.stopped_short(row, &f.episode_key)
                    && rewatch.is_none_or(|r| {
                        !(here || tracked) || self.resume_written_since(id, &f.episode_key, r.began)
                    })
                    // On Rewatching the ones after it read unwatched, so there every point is
                    && rerun
                        .and_then(|r| r.began)
                        .is_none_or(|at| self.resume_written_since(id, &f.episode_key, at)),
                watched: here || tracked,
                next_up: next == Some(f.id),
                downloading: None,
                cube: if tracked {
                    "w"
                } else if here {
                    "l"
                } else {
                    "d"
                }
                .to_string(),
                fixed: f.fixed,
                versions: versions.get(&version_key(f)).cloned().unwrap_or_default(),
                still: detail.and_then(|d| d.still.clone()),
                frame: None,
                synopsis: detail.and_then(|d| d.synopsis.clone()),
                size: f.size,
                torrent: torrent(f),
            }
        };

        // The aired episodes with no file, read off the card's own cube row
        // so the page and every cube row agree on what is missing. Those the
        // tracker covers ('w') are left out: a series watched elsewhere would
        // otherwise list every episode it never had. A record numbering
        // without seasons takes the newest file's, so the rows sort and code
        // like the files around them (S04E09 after S04E08).
        let season = self
            .card_season(row)
            .or_else(|| episodes.last().and_then(|f| f.season));
        let airing = self.airing_of(row);
        // Every aired episode with no file here, a watched one included: watched elsewhere is
        // still not on this device (#156). Its cube stays watched, so it reads as tracked.
        let absent: Vec<AbsentEpisode> = card
            .cubes
            .chars()
            .zip(1u32..)
            .filter(|(c, n)| {
                matches!(c, 'm' | 'g')
                    || (matches!(c, 'w' | 'l') && !card.episodes_here.contains(n))
            })
            .map(|(c, number)| {
                let air = airing.iter().find(|a| a.number == number);
                let detail = zip.episode(season, f64::from(number));
                AbsentEpisode {
                    number,
                    season,
                    code: labels::episode_code(season, f64::from(number)),
                    title: detail
                        .and_then(|d| d.title.clone())
                        .or_else(|| air.and_then(|a| a.title.clone())),
                    air_date: air
                        .and_then(|a| a.aired_at)
                        .or_else(|| detail.and_then(|d| d.aired_at))
                        .map(time::from_secs),
                    cube: c.to_string(),
                    still: detail.and_then(|d| d.still.clone()),
                    synopsis: detail.and_then(|d| d.synopsis.clone()),
                }
            })
            .collect();
        // A TVmaze count set by hand runs within the card's season (#283)
        let plan_total = self.season_total(row, total);
        let released = self.released_of(
            row,
            &episodes,
            plan_total,
            latest_aired,
            next_scheduled,
            card.watched,
        );
        let notes = self.notes_of(row);
        let upcoming = upcoming(airing, &notes, released, plan_total, card.status, now)
            .into_iter()
            .map(|(number, at, predicted)| {
                let detail = zip.episode(season, f64::from(number));
                UpcomingEpisode {
                    number,
                    season,
                    code: labels::episode_code(season, f64::from(number)),
                    title: detail.and_then(|d| d.title.clone()).or_else(|| {
                        airing
                            .iter()
                            .find(|a| a.number == number)
                            .and_then(|a| a.title.clone())
                    }),
                    at: time::from_secs(at),
                    predicted,
                    still: detail.and_then(|d| d.still.clone()),
                    synopsis: detail.and_then(|d| d.synopsis.clone()),
                }
            })
            .collect();

        let absent_numbers: Vec<u32> = absent.iter().map(|a| a.number).collect();
        let suggested_fix = suggest(
            row.kind,
            media.and_then(|m| m.format.as_deref()),
            total,
            row.seasoned(),
            files,
            &absent_numbers,
        );

        let mut extras: Vec<&FileRow> = files.iter().filter(|f| !f.is_episode).collect();
        // Two releases of one extra share a key and a folder; the same name in another
        // folder (Season 2/NCOP.mkv) is another extra.
        let extra_versions = versions_by(&extras, extra_version_key);
        extras.sort_by(|a, b| {
            extra_order(a.extra_kind)
                .cmp(&extra_order(b.extra_kind))
                .then_with(|| a.extra_index.unwrap_or(0).cmp(&b.extra_index.unwrap_or(0)))
                .then_with(|| a.label.cmp(&b.label))
                .then_with(|| a.path.cmp(&b.path))
        });

        let stills_coming: HashSet<u64> = episodes
            .iter()
            .filter(|f| {
                zip.episode(f.season, f.number)
                    .is_some_and(|d| d.has_still_url && d.still.is_none())
            })
            .map(|f| f.id)
            .collect();

        let detail = SeriesDetail {
            banner: row.banner_path.clone(),
            // Plain text in paragraphs for every shell. AniList's description is HTML;
            // TVmaze's summary was made plain when it was stored, and a second pass would
            // read a decoded `<Title>` in it as a tag (#450). Which record the text came
            // from decides, not the provider: a TMDB match that keeps an AniList id
            // draws AniList's (#1645).
            synopsis: media
                .and_then(|m| {
                    let d = m.description.as_deref()?;
                    Some(if m.description_html {
                        anibeam_foundation::html::plain_text(d)
                    } else {
                        d.to_string()
                    })
                })
                .unwrap_or_default(),
            year: media.and_then(|m| m.year),
            season: media.and_then(|m| m.season.clone()),
            studio: media.and_then(|m| m.studio.clone()),
            episode_minutes: media.and_then(|m| m.duration).filter(|m| *m > 0),
            genres: media.map(|m| m.genres.clone()).unwrap_or_default(),
            tags: media.map(|m| tags_of(&m.tags)).unwrap_or_default(),
            rewatch_count: entry.map(|e| e.repeat).filter(|r| *r > 0),
            rewatch_under_way: rewatch.is_some() || rerun.is_some(),
            asks_rewatch: self.asks_rewatch(row, &card, &episodes, total),
            notes: entry.and_then(|e| e.notes.clone()),
            site_url: media.and_then(|m| m.site_url.clone()),
            progress: ProgressLine {
                watched: card.watched,
                total: progress_total,
                estimate,
                on_disk,
            },
            next_up: next,
            next_season: match next {
                Some(_) => None,
                None => self.next_seasons.get(&id).copied(),
            },
            episodes: episodes
                .iter()
                .filter(|f| !unmatched.contains(&f.id))
                .map(|f| episode(f))
                .collect(),
            absent,
            upcoming,
            schedule_notes: notes.iter().map(|n| n.to_wire()).collect(),
            extras: extras
                .iter()
                .map(|f| {
                    let kind = f.extra_kind.unwrap_or(ExtraKind::Other);
                    Extra {
                        file: f.id,
                        kind,
                        code: labels::extra_code_with_index(kind, f.extra_index),
                        label: f.label.clone(),
                        path: f.path.clone(),
                        sidecars: f.sidecars.clone(),
                        resume: self.resume_of(id, &f.episode_key),
                        index: f.extra_index,
                        fixed: f.fixed,
                        versions: extra_versions
                            .get(&extra_version_key(f))
                            .cloned()
                            .unwrap_or_default(),
                        size: f.size,
                        torrent: torrent(f),
                    }
                })
                .collect(),
            unmatched_files: episodes
                .iter()
                .filter(|f| unmatched.contains(&f.id))
                .map(|f| episode(f))
                .collect(),
            characters: if full {
                self.characters(conn, media)?
            } else {
                Vec::new()
            },
            recommendations: if full {
                self.recommendations(conn, row.anilist_id)?
            } else {
                Vec::new()
            },
            has_graph: row
                .anilist_id
                .is_some_and(|a| self.graph_seeds.contains(&a)),
            relations_known: match row.anilist_id {
                Some(a) if full => relations_known(conn, a)?,
                _ => false,
            },
            suggested_fix,
            logo: zip.logo,
            artwork: zip.artwork,
            backdrop: backdrop(
                zip.fanart,
                row.banner_path.as_deref(),
                anibeam_net::dimensions::width_of,
            ),
            logo_choice: if full {
                conn.query_row(
                    "SELECT logo_choice FROM series WHERE id = ?1",
                    [id as i64],
                    |r| r.get::<_, Option<i64>>(0),
                )
                .optional()?
                .flatten()
                .map(|v| v != 0)
            } else {
                None
            },
            card,
        };
        Ok(Some((detail, stills_coming)))
    }

    /// A path in the image cache's folder, for its row's relative one.
    fn local(&self, p: Option<String>) -> Option<String> {
        p.map(|p| {
            Path::new(&self.images_dir)
                .join(p)
                .to_string_lossy()
                .into_owned()
        })
    }

    /// What a TVmaze match draws beyond its record (#1651): each episode's
    /// still, by season, and the clear logo fanart.tv or TheTVDB has for the
    /// TheTVDB series TVmaze names. A path is handed out only when the image
    /// cache holds the file's row.
    fn tvmaze_of(
        &self,
        conn: &Connection,
        show_id: u64,
        fill: Fill,
    ) -> Result<AniZipView, CoreError> {
        let mut view = AniZipView {
            seasoned: true,
            ..AniZipView::default()
        };
        let mut stmt = conn.prepare(
            "SELECT e.season, e.number, i.path FROM tvmaze_episodes e
             LEFT JOIN images i ON i.url = e.still_url
             WHERE e.show_id = ?1 AND e.still_url IS NOT NULL",
        )?;
        let rows = stmt.query_map([show_id as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?;
        for row in rows {
            let (season, number, still) = row?;
            let Ok(season) = u32::try_from(season) else {
                continue;
            };
            view.episodes.insert(
                (season, number),
                AniZipEpisodeView {
                    still: self.local(still),
                    has_still_url: true,
                    ..AniZipEpisodeView::default()
                },
            );
        }
        if fill == Fill::Play {
            return Ok(view);
        }
        let tvdb_id: Option<i64> = conn
            .query_row(
                "SELECT thetvdb FROM tvmaze_shows WHERE id = ?1",
                [show_id as i64],
                |r| r.get(0),
            )
            .optional()?
            .flatten()
            .filter(|v| *v > 0);
        view.logo = pick_logo(conn, tvdb_id, &[], |p| self.local(p))?;
        Ok(view)
    }

    /// What ani.zip keeps for an AniList series (#1036): each regular
    /// episode's title and still, the clear logo, and the artwork. A TVmaze
    /// match gets its own (`tvmaze_of`); nothing for any other match or an
    /// unmatched folder, the same rule the image cache fetches and pins by.
    /// A path is handed out only when the image cache holds the file's row.
    fn anizip_of(
        &self,
        conn: &Connection,
        row: &SeriesRow,
        fill: Fill,
        zips: Option<&Zips>,
    ) -> Result<AniZipView, CoreError> {
        if let (Some(Provider::Tvmaze), Some(show_id)) = (row.provider, row.tvmaze_id) {
            return self.tvmaze_of(conn, show_id, fill);
        }
        let mut view = AniZipView::default();
        let Some(anilist_id) = row
            .anilist_id
            .filter(|_| row.provider == Some(Provider::Anilist))
        else {
            return Ok(view);
        };
        let local = |p: Option<String>| self.local(p);
        let read;
        let zips = match zips {
            Some(zips) => zips,
            None => {
                read = Zips::read(conn, &[anilist_id])?;
                &read
            }
        };
        let none = Vec::new();
        let episodes = zips.episodes.get(&anilist_id).unwrap_or(&none);
        for e in episodes {
            view.episodes.insert(
                (0, e.number),
                AniZipEpisodeView {
                    title: e.title.clone(),
                    still: local(e.still.clone()),
                    has_still_url: e.has_still_url,
                    synopsis: e.synopsis.clone(),
                    aired_at: e.aired_at,
                },
            );
        }
        // The franchise fallback stands in while ani.zip has no regular
        // episodes for the series, and only then (#1461): once ani.zip maps
        // the season, another source's guesses never fill its gaps.
        if episodes.is_empty() {
            for f in zips.fallback.get(&anilist_id).unwrap_or(&none) {
                let e = view.episodes.entry((0, f.number)).or_default();
                e.title = e.title.take().or_else(|| f.title.clone());
                e.still = e.still.take().or_else(|| local(f.still.clone()));
                e.has_still_url |= f.has_still_url;
                e.synopsis = e.synopsis.take().or_else(|| f.synopsis.clone());
                e.aired_at = e.aired_at.or(f.aired_at);
            }
        }
        // Each usable logo's language and file, in the reply's order.
        let mut logos: Vec<(Option<String>, Option<String>)> = Vec::new();
        let mut seen_fanart = false;
        for image in zips.images.get(&anilist_id).into_iter().flatten() {
            let path = local(image.path.clone());
            // A logo on a solid rectangle is no logo (#1470): the next one
            // is picked, then a franchise season's, then the title.
            if image.kind == "Clearlogo" && !image.not_a_logo {
                logos.push((image.lang.clone(), path.clone()));
            } else if image.kind == "Fanart" && !seen_fanart {
                // The first one only, on disk or not: the one the cache
                // fetches and pins, so the pick and the pin agree.
                seen_fanart = true;
                view.fanart = path.clone();
            }
            view.artwork.push(Artwork {
                kind: image.kind.clone(),
                url: image.url.clone(),
                path,
            });
        }
        if fill == Fill::Play {
            return Ok(view);
        }
        // fanart.tv's, TheTVDB's and ani.zip's, picked by language
        // (`pick_logo`). No logo of its own at all: the nearest franchise
        // season's (#1461). One of its own that is not on disk yet is waited
        // for, the same rule the image cache fetches and pins by.
        let tvdb_id: Option<i64> = conn
            .query_row(
                "SELECT tvdb_id FROM anizip_shows WHERE anilist_id = ?1 AND found = 1",
                [anilist_id as i64],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        view.logo = pick_logo(conn, tvdb_id, &logos, local)?;
        if view.logo.is_none() && logos.is_empty() {
            let borrowed: Option<String> = conn
                .query_row(
                    "SELECT i.path FROM fallback_shows b JOIN images i ON i.url = b.logo_url
                     WHERE b.anilist_id = ?1 AND NOT EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = b.logo_url AND v.verdict = 0)",
                    [anilist_id as i64],
                    |r| r.get(0),
                )
                .optional()?;
            view.logo = local(borrowed);
        }
        Ok(view)
    }

    fn resume_of(&self, series: u64, key: &str) -> Option<ResumePoint> {
        self.resume
            .get(&(series, key.to_string()))
            .map(|(position, duration)| ResumePoint {
                position: *position,
                duration: *duration,
            })
    }

    /// Whether the episode's resume point was written at or after `since`.
    fn resume_written_since(&self, series: u64, key: &str, since: i64) -> bool {
        self.resume_at
            .get(&(series, key.to_string()))
            .is_some_and(|at| *at >= since)
    }

    /// Whether the episode's resume point sits before its end line: the
    /// outro's start when the skip windows name one, else the tracker
    /// mark's 85 percent. The same line `playback::session` marks on. A
    /// film's point goes once it is played into its credits, which only the
    /// player knows the start of, so one still here was left before them.
    fn stopped_short(&self, row: &SeriesRow, key: &str) -> bool {
        let k = (row.id, key.to_string());
        let Some((position, duration)) = self.resume.get(&k) else {
            return false;
        };
        if row.kind == SeriesKind::Movie {
            return true;
        }
        let line = self
            .outro
            .get(&k)
            .copied()
            .unwrap_or(duration * MARK_FRACTION);
        *position < line
    }

    /// The season and number of the most recently completed episode,
    /// resolved through the file that carries its key, or the key itself
    /// when no file does.
    fn last_completed(&self, id: u64) -> Option<(u32, f64)> {
        self.last_completed_after(id, i64::MIN)
    }

    /// Where a rewatch on the list kept here has got to: the last episode it
    /// finished, or the furthest it began with.
    fn furthest_seen_again(
        &self,
        row: &SeriesRow,
        r: Rerun,
        finished: Option<(u32, f64)>,
    ) -> Option<(u32, f64)> {
        self.seen_again(row, r)
            .map(|f| (season_of(f), f.number))
            .chain(finished)
            .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    }

    /// `SeriesDetail::asks_rewatch`: with no list to say so, a show watched to
    /// its end here is finished too.
    fn asks_rewatch(
        &self,
        row: &SeriesRow,
        card: &SeriesCard,
        episodes: &[&FileRow],
        total: Option<u32>,
    ) -> Vec<u64> {
        let finished = match card.list_status {
            Some(status) => status == ListStatus::Completed,
            None => card.finished_watched,
        };
        if card.hidden || is_film(card) || !finished {
            return Vec::new();
        }
        // The list kept here is the whole folder's
        let season = self.tracker(row).map(|_| self.first_season(row.id));
        episodes
            .iter()
            .filter(|f| season.is_none_or(|s| season_of(f) == s))
            .filter(|f| total.is_none_or(|t| !self.past_the_end(row, f, t)))
            .map(|f| f.id)
            .collect()
    }

    /// [`Self::last_completed`] among the completions after `since`.
    fn last_completed_after(&self, id: u64, since: i64) -> Option<(u32, f64)> {
        let (key, _) = self
            .completed
            .get(&id)?
            .iter()
            .filter(|(_, at)| *at > since)
            .max_by_key(|(_, at)| *at)?;
        self.files_of(id)
            .iter()
            .find(|f| f.is_episode && f.episode_key == *key)
            .map(|f| (season_of(f), f.number))
            .or_else(|| classifier::parse_episode_key(key))
    }

    /// The top characters, their portraits resolved through the image cache
    /// in one query. A portrait that has not been fetched yet is None.
    fn characters(
        &self,
        conn: &Connection,
        media: Option<&MediaRow>,
    ) -> Result<Vec<Person>, CoreError> {
        let Some(media) = media else {
            return Ok(Vec::new());
        };
        let people = json_array(&media.characters);
        if people.is_empty() {
            return Ok(Vec::new());
        }
        let urls: Vec<String> = people
            .iter()
            .filter_map(|c| {
                c.get("image_url")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .collect();
        let mut cached: HashMap<String, String> = HashMap::new();
        if !urls.is_empty() {
            let sql = format!(
                "SELECT url, path FROM images WHERE url IN ({})",
                placeholders(urls.len())
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(params_from_iter(urls.iter()), |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?;
            for row in rows {
                let (url, path) = row?;
                cached.insert(url, path);
            }
        }
        Ok(people
            .iter()
            .map(|c| Person {
                anilist_id: c.get("id").and_then(Value::as_u64).filter(|id| *id > 0),
                name: c
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                image: c
                    .get("image_url")
                    .and_then(Value::as_str)
                    .and_then(|u| cached.get(u))
                    .map(|p| {
                        Path::new(&self.images_dir)
                            .join(p)
                            .to_string_lossy()
                            .into_owned()
                    }),
                role: c
                    .get("role")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                actor: c
                    .get("actor")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .map(str::to_string),
            })
            .collect())
    }

    /// AniList's recommendations for this series, in AniList's own order,
    /// each one told whether the library owns it and where it sits on the
    /// list.
    fn recommendations(
        &self,
        conn: &Connection,
        anilist_id: Option<u64>,
    ) -> Result<Vec<Recommendation>, CoreError> {
        let Some(anilist_id) = anilist_id else {
            return Ok(Vec::new());
        };
        let mut stmt = conn.prepare(
            "SELECT r.recommended_id, m.title_romaji, m.title_english, i.path,
                    (SELECT s.id FROM series s WHERE s.anilist_id = m.id AND s.missing_since IS NULL ORDER BY EXISTS (SELECT 1 FROM files f WHERE f.series_id = s.id) DESC, s.id LIMIT 1),
                    (SELECT ta.status FROM tracker_entries ta WHERE ta.tracker = 'anilist' AND ta.media_id = m.id AND ta.profile_id = ?2),
                    (SELECT tm.status FROM tracker_entries tm WHERE tm.tracker = 'mal' AND tm.media_id = m.mal_id AND tm.profile_id = ?2),
                    m.title_native,
                    (SELECT l.status FROM local_lists l JOIN series ls ON ls.id = l.series_id WHERE ls.anilist_id = m.id AND l.status IS NOT NULL AND l.profile_id = ?2 ORDER BY ls.missing_since IS NOT NULL, EXISTS (SELECT 1 FROM files f WHERE f.series_id = ls.id) DESC, ls.id LIMIT 1)
             FROM recommendations r
             JOIN anilist_media m ON m.id = r.recommended_id
             LEFT JOIN images i ON i.url = m.cover_url
             WHERE r.anilist_id = ?1
             ORDER BY r.rank",
        )?;
        // Each tracker list is the reader's own (#852).
        let rows = stmt.query_map([anilist_id as i64, self.profile as i64], |r| {
            let romaji: Option<String> = r.get(1)?;
            let english: Option<String> = r.get(2)?;
            let anilist_status: Option<String> = r.get(5)?;
            let mal_status: Option<String> = r.get(6)?;
            let native: Option<String> = r.get(7)?;
            // The list kept on this device is the owner's alone, as `load_for` reads it.
            let kept_here: Option<String> = r
                .get::<_, Option<String>>(8)?
                .filter(|_| self.profile == anibeam_foundation::trust::OWNER);
            let (main, other) = match self.main_tracker {
                Tracker::Anilist => (anilist_status, mal_status),
                Tracker::Mal => (mal_status, anilist_status),
            };
            Ok(Recommendation {
                anilist_id: r.get::<_, i64>(0)? as u64,
                title: titles::resolve(
                    self.lang,
                    romaji.as_deref(),
                    english.as_deref(),
                    native.as_deref(),
                    "",
                ),
                poster: r.get::<_, Option<String>>(3)?.map(|p| {
                    Path::new(&self.images_dir)
                        .join(p)
                        .to_string_lossy()
                        .into_owned()
                }),
                owned: r.get::<_, Option<i64>>(4)?.map(|v| v as u64),
                list_status: main
                    .or(other)
                    .or(kept_here)
                    .and_then(|s| ListStatus::from_column(&s)),
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

/// The versions of every episode that is on disk more than once, keyed by
/// `season_of` and the number's bits. Files read as an episode of the same
/// season and number are two releases of it; the web shell's old rule, moved
/// here so every shell lists one row per episode. Takes the episodes on disk.
pub(crate) fn episode_versions(files: &[&FileRow]) -> HashMap<(u32, u64), Vec<EpisodeVersion>> {
    versions_by(files, version_key)
}

/// Which extra a file is, for its versions: its history key in its folder.
fn extra_version_key(f: &FileRow) -> (String, String) {
    let folder = f.path.rsplit_once(['/', '\\']).map_or("", |(dir, _)| dir);
    (f.episode_key.clone(), folder.to_string())
}

/// The versions of every file that shares its `key` with another, each group
/// named by release as `episode_versions` names an episode's. Extras group by
/// their history key, so two revisions of one extra are its two releases.
fn versions_by<K: std::hash::Hash + Eq>(
    files: &[&FileRow],
    key: impl Fn(&FileRow) -> K,
) -> HashMap<K, Vec<EpisodeVersion>> {
    let mut by: HashMap<K, Vec<&FileRow>> = HashMap::new();
    for f in files.iter().copied() {
        by.entry(key(f)).or_default().push(f);
    }
    by.into_iter()
        .filter(|(_, group)| group.len() > 1)
        .map(|(key, group)| {
            let labels: Vec<String> = group
                .iter()
                .map(|f| classifier::release_label(&f.path))
                .collect();
            let names: Vec<&str> = group
                .iter()
                .map(|f| classifier::base_name(&f.path))
                .collect();
            let alike = |list: &[&str], x: &str| list.iter().filter(|l| **l == x).count() > 1;
            let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let versions = group
                .iter()
                .enumerate()
                .map(|(i, f)| EpisodeVersion {
                    file: f.id,
                    // Two that still read alike get their file names, and two
                    // of one name in different folders their whole paths
                    label: if !alike(&label_refs, &labels[i]) {
                        labels[i].clone()
                    } else if !alike(&names, names[i]) {
                        names[i].to_string()
                    } else {
                        f.path.clone()
                    },
                })
                .collect();
            (key, versions)
        })
        .collect()
}

/// Which episode a file is, for `episode_versions`.
pub(crate) fn version_key(f: &FileRow) -> (u32, u64) {
    (season_of(f), f.number.to_bits())
}

/// A misreading of a series' files the page can see on its own (#170), and
/// the fixes that would undo it. The first of these that fits, never touching
/// a file the user already fixed:
///
/// - A one-episode record (a lone OVA, a special) holding one file, an
///   episode or a special, that is not read as that episode. A film record
///   reads its one file as the film at the scan (`readings`), so this only
///   speaks for a film when the count came from somewhere else.
/// - Numbered specials where the episodes they number are missing and no
///   regular episode is on disk.
/// - Every episode numbered past the record's count, two or more in one
///   unbroken run no longer than the count: a later season numbered on from
///   the first, 13 to 24 for this record's 1 to 12. A TVmaze match counts
///   within its season and is left out.
fn suggest(
    kind: SeriesKind,
    format: Option<&str>,
    total: Option<u32>,
    tvmaze: bool,
    files: &[FileRow],
    absent: &[u32],
) -> Option<SuggestedFix> {
    if kind != SeriesKind::Show || files.is_empty() || files.iter().any(|f| f.fixed) {
        return None;
    }
    let to_episode = |f: &FileRow, number: u32| FileFix {
        file: f.id,
        reading: Some(FileReading::Episode {
            number: f64::from(number),
            season: None,
        }),
    };

    if let ([only], Some(1)) = (files, total)
        && !(only.is_episode && only.number == 1.0)
        && (only.is_episode || only.extra_kind == Some(ExtraKind::Sp))
    {
        // The file's own label is what the scan stored for it
        let (read, label) = if only.is_episode {
            ("episode", String::new())
        } else {
            ("label", only.label.to_lowercase())
        };
        let what = if format == Some("MOVIE") {
            "film"
        } else {
            "episode"
        };
        return Some(SuggestedFix {
            text: tr(
                "core-library-fix-one-file",
                &[
                    ("read", read.into()),
                    ("number", classifier::format_number(only.number).into()),
                    ("label", label.into()),
                    ("what", what.into()),
                ],
            ),
            fixes: vec![to_episode(only, 1)],
        });
    }

    let specials: Vec<&FileRow> = files
        .iter()
        .filter(|f| !f.is_episode && f.extra_kind == Some(ExtraKind::Sp))
        .collect();
    let indexes: Vec<u32> = specials.iter().filter_map(|f| f.extra_index).collect();
    let distinct: HashSet<u32> = indexes.iter().copied().collect();
    // Only where no regular episode is on disk at all: beside episodes, a
    // numbered special is a special, whatever is missing around it.
    if !specials.is_empty()
        && files.iter().all(|f| !f.is_episode)
        && indexes.len() == specials.len()
        && distinct.len() == indexes.len()
        && indexes.iter().all(|n| absent.contains(n))
    {
        let mut numbers = indexes.clone();
        numbers.sort_unstable();
        return Some(SuggestedFix {
            text: tr(
                "core-library-fix-specials",
                &[
                    ("count", specials.len().into()),
                    ("episodes", numbers.len().into()),
                    ("numbers", runs(&numbers).into()),
                ],
            ),
            fixes: specials
                .iter()
                .map(|f| to_episode(f, f.extra_index.unwrap_or(0)))
                .collect(),
        });
    }

    let episodes: Vec<&FileRow> = files.iter().filter(|f| f.is_episode).collect();
    if let (Some(total), false, false) = (total, tvmaze, episodes.is_empty()) {
        let whole: Option<Vec<u32>> = episodes
            .iter()
            .map(|f| {
                (f.number.fract() == 0.0 && f.season.is_none_or(|s| s <= 1))
                    .then_some(f.number as u32)
            })
            .collect();
        if let Some(mut numbers) = whole {
            numbers.sort_unstable();
            let first = numbers[0];
            let last = numbers[numbers.len() - 1];
            let unbroken = numbers.windows(2).all(|w| w[1] == w[0] + 1);
            if numbers.len() > 1 && first > total && unbroken && last - first < total {
                let shift = first - 1;
                return Some(SuggestedFix {
                    text: tr(
                        "core-library-fix-numbered-on",
                        &[
                            ("from", runs(&numbers).into()),
                            (
                                "to",
                                runs(&numbers.iter().map(|n| n - shift).collect::<Vec<_>>()).into(),
                            ),
                        ],
                    ),
                    fixes: episodes
                        .iter()
                        .map(|f| to_episode(f, f.number as u32 - shift))
                        .collect(),
                });
            }
        }
    }
    None
}

/// Sorted whole numbers in words: `1 to 6`, `2, 4 and 7`, `1 and 2`, `3`.
fn runs(numbers: &[u32]) -> String {
    match numbers {
        [] => String::new(),
        [only] => only.to_string(),
        [first, _, .., last] if numbers.windows(2).all(|w| w[1] == w[0] + 1) => tr(
            "core-library-runs-span",
            &[
                ("first", first.to_string().into()),
                ("last", last.to_string().into()),
            ],
        ),
        [init @ .., last] => tr(
            "core-library-runs-list",
            &[
                (
                    "init",
                    init.iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                        .into(),
                ),
                ("last", last.to_string().into()),
            ],
        ),
    }
}

/// Openings, then endings, previews, specials and the rest.
fn extra_order(kind: Option<ExtraKind>) -> u8 {
    match kind.unwrap_or(ExtraKind::Other) {
        ExtraKind::Op => 0,
        ExtraKind::Ed => 1,
        ExtraKind::Pv => 2,
        ExtraKind::Sp => 3,
        ExtraKind::Other => 4,
    }
}

fn tags_of(raw: &Value) -> Vec<Tag> {
    json_array(raw)
        .iter()
        .map(|t| Tag {
            name: t
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            rank: t.get("rank").and_then(Value::as_u64).unwrap_or(0) as u32,
            spoiler: t.get("spoiler").and_then(Value::as_bool).unwrap_or(false),
            adult: t.get("adult").and_then(Value::as_bool).unwrap_or(false),
        })
        .collect()
}

fn json_array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// Whether AniList's relations for this id have been fetched: by a full
/// metadata fetch or by the crawl. Until then a node with no edges may
/// only be a node whose edges nobody asked for yet.
fn relations_known(conn: &Connection, anilist_id: u64) -> Result<bool, CoreError> {
    let known: Option<bool> = conn
        .query_row(
            "SELECT relations_fetched_at IS NOT NULL FROM anilist_media WHERE id = ?1",
            params![as_i64(anilist_id)],
            |r| r.get(0),
        )
        .optional()?;
    Ok(known.unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(id: u64, name: &str, episode: Option<f64>, special: Option<Option<u32>>) -> FileRow {
        FileRow {
            id,
            series_id: 1,
            path: format!("/lib/Show/{name}"),
            mtime: 0,
            is_episode: episode.is_some(),
            number: episode.unwrap_or(0.0),
            season: None,
            extra_kind: special.map(|_| ExtraKind::Sp),
            extra_index: special.flatten(),
            label: if episode.is_some() {
                name.to_string()
            } else {
                "Special".to_string()
            },
            episode_key: name.to_string(),
            sidecars: Vec::new(),
            fixed: false,
            size: 0,
        }
    }

    #[test]
    fn two_revisions_of_one_extra_are_its_versions() {
        // SP01 and SP01v2 share the key the scan gives them (#468); a lone
        // SP02 has no versions.
        let mut a = file(1, "[A] Show - SP01.mkv", None, Some(Some(1)));
        let mut b = file(2, "[A] Show - SP01v2.mkv", None, Some(Some(1)));
        let c = file(3, "[A] Show - SP02.mkv", None, Some(Some(2)));
        a.episode_key = "[A] Show - SP01.mkv".into();
        b.episode_key = "[A] Show - SP01.mkv".into();
        let mut d = file(4, "Season 2/[A] Show - SP01.mkv", None, Some(Some(1)));
        d.episode_key = "[A] Show - SP01.mkv".into();
        let v = versions_by(&[&a, &b, &c, &d], extra_version_key);
        assert_eq!(
            v.len(),
            1,
            "the same name in another folder is another extra"
        );
        let files: Vec<u64> = v[&extra_version_key(&a)].iter().map(|x| x.file).collect();
        assert_eq!(files, [1, 2]);
    }

    fn numbers(fix: &SuggestedFix) -> Vec<(u64, f64)> {
        fix.fixes
            .iter()
            .map(|f| match f.reading {
                Some(FileReading::Episode { number, .. }) => (f.file, number),
                _ => panic!("not an episode"),
            })
            .collect()
    }

    fn ovas() -> Vec<FileRow> {
        (1..=6)
            .map(|n| file(n, &format!("OVA {n}.mkv"), None, Some(Some(n as u32))))
            .collect()
    }

    #[test]
    fn numbered_specials_where_their_episodes_are_missing() {
        let all = [1, 2, 3, 4, 5, 6];
        let fix = suggest(SeriesKind::Show, Some("TV"), Some(6), false, &ovas(), &all).unwrap();
        assert_eq!(
            fix.text,
            "6 specials look like the missing episodes 1 to 6."
        );
        assert_eq!(numbers(&fix)[5], (6, 6.0));
        // A special whose episode is on disk, or one with no number, is no such case.
        assert!(
            suggest(
                SeriesKind::Show,
                Some("TV"),
                Some(6),
                false,
                &ovas(),
                &[1, 2, 3]
            )
            .is_none()
        );
        let mut loose = ovas();
        loose[0].extra_index = None;
        assert!(suggest(SeriesKind::Show, Some("TV"), Some(6), false, &loose, &all).is_none());
        // Nor a series the user already fixed.
        let mut fixed = ovas();
        fixed[2].fixed = true;
        assert!(suggest(SeriesKind::Show, Some("TV"), Some(6), false, &fixed, &all).is_none());
    }

    fn numbered_on() -> Vec<FileRow> {
        (13..=24)
            .map(|n| file(n, &format!("Show - {n}.mkv"), Some(n as f64), None))
            .collect()
    }

    #[test]
    fn a_season_numbered_on_from_the_last() {
        let fix = suggest(
            SeriesKind::Show,
            Some("TV"),
            Some(12),
            false,
            &numbered_on(),
            &[],
        )
        .unwrap();
        assert_eq!(
            fix.text,
            "Episodes 13 to 24 look like episodes 1 to 12, continuing numbering from an earlier season."
        );
        assert_eq!(numbers(&fix)[0], (13, 1.0));
        // A gap, a run longer than the count, a TVmaze match or one file in range: no.
        assert!(
            suggest(
                SeriesKind::Show,
                Some("TV"),
                Some(12),
                true,
                &numbered_on(),
                &[]
            )
            .is_none()
        );
        assert!(
            suggest(
                SeriesKind::Show,
                Some("TV"),
                Some(11),
                false,
                &numbered_on(),
                &[]
            )
            .is_none()
        );
        let mut gap = numbered_on();
        gap.remove(3);
        assert!(suggest(SeriesKind::Show, Some("TV"), Some(12), false, &gap, &[]).is_none());
        let mut mixed = numbered_on();
        mixed.push(file(99, "Show - 01.mkv", Some(1.0), None));
        assert!(suggest(SeriesKind::Show, Some("TV"), Some(12), false, &mixed, &[]).is_none());
    }

    #[test]
    fn two_files_of_one_episode_are_versions() {
        let a = file(
            1,
            "[TBK] Show - 01 [1080p WEB-DL H264].mkv",
            Some(1.0),
            None,
        );
        let b = file(2, "Show.S01E01.1080p.x265-ELiTE.mkv", Some(1.0), None);
        let c = file(3, "Show - 02.mkv", Some(2.0), None);
        let files = [&a, &b, &c];
        let v = episode_versions(&files);
        assert_eq!(v.len(), 1);
        let list = &v[&(1, 1.0f64.to_bits())];
        assert_eq!(list.iter().map(|x| x.file).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(list[0].label, "TBK, 1080p WEB-DL H264");
        assert_eq!(list[1].label, "ELiTE, 1080p x265");
    }

    #[test]
    fn each_profile_sees_its_own_list_status_on_a_recommendation() {
        // Two people on one host (#852): the owner watches the recommended
        // show, the friend has finished it. Each page says its reader's own.
        let dir = tempfile::tempdir().unwrap();
        let store = anibeam_foundation::store::Store::open(&dir.path().join("anibeam.db")).unwrap();
        let sql = |batch: &'static str| {
            store
                .write(move |c| {
                    c.execute_batch(batch)?;
                    Ok(())
                })
                .unwrap()
        };
        sql("INSERT INTO profiles (id, created_at) VALUES (2, 0);
             INSERT INTO anilist_media (id, mal_id, title_romaji) VALUES (10, 110, 'Show'), (11, 111, 'Other');
             INSERT INTO recommendations (anilist_id, recommended_id, rank) VALUES (10, 11, 1);
             INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
             INSERT INTO series (id, source_id, kind, path, folder_name, added_at, anilist_id) VALUES (1, 1, 'show', '/tv/Show', 'Show', 0, 10);
             INSERT INTO tracker_entries (profile_id, tracker, media_id, status, fetched_at) VALUES
                 (1, 'anilist', 11, 'watching', 0), (2, 'anilist', 11, 'completed', 0),
                 (1, 'mal', 111, 'paused', 0), (2, 'mal', 111, 'dropped', 0);");
        let status = |profile: u64, main: Tracker| {
            store
                .read(move |c| {
                    let mut snap = Snapshot::load_for(
                        c,
                        profile,
                        Path::new("/images"),
                        std::time::SystemTime::now(),
                        Some(&[1]),
                    )?;
                    snap.main_tracker = main;
                    Ok(snap.detail(c, 1)?.unwrap().recommendations[0].list_status)
                })
                .unwrap()
        };
        let owner = anibeam_foundation::trust::OWNER;
        assert_eq!(status(owner, Tracker::Anilist), Some(ListStatus::Watching));
        assert_eq!(status(2, Tracker::Anilist), Some(ListStatus::Completed));
        assert_eq!(status(owner, Tracker::Mal), Some(ListStatus::Paused));
        assert_eq!(status(2, Tracker::Mal), Some(ListStatus::Dropped));
        // Someone else's row never stands in for a reader who has none.
        sql("DELETE FROM tracker_entries WHERE profile_id = 1;");
        assert_eq!(status(owner, Tracker::Anilist), None);
        assert_eq!(status(2, Tracker::Anilist), Some(ListStatus::Completed));
        // The list kept on this device is the owner's alone.
        sql("DELETE FROM tracker_entries;
             INSERT INTO series (id, source_id, kind, path, folder_name, added_at, anilist_id) VALUES (2, 1, 'show', '/tv/Other', 'Other', 0, 11);
             INSERT INTO local_entries (series_id, status, updated_at) VALUES (2, 'planning', 0);");
        assert_eq!(status(owner, Tracker::Anilist), Some(ListStatus::Planning));
        assert_eq!(status(2, Tracker::Anilist), None);
    }

    #[test]
    fn an_episode_carries_its_size_and_the_torrent_it_came_from() {
        // About episode (#1562) reads both off the page's own record. Episode 1
        // was written after its origin was recorded, so that origin is not its.
        let dir = tempfile::tempdir().unwrap();
        let store = anibeam_foundation::store::Store::open(&dir.path().join("anibeam.db")).unwrap();
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                     INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES (1, 1, 'show', '/tv/Show', 'Show', 0);
                     INSERT INTO files (id, series_id, path, size, mtime, kind, number, label, episode_key, seen_at) VALUES
                         (1, 1, '/tv/Show/Show - 01.mkv', 1234, 0, 'episode', 1, 'Show - 01', '1', 0),
                         (2, 1, '/tv/Show/Show - 02.mkv', 5678, 0, 'episode', 2, 'Show - 02', '2', 0),
                         (3, 1, '/tv/Show/NCOP.mkv', 99, 0, 'extra', NULL, 'NCOP', 'NCOP.mkv', 0);
                     UPDATE files SET extra_kind = 'op' WHERE id = 3;
                     INSERT INTO file_origins (path, info_hash, torrent_name, recorded_at) VALUES
                         ('/tv/Show/Show - 01.mkv', 'old', '[Other] Show - 01', -1),
                         ('/tv/Show/Show - 02.mkv', 'abc', '[Group] Show - 02 [1080p]', 0),
                         ('/tv/Show/NCOP.mkv', 'def', '[Group] Show Batch', 0);",
                )?;
                Ok(())
            })
            .unwrap();
        let detail = store
            .read(|c| {
                let snap = Snapshot::load_for(
                    c,
                    anibeam_foundation::trust::OWNER,
                    Path::new("/images"),
                    std::time::SystemTime::now(),
                    Some(&[1]),
                )?;
                Ok(snap.detail(c, 1)?.unwrap())
            })
            .unwrap();
        let eps: Vec<(u64, Option<&str>)> = detail
            .episodes
            .iter()
            .map(|e| (e.size, e.torrent.as_deref()))
            .collect();
        assert_eq!(
            eps,
            [(1234, None), (5678, Some("[Group] Show - 02 [1080p]"))]
        );
        assert_eq!(detail.extras[0].size, 99);
        assert_eq!(
            detail.extras[0].torrent.as_deref(),
            Some("[Group] Show Batch")
        );
    }

    /// A TMDB match that keeps an AniList id draws AniList's description,
    /// which is HTML, so the page gets it as plain text; a TMDB match of its
    /// own keeps its plain overview as it is, `<angle>` words and all (#1645).
    #[test]
    fn a_tmdb_match_that_keeps_an_anilist_id_shows_plain_synopsis_text() {
        let dir = tempfile::tempdir().unwrap();
        let store = anibeam_foundation::store::Store::open(&dir.path().join("anibeam.db")).unwrap();
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                     INSERT INTO anilist_media (id, media_type, title_romaji, description)
                         VALUES (10, 'ANIME', 'Quiet Harbour', 'A <i>quiet</i> harbour.<br><br>Ships &amp; tides.');
                     INSERT INTO tmdb_titles (kind, id, name, summary, fetched_at) VALUES
                         ('tv', 20, 'Quiet Harbour', 'An overview, as TMDB sends it.', 0),
                         ('tv', 30, 'Low Tide', 'The <Tide> keeps its brackets.', 0);
                     INSERT INTO series (id, source_id, kind, path, folder_name, added_at, provider, anilist_id, tmdb_kind, tmdb_id)
                         VALUES (1, 1, 'show', '/tv/Quiet Harbour', 'Quiet Harbour', 0, 'tmdb', 10, 'tv', 20),
                                (2, 1, 'show', '/tv/Low Tide', 'Low Tide', 0, 'tmdb', NULL, 'tv', 30);",
                )?;
                Ok(())
            })
            .unwrap();
        let synopsis = |series: u64| {
            store
                .read(|c| {
                    let snap = Snapshot::load_for(
                        c,
                        anibeam_foundation::trust::OWNER,
                        Path::new("/images"),
                        std::time::SystemTime::now(),
                        Some(&[series]),
                    )?;
                    Ok(snap.detail_and_stills(c, series)?.unwrap().0.synopsis)
                })
                .unwrap()
        };
        assert_eq!(synopsis(1), "A quiet harbour.\n\nShips & tides.");
        assert_eq!(synopsis(2), "The <Tide> keeps its brackets.");
    }

    #[test]
    fn recommendations_skip_missing_series_tombstones() {
        // A removed or renamed folder leaves a missing row behind; a
        // recommendation must link to the live folder instead (#1566), and a
        // score-only live entry must not hide a tombstone's real status.
        let dir = tempfile::tempdir().unwrap();
        let store = anibeam_foundation::store::Store::open(&dir.path().join("anibeam.db")).unwrap();
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                     INSERT INTO anilist_media (id, title_romaji) VALUES
                         (10, 'Current'),
                         (20, 'Gone'),
                         (30, 'Renamed'),
                         (40, 'TwoLive'),
                         (50, 'ScoreOnlyLive');
                     INSERT INTO recommendations (anilist_id, recommended_id, rank) VALUES
                         (10, 20, 1),
                         (10, 30, 2),
                         (10, 40, 3),
                         (10, 50, 4);
                     INSERT INTO series (id, source_id, kind, path, folder_name, missing_since, added_at, anilist_id) VALUES
                         (1, 1, 'show', '/tv/Current', 'Current', NULL, 0, 10),
                         (2, 1, 'show', '/tv/Gone', 'Gone', 1000, 0, 20),
                         (3, 1, 'show', '/tv/Renamed-old', 'Renamed-old', 1000, 0, 30),
                         (4, 1, 'show', '/tv/Renamed-new', 'Renamed-new', NULL, 0, 30),
                         (5, 1, 'show', '/tv/TwoLive-empty', 'TwoLive-empty', NULL, 0, 40),
                         (6, 1, 'show', '/tv/TwoLive-full', 'TwoLive-full', NULL, 0, 40),
                         (7, 1, 'show', '/tv/Scored-old', 'Scored-old', 1000, 0, 50),
                         (8, 1, 'show', '/tv/Scored-new', 'Scored-new', NULL, 0, 50);
                     INSERT INTO files (id, series_id, path, size, mtime, kind, number, label, episode_key, seen_at) VALUES
                         (1, 6, '/tv/TwoLive-full/ep01.mkv', 100, 0, 'episode', 1, 'ep01', '1', 0);
                     INSERT INTO local_entries (series_id, status, score, updated_at) VALUES
                         (2, 'completed', NULL, 0),
                         (3, 'dropped', NULL, 0),
                         (4, 'watching', NULL, 0),
                         (5, 'dropped', NULL, 0),
                         (6, 'watching', NULL, 0),
                         (7, 'completed', NULL, 0),
                         (8, NULL, 8.0, 0);",
                )?;
                Ok(())
            })
            .unwrap();
        let recs = store
            .read(|c| {
                let snap = Snapshot::load_for(
                    c,
                    anibeam_foundation::trust::OWNER,
                    Path::new("/images"),
                    std::time::SystemTime::now(),
                    Some(&[1]),
                )?;
                Ok(snap.detail(c, 1)?.unwrap().recommendations)
            })
            .unwrap();
        let summary: Vec<(u64, Option<u64>, Option<ListStatus>)> = recs
            .iter()
            .map(|r| (r.anilist_id, r.owned, r.list_status))
            .collect();
        assert_eq!(
            summary,
            [
                (20, None, Some(ListStatus::Completed)),
                (30, Some(4), Some(ListStatus::Watching)),
                (40, Some(6), Some(ListStatus::Watching)),
                (50, Some(8), Some(ListStatus::Completed)),
            ]
        );
    }
}
