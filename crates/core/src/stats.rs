//! Stats (#216): what a year of watching adds up to, read off the watch log
//! (#593: every finish of an episode, with when) and the records behind each
//! series (length, genres, studio, season). A rewatch adds to the year it
//! happened in; progress set by hand adds nothing.
//!
//! Pure over one snapshot and the log: no request, no write. An episode's minutes are its
//! record's length, or a plain default when the record names none, so a
//! number is always there; the page says hours, rounded.
//!
//! On a phone the year also holds what was watched on the computers it reads (#1919),
//! when they answer (`host::watch_log`): each one's own finishes, laid on the show here
//! that has the same AniList, MyAnimeList or TVmaze id, or counted as a show of their own.
//! A finish is one show's episode at one moment, wherever it is kept, so one that two
//! devices both hold counts once.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use crate::contract::*;
use crate::foundation::titles;
use crate::host::wire;
use crate::library::history::How;
use crate::library::snapshot::{SeriesRow, Snapshot};

const SHOW_MINUTES: u32 = 24;
const FILM_MINUTES: u32 = 100;
const TOP: usize = 8;

/// The minutes one episode of `row` counts for.
fn minutes_of(row: &SeriesRow) -> u32 {
    row.media
        .as_ref()
        .and_then(|m| m.duration)
        .filter(|d| *d > 0)
        .unwrap_or(match row.kind {
            SeriesKind::Movie => FILM_MINUTES,
            _ => SHOW_MINUTES,
        })
}

/// Whether a series is finished: the library's own rule (the provider says
/// Finished and every episode of its own count is watched, never a guessed
/// or hand-set count), or the same rule over the history alone, so a show
/// whose files are gone still counts. Only plain episode keys count there:
/// an episode 0, a half episode, a special or an extra finishes nothing.
fn finished(snap: &Snapshot, row: &SeriesRow, done: &[(String, i64)]) -> bool {
    if snap.finished_watched(row, &snap.ever_watched_of(row)) {
        return true;
    }
    let Some(media) = row.media.as_ref() else {
        return false;
    };
    finished_by_history(
        row.kind == SeriesKind::Movie,
        media.status.as_deref(),
        media.episodes,
        done,
    )
}

/// The history's half of [`finished`], over a record's status and episode count.
fn finished_by_history(
    movie: bool,
    status: Option<&str>,
    episodes: Option<u32>,
    done: &[(String, i64)],
) -> bool {
    if status.and_then(AiringStatus::from_provider) != Some(AiringStatus::Finished) {
        return false;
    }
    if movie {
        return !done.is_empty();
    }
    let Some(total) = episodes.filter(|n| *n > 0) else {
        return false;
    };
    let keys: HashSet<u32> = done
        .iter()
        .filter_map(|(key, _)| key.parse::<u32>().ok())
        .collect();
    (1..=total).all(|n| keys.contains(&n))
}

/// Every finish Stats counts, by series: what the watch log holds but the
/// progress set by hand.
pub(crate) type Finishes = HashMap<u64, Vec<(String, i64)>>;

/// Reads the counted finishes off the watch log.
pub(crate) fn finishes(conn: &Connection) -> Result<Finishes, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT series_id, episode_key, at FROM watch_log WHERE profile_id = 1 AND how <> ?1",
    )?;
    let rows = stmt.query_map([How::Marked.as_str()], |r| {
        Ok((
            r.get::<_, i64>(0)? as u64,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })?;
    let mut out = Finishes::new();
    for row in rows {
        let (series, key, at) = row?;
        out.entry(series).or_default().push((key, at));
    }
    Ok(out)
}

/// When a finished series was finished: the moment the last of its watched
/// episodes was first finished, so watching one again never moves it. None
/// when any of them has no counted finish: a series finished partly by hand
/// was finished by hand, and Stats counts no finish for it.
fn finished_at(done: &[(String, i64)], log: &[(String, i64)]) -> Option<i64> {
    let mut first: HashMap<&str, i64> = HashMap::new();
    for (key, at) in log {
        first
            .entry(key.as_str())
            .and_modify(|t| *t = (*t).min(*at))
            .or_insert(*at);
    }
    done.iter()
        .map(|(key, _)| first.get(key.as_str()).copied())
        .collect::<Option<Vec<i64>>>()?
        .into_iter()
        .max()
}

/// The calendar year and month (1 to 12) of a moment, `offset` seconds east of UTC.
pub fn year_month(at: i64, offset: i64) -> (i32, u32) {
    let days = (at + offset).div_euclid(86_400);
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    (year, month)
}

#[derive(Default)]
struct Tally {
    episodes: u32,
    series: std::collections::HashSet<u64>,
}

fn top(map: HashMap<String, Tally>) -> Vec<StatCount> {
    let mut out: Vec<StatCount> = map
        .into_iter()
        .map(|(name, t)| StatCount {
            name,
            episodes: t.episodes,
            series: t.series.len() as u32,
        })
        .collect();
    out.sort_by(|a, b| {
        b.episodes
            .cmp(&a.episodes)
            .then_with(|| b.series.cmp(&a.series))
            .then_with(|| a.name.cmp(&b.name))
    });
    out.truncate(TOP);
    out
}

/// A series watched on a computer this phone reads (#1919), as that computer answered
/// it, with the id the page opens it by and the local copy of its poster.
pub struct Away {
    pub card: u64,
    pub poster: Option<String>,
    pub watched: wire::Watched,
}

/// One show as Stats counts it: a series of this library, a computer's series alone, or
/// both, with every finish counted for it once.
struct Unit<'a> {
    row: Option<&'a SeriesRow>,
    /// The first computer's series laid on it: what a show watched only there is counted
    /// by.
    away: Option<&'a wire::Watched>,
    show: (u8, u64),
    /// What its tallies and the page know it by.
    id: u64,
    /// Every finish counted for it, this library's first.
    finishes: Vec<(String, i64)>,
    /// The computers' finishes among them.
    theirs: Vec<(String, i64)>,
}

/// The ids a series may share with one on another device, in the order they are matched
/// by.
fn ids(anilist: Option<u64>, mal: Option<u64>, tvmaze: Option<u64>) -> Vec<(u8, u64)> {
    [(0, anilist), (1, mal), (2, tvmaze)]
        .into_iter()
        .filter_map(|(kind, id)| Some((kind, id?)))
        .collect()
}

/// Every show with what is counted for it: this library's series with their finishes, and
/// each computer's series laid on the first one here with the same id, or on a show of its
/// own. A computer's finish that this library or another computer holds already, the same
/// episode of the same show at the same moment, is left out.
fn gather<'a>(snap: &'a Snapshot, log: &Finishes, away: &'a [Away]) -> Vec<Unit<'a>> {
    let mut units: Vec<Unit> = snap
        .series
        .iter()
        .map(|row| Unit {
            row: Some(row),
            away: None,
            show: show_of(snap, row),
            id: row.id,
            finishes: log.get(&row.id).cloned().unwrap_or_default(),
            theirs: Vec::new(),
        })
        .collect();
    if away.is_empty() {
        return units;
    }
    let mut by_id: HashMap<(u8, u64), usize> = HashMap::new();
    for (i, row) in snap.series.iter().enumerate() {
        for id in ids(row.anilist_id, row.mal_id, row.tvmaze_id) {
            by_id.entry(id).or_insert(i);
        }
    }
    let mut seen: HashSet<((u8, u64), String, i64)> = units
        .iter()
        .flat_map(|u| {
            u.finishes
                .iter()
                .map(|(key, at)| (u.show, key.clone(), *at))
        })
        .collect();
    for a in away {
        let w = &a.watched;
        let theirs = ids(w.anilist_id, w.mal_id, w.tvmaze_id);
        let at = match theirs.iter().find_map(|id| by_id.get(id).copied()) {
            Some(at) => at,
            None => {
                // Apart from every show here, and from every other computer's but one
                // with the same id
                let show = theirs
                    .first()
                    .map_or((7, a.card), |(kind, id)| (4 + kind, *id));
                units.push(Unit {
                    row: None,
                    away: None,
                    show,
                    id: a.card,
                    finishes: Vec::new(),
                    theirs: Vec::new(),
                });
                units.len() - 1
            }
        };
        for id in theirs {
            by_id.entry(id).or_insert(at);
        }
        let unit = &mut units[at];
        unit.away.get_or_insert(w);
        for (key, when) in &w.finishes {
            if seen.insert((unit.show, key.clone(), *when)) {
                unit.finishes.push((key.clone(), *when));
                unit.theirs.push((key.clone(), *when));
            }
        }
    }
    units
}

/// The episodes a show counts as watched, for [`finished`]: this library's, and the
/// computers' too.
fn done_of(snap: &Snapshot, unit: &Unit) -> Vec<(String, i64)> {
    let mut done = unit
        .row
        .and_then(|row| snap.completed.get(&row.id).cloned())
        .unwrap_or_default();
    for (key, at) in &unit.theirs {
        if !done.iter().any(|(k, _)| k == key) {
            done.push((key.clone(), *at));
        }
    }
    done
}

/// The year's stats. `year` None is the year `now` falls in. `month_starts`,
/// when the shell sends the thirteen local midnights that open each month of
/// `year` and the next, places the year's moments in their months across a
/// daylight saving change; anything else is placed by `offset`. `away` is what the
/// computers this phone reads answered, empty on a desktop.
pub fn compute(
    snap: &Snapshot,
    log: &Finishes,
    away: &[Away],
    year: Option<i32>,
    offset: i64,
    month_starts: &[i64],
    now: i64,
) -> Stats {
    let year = year.unwrap_or_else(|| year_month(now, offset).0);
    let place = |at: i64| -> (i32, u32) {
        if month_starts.len() == 13 && at >= month_starts[0] && at < month_starts[12] {
            let m = month_starts.partition_point(|start| *start <= at) as u32;
            return (year, m);
        }
        year_month(at, offset)
    };
    let mut years: Vec<i32> = Vec::new();
    let mut months: Vec<StatMonth> = (1..=12)
        .map(|month| StatMonth {
            month,
            episodes: 0,
            minutes: 0,
            series_completed: 0,
        })
        .collect();
    let (mut genres, mut studios, mut seasons) = (HashMap::new(), HashMap::new(), HashMap::new());
    let mut per_series: Vec<StatSeries> = Vec::new();
    let mut scores: Vec<StatScore> = (1..=10)
        .map(|score| StatScore { score, series: 0 })
        .collect();
    let (mut score_sum, mut scored) = (0.0f64, 0u32);
    // Two folders matched to one show hold one score and one place among the
    // most watched: count the score once and add the folders' episodes up.
    let mut scored_shows: HashSet<(u8, u64)> = HashSet::new();
    let mut series_of_show: HashMap<(u8, u64), usize> = HashMap::new();
    for unit in gather(snap, log, away) {
        let finishes = unit.finishes.as_slice();
        if finishes.is_empty() {
            continue;
        }
        let (row, w) = (unit.row, unit.away);
        let minutes = match (row, w) {
            (Some(row), _) => minutes_of(row),
            (None, Some(w)) => w.minutes.filter(|m| *m > 0).unwrap_or(match w.kind {
                wire::Kind::Movie => FILM_MINUTES,
                wire::Kind::Show => SHOW_MINUTES,
            }),
            (None, None) => SHOW_MINUTES,
        };
        let mut episodes = 0u32;
        for (_, at) in finishes {
            let (y, m) = place(*at);
            if !years.contains(&y) {
                years.push(y);
            }
            if y != year {
                continue;
            }
            episodes += 1;
            let slot = &mut months[(m - 1) as usize];
            slot.episodes += 1;
            slot.minutes += u64::from(minutes);
        }
        // Finished by the library's own rule (the provider says Finished and
        // every episode of its count is watched), in the month the last of
        // its episodes was first watched.
        let done = done_of(snap, &unit);
        let is_finished = match (row, w) {
            (Some(row), _) => finished(snap, row, &done),
            (None, Some(w)) => finished_by_history(
                w.kind == wire::Kind::Movie,
                w.status.as_deref(),
                w.total_episodes,
                &done,
            ),
            (None, None) => false,
        };
        if is_finished && let Some(last) = finished_at(&done, finishes) {
            let (y, m) = place(last);
            if y == year {
                months[(m - 1) as usize].series_completed += 1;
            }
        }
        if episodes == 0 {
            continue;
        }
        let show = unit.show;
        let score = row
            .and_then(|row| snap.list_of(row).1)
            .or(w.and_then(|w| w.my_score));
        if let Some(score) = score.and_then(bucket_of)
            && scored_shows.insert(show)
        {
            scores[(score.1 - 1) as usize].series += 1;
            score_sum += score.0;
            scored += 1;
        }
        let media = row.and_then(|row| row.media.as_ref());
        let (genre_list, studio, season, season_year) = match (media, w) {
            (Some(m), _) => (m.genres.clone(), m.studio.clone(), m.season.clone(), m.year),
            (None, Some(w)) => (w.genres.clone(), w.studio.clone(), w.season.clone(), w.year),
            (None, None) => (Vec::new(), None, None, None),
        };
        for g in genre_list {
            let t: &mut Tally = genres.entry(g).or_default();
            t.episodes += episodes;
            t.series.insert(unit.id);
        }
        if let Some(studio) = studio.filter(|s| !s.is_empty()) {
            let t: &mut Tally = studios.entry(studio).or_default();
            t.episodes += episodes;
            t.series.insert(unit.id);
        }
        if let (Some(season), Some(y)) = (season, season_year) {
            let t: &mut Tally = seasons
                .entry(format!("{} {y}", title_case(&season)))
                .or_default();
            t.episodes += episodes;
            t.series.insert(unit.id);
        }
        if let Some(&at) = series_of_show.get(&show) {
            let same: &mut StatSeries = &mut per_series[at];
            same.episodes += episodes;
            same.minutes += u64::from(episodes) * u64::from(minutes);
            continue;
        }
        series_of_show.insert(show, per_series.len());
        let (title, poster) = match (row, w) {
            (Some(row), _) => (
                titles::resolve(
                    snap.lang,
                    media.and_then(|m| m.title_romaji.as_deref()),
                    media.and_then(|m| m.title_english.as_deref()),
                    media.and_then(|m| m.title_native.as_deref()),
                    &row.folder_name,
                ),
                row.poster_path.clone(),
            ),
            (None, Some(w)) => (
                titles::resolve(
                    snap.lang,
                    w.titles.romaji.as_deref(),
                    w.titles.english.as_deref(),
                    w.titles.native.as_deref(),
                    &w.title,
                ),
                away.iter()
                    .find(|a| a.card == unit.id)
                    .and_then(|a| a.poster.clone()),
            ),
            (None, None) => (String::new(), None),
        };
        per_series.push(StatSeries {
            series: unit.id,
            title,
            poster,
            episodes,
            minutes: u64::from(episodes) * u64::from(minutes),
        });
    }
    years.sort_unstable_by(|a, b| b.cmp(a));
    per_series.sort_by(|a, b| {
        b.minutes
            .cmp(&a.minutes)
            .then_with(|| a.title.cmp(&b.title))
    });
    per_series.truncate(5);
    Stats {
        year,
        years,
        minutes: months.iter().map(|m| m.minutes).sum(),
        episodes: months.iter().map(|m| m.episodes).sum(),
        series_completed: months.iter().map(|m| m.series_completed).sum(),
        months,
        genres: top(genres),
        studios: top(studios),
        seasons: top(seasons),
        top_series: per_series,
        scores,
        average_score: (scored > 0).then(|| score_sum / f64::from(scored)),
    }
}

/// Which show a row is, so two folders of one show count as one. A row with a
/// tracker entry is the entry its list and score come from, which also joins a
/// folder matched on AniList to one matched on MyAnimeList alone; then its
/// AniList id, its MyAnimeList id, and last the row itself.
fn show_of(snap: &Snapshot, row: &SeriesRow) -> (u8, u64) {
    if let Some(entry) = snap.tracker(row) {
        return (3, std::ptr::from_ref(entry).addr() as u64);
    }
    row.anilist_id
        .map(|id| (0, id))
        .or(row.mal_id.map(|id| (1, id)))
        .unwrap_or((2, row.id))
}

/// A score on the 0 to 10 scale and its whole-point bucket, 1 to 10. A score
/// of 0 is how a tracker says unrated, so it has none.
fn bucket_of(score: f64) -> Option<(f64, u32)> {
    (score.is_finite() && score > 0.0).then(|| (score, (score.round() as u32).clamp(1, 10)))
}

fn title_case(season: &str) -> String {
    let lower = season.to_lowercase();
    let mut c = lower.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// `GetStats`: the year read off one snapshot and the watch log, and on a phone what the
/// computers it reads answered.
pub(crate) fn get_call(
    services: &crate::foundation::services::Services,
    host: &std::sync::Arc<crate::host::Host>,
    year: Option<i32>,
    utc_offset: i32,
    month_starts: &[i64],
) -> Result<Reply, CoreError> {
    let away = from_computers(host);
    let images_dir = services.paths.images_dir();
    let now = crate::time::now();
    let stats = services.store.read(|c| {
        let snap = Snapshot::load(c, &images_dir, now, None)?;
        let log = finishes(c)?;
        Ok(compute(
            &snap,
            &log,
            &away,
            year,
            i64::from(utc_offset),
            month_starts,
            crate::time::to_secs(now),
        ))
    })?;
    Ok(Reply::Stats { stats })
}

/// What the computers this phone reads answered, each series by the id its card goes by
/// here.
fn from_computers(host: &std::sync::Arc<crate::host::Host>) -> Vec<Away> {
    let mut out = Vec::new();
    for read in crate::host::watch_log::from_computers(host) {
        for watched in read.log.series {
            let Some(card) = crate::library::overlay::remote(read.index, watched.id) else {
                continue;
            };
            out.push(Away {
                card,
                poster: read.posters.get(&watched.id).cloned(),
                watched,
            });
        }
    }
    out
}
