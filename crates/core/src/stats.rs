//! Stats (#216): what a year of watching adds up to, read off the watch log
//! (#593: every finish of an episode, with when) and the records behind each
//! series (length, genres, studio, season). A rewatch adds to the year it
//! happened in; progress set by hand adds nothing.
//!
//! Pure over one snapshot and the log: no request, no write. An episode's minutes are its
//! record's length, or a plain default when the record names none, so a
//! number is always there; the page says hours, rounded.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};

use crate::contract::*;
use crate::foundation::titles;
use crate::foundation::trust::OWNER;
use crate::library::history::How;
use crate::library::snapshot::{GONE, SeriesRow, Snapshot};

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
    if media
        .status
        .as_deref()
        .and_then(AiringStatus::from_provider)
        != Some(AiringStatus::Finished)
    {
        return false;
    }
    if row.kind == SeriesKind::Movie {
        return !done.is_empty();
    }
    let Some(total) = media.episodes.filter(|n| *n > 0) else {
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

/// Reads the counted finishes off the watch log, those of the shows that are gone under
/// the ids `Snapshot::load_gone` gives them.
pub(crate) fn finishes(conn: &Connection) -> Result<Finishes, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT coalesce(series_id, ?2 + show_id), episode_key, at FROM watch_log
         WHERE profile_id = 1 AND how <> ?1",
    )?;
    let rows = stmt.query_map(params![How::Marked.as_str(), GONE as i64], |r| {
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

/// The year's stats. `year` None is the year `now` falls in. `month_starts`,
/// when the shell sends the thirteen local midnights that open each month of
/// `year` and the next, places the year's moments in their months across a
/// daylight saving change; anything else is placed by `offset`.
pub fn compute(
    snap: &Snapshot,
    log: &Finishes,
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
    // A show that went and came back is one show with two rows. The row it has now stands
    // for both (the rows that are gone come last), and its finishes before are its own.
    let mut stands: HashMap<Identity, &SeriesRow> = HashMap::new();
    let mut before: HashMap<u64, Vec<u64>> = HashMap::new();
    for row in &snap.series {
        let first = *stands.entry(identity(snap, row)).or_insert(row);
        if row.id >= GONE && first.id != row.id {
            before.entry(first.id).or_default().push(row.id);
        }
    }
    // An import can bring back the very finishes that stayed here.
    let mut counted: HashSet<(Identity, &str, i64)> = HashSet::new();
    let done_of = |id: u64| snap.completed.get(&id).map_or(&[][..], Vec::as_slice);
    let log_of = |id: u64| log.get(&id).map_or(&[][..], Vec::as_slice);
    for row in &snap.series {
        let logged = log_of(row.id);
        let gone = row.id >= GONE;
        let who = identity(snap, row);
        let stand = if gone { stands[&who] } else { row };
        let show = show_of(snap, stand);
        // Finished by the library's own rule (the provider says Finished and
        // every episode of its count is watched), in the month the last of
        // its episodes was first watched.
        if stand.id == row.id {
            let ids = || std::iter::once(&row.id).chain(before.get(&row.id).into_iter().flatten());
            let all: Vec<(String, i64)> = ids().flat_map(|id| log_of(*id)).cloned().collect();
            let done: Vec<(String, i64)> = ids().flat_map(|id| done_of(*id)).cloned().collect();
            if !all.is_empty()
                && finished(snap, row, &done)
                && let Some(last) = finished_at(&done, &all)
            {
                let (y, m) = place(last);
                if y == year {
                    months[(m - 1) as usize].series_completed += 1;
                }
            }
        }
        if logged.is_empty() {
            continue;
        }
        let finishes: Vec<(String, i64)> = logged
            .iter()
            .filter(|(key, at)| counted.insert((who, key, *at)) || !gone)
            .cloned()
            .collect();
        let minutes = minutes_of(row);
        let mut episodes = 0u32;
        for (_, at) in &finishes {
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
        if episodes == 0 {
            continue;
        }
        if let Some(score) = snap.list_of(row).1.and_then(bucket_of)
            && scored_shows.insert(show)
        {
            scores[(score.1 - 1) as usize].series += 1;
            score_sum += score.0;
            scored += 1;
        }
        let media = row.media.as_ref();
        for g in media.map(|m| m.genres.clone()).unwrap_or_default() {
            let t: &mut Tally = genres.entry(g).or_default();
            t.episodes += episodes;
            t.series.insert(stand.id);
        }
        if let Some(studio) = media
            .and_then(|m| m.studio.clone())
            .filter(|s| !s.is_empty())
        {
            let t: &mut Tally = studios.entry(studio).or_default();
            t.episodes += episodes;
            t.series.insert(stand.id);
        }
        if let (Some(season), Some(y)) = (
            media.and_then(|m| m.season.clone()),
            media.and_then(|m| m.year),
        ) {
            let t: &mut Tally = seasons
                .entry(format!("{} {y}", title_case(&season)))
                .or_default();
            t.episodes += episodes;
            t.series.insert(stand.id);
        }
        if let Some(&at) = series_of_show.get(&show) {
            let same: &mut StatSeries = &mut per_series[at];
            same.episodes += episodes;
            same.minutes += u64::from(episodes) * u64::from(minutes);
            continue;
        }
        series_of_show.insert(show, per_series.len());
        let media = stand.media.as_ref();
        per_series.push(StatSeries {
            series: stand.id,
            gone: stand.id >= GONE,
            title: titles::resolve(
                snap.lang,
                media.and_then(|m| m.title_romaji.as_deref()),
                media.and_then(|m| m.title_english.as_deref()),
                media.and_then(|m| m.title_native.as_deref()),
                &stand.folder_name,
            ),
            poster: stand.poster_path.clone(),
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

type Identity<'a> = (u8, u64, &'a str);

/// The show behind a row, wherever the row is: what tells that a show in the library is one
/// that left it. `show_of` as far as it goes, then the TVmaze or TMDB id, and for a folder
/// with no match its name.
fn identity<'a>(snap: &Snapshot, row: &'a SeriesRow) -> Identity<'a> {
    let (by, id) = show_of(snap, row);
    if by != 2 {
        return (by, id, "");
    }
    if let Some(id) = row.tvmaze_id {
        return (4, id, "");
    }
    if let Some(id) = row.tmdb_id {
        return (5 + u8::from(row.tmdb_kind == Some(TmdbKind::Movie)), id, "");
    }
    // Finishes with no name left (`store::files::settle`) are nobody's.
    if row.folder_name.is_empty() {
        return (by, id, "");
    }
    (7, 0, &row.folder_name)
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

/// `GetStats`: the year read off one snapshot and the watch log.
pub(crate) fn get_call(
    services: &crate::foundation::services::Services,
    year: Option<i32>,
    utc_offset: i32,
    month_starts: &[i64],
) -> Result<Reply, CoreError> {
    let images_dir = services.paths.images_dir();
    let now = crate::time::now();
    let stats = services.store.read(|c| {
        let mut snap = Snapshot::load(c, &images_dir, now, None)?;
        snap.load_gone(c, &images_dir, OWNER)?;
        let log = finishes(c)?;
        Ok(compute(
            &snap,
            &log,
            year,
            i64::from(utc_offset),
            month_starts,
            crate::time::to_secs(now),
        ))
    })?;
    Ok(Reply::Stats { stats })
}
