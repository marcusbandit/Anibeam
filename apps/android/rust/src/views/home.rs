//! Home: everything there is to watch, wherever it lives, in one read. The same rows and
//! rules as the desktop's Home (`apps/desktop/src/home_view.rs` and `HomePage.qml`): the
//! series to go on with, what aired lately and what airs this week, what was added, what
//! is recommended, what was never started, and what is on hold. Each row names its series
//! by id; every card the page draws crosses once.

use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use anibeam_core::{
    Call, Core, CoreError, Direction, Episode, Holder, ListStatus, Preferences, RecommendedScope,
    Reply, SeriesCard, Sort, Tab, WatchedState,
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    added: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    recommended: Vec<Rec>,
    scope: RecommendedScope,
    /// Never started, best rated first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    fresh: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hold: Vec<u64>,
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
    /// The computer it plays from, said only where it matters: the places hold different
    /// episodes and this one is not on the phone.
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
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
                from: from(card, e),
            });
        }
    }
    let going: HashSet<u64> = go.iter().map(|g| g.id).collect();
    home.go = go;

    let (aired, soon) = week(&airing, now);
    home.aired = aired;
    home.soon = soon;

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

    let prefs = preferences(core)?;
    home.scope = match ask.scope {
        Some(scope) if scope != prefs.home_recommended => {
            let mut p = prefs.clone();
            p.home_recommended = scope;
            core.call(Call::SetPreferences { preferences: p })?;
            scope
        }
        _ => prefs.home_recommended,
    };
    if prefs.browse_show_recommended
        && let Ok(Reply::Recommended { recommended, .. }) =
            core.call(Call::ListRecommended { scope: home.scope })
    {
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
    wanted.extend(home.added.iter().chain(&home.fresh).chain(&home.hold));
    let mut by_id: HashMap<u64, SeriesCard> = HashMap::new();
    for c in rewatching.into_iter().chain(airing).chain(series) {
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
    }
}
