//! Discover: what there is to find. Airing now with the desktop's seasons, filters, hides and
//! sorts (`AiringPage.qml`), Recommended with its scopes (`RecommendedPage.qml`), the tracker
//! lists cut as `WatchingPage.qml` cuts them, a year of watching (`StatsPage.qml`), and a search
//! over AniList. Each read is off what the core already holds, so it draws at once and offline;
//! the refreshes that go to AniList are their own calls, through the shared rate limiter.

use std::cmp::Ordering;
use std::collections::HashMap;

use anibeam_core::{
    AiringShow, Call, Core, CoreError, Direction, Preferences, RecommendedScope, RecommendedState,
    Reply, SeasonName, SeasonPick, Sort, Stats, Tab, WatchingEntry,
};
use serde::{Deserialize, Serialize};

use super::card::secs;

fn no(b: &bool) -> bool {
    !*b
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// One show on a Discover page, in the library or not.
#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Tile {
    pub anilist: u64,
    /// The library series that holds it, or 0.
    #[serde(skip_serializing_if = "is_zero")]
    pub series: u64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    /// AniList's 0 to 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Next>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episodes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    /// On a list of a connected tracker.
    #[serde(skip_serializing_if = "no")]
    pub listed: bool,
    /// The share of the person's rated shows it is predicted to beat, for a recommendation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Next {
    pub episode: u32,
    pub at: i64,
}

// Airing now -------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    #[default]
    All,
    Lists,
    Library,
}

/// The desktop's sorts, by its keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    #[default]
    Popular,
    Score,
    Trending,
    Favourites,
    Soonest,
    Aired,
    Episodes,
    Start,
    Duration,
    Title,
}

impl Order {
    /// The way each sort runs until the person turns it: the desktop's.
    fn rises(self) -> bool {
        matches!(self, Order::Popular | Order::Soonest | Order::Title)
    }
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct AiringAsk {
    pub season: SeasonPick,
    pub filter: Filter,
    pub hide_listed: bool,
    pub hide_owned: bool,
    pub sort: Order,
    /// Rising, or the sort's own way when left out.
    pub rising: Option<bool>,
    /// Unix seconds, for a test; now when left out.
    pub now: Option<i64>,
}

impl Default for AiringAsk {
    fn default() -> Self {
        AiringAsk {
            season: SeasonPick::Now,
            filter: Filter::All,
            hide_listed: false,
            hide_owned: false,
            sort: Order::Popular,
            rising: None,
            now: None,
        }
    }
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Counts {
    pub all: u32,
    pub lists: u32,
    pub library: u32,
}

#[derive(Debug, Serialize)]
pub struct Airing {
    pub season: SeasonPick,
    pub label: String,
    /// The season a step back and a step on, None past 1940 or the year after this one.
    pub earlier: Option<SeasonPick>,
    pub later: Option<SeasonPick>,
    /// How many each filter holds with the hides applied, for its pill.
    pub counts: Counts,
    /// How many the filter holds before the hides: says which emptied the page.
    pub unhidden: u32,
    pub shows: Vec<Tile>,
    /// What came out in the last day, newest first; for Airing now only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub out: Vec<Out>,
    /// How many of the season's shows are marked not interested.
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub hidden: u32,
    pub sort: Order,
    pub rising: bool,
    /// When AniList was last read for this season, 0 for never.
    pub read: i64,
    /// A read of AniList is under way.
    #[serde(skip_serializing_if = "no")]
    pub reading: bool,
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Out {
    pub anilist: u64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub series: u64,
    pub episode: u32,
    pub at: i64,
}

pub fn airing(core: &Core, ask: AiringAsk) -> Result<Airing, CoreError> {
    let (now, refreshing) = match core.call(Call::ListAiringNow { season: ask.season })? {
        Reply::AiringNow { now, refreshing } => (now, refreshing),
        _ => return Err(CoreError::internal("ListAiringNow answered something else")),
    };
    let clock = ask
        .now
        .unwrap_or_else(|| secs(std::time::SystemTime::now()));
    let rising = ask.rising.unwrap_or(ask.sort.rises());
    let kept = |s: &AiringShow| {
        !(ask.hide_listed && s.list_status.is_some() || ask.hide_owned && s.owned.is_some())
    };
    let holds = |s: &AiringShow, f: Filter| match f {
        Filter::All => true,
        Filter::Lists => s.list_status.is_some(),
        Filter::Library => s.owned.is_some(),
    };
    let count = |f: Filter| now.shows.iter().filter(|s| holds(s, f) && kept(s)).count() as u32;
    let counts = Counts {
        all: count(Filter::All),
        lists: count(Filter::Lists),
        library: count(Filter::Library),
    };
    let unhidden = now.shows.iter().filter(|s| holds(s, ask.filter)).count() as u32;
    let mut shows: Vec<(usize, &AiringShow)> = now
        .shows
        .iter()
        .enumerate()
        .filter(|(_, s)| holds(s, ask.filter) && kept(s))
        .collect();
    order(&mut shows, ask.sort, rising);

    // The strip follows the narrowing: a filter keeps only its shows' episodes, a hide drops only
    // the episodes of the shows it hides, so one that just finished and left the season stays
    let by_id: HashMap<u64, &AiringShow> = now.shows.iter().map(|s| (s.anilist_id, s)).collect();
    let out = if ask.season == SeasonPick::Now {
        now.aired
            .iter()
            .filter(|a| match by_id.get(&a.anilist_id) {
                Some(s) => holds(s, ask.filter) && kept(s),
                None => ask.filter == Filter::All,
            })
            .map(|a| {
                let s = by_id.get(&a.anilist_id);
                Out {
                    anilist: a.anilist_id,
                    title: a.title.clone(),
                    poster: s.and_then(|s| s.poster.clone()),
                    series: s.and_then(|s| s.owned).unwrap_or(0),
                    episode: a.episode,
                    at: secs(a.at),
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(Airing {
        season: now.season,
        label: now.label,
        earlier: step(ask.season, -1, clock),
        later: step(ask.season, 1, clock),
        counts,
        unhidden,
        shows: shows.into_iter().map(|(_, s)| tile(s)).collect(),
        out,
        hidden: now.not_interested,
        sort: ask.sort,
        rising,
        read: now.fetched_at.map_or(0, secs),
        reading: refreshing.is_some(),
    })
}

fn tile(s: &AiringShow) -> Tile {
    Tile {
        anilist: s.anilist_id,
        series: s.owned.unwrap_or(0),
        title: s.title.clone(),
        poster: s.poster.clone(),
        score: s.average_score,
        next: s.next_airing.as_ref().map(|n| Next {
            episode: n.episode,
            at: secs(n.at),
        }),
        episodes: s.episodes,
        format: s.format.clone(),
        year: s.start_date.map(|d| (d / 10000) as i32),
        listed: s.list_status.is_some(),
        forecast: None,
        url: s.site_url.clone(),
    }
}

/// What a sort reads off a show; None sorts after every show that has a value, whichever way
/// the order runs.
#[derive(Debug, PartialEq, PartialOrd)]
enum Key {
    Number(i64),
    Text(String),
}

fn key(order: Order, place: usize, s: &AiringShow) -> Option<Key> {
    let n = |v: Option<u32>| v.map(|v| Key::Number(i64::from(v)));
    match order {
        Order::Popular => Some(Key::Number(place as i64)),
        Order::Score => n(s.average_score),
        Order::Trending => n(s.trending),
        Order::Favourites => n(s.favourites),
        Order::Soonest => s.next_airing.as_ref().map(|a| Key::Number(secs(a.at))),
        // The last episode out: the newest seen airing, else the one before the next, else all
        // of them for a show with none due and none just out
        Order::Aired => match (&s.latest, &s.next_airing) {
            (Some(l), _) => Some(Key::Number(i64::from(l.episode))),
            (None, Some(n)) => Some(Key::Number(i64::from(n.episode) - 1)),
            _ => n(s.episodes.filter(|e| *e > 0)),
        },
        Order::Episodes => n(s.episodes),
        Order::Start => n(s.start_date),
        Order::Duration => n(s.duration),
        Order::Title => Some(Key::Text(s.title.to_lowercase())),
    }
}

/// The desktop's order: ties and shows without the value keep AniList's popularity order.
fn order(shows: &mut [(usize, &AiringShow)], order: Order, rising: bool) {
    if order == Order::Popular && rising {
        return;
    }
    let mut keyed: Vec<(Option<Key>, usize)> =
        shows.iter().map(|(i, s)| (key(order, *i, s), *i)).collect();
    keyed.sort_by(|(a, i), (b, j)| match (a, b) {
        (None, None) => i.cmp(j),
        (None, _) => Ordering::Greater,
        (_, None) => Ordering::Less,
        (Some(a), Some(b)) => {
            let o = a.partial_cmp(b).unwrap_or(Ordering::Equal);
            let o = if rising { o } else { o.reverse() };
            o.then(i.cmp(j))
        }
    });
    let place: HashMap<usize, usize> = keyed
        .iter()
        .enumerate()
        .map(|(n, (_, i))| (*i, n))
        .collect();
    shows.sort_by_key(|(i, _)| place[i]);
}

/// The quarter a moment falls in, by its UTC date, as AniList counts them.
fn quarter(now: i64) -> (i32, usize) {
    // Days to a civil date (Howard Hinnant's algorithm), only as far as the month
    let z = now.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year as i32, ((month - 1) / 3) as usize)
}

const NAMES: [SeasonName; 4] = [
    SeasonName::Winter,
    SeasonName::Spring,
    SeasonName::Summer,
    SeasonName::Fall,
];

/// The season one step on, across years: Winter to Spring, Fall 2026 to Winter 2027, and back.
/// Now counts as the quarter this moment is in, Next as the one after it.
fn step(pick: SeasonPick, by: i32, now: i64) -> Option<SeasonPick> {
    let (year, q) = quarter(now);
    let index = match pick {
        SeasonPick::Now => year * 4 + q as i32,
        SeasonPick::Next => year * 4 + q as i32 + 1,
        SeasonPick::Season { name, year } => year * 4 + name as i32,
    } + by;
    if index < 1940 * 4 || index > (year + 1) * 4 + 3 {
        return None;
    }
    let pick = SeasonPick::Season {
        name: NAMES[index.rem_euclid(4) as usize],
        year: index.div_euclid(4),
    };
    // The next season by name is Next, and this one is on air
    Some(if index == year * 4 + q as i32 + 1 {
        SeasonPick::Next
    } else {
        pick
    })
}

// Recommended ------------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RecommendedAsk {
    /// A scope to switch to, kept in the preferences; the kept one when left out.
    pub scope: Option<RecommendedScope>,
}

#[derive(Debug, Serialize)]
pub struct Recommended {
    pub scope: RecommendedScope,
    pub state: RecommendedState,
    pub counts: Counts,
    pub shows: Vec<Tile>,
    /// When the recommender last ranked, 0 for never.
    pub ranked: i64,
    #[serde(skip_serializing_if = "no")]
    pub ranking: bool,
}

pub fn recommended(core: &Core, ask: RecommendedAsk) -> Result<Recommended, CoreError> {
    let prefs = preferences(core)?;
    let scope = match ask.scope {
        Some(scope) if scope != prefs.home_recommended => {
            let mut p = prefs.clone();
            p.home_recommended = scope;
            core.call(Call::SetPreferences { preferences: p })?;
            scope
        }
        _ => prefs.home_recommended,
    };
    let (r, refreshing) = match core.call(Call::ListRecommended { scope })? {
        Reply::Recommended {
            recommended,
            refreshing,
        } => (recommended, refreshing),
        _ => {
            return Err(CoreError::internal(
                "ListRecommended answered something else",
            ));
        }
    };
    Ok(Recommended {
        scope: r.scope,
        state: r.state,
        counts: Counts {
            all: r.counts.all,
            lists: r.counts.on_list,
            library: r.counts.in_library,
        },
        shows: r
            .shows
            .into_iter()
            .map(|s| Tile {
                anilist: s.anilist_id,
                series: s.owned.unwrap_or(0),
                title: s.title,
                poster: s.poster,
                score: s.average_score,
                episodes: s.episodes,
                format: s.format,
                year: s.year,
                listed: s.list_status.is_some(),
                forecast: Some(s.forecast),
                url: s.site_url,
                ..Tile::default()
            })
            .collect(),
        ranked: r.fitted_at.map_or(0, secs),
        ranking: refreshing.is_some(),
    })
}

fn preferences(core: &Core) -> Result<Preferences, CoreError> {
    match core.call(Call::GetPreferences)? {
        Reply::Preferences { preferences } => Ok(preferences),
        _ => Err(CoreError::internal(
            "GetPreferences answered something else",
        )),
    }
}

// Search -----------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct SearchAsk {
    pub query: String,
}

#[derive(Debug, Serialize)]
pub struct Found {
    pub shows: Vec<Tile>,
}

/// How many hits a search shows: a phone's screen or two.
const HITS: u32 = 24;

/// AniList's hits for a name, each marked with the library series that holds it. Goes to
/// AniList through the rate limiter, so the page asks it off the main thread and only once
/// the person stops typing.
pub fn search(core: &Core, ask: SearchAsk) -> Result<Found, CoreError> {
    let query = ask.query.trim();
    if query.is_empty() {
        return Ok(Found { shows: Vec::new() });
    }
    let (shows, posters) = match core.call(Call::PhoneFindShows {
        query: query.to_string(),
        limit: HITS,
    })? {
        Reply::PhoneShows { shows, posters } => (shows, posters),
        _ => {
            return Err(CoreError::internal(
                "PhoneFindShows answered something else",
            ));
        }
    };
    let held = held(core)?;
    Ok(Found {
        shows: shows
            .into_iter()
            .zip(posters.into_iter().chain(std::iter::repeat(String::new())))
            .map(|(s, p)| Tile {
                anilist: s.id,
                series: held.get(&s.id).map_or(0, |h| h.0),
                listed: held.get(&s.id).is_some_and(|h| h.1),
                title: s.title,
                poster: Some(p).filter(|p| !p.is_empty()),
                episodes: s.episodes,
                format: s.format,
                year: s.year.map(|y| y as i32),
                ..Tile::default()
            })
            .collect(),
    })
}

/// Which library series holds each AniList show, and whether it is on a tracker's list.
fn held(core: &Core) -> Result<HashMap<u64, (u64, bool)>, CoreError> {
    let series = match core.call(Call::ListLibrary {
        tab: Tab::All,
        query: String::new(),
        sort: Sort::Alpha,
        direction: Direction::Asc,
        reveal_hidden: false,
    })? {
        Reply::Library { series, .. } => series,
        _ => return Err(CoreError::internal("ListLibrary answered something else")),
    };
    Ok(series
        .into_iter()
        .filter_map(|c| {
            let listed = c.list_status.is_some();
            c.match_info
                .and_then(|m| m.anilist_id)
                .map(|a| (a, (c.id, listed)))
        })
        .collect())
}

// Your lists ------------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ListsAsk {
    /// Unix seconds, for a test; now when left out.
    pub now: Option<i64>,
}

/// The parts the desktop cuts the lists into, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// On the library and on air, the soonest first.
    Airing,
    /// On the library, finished airing, with episodes left.
    Waiting,
    /// On the library and seen to the end.
    Done,
    /// Watching on AniList, but not in the library.
    Away,
    /// On Planning, the shows on disk first.
    Planning,
}

#[derive(Debug, Serialize)]
pub struct Shelf {
    pub part: Part,
    pub shows: Vec<Entry>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Entry {
    pub anilist: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub series: u64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    pub progress: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Next>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The latin title Get episodes searches by, when the page shows another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Lists {
    pub connected: bool,
    pub shelves: Vec<Shelf>,
    /// The watching list did not read; Planning still shows, off its own cache.
    #[serde(skip_serializing_if = "no")]
    pub failed: bool,
    #[serde(skip_serializing_if = "no")]
    pub planning_failed: bool,
    /// When AniList was last read, or 0.
    pub read: i64,
    pub reading: bool,
}

/// The AniList lists, off the cache the watching refresh fills, so they show at once and offline.
pub fn lists(core: &Core, ask: ListsAsk) -> Result<Lists, CoreError> {
    let connected = match core.call(Call::GetTrackers)? {
        Reply::Trackers { state } => state.anilist.connected,
        _ => return Err(CoreError::internal("GetTrackers answered something else")),
    };
    let mut out = Lists {
        connected,
        shelves: Vec::new(),
        failed: false,
        planning_failed: false,
        read: 0,
        reading: false,
    };
    if !connected {
        return Ok(out);
    }
    let now = ask
        .now
        .unwrap_or_else(|| secs(std::time::SystemTime::now()));
    match core.call(Call::ListWatching) {
        Ok(Reply::Watching { list, refreshing }) => {
            out.read = list.fetched_at.map_or(0, secs);
            out.reading = refreshing.is_some();
            out.shelves = cut(list.entries, now);
        }
        _ => out.failed = true,
    }
    match core.call(Call::ListPlanning) {
        Ok(Reply::Planning { list }) => {
            let (mut here, away): (Vec<_>, Vec<_>) =
                list.entries.into_iter().partition(|e| e.owned.is_some());
            here.extend(away);
            if !here.is_empty() {
                out.shelves.push(Shelf {
                    part: Part::Planning,
                    shows: here.into_iter().map(entry).collect(),
                });
            }
        }
        _ => out.planning_failed = true,
    }
    Ok(out)
}

/// Watching cut as the desktop cuts it: every entry the library lacks is away; of the rest, one
/// with an episode still to air is airing, one seen to its last episode done, the rest waiting.
fn cut(entries: Vec<WatchingEntry>, now: i64) -> Vec<Shelf> {
    let mut parts: [Vec<WatchingEntry>; 4] = Default::default();
    for e in entries {
        let airs = e.next_airing.as_ref().is_some_and(|a| secs(a.at) > now);
        let i = if e.owned.is_none() {
            3
        } else if airs {
            0
        } else if e.total.is_some_and(|t| t > 0 && e.progress >= t) {
            2
        } else {
            1
        };
        parts[i].push(e);
    }
    parts[0].sort_by_key(|e| e.next_airing.as_ref().map_or(i64::MAX, |a| secs(a.at)));
    [Part::Airing, Part::Waiting, Part::Done, Part::Away]
        .into_iter()
        .zip(parts)
        .filter(|(_, shows)| !shows.is_empty())
        .map(|(part, shows)| Shelf {
            part,
            shows: shows.into_iter().map(entry).collect(),
        })
        .collect()
}

fn entry(e: WatchingEntry) -> Entry {
    let search = e
        .romaji
        .clone()
        .or_else(|| e.english.clone())
        .filter(|t| *t != e.title);
    Entry {
        anilist: e.anilist_id,
        series: e.owned.unwrap_or(0),
        poster: e.poster,
        progress: e.progress,
        total: e.total,
        next: e.next_airing.map(|a| Next {
            episode: a.episode,
            at: secs(a.at),
        }),
        url: e.site_url,
        search,
        title: e.title,
    }
}

#[derive(Debug, Deserialize)]
pub struct NextAsk {
    pub series: u64,
}

#[derive(Debug, Serialize)]
pub struct NextFile {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<u64>,
}

/// The file Play next plays: the series' own next up, as the desktop plays it, so a library
/// folder with several seasons or progress AniList has not caught up with plays the right one.
pub fn next(core: &Core, ask: NextAsk) -> Result<NextFile, CoreError> {
    match core.call(Call::GetSeries { series: ask.series })? {
        Reply::SeriesDetail { detail } => Ok(NextFile {
            file: detail.next_up,
        }),
        _ => Err(CoreError::internal("GetSeries answered something else")),
    }
}

// Stats ------------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct StatsAsk {
    #[serde(default)]
    pub year: Option<i32>,
    pub utc_offset: i32,
    /// The thirteen local midnights that open each month of the year and the next January.
    #[serde(default)]
    pub month_starts: Vec<i64>,
    /// Unix seconds, for a test; now when left out.
    #[serde(default)]
    pub now: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Year {
    #[serde(flatten)]
    pub stats: Stats,
    /// The years to pick from, newest first: this one, the one shown, and every year with any
    /// watching.
    pub choices: Vec<i32>,
    /// The month with the most minutes, 0 for January, None for a year with none.
    pub busiest: Option<usize>,
}

/// A year of watching added up, off the history on this phone and on the computers it reads
/// that answer (#1919).
pub fn stats(core: &Core, ask: StatsAsk) -> Result<Year, CoreError> {
    let stats = match core.call(Call::GetStats {
        year: ask.year,
        utc_offset: ask.utc_offset,
        month_starts: ask.month_starts,
    })? {
        Reply::Stats { stats } => stats,
        _ => return Err(CoreError::internal("GetStats answered something else")),
    };
    let (this, _) = quarter(
        ask.now
            .unwrap_or_else(|| secs(std::time::SystemTime::now()))
            + i64::from(ask.utc_offset),
    );
    let mut choices = stats.years.clone();
    choices.extend([this, stats.year]);
    choices.sort_unstable_by(|a, b| b.cmp(a));
    choices.dedup();
    // The first of the most, as the desktop picks it
    let busiest = stats
        .months
        .iter()
        .enumerate()
        .fold(None, |best: Option<(usize, u64)>, (i, m)| match best {
            Some((_, n)) if n >= m.minutes => best,
            _ if m.minutes > 0 => Some((i, m.minutes)),
            _ => best,
        })
        .map(|(i, _)| i);
    Ok(Year {
        stats,
        choices,
        busiest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn show(id: u64, title: &str) -> AiringShow {
        AiringShow {
            anilist_id: id,
            mal_id: None,
            title: title.into(),
            romaji: None,
            english: None,
            native: None,
            poster: None,
            banner: None,
            format: None,
            episodes: None,
            average_score: None,
            trending: None,
            favourites: None,
            duration: None,
            start_date: None,
            site_url: None,
            next_airing: None,
            latest: None,
            owned: None,
            list_status: None,
        }
    }

    fn sorted(list: &[AiringShow], o: Order, rising: bool) -> Vec<u64> {
        let mut v: Vec<(usize, &AiringShow)> = list.iter().enumerate().collect();
        order(&mut v, o, rising);
        v.iter().map(|(_, s)| s.anilist_id).collect()
    }

    #[test]
    fn a_show_without_the_value_sorts_last_either_way() {
        let mut a = show(1, "Brass Lantern");
        a.average_score = Some(70);
        let b = show(2, "Copper Field");
        let mut c = show(3, "amber Hour");
        c.average_score = Some(90);
        let mut d = show(4, "Dune Kites");
        d.average_score = Some(70);
        let list = [a, b, c, d];
        assert_eq!(sorted(&list, Order::Score, false), vec![3, 1, 4, 2]);
        assert_eq!(sorted(&list, Order::Score, true), vec![1, 4, 3, 2]);
        assert_eq!(sorted(&list, Order::Popular, true), vec![1, 2, 3, 4]);
        assert_eq!(sorted(&list, Order::Popular, false), vec![4, 3, 2, 1]);
        // Case does not split the alphabet
        assert_eq!(sorted(&list, Order::Title, true), vec![3, 1, 2, 4]);
    }

    #[test]
    fn aired_reads_the_latest_then_the_next_then_the_count() {
        let mut a = show(1, "One");
        a.latest = Some(anibeam_core::AiredEpisode {
            anilist_id: 1,
            title: "One".into(),
            episode: 7,
            at: UNIX_EPOCH,
        });
        let mut b = show(2, "Two");
        b.next_airing = Some(anibeam_core::Airing {
            episode: 10,
            at: UNIX_EPOCH + Duration::from_secs(5),
            season: None,
            predicted: false,
            through: None,
        });
        let mut c = show(3, "Three");
        c.episodes = Some(3);
        let list = [a, b, c, show(4, "Four")];
        assert_eq!(sorted(&list, Order::Aired, false), vec![2, 1, 3, 4]);
    }

    #[test]
    fn seasons_step_across_years_and_stop_at_the_ends() {
        // 2026-12-24: the fall quarter
        let now = 1_798_070_400;
        assert_eq!(quarter(now), (2026, 3));
        assert_eq!(quarter(0), (1970, 0));
        assert_eq!(step(SeasonPick::Now, 1, now), Some(SeasonPick::Next));
        assert_eq!(
            step(SeasonPick::Now, -1, now),
            Some(SeasonPick::Season {
                name: SeasonName::Summer,
                year: 2026
            })
        );
        assert_eq!(
            step(SeasonPick::Next, 1, now),
            Some(SeasonPick::Season {
                name: SeasonName::Spring,
                year: 2027
            })
        );
        let last = SeasonPick::Season {
            name: SeasonName::Fall,
            year: 2027,
        };
        assert_eq!(step(last, 1, now), None);
        let first = SeasonPick::Season {
            name: SeasonName::Winter,
            year: 1940,
        };
        assert_eq!(step(first, -1, now), None);
    }

    fn watching(
        id: u64,
        owned: bool,
        progress: u32,
        total: Option<u32>,
        airs: Option<i64>,
    ) -> WatchingEntry {
        WatchingEntry {
            anilist_id: id,
            title: format!("Show {id}"),
            romaji: None,
            english: None,
            native: None,
            poster: None,
            progress,
            total,
            updated_at: UNIX_EPOCH,
            owned: owned.then_some(id * 10),
            repeating: false,
            site_url: None,
            next_airing: airs.map(|at| anibeam_core::Airing {
                episode: progress + 1,
                at: UNIX_EPOCH + Duration::from_secs(at as u64),
                season: None,
                predicted: false,
                through: None,
            }),
            score: None,
        }
    }

    #[test]
    fn watching_is_cut_as_the_desktop_cuts_it() {
        let now = 1_000;
        let shelves = cut(
            vec![
                watching(1, true, 3, Some(12), Some(5_000)),
                watching(2, true, 12, Some(12), None),
                watching(3, false, 1, None, Some(2_000)),
                watching(4, true, 2, Some(12), Some(500)),
                watching(5, true, 4, Some(12), Some(1_500)),
                watching(6, true, 4, None, None),
                watching(7, true, 0, Some(0), None),
            ],
            now,
        );
        let got: Vec<(Part, Vec<u64>)> = shelves
            .iter()
            .map(|s| (s.part, s.shows.iter().map(|e| e.anilist).collect()))
            .collect();
        assert_eq!(
            got,
            vec![
                (Part::Airing, vec![5, 1]),
                // An episode that already aired is waiting, and so is a run of unknown length
                // A total of 0 is no total, as the desktop reads it
                (Part::Waiting, vec![4, 6, 7]),
                (Part::Done, vec![2]),
                (Part::Away, vec![3]),
            ]
        );
        assert_eq!(shelves[0].shows[0].series, 50);
        assert_eq!(shelves[3].shows[0].series, 0);
    }

    #[test]
    fn get_episodes_searches_by_the_latin_title() {
        let mut e = watching(1, true, 0, None, None);
        e.romaji = Some("Show 1".into());
        e.english = Some("The First Show".into());
        assert_eq!(entry(e.clone()).search, None);
        e.romaji = None;
        assert_eq!(entry(e).search.as_deref(), Some("The First Show"));
    }

    #[test]
    fn an_empty_core_reads_every_page() {
        let dir = std::env::temp_dir().join(format!("anibeam-discover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let core = crate::open::core(&dir).unwrap();
        let a = airing(&core, AiringAsk::default()).unwrap();
        assert!(a.shows.is_empty());
        assert_eq!(a.season, SeasonPick::Now);
        assert_eq!(a.later, Some(SeasonPick::Next));
        let r = recommended(&core, RecommendedAsk::default()).unwrap();
        assert!(r.shows.is_empty());
        let r = recommended(
            &core,
            RecommendedAsk {
                scope: Some(RecommendedScope::OnList),
            },
        )
        .unwrap();
        assert_eq!(r.scope, RecommendedScope::OnList);
        // The scope is kept for the next read
        let r = recommended(&core, RecommendedAsk::default()).unwrap();
        assert_eq!(r.scope, RecommendedScope::OnList);
        let found = search(&core, SearchAsk { query: "  ".into() }).unwrap();
        assert!(found.shows.is_empty());
        let l = lists(&core, ListsAsk::default()).unwrap();
        assert!(!l.connected && l.shelves.is_empty());
        let y = stats(
            &core,
            StatsAsk {
                year: Some(2026),
                utc_offset: 0,
                month_starts: Vec::new(),
                now: Some(1_798_070_400),
            },
        )
        .unwrap();
        assert_eq!(y.choices, vec![2026]);
        assert_eq!(y.busiest, None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
