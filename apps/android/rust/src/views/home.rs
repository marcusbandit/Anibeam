//! Home: everything there is to watch, wherever it lives, in one read. The same rows and
//! rules as the desktop's Home (`apps/desktop/src/home_view.rs` and `HomePage.qml`): the
//! series to go on with, what aired lately and what airs this week, what was added, what
//! is recommended, what was never started, and what is on hold. Each row names its series
//! by id; every card the page draws crosses once.

use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use anibeam_core::library::overlay::REMOTE;
use anibeam_core::{
    Call, Core, CoreError, Direction, Episode, FeedCard, FeedReason, FeedSort, Holder, ListStatus,
    Preferences, RecommendedScope, Reply, SeriesCard, Sort, Tab, WatchedState,
};
use serde::{Deserialize, Serialize};

use super::card::{Card, secs};

/// How many series Continue holds, and how many are read to find them: one with nothing to
/// go on with takes no place.
const SHOWN: usize = 16;
const READ: usize = 32;
/// How far back an aired episode still counts as recent, and how far ahead the week runs.
const RECENT: i64 = 48 * 3600;
const WEEK: i64 = 7 * 86400;
/// How long a series counts as recently added.
const ADDED: i64 = 14 * 86400;
/// How many of a row cross: more than a phone scrolls sideways through.
const ROW: usize = 24;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Ask {
    /// Unix seconds, for a test; now when left out.
    now: Option<i64>,
    /// The Recommended row's scope, kept in the preferences when it is a new one.
    scope: Option<RecommendedScope>,
    /// The feed's sort, kept in the preferences the desktop reads when it is a new one.
    feed: Option<FeedSort>,
}

#[derive(Debug, Default, Serialize)]
pub struct Home {
    /// Every card a row names, once.
    cards: Vec<Card>,
    /// Continue, in its order: the first is the hero, what Play plays.
    go: Vec<Go>,
    /// Episodes out in the last two days and not seen, newest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    aired: Vec<Drop>,
    /// Episodes due this week, soonest first; one past its guessed time first of all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    soon: Vec<Drop>,
    /// Series on air with no date known for what comes next, as the desktop's No date yet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    later: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    added: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    recommended: Vec<Rec>,
    /// Whether Recommended was read, so a scope with nothing left keeps its row and the way back.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    recs: bool,
    scope: RecommendedScope,
    /// Never started, best rated first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    fresh: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hold: Vec<u64>,
    /// The desktop's Feed: the shows with files as the core sorts them, up to a row of each part.
    #[serde(skip_serializing_if = "Option::is_none")]
    feed: Option<Feed>,
    computers: Computers,
    /// Nothing anywhere: no series here, none on a computer, none hidden.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    empty: bool,
}

/// An episode to go on with.
#[derive(Debug, Serialize)]
pub struct Go {
    /// The series.
    id: u64,
    /// The file Play opens.
    file: u64,
    number: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    season: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// Stopped short: how far in, 0 to 1, and the minutes left.
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    left: Option<u32>,
    /// The widest picture there is of the show: backdrop, else banner.
    #[serde(skip_serializing_if = "Option::is_none")]
    art: Option<String>,
    /// The episode's own picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    still: Option<String>,
    /// The show's clear logo, drawn in place of its title where the person wants logos.
    #[serde(skip_serializing_if = "Option::is_none")]
    logo: Option<String>,
    /// The first paragraph of the show's synopsis.
    #[serde(skip_serializing_if = "Option::is_none")]
    synopsis: Option<String>,
    /// The computer it plays from, said only where it matters: the places hold different
    /// episodes and this one is not on the phone.
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
}

/// Whether a show's logo stands in for its title: the person's pick for the show, else the
/// setting, as on its page.
fn shows_logo(choice: Option<bool>, setting: bool) -> bool {
    choice.unwrap_or(setting)
}

/// A synopsis's first paragraph, as the desktop's hero shows it; None when there is none.
fn first_paragraph(text: &str) -> Option<String> {
    // Up to the first blank line, as the desktop splits on /\n\s*\n/
    let lines: Vec<&str> = text
        .lines()
        .skip_while(|l| l.trim().is_empty())
        .take_while(|l| !l.trim().is_empty())
        .collect();
    let first = lines.join("\n");
    let first = first.trim();
    (!first.is_empty()).then(|| first.chars().take(400).collect())
}

/// One episode on the week, or several out at once.
#[derive(Debug, Clone, Serialize)]
pub struct Drop {
    id: u64,
    episode: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    through: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    season: Option<u32>,
    at: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    guess: bool,
    state: DropState,
    /// Episodes there to watch past the tracker's progress; aired drops only.
    #[serde(skip_serializing_if = "Option::is_none")]
    to_watch: Option<u32>,
}

/// Where an episode stands: not out yet, out and here, being written, out and not here,
/// or guessed and past its time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DropState {
    Future,
    Here,
    Downloading,
    Late,
    Overdue,
}

/// A recommended show: one in the library opens its series, any other its listing.
#[derive(Debug, Serialize)]
pub struct Rec {
    anilist: u64,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    poster: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    owned: Option<u64>,
    /// The share of the person's rated shows it is guessed to beat, 0 to 100.
    forecast: u32,
}

/// The feed, sorted by the core (`ListFeed`) and cut as the desktop and the Slint app cut it:
/// Recently released is this week's over the earlier ones, Coming soon the scheduled ones
/// over everything else.
#[derive(Debug, Serialize)]
pub struct Feed {
    sort: FeedSort,
    shelves: Vec<Shelf>,
}

/// One part of the feed, under its title's message id.
#[derive(Debug, Serialize)]
pub struct Shelf {
    part: &'static str,
    items: Vec<FeedItem>,
}

/// Why a show is where it is on the feed.
#[derive(Debug, Serialize)]
pub struct FeedItem {
    id: u64,
    kind: FeedKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    episode: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    season: Option<u32>,
    #[serde(skip_serializing_if = "is_zero")]
    at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedKind {
    Aired,
    Downloaded,
    Scheduled,
    None,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

fn item(c: &FeedCard) -> FeedItem {
    let (kind, episode, season, at) = match &c.reason {
        FeedReason::Aired { episode, at } => (FeedKind::Aired, Some(*episode), None, secs(*at)),
        FeedReason::Downloaded { at } => (FeedKind::Downloaded, None, None, secs(*at)),
        FeedReason::Scheduled {
            episode,
            at,
            season,
        } => (FeedKind::Scheduled, Some(*episode), *season, secs(*at)),
        FeedReason::None => (FeedKind::None, None, None, 0),
    };
    FeedItem {
        id: c.series.id,
        kind,
        episode,
        season,
        at,
    }
}

/// When a feed card's reason happened, or happens: what its part sorts on.
fn instant(c: &FeedCard) -> i64 {
    match &c.reason {
        FeedReason::Aired { at, .. }
        | FeedReason::Downloaded { at }
        | FeedReason::Scheduled { at, .. } => secs(*at),
        FeedReason::None => 0,
    }
}

/// A computer's series on the feed, by the core's rules for the phone's own (`releases::feed`)
/// read off its card: the latest episode out this week that it holds, else its newest file,
/// with nothing held no place at all. Coming soon puts a dated next episode first.
fn remote_entry(c: &SeriesCard, sort: FeedSort, now: i64) -> Option<FeedCard> {
    if c.hidden || c.missing || c.episodes_on_disk == 0 {
        return None;
    }
    let downloaded = c.downloaded_at.map(|at| FeedReason::Downloaded { at });
    let aired = (!c.film)
        .then(|| {
            c.week_airings
                .iter()
                .filter(|w| w.here && secs(w.at) <= now)
                .max_by_key(|w| secs(w.at))
        })
        .flatten()
        .map(|w| FeedReason::Aired {
            episode: w.through.unwrap_or(w.episode),
            at: w.at,
        });
    let recent = aired.or(downloaded)?;
    let reason = match (sort, &c.next_airing) {
        (FeedSort::Upcoming, Some(n)) if secs(n.at) > now => FeedReason::Scheduled {
            episode: n.episode,
            at: n.at,
            season: n.season,
        },
        _ => recent,
    };
    Some(FeedCard {
        series: c.clone(),
        reason,
        highest_on_disk: c.episodes_here.last().map(|e| f64::from(*e)),
    })
}

/// The phone's feed and the computers' series as one, in the feed's order: newest first, or
/// the scheduled soonest first and the rest newest first. A show the phone holds itself is
/// listed once, as the phone's.
fn collective(
    local: Vec<FeedCard>,
    series: &[SeriesCard],
    sort: FeedSort,
    now: i64,
) -> Vec<FeedCard> {
    let held: HashSet<u64> = local
        .iter()
        .filter_map(|c| c.series.match_info.as_ref().and_then(|m| m.anilist_id))
        .collect();
    let mut cards = local;
    cards.extend(
        series
            .iter()
            .filter(|c| c.id >= REMOTE)
            .filter(|c| {
                c.match_info
                    .as_ref()
                    .and_then(|m| m.anilist_id)
                    .is_none_or(|a| !held.contains(&a))
            })
            .filter_map(|c| remote_entry(c, sort, now)),
    );
    let scheduled = |c: &FeedCard| matches!(c.reason, FeedReason::Scheduled { .. });
    cards.sort_by(|a, b| {
        match sort {
            FeedSort::Upcoming if scheduled(a) && scheduled(b) => instant(a).cmp(&instant(b)),
            FeedSort::Upcoming if scheduled(a) != scheduled(b) => scheduled(b).cmp(&scheduled(a)),
            _ => instant(b).cmp(&instant(a)),
        }
        .then_with(|| a.series.id.cmp(&b.series.id))
    });
    cards
}

/// The feed's cards cut into its two parts, each cut to a row's length; an empty part goes.
fn cut(cards: &[FeedCard], sort: FeedSort, now: i64) -> Vec<Shelf> {
    let items: Vec<FeedItem> = cards.iter().map(item).collect();
    let fresh = |i: &FeedItem| {
        matches!(i.kind, FeedKind::Aired | FeedKind::Downloaded) && i.at > 0 && now - i.at <= WEEK
    };
    let (first, rest): (Vec<FeedItem>, Vec<FeedItem>) = match sort {
        FeedSort::Recent => items.into_iter().partition(fresh),
        FeedSort::Upcoming => items
            .into_iter()
            .partition(|i| i.kind == FeedKind::Scheduled),
    };
    let names = match sort {
        FeedSort::Recent => ["feed-this-week", "feed-earlier"],
        FeedSort::Upcoming => ["feed-coming-soon", "feed-everything-else"],
    };
    names
        .into_iter()
        .zip([first, rest])
        .filter(|(_, items)| !items.is_empty())
        .map(|(part, mut items)| {
            items.truncate(ROW);
            Shelf { part, items }
        })
        .collect()
}

/// The computers this phone reads, as far as Home needs them.
#[derive(Debug, Default, Serialize)]
pub struct Computers {
    /// Any computer is known.
    any: bool,
    /// Known computers that did not answer, by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    away: Vec<String>,
}

pub fn read(core: &Core, ask: Ask) -> Result<Home, CoreError> {
    let now = ask.now.unwrap_or_else(|| secs(SystemTime::now()));
    let Reply::Library {
        series,
        airing,
        counts,
        rewatching,
    } = core.call(Call::ListLibrary {
        tab: Tab::All,
        query: String::new(),
        sort: Sort::LastViewed,
        direction: Direction::Desc,
        reveal_hidden: false,
    })?
    else {
        return Err(CoreError::internal("ListLibrary answered something else"));
    };
    let mut home = Home {
        empty: counts.all == 0 && counts.watched == 0 && counts.hidden == 0,
        computers: computers(core, &series),
        ..Home::default()
    };

    // A scope or a sort picked here is kept where the desktop reads it, in one write below;
    // the logo setting is read first, for the hero
    let mut prefs = preferences(core)?;
    let mut go = Vec::new();
    for card in started(&series, &rewatching).into_iter().take(READ) {
        if go.len() == SHOWN {
            break;
        }
        let Ok(Reply::SeriesDetail { detail }) = core.call(Call::GetSeries { series: card.id })
        else {
            continue;
        };
        if let Some((e, partial)) = to_play(&detail.episodes, detail.next_up, card.rewatching) {
            let resume = e.resume.as_ref().filter(|_| partial);
            go.push(Go {
                id: card.id,
                file: e.file,
                number: e.number,
                season: e.season,
                title: e.title.clone(),
                at: resume.map(|r| (r.position / r.duration).clamp(0.0, 1.0) as f32),
                left: resume.map(|r| ((r.duration - r.position).max(0.0) / 60.0).ceil() as u32),
                art: detail.backdrop.clone().or_else(|| detail.banner.clone()),
                still: e.still.clone().or_else(|| e.frame.clone()),
                // The show's own pick wins over the setting, as on its page
                logo: detail
                    .logo
                    .clone()
                    .filter(|_| shows_logo(detail.logo_choice, prefs.series_logos)),
                synopsis: first_paragraph(&detail.synopsis),
                from: from(card, e),
            });
        }
    }
    let going: HashSet<u64> = go.iter().map(|g| g.id).collect();
    home.go = go;

    let (aired, soon) = week(&airing, now);
    home.aired = aired;
    home.soon = soon;
    home.later = dateless(&airing);

    let live = |c: &&SeriesCard| {
        !going.contains(&c.id)
            && !matches!(
                c.list_status,
                Some(ListStatus::Dropped | ListStatus::Paused)
            )
    };
    let mut added: Vec<&SeriesCard> = series
        .iter()
        .filter(live)
        .filter(|c| secs(c.added_at) >= now - ADDED && c.episodes_on_disk > 0)
        .collect();
    added.sort_by_key(|c| std::cmp::Reverse((secs(c.added_at), c.downloaded_at.map_or(0, secs))));
    added.truncate(ROW);
    let shown: HashSet<u64> = added.iter().map(|c| c.id).collect();
    home.added = added.iter().map(|c| c.id).collect();

    let mut fresh: Vec<&SeriesCard> = series
        .iter()
        .filter(live)
        .filter(|c| {
            !shown.contains(&c.id)
                && c.last_viewed_at.is_none()
                && c.watched.unwrap_or(0) == 0
                && c.episodes_on_disk > 0
        })
        .collect();
    fresh.sort_by(|a, b| {
        b.community_score
            .unwrap_or(0.0)
            .total_cmp(&a.community_score.unwrap_or(0.0))
    });
    fresh.truncate(ROW);
    home.fresh = fresh.iter().map(|c| c.id).collect();

    let mut hold: Vec<&SeriesCard> = series
        .iter()
        .filter(|c| c.list_status == Some(ListStatus::Paused))
        .collect();
    hold.sort_by_key(|c| {
        let touched = c
            .last_viewed_at
            .map_or(0, secs)
            .max(secs(c.latest_activity_at));
        std::cmp::Reverse((to_watch(c).is_some_and(|n| n > 0), touched))
    });
    hold.truncate(ROW);
    home.hold = hold.iter().map(|c| c.id).collect();

    let mut changed = false;
    if let Some(scope) = ask.scope.filter(|s| *s != prefs.home_recommended) {
        prefs.home_recommended = scope;
        changed = true;
    }
    if let Some(sort) = ask.feed.filter(|s| *s != prefs.feed_sort) {
        prefs.feed_sort = sort;
        changed = true;
    }
    if changed {
        core.call(Call::SetPreferences {
            preferences: prefs.clone(),
        })?;
    }
    home.scope = prefs.home_recommended;
    let mut fed: Vec<SeriesCard> = Vec::new();
    // The core's feed reads this phone's series; the computers' join it on the same reasons
    let local = match core.call(Call::ListFeed {
        sort: prefs.feed_sort,
    }) {
        Ok(Reply::Feed { cards }) => cards,
        _ => Vec::new(),
    };
    {
        let cards = collective(local, &series, prefs.feed_sort, now);
        let shelves = cut(&cards, prefs.feed_sort, now);
        let named: HashSet<u64> = shelves
            .iter()
            .flat_map(|s| s.items.iter().map(|i| i.id))
            .collect();
        fed = cards
            .into_iter()
            .map(|c| c.series)
            .filter(|c| named.contains(&c.id))
            .collect();
        // An empty feed has nothing to sort, so its sort stays off the page too
        if !shelves.is_empty() {
            home.feed = Some(Feed {
                sort: prefs.feed_sort,
                shelves,
            });
        }
    }
    if prefs.browse_show_recommended
        && let Ok(Reply::Recommended { recommended, .. }) =
            core.call(Call::ListRecommended { scope: home.scope })
    {
        home.recs = true;
        home.recommended = recommended
            .shows
            .into_iter()
            .take(ROW)
            .map(|s| Rec {
                anilist: s.anilist_id,
                title: s.title,
                poster: s.poster,
                owned: s.owned,
                forecast: s.forecast,
            })
            .collect();
    }

    // Every card a row names, once, from wherever it was found
    let mut wanted: Vec<u64> = home.go.iter().map(|g| g.id).collect();
    wanted.extend(home.aired.iter().chain(&home.soon).map(|d| d.id));
    wanted.extend(
        home.added
            .iter()
            .chain(&home.fresh)
            .chain(&home.hold)
            .chain(&home.later),
    );
    if let Some(feed) = &home.feed {
        wanted.extend(
            feed.shelves
                .iter()
                .flat_map(|s| s.items.iter().map(|i| i.id)),
        );
    }
    let mut by_id: HashMap<u64, SeriesCard> = HashMap::new();
    for c in fed
        .into_iter()
        .chain(rewatching)
        .chain(airing)
        .chain(series)
    {
        by_id.insert(c.id, c);
    }
    let mut seen = HashSet::new();
    home.cards = wanted
        .into_iter()
        .filter(|id| seen.insert(*id))
        .filter_map(|id| by_id.remove(&id))
        .map(Card::from)
        .collect();
    Ok(home)
}

fn preferences(core: &Core) -> Result<Preferences, CoreError> {
    match core.call(Call::GetPreferences)? {
        Reply::Preferences { preferences } => Ok(preferences),
        _ => Err(CoreError::internal(
            "GetPreferences answered something else",
        )),
    }
}

/// The computers this phone knows: the ones saved on it and how their last read went, or
/// on a desktop the ones its tailnet lists. One that was asked and did not answer is away;
/// one that only wants pairing is not, its own page says so.
fn computers(core: &Core, series: &[SeriesCard]) -> Computers {
    let saved = core.host_computers();
    let away = saved
        .iter()
        .filter(|s| s.checked_at > 0 && !s.online && !s.pair_first)
        .map(|s| {
            if s.name.is_empty() {
                s.address.clone()
            } else {
                s.name.clone()
            }
        })
        .collect();
    let found = || {
        series
            .iter()
            .any(|c| c.places.iter().any(|p| p.holder == Holder::Host))
    };
    // Asked only when nothing else says there is one
    let listed = || matches!(core.call(Call::ListTargets), Ok(Reply::Targets { hosts }) if !hosts.is_empty());
    Computers {
        any: !saved.is_empty() || found() || listed(),
        away,
    }
}

/// The computer an episode plays from, when that is worth saying: only a computer holds
/// it, and the series' places do not all hold the same episodes.
fn from(card: &SeriesCard, e: &Episode) -> Option<String> {
    if card.places.len() < 2 || e.places.iter().any(|p| p.holder == Holder::Here) {
        return None;
    }
    let first = card.places[0].episodes;
    if card.places.iter().all(|p| p.episodes == first) {
        return None;
    }
    e.places
        .iter()
        .find(|p| p.holder == Holder::Host)
        .map(|p| p.device.clone())
}

/// The series to go on with, in Continue's order, as the desktop picks them
/// (`home_view::started`).
fn started<'a>(series: &'a [SeriesCard], rewatching: &'a [SeriesCard]) -> Vec<&'a SeriesCard> {
    let on_shelf: HashSet<u64> = series.iter().map(|c| c.id).collect();
    let mut out: Vec<&SeriesCard> = series
        .iter()
        .chain(rewatching.iter().filter(|c| !on_shelf.contains(&c.id)))
        .filter(|c| match c.list_status {
            Some(ListStatus::Completed) => c.rewatching,
            Some(ListStatus::Dropped | ListStatus::Paused) => false,
            Some(ListStatus::Repeating) => true,
            status => {
                c.last_viewed_at.is_some()
                    || c.previous_season_finished_at.is_some()
                    || (c.watched.unwrap_or(0) > 0 && status == Some(ListStatus::Watching))
            }
        })
        .collect();
    out.sort_by_key(|c| {
        let arrived = (c.watched_state == WatchedState::Behind).then_some(c.latest_activity_at);
        std::cmp::Reverse(
            c.last_viewed_at
                .max(c.previous_season_finished_at)
                .max(arrived),
        )
    });
    out
}

/// The episode to go on with: one stopped short of its end, else next up; never one a
/// torrent still writes (`home_view::to_play`).
fn to_play(episodes: &[Episode], next_up: Option<u64>, again: bool) -> Option<(&Episode, bool)> {
    let here = || episodes.iter().filter(|e| e.downloading.is_none());
    let partial = here().rfind(|e| {
        (!e.watched || again)
            && e.stopped_short
            && e.resume.as_ref().is_some_and(|r| r.duration > 0.0)
    });
    match partial {
        Some(e) => Some((e, true)),
        None => here()
            .rfind(|e| Some(e.file) == next_up)
            .map(|e| (e, false)),
    }
}

/// One drop as the week reads it.
struct Week {
    episode: u32,
    through: Option<u32>,
    season: Option<u32>,
    at: i64,
    guess: bool,
    here: bool,
}

/// The airing series with neither an episode this week nor a next one dated, in their order.
fn dateless(airing: &[SeriesCard]) -> Vec<u64> {
    airing
        .iter()
        .filter(|c| c.week_airings.is_empty() && c.next_airing.is_none())
        .map(|c| c.id)
        .take(ROW)
        .collect()
}

/// Recently aired and the week ahead, as the desktop's Coming up cuts them.
fn week(airing: &[SeriesCard], now: i64) -> (Vec<Drop>, Vec<Drop>) {
    let mut recent: HashMap<u64, Drop> = HashMap::new();
    let mut soon = Vec::new();
    for c in airing {
        let mut drops: Vec<Week> = c
            .week_airings
            .iter()
            .map(|w| Week {
                episode: w.episode,
                through: w.through,
                season: w.season,
                at: secs(w.at),
                guess: false,
                here: w.here,
            })
            .collect();
        if let Some(n) = &c.next_airing
            && !drops
                .iter()
                .any(|d| d.episode == n.episode && d.season.unwrap_or(1) == n.season.unwrap_or(1))
        {
            drops.push(Week {
                episode: n.episode,
                through: n.through,
                season: n.season,
                at: secs(n.at),
                guess: n.predicted,
                here: false,
            });
        }
        for d in drops {
            let state = state(c, &d, now);
            let drop = Drop {
                id: c.id,
                episode: d.episode,
                through: d.through,
                season: d.season,
                at: d.at,
                guess: d.guess,
                state,
                to_watch: None,
            };
            match state {
                DropState::Here | DropState::Downloading | DropState::Late => {
                    if d.at >= now - RECENT && !seen(c, &d) {
                        let newer = recent.get(&c.id).is_none_or(|p| d.at > p.at);
                        if newer {
                            recent.insert(
                                c.id,
                                Drop {
                                    to_watch: to_watch(c),
                                    ..drop
                                },
                            );
                        }
                    }
                }
                DropState::Overdue => {
                    if !seen(c, &d) {
                        soon.push(drop);
                    }
                }
                DropState::Future => {
                    if d.at < now + WEEK {
                        soon.push(drop);
                    }
                }
            }
        }
    }
    let mut aired: Vec<Drop> = recent.into_values().collect();
    aired.sort_by_key(|d| (std::cmp::Reverse(d.at), d.id));
    soon.sort_by_key(|d| (d.state != DropState::Overdue, d.at, d.id));
    aired.truncate(ROW);
    soon.truncate(ROW * 2);
    (aired, soon)
}

fn seen(c: &SeriesCard, d: &Week) -> bool {
    match c.watched {
        Some(w) => w >= d.through.unwrap_or(d.episode),
        None => c.watched_state == WatchedState::CaughtUp,
    }
}

fn state(c: &SeriesCard, d: &Week, now: i64) -> DropState {
    if d.at > now {
        return DropState::Future;
    }
    if d.here {
        return DropState::Here;
    }
    let last = d.through.unwrap_or(d.episode);
    if c.downloading
        .iter()
        .any(|x| x.number >= d.episode && x.number <= last)
    {
        return DropState::Downloading;
    }
    if d.guess {
        DropState::Overdue
    } else {
        DropState::Late
    }
}

/// The episodes on disk past the tracker's progress; None with no tracker entry.
fn to_watch(c: &SeriesCard) -> Option<u32> {
    let watched = c.watched?;
    let newest = c
        .code
        .as_deref()
        .and_then(|code| {
            let digits: String = code
                .chars()
                .rev()
                .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
                .collect();
            digits.chars().rev().collect::<String>().parse::<f64>().ok()
        })
        .unwrap_or(0.0);
    let past = (newest - f64::from(watched)).max(0.0) as u64;
    Some(c.episodes_on_disk.min(past) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_show_picked_for_logo_or_title_wins_over_the_setting() {
        assert!(shows_logo(Some(true), false));
        assert!(!shows_logo(Some(false), true));
        assert!(shows_logo(None, true));
        assert!(!shows_logo(None, false));
    }

    #[test]
    fn the_hero_keeps_a_synopsis_first_paragraph() {
        assert_eq!(first_paragraph(""), None);
        assert_eq!(first_paragraph("  \n "), None);
        assert_eq!(
            first_paragraph("A lighthouse keeper.\r\n\r\n(Source: somewhere)").as_deref(),
            Some("A lighthouse keeper.")
        );
        assert_eq!(first_paragraph("A.\n \nB.").as_deref(), Some("A."));
        assert_eq!(first_paragraph(&"a".repeat(900)).unwrap().len(), 400);
    }
    use crate::views::library::tests::{at, card};
    use serde_json::json;

    #[test]
    fn continue_holds_what_was_started_latest_first() {
        let shelf = [
            card(1, json!({})),
            card(2, json!({ "last_viewed_at": at(10) })),
            card(3, json!({ "previous_season_finished_at": at(30) })),
            card(4, json!({ "list_status": "Watching", "watched": 3 })),
            card(
                6,
                json!({ "last_viewed_at": at(90), "list_status": "Dropped" }),
            ),
            card(
                7,
                json!({ "last_viewed_at": at(90), "list_status": "Paused" }),
            ),
            card(
                9,
                json!({ "last_viewed_at": at(5), "watched_state": "Behind", "latest_activity_at": at(40) }),
            ),
        ];
        let again =
            json!({ "last_viewed_at": at(50), "list_status": "Completed", "rewatching": true });
        let ids: Vec<u64> = started(&shelf, &[card(11, again)])
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, [11, 9, 3, 2, 4]);
    }

    /// A phone that holds nothing still has a feed: the computers' series, on the reasons the
    /// core gives its own, and a show both hold listed once.
    #[test]
    fn the_feed_takes_in_the_computers() {
        let now = 1_000_000;
        let r = REMOTE;
        let series = [
            card(r + 1, json!({ "downloaded_at": at(now - 3 * 86400) })),
            card(
                r + 2,
                json!({ "downloaded_at": at(now - 9 * 86400), "week_airings": [
                    { "episode": 4, "at": at(now - 3600), "here": true },
                    { "episode": 5, "at": at(now + 3600), "here": false }
                ], "next_airing": { "episode": 5, "at": at(now + 3600) } }),
            ),
            // Nothing held on the computer
            card(
                r + 3,
                json!({ "episodes_on_disk": 0, "downloaded_at": at(now - 60) }),
            ),
            // The phone's own show, also on a computer
            card(
                r + 4,
                json!({ "downloaded_at": at(now - 30), "match_info": { "provider": "Anilist", "anilist_id": 77, "confirmed": true } }),
            ),
            // The phone's own, read through the core's feed
            card(9, json!({})),
        ];
        let local = vec![FeedCard {
            series: card(
                9,
                json!({ "match_info": { "provider": "Anilist", "anilist_id": 77, "confirmed": true } }),
            ),
            reason: FeedReason::Downloaded {
                at: when(now as i64 - 7200),
            },
            highest_on_disk: None,
        }];
        let recent = collective(local.clone(), &series, FeedSort::Recent, now as i64);
        let got: Vec<(u64, FeedKind)> =
            recent.iter().map(|c| (c.series.id, item(c).kind)).collect();
        assert_eq!(
            got,
            [
                (r + 2, FeedKind::Aired),
                (9, FeedKind::Downloaded),
                (r + 1, FeedKind::Downloaded),
            ]
        );
        assert!(collective(Vec::new(), &[], FeedSort::Recent, now as i64).is_empty());

        let soon = collective(local, &series, FeedSort::Upcoming, now as i64);
        let got: Vec<(u64, FeedKind)> = soon.iter().map(|c| (c.series.id, item(c).kind)).collect();
        assert_eq!(
            got,
            [
                (r + 2, FeedKind::Scheduled),
                (9, FeedKind::Downloaded),
                (r + 1, FeedKind::Downloaded),
            ]
        );
    }

    #[test]
    fn the_week_splits_into_aired_and_ahead() {
        let now = 1_000_000;
        let airing = [
            // Out an hour ago and here, two to watch past progress
            card(
                1,
                json!({ "watched": 3, "code": "EP 5", "week_airings": [
                    { "episode": 5, "at": at(now - 3600), "here": true }
                ] }),
            ),
            // Out, but seen already
            card(
                2,
                json!({ "watched": 5, "week_airings": [
                    { "episode": 5, "at": at(now - 3600), "here": true }
                ] }),
            ),
            // Tomorrow, and a guessed one past its time
            card(
                3,
                json!({ "next_airing": { "episode": 8, "at": at(now + 86400) } }),
            ),
            card(
                4,
                json!({ "watched": 1, "next_airing": { "episode": 2, "at": at(now - 60), "predicted": true } }),
            ),
            // Too far ahead
            card(
                5,
                json!({ "next_airing": { "episode": 1, "at": at(now + 9 * 86400) } }),
            ),
        ];
        let (aired, soon) = week(&airing, now as i64);
        assert_eq!(aired.len(), 1);
        assert_eq!((aired[0].id, aired[0].to_watch), (1, Some(2)));
        let ahead: Vec<(u64, DropState)> = soon.iter().map(|d| (d.id, d.state)).collect();
        assert_eq!(ahead, [(4, DropState::Overdue), (3, DropState::Future)]);
        // Every one of these has a date, this week or next
        assert!(dateless(&airing).is_empty());
    }

    #[test]
    fn a_series_with_no_date_waits_apart() {
        let airing = [
            card(1, json!({})),
            card(2, json!({ "next_airing": { "episode": 3, "at": at(500) } })),
            card(
                3,
                json!({ "week_airings": [{ "episode": 4, "at": at(400), "here": false }] }),
            ),
            card(4, json!({})),
        ];
        assert_eq!(dateless(&airing), [1, 4]);
    }

    fn fed(id: u64, reason: FeedReason) -> FeedCard {
        FeedCard {
            series: card(id, serde_json::json!({})),
            reason,
            highest_on_disk: None,
        }
    }

    fn when(secs: i64) -> SystemTime {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs as u64)
    }

    #[test]
    fn the_feed_is_cut_as_the_desktop_cuts_it() {
        let now = 100 * WEEK;
        let cards = vec![
            fed(
                1,
                FeedReason::Aired {
                    episode: 3,
                    at: when(now - 3600),
                },
            ),
            fed(
                2,
                FeedReason::Downloaded {
                    at: when(now - 2 * WEEK),
                },
            ),
            fed(
                3,
                FeedReason::Scheduled {
                    episode: 5,
                    at: when(now + 600),
                    season: Some(2),
                },
            ),
            fed(
                4,
                FeedReason::Downloaded {
                    at: when(now - 86_400),
                },
            ),
            fed(5, FeedReason::None),
        ];
        let parts = |sort| {
            cut(&cards, sort, now)
                .into_iter()
                .map(|s| (s.part, s.items.iter().map(|i| i.id).collect::<Vec<_>>()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            parts(FeedSort::Recent),
            [
                ("feed-this-week", vec![1, 4]),
                ("feed-earlier", vec![2, 3, 5])
            ]
        );
        assert_eq!(
            parts(FeedSort::Upcoming),
            [
                ("feed-coming-soon", vec![3]),
                ("feed-everything-else", vec![1, 2, 4, 5])
            ]
        );
        let s = cut(&cards, FeedSort::Upcoming, now);
        assert_eq!(
            (s[0].items[0].episode, s[0].items[0].season),
            (Some(5), Some(2))
        );
        assert!(cut(&[], FeedSort::Recent, now).is_empty());
    }

    #[test]
    fn an_empty_library_reads_as_empty() {
        let dir = std::env::temp_dir().join(format!("anibeam-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let core = crate::open::core(&dir).unwrap();
        let home = read(&core, Ask::default()).unwrap();
        assert!(home.empty && home.go.is_empty() && !home.computers.any);
        let said = serde_json::to_string(&home).unwrap();
        assert!(said.len() < 120, "{said}");
        // A sort picked here is kept where the desktop reads it
        read(
            &core,
            Ask {
                feed: Some(FeedSort::Upcoming),
                ..Ask::default()
            },
        )
        .unwrap();
        assert_eq!(preferences(&core).unwrap().feed_sort, FeedSort::Upcoming);
    }
}
