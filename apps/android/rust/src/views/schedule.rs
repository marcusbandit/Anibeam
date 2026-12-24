//! The Schedule tab: what airs when, a day at a time, over any span the page asks for.
//!
//! The phone says where its days start (its own midnights, so a day that changes the clock
//! is still one day) and whether it wants only the shows the person follows or everything on
//! air. The answer names each show once and lists each day's episodes by the show's place in
//! that list, so a month of a full season crosses in a few kilobytes.
//!
//! Where a time comes from: the library's own schedule for a series this phone holds (the
//! record's airing rows), the card's next episode for one only a computer holds, and the
//! season AniList has on air (the cached read; the page asks for a fresh one). An episode
//! past what a record names is guessed a week on from the last one known, and says so.

use std::collections::{BTreeSet, HashMap, HashSet};

use anibeam_core::library::overlay::REMOTE;
use anibeam_core::library::snapshot::Snapshot;
use anibeam_core::{
    AiringNow, AiringShow, Call, Core, CoreError, Direction, Holder, ListStatus, Reply, SeasonPick,
    SeriesCard, Sort, Tab,
};
use serde::{Deserialize, Serialize};

use super::card::secs;

const DAY: i64 = 86_400;
const WEEK: i64 = 7 * DAY;
/// How many weeks a guess runs past the last episode a record names, for a show whose
/// episode count nobody knows.
const GUESS_WEEKS: u32 = 13;

fn no(b: &bool) -> bool {
    !b
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Ask {
    /// Everything on air, not only the shows the person follows.
    pub all: bool,
    /// The phone's midnights, Unix seconds: where each day asked starts, then where the last
    /// one ends. Seven and one for a week.
    pub days: Vec<i64>,
}

/// What crosses JNI is kept short: one-letter names, a poster as its file name under `base`,
/// and an episode's time as seconds into its own day.
#[derive(Debug, Serialize)]
pub struct Schedule {
    /// The folder every poster below is a file in.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub base: String,
    /// Each show the days name, once.
    pub shows: Vec<Show>,
    /// One list a day asked, in air order.
    pub days: Vec<Vec<Item>>,
    /// The next episode to air of the shows shown, wherever it falls.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Item>,
    /// When the season on air was last read from AniList; 0 for never.
    #[serde(skip_serializing_if = "is_zero")]
    pub season_read: i64,
    /// Places in `shows` of the person's shows on air with no date known at all.
    #[serde(rename = "later", skip_serializing_if = "Vec::is_empty")]
    pub later: Vec<u32>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Serialize)]
pub struct Show {
    /// The series in the library, or 0 for a show it does not hold.
    #[serde(rename = "i", skip_serializing_if = "is_zero_u")]
    pub id: u64,
    /// AniList's id, which opens a show the library does not hold.
    #[serde(rename = "a", skip_serializing_if = "is_zero_u")]
    pub anilist: u64,
    #[serde(rename = "n")]
    pub title: String,
    /// What Get searches Downloads for, when it is not the title: the romaji name. A series
    /// with no match never airs here, so the folder name the show page falls back to is not
    /// needed.
    #[serde(rename = "q", skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(rename = "p", skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    /// One the person follows: on a list, or in the library.
    #[serde(rename = "m", skip_serializing_if = "no")]
    pub mine: bool,
    /// Only a computer holds it: its episodes are that computer's to get, as on the show page.
    #[serde(rename = "f", skip_serializing_if = "no")]
    pub far: bool,
}

fn is_zero_u(n: &u64) -> bool {
    *n == 0
}

/// Where an episode stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum State {
    /// Still to air.
    #[serde(rename = "s")]
    Soon,
    /// Out, and a file of it is here or on a computer: it plays.
    #[serde(rename = "r")]
    Ready,
    /// Out and watched.
    #[serde(rename = "w")]
    Watched,
    /// Out, and no file of it anywhere yet.
    #[serde(rename = "m")]
    Missing,
    /// Out, of a show the library does not hold.
    #[serde(rename = "o")]
    Out,
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    /// The show's place in `shows`.
    #[serde(rename = "s")]
    pub show: u32,
    #[serde(rename = "e")]
    pub episode: u32,
    /// The last of several episodes out at once.
    #[serde(rename = "u", skip_serializing_if = "Option::is_none")]
    pub through: Option<u32>,
    /// A season, for a show numbered within seasons, past its first.
    #[serde(rename = "n", skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    /// Unix seconds. Sent only for `next`; a day's episodes send `off`.
    #[serde(skip_serializing_if = "is_zero")]
    pub at: i64,
    /// Seconds after the start of the day it is listed under.
    #[serde(rename = "t", skip_serializing_if = "is_zero")]
    pub off: i64,
    /// Guessed, a week on from the episodes known.
    #[serde(rename = "g", skip_serializing_if = "no")]
    pub guess: bool,
    #[serde(rename = "k")]
    pub state: State,
    /// Missing, and every missing episode of it is downloading already.
    #[serde(rename = "d", skip_serializing_if = "no")]
    pub loading: bool,
    /// A guess past its time, after the last episode known, and not out: listed on today.
    #[serde(rename = "o", skip_serializing_if = "no")]
    pub overdue: bool,
}

impl Item {
    /// When it airs, in Unix seconds, listed under the day that starts at `day`.
    pub fn when(&self, day: i64) -> i64 {
        if self.at != 0 {
            self.at
        } else {
            day + self.off
        }
    }
}

/// One episode's air: its number, Unix seconds, and whether the time is a guess.
type Air = (u32, i64, bool);

/// One show's airings before they are cut into days.
struct Airings {
    show: Show,
    season: Option<u32>,
    /// (episode, at, guess), any order, one per episode.
    times: Vec<(u32, i64, bool)>,
    /// What an episode that is out is: by number.
    state: Box<dyn Fn(u32) -> State>,
    /// The episodes downloading now.
    loading: BTreeSet<u32>,
    /// When the last episode known airs: a guess after it that is past and not here is late
    /// to come out. `i64::MAX` for a show the library does not hold.
    known: i64,
}

/// Whether a list status is one a person follows a show by.
fn following(status: Option<ListStatus>) -> bool {
    matches!(
        status,
        Some(
            ListStatus::Watching
                | ListStatus::Repeating
                | ListStatus::Planning
                | ListStatus::Paused
        )
    )
}

/// A library card the schedule shows among the person's own: not hidden, not dropped, and
/// followed on a list or held somewhere.
fn mine(c: &SeriesCard) -> bool {
    !c.hidden
        && !c.missing
        && !c.film
        && c.list_status != Some(ListStatus::Dropped)
        && (following(c.list_status) || c.episodes_on_disk > 0 || !c.places.is_empty())
}

/// Episodes a week apart from `known` (episode, at), both ways, from episode 1 to `last`,
/// inside `from..to`. The known one is left out; every one returned is a guess.
fn weekly(known: (u32, i64), last: Option<u32>, from: i64, to: i64) -> Vec<(u32, i64, bool)> {
    let (n, at) = known;
    let last = last.unwrap_or(n + GUESS_WEEKS).max(n);
    let mut out = Vec::new();
    let mut k = 1;
    while n > k && at - i64::from(k) * WEEK >= from {
        let t = at - i64::from(k) * WEEK;
        if t < to {
            out.push((n - k, t, true));
        }
        k += 1;
    }
    let mut k = 1;
    while n + k <= last && at + i64::from(k) * WEEK < to {
        let t = at + i64::from(k) * WEEK;
        if t >= from {
            out.push((n + k, t, true));
        }
        k += 1;
    }
    out
}

/// A library card's state for an episode that is out: by its files, then by its cubes, which
/// know what a computer holds and what is watched.
fn card_state(c: &SeriesCard) -> Box<dyn Fn(u32) -> State> {
    let here: BTreeSet<u32> = c.episodes_here.iter().copied().collect();
    let loading: BTreeSet<u32> = c.downloading.iter().map(|d| d.number).collect();
    let cubes = c.cubes.as_bytes().to_vec();
    Box::new(move |n| {
        if loading.contains(&n) {
            return State::Missing;
        }
        let cube = n
            .checked_sub(1)
            .and_then(|i| cubes.get(i as usize))
            .copied();
        match cube {
            Some(b'w' | b'l') => State::Watched,
            _ if here.contains(&n) => State::Ready,
            Some(b'd') => State::Ready,
            _ => State::Missing,
        }
    })
}

fn show_of(c: &SeriesCard, is_mine: bool) -> Show {
    Show {
        id: c.id,
        anilist: c
            .match_info
            .as_ref()
            .and_then(|m| m.anilist_id)
            .unwrap_or(0),
        title: c.title.clone(),
        query: search(
            &c.title,
            c.match_info.as_ref().and(c.titles.romaji.as_deref()),
        ),
        poster: c.poster.clone(),
        mine: is_mine,
        far: !c.places.is_empty() && !c.places.iter().any(|p| p.holder == Holder::Here),
    }
}

/// The search Get starts from, kept off the wire when it is the title already.
fn search(title: &str, romaji: Option<&str>) -> Option<String> {
    romaji
        .map(str::trim)
        .filter(|r| !r.is_empty() && *r != title)
        .map(str::to_string)
}

/// A library card's airings in `from..to`, its next one after `now`, and when the last one
/// with a real date airs.
fn of_card(
    c: &SeriesCard,
    snap: &Snapshot,
    from: i64,
    to: i64,
    now: i64,
) -> (Vec<Air>, Option<Air>, i64) {
    let mut times: Vec<(u32, i64, bool)> = Vec::new();
    let mut next: Option<Air> = None;
    let total = c.total_episodes.filter(|t| *t > 0);
    let mut last_known: Option<(u32, i64)> = None;
    // The last one with a real date: a guess, even the core's, says nothing of when one is late
    let mut dated: Option<i64> = None;
    if let Some(row) = (c.id < REMOTE).then(|| snap.row(c.id)).flatten() {
        for a in snap.airing_of(row) {
            let Some(at) = a.aired_at else { continue };
            if at >= from && at < to {
                times.push((a.number, at, false));
            }
            if at > now && next.is_none_or(|(_, t, _)| at < t) {
                next = Some((a.number, at, false));
            }
            if last_known.is_none_or(|(n, _)| a.number > n) {
                last_known = Some((a.number, at));
            }
            dated = Some(dated.map_or(at, |d| d.max(at)));
        }
    }
    // A computer's series, a guess from the dates out, or a record that names no rows
    if let Some(a) = &c.next_airing {
        let at = secs(a.at);
        if next.is_none() && at > now {
            next = Some((a.episode, at, a.predicted));
        }
        if !times.iter().any(|t| t.0 == a.episode) && at >= from && at < to {
            times.push((a.episode, at, a.predicted));
        }
        if last_known.is_none_or(|(n, _)| a.episode > n) {
            last_known = Some((a.episode, at));
        }
        if !a.predicted {
            dated = Some(dated.map_or(at, |d| d.max(at)));
        }
    }
    // A week on from the last episode known, while a record still has more to come
    if let Some(known) = last_known {
        let releasing =
            c.status == Some(anibeam_core::AiringStatus::Releasing) || c.next_airing.is_some();
        let more = total.is_none_or(|t| known.0 < t);
        if releasing && more {
            for g in weekly(known, total, from, to) {
                if g.0 > known.0 && !times.iter().any(|t| t.0 == g.0) {
                    times.push(g);
                }
            }
        }
    }
    // One only a computer holds names its next episode alone: what came before, a week apart
    if c.id >= REMOTE
        && let Some(a) = &c.next_airing
    {
        for g in weekly((a.episode, secs(a.at)), Some(a.episode), from, to) {
            if !times.iter().any(|t| t.0 == g.0) {
                times.push(g);
            }
        }
    }
    (times, next, dated.unwrap_or(i64::MAX))
}

/// An AniList show on air in `from..to`: its next episode, the ones out in the last day,
/// and a week either way of them.
fn of_season(
    s: &AiringShow,
    aired: &[(u32, i64)],
    from: i64,
    to: i64,
    now: i64,
) -> (Vec<Air>, Option<Air>) {
    let mut times: Vec<(u32, i64, bool)> = aired
        .iter()
        .filter(|(_, at)| *at >= from && *at < to)
        .map(|&(n, at)| (n, at, false))
        .collect();
    let known = s
        .next_airing
        .as_ref()
        .map(|a| (a.episode, secs(a.at)))
        .or_else(|| aired.iter().max_by_key(|(n, _)| *n).copied());
    let next = s
        .next_airing
        .as_ref()
        .map(|a| (a.episode, secs(a.at), false))
        .filter(|(_, at, _)| *at > now);
    if let Some((n, at)) = known {
        if at >= from && at < to && !times.iter().any(|t| t.0 == n) {
            times.push((n, at, false));
        }
        for g in weekly((n, at), s.episodes.filter(|e| *e > 0), from, to) {
            if !times.iter().any(|t| t.0 == g.0) {
                times.push(g);
            }
        }
    }
    (times, next)
}

pub fn read(core: &Core, ask: Ask) -> Result<Schedule, CoreError> {
    if ask.days.len() < 2 || ask.days.windows(2).any(|w| w[0] >= w[1]) {
        return Err(CoreError::internal("schedule: days must rise"));
    }
    let (from, to) = (ask.days[0], ask.days[ask.days.len() - 1]);
    let now = secs(std::time::SystemTime::now());
    read_at(core, &ask, from, to, now)
}

fn read_at(core: &Core, ask: &Ask, from: i64, to: i64, now: i64) -> Result<Schedule, CoreError> {
    let cards = match core.call(Call::ListLibrary {
        tab: Tab::All,
        query: String::new(),
        sort: Sort::Alpha,
        direction: Direction::Asc,
        reveal_hidden: false,
    })? {
        Reply::Library { series, .. } => series,
        _ => return Err(CoreError::internal("ListLibrary answered something else")),
    };
    let season = match core.call(Call::ListAiringNow {
        season: SeasonPick::Now,
    })? {
        Reply::AiringNow { now, .. } => now,
        _ => return Err(CoreError::internal("ListAiringNow answered something else")),
    };

    let followed: Vec<&SeriesCard> = cards.iter().filter(|c| mine(c)).collect();
    // The airing rows of the series this phone holds, read once for all of them
    let local: Vec<u64> = followed
        .iter()
        .map(|c| c.id)
        .filter(|id| *id < REMOTE)
        .collect();
    let images = core.services().paths.images_dir();
    let snap = core
        .store()
        .read(|c| Snapshot::load(c, &images, anibeam_core::time::from_secs(now), Some(&local)))?;

    // With today asked, a guess up to a week late is read too, to be listed on today
    let today = ask.days.windows(2).any(|w| w[0] <= now && now < w[1]);
    let early = if today { from.min(now - WEEK) } else { from };
    let mut all: Vec<(Airings, Option<Air>)> = Vec::new();
    let mut held: HashSet<u64> = HashSet::new();
    // Series with any date this read, known or guessed: never also under No date yet
    let mut dated: HashSet<u64> = HashSet::new();
    for c in &followed {
        if let Some(a) = c.match_info.as_ref().and_then(|m| m.anilist_id) {
            held.insert(a);
        }
        let (times, next, known) = of_card(c, &snap, early, to, now);
        if !times.is_empty() || next.is_some() {
            dated.insert(c.id);
        }
        let season = c.next_airing.as_ref().and_then(|a| a.season);
        all.push((
            Airings {
                show: show_of(c, true),
                season,
                times,
                state: card_state(c),
                loading: c.downloading.iter().map(|d| d.number).collect(),
                known,
            },
            next,
        ));
    }
    let owned: HashMap<u64, &SeriesCard> = cards.iter().map(|c| (c.id, c)).collect();
    all.extend(season_shows(&season, &held, &owned, ask.all, from, to, now));

    let mut s = cut(all, &ask.days, now, secs_opt(season.fetched_at));
    // On air with no episode this week and none next, as Home and the desktop's No date yet;
    // only while the days asked hold today, since it says nothing of another time
    for c in followed.iter().filter(|_| today) {
        if c.status == Some(anibeam_core::AiringStatus::Releasing)
            && c.next_airing.is_none()
            && c.week_airings.is_empty()
            && !dated.contains(&c.id)
        {
            s.later.push(s.shows.len() as u32);
            s.shows.push(show_of(c, true));
        }
    }
    s.base = format!("{}/", images.to_string_lossy().trim_end_matches('/'));
    for show in &mut s.shows {
        if let Some(p) = show.poster.as_mut()
            && let Some(name) = p.strip_prefix(&s.base)
        {
            *p = name.to_string();
        }
    }
    Ok(s)
}

fn secs_opt(t: Option<std::time::SystemTime>) -> i64 {
    t.map_or(0, secs)
}

/// The season's shows the library does not already list: those on a list always, every one
/// with `all`.
fn season_shows(
    season: &AiringNow,
    held: &HashSet<u64>,
    owned: &HashMap<u64, &SeriesCard>,
    all: bool,
    from: i64,
    to: i64,
    now: i64,
) -> Vec<(Airings, Option<Air>)> {
    let mut aired: HashMap<u64, Vec<(u32, i64)>> = HashMap::new();
    for a in &season.aired {
        aired
            .entry(a.anilist_id)
            .or_default()
            .push((a.episode, secs(a.at)));
    }
    let mut out = Vec::new();
    for s in &season.shows {
        if held.contains(&s.anilist_id) {
            continue;
        }
        // A library series this read left out (hidden, dropped) stays out
        if s.owned
            .is_some_and(|id| owned.get(&id).is_none_or(|c| !mine(c)))
            && !all
        {
            continue;
        }
        let is_mine = following(s.list_status);
        if !all && !is_mine {
            continue;
        }
        let (times, next) = of_season(
            s,
            aired.get(&s.anilist_id).map_or(&[], Vec::as_slice),
            from,
            to,
            now,
        );
        let show = Show {
            id: s.owned.unwrap_or(0),
            anilist: s.anilist_id,
            title: s.title.clone(),
            query: search(&s.title, s.romaji.as_deref()),
            poster: s.poster.clone(),
            mine: is_mine,
            far: false,
        };
        out.push((
            Airings {
                show,
                season: None,
                times,
                state: Box::new(|_| State::Out),
                loading: BTreeSet::new(),
                known: i64::MAX,
            },
            next,
        ));
    }
    out
}

/// The airings cut into the asked days, episodes out at one moment as one, the shows named
/// once in the order they first air.
fn cut(all: Vec<(Airings, Option<Air>)>, days: &[i64], now: i64, season_read: i64) -> Schedule {
    let mut flat: Vec<(usize, u32, i64, bool)> = Vec::new();
    let mut next: Option<(usize, u32, i64, bool)> = None;
    for (i, (a, n)) in all.iter().enumerate() {
        for &(e, at, g) in &a.times {
            flat.push((i, e, at, g));
        }
        if let Some((e, at, g)) = *n
            && next.is_none_or(|x| at < x.2)
        {
            next = Some((i, e, at, g));
        }
    }
    flat.sort_by_key(|&(i, e, at, _)| (at, i, e));

    let mut shows: Vec<Show> = Vec::new();
    let mut place: HashMap<usize, u32> = HashMap::new();
    let mut name = |i: usize, shows: &mut Vec<Show>| -> u32 {
        *place.entry(i).or_insert_with(|| {
            shows.push(all[i].0.show.clone());
            (shows.len() - 1) as u32
        })
    };
    let item = |i: usize, e: u32, at: i64, g: bool, show: u32| {
        // A file can land before the listed time; then it plays like any other
        let state = match (all[i].0.state)(e) {
            s @ (State::Ready | State::Watched) => s,
            _ if at > now => State::Soon,
            s => s,
        };
        let loading = state == State::Missing && all[i].0.loading.contains(&e);
        Item {
            show,
            episode: e,
            through: None,
            season: all[i].0.season.filter(|s| *s > 1),
            at,
            off: 0,
            guess: g,
            state,
            loading,
            overdue: g && state == State::Missing && !loading && at > all[i].0.known,
        }
    };
    // Today, when it is one of the asked days: a late guess is listed there, like the desktop
    let today = (0..days.len() - 1).find(|&d| days[d] <= now && now < days[d + 1]);

    let mut out: Vec<Vec<Item>> = vec![Vec::new(); days.len() - 1];
    let mut d = 0;
    for (i, e, at, g) in flat {
        while d + 1 < days.len() && at >= days[d + 1] {
            d += 1;
        }
        if d + 1 >= days.len() {
            continue;
        }
        // Before the first day asked only a late guess shows, and only on today
        let early = at < days[d];
        let late = today
            .filter(|&t| t > d || early)
            .filter(|_| item(i, e, at, g, 0).overdue);
        if early && late.is_none() {
            continue;
        }
        let show = name(i, &mut shows);
        let day = late.unwrap_or(d);
        let list = &mut out[day];
        // Episodes of one show out at one moment are one drop
        if let Some(last) = list
            .iter_mut()
            .rev()
            .find(|x| x.show == show && x.at == at && x.guess == g)
        {
            let one = item(i, e, at, g, show);
            let state = one.state;
            last.through = Some(e.max(last.through.unwrap_or(last.episode)));
            // Get stays off a drop only while every missing episode of it is downloading
            if state == State::Missing {
                last.loading = one.loading && (last.state != State::Missing || last.loading);
            }
            if state != last.state {
                last.state = worst(last.state, state);
            }
            continue;
        }
        list.push(item(i, e, at, g, show));
    }
    let next = next.map(|(i, e, at, g)| {
        let show = name(i, &mut shows);
        item(i, e, at, g, show)
    });
    if let Some(t) = today {
        // The late ones lead today, then the day in time order
        out[t].sort_by_key(|x| (!x.overdue, x.at));
    }
    for (d, list) in out.iter_mut().enumerate() {
        for x in list {
            x.off = x.at - days[d];
            x.at = 0;
        }
    }
    Schedule {
        base: String::new(),
        shows,
        days: out,
        next,
        season_read,
        later: Vec::new(),
    }
}

/// What a drop of several is, when its episodes stand apart: missing over ready over watched.
fn worst(a: State, b: State) -> State {
    let rank = |s: State| match s {
        State::Missing => 0,
        State::Out => 1,
        State::Soon => 2,
        State::Ready => 3,
        State::Watched => 4,
    };
    if rank(a) <= rank(b) { a } else { b }
}

/// What the page asks to play an episode: its file, wherever it is.
#[derive(Debug, Deserialize)]
pub struct FileAsk {
    pub series: u64,
    pub episode: u32,
    #[serde(default)]
    pub season: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct File {
    pub file: u64,
}

/// The file that plays an episode: this phone's copy before a computer's, none while a
/// download is still writing it.
pub fn file(core: &Core, ask: FileAsk) -> Result<File, CoreError> {
    let detail = match core.call(Call::GetSeries { series: ask.series })? {
        Reply::SeriesDetail { detail } => detail,
        _ => return Err(CoreError::internal("GetSeries answered something else")),
    };
    let found = detail
        .episodes
        .iter()
        .filter(|e| e.number == f64::from(ask.episode) && e.downloading.is_none())
        .filter(|e| ask.season.is_none_or(|s| e.season.unwrap_or(1) == s))
        // No season asked means the first: a numbered match from a later season comes last
        .min_by_key(|e| {
            (
                e.season.unwrap_or(1) != ask.season.unwrap_or(1),
                e.file >= REMOTE,
            )
        })
        .ok_or_else(|| CoreError::internal("no file for that episode"))?;
    Ok(File { file: found.file })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_week_either_way_stops_at_the_first_and_the_last() {
        let at = 100 * WEEK;
        let got = weekly((3, at), Some(5), 0, i64::MAX);
        let eps: Vec<u32> = got.iter().map(|g| g.0).collect();
        assert_eq!(eps, vec![2, 1, 4, 5]);
        assert!(got.iter().all(|g| g.2));
        assert_eq!(got[0].1, at - WEEK);
        assert_eq!(got[3].1, at + 2 * WEEK);
    }

    #[test]
    fn a_week_either_way_keeps_inside_the_span() {
        let at = 100 * WEEK;
        let got = weekly((10, at), None, at - WEEK, at + 2 * WEEK);
        let eps: Vec<u32> = got.iter().map(|g| g.0).collect();
        assert_eq!(eps, vec![9, 11]);
    }

    #[test]
    fn get_searches_the_romaji_name_only_when_it_is_not_the_title() {
        assert_eq!(
            search("Paper Comet", Some("Kami no Suisei")),
            Some("Kami no Suisei".into())
        );
        assert_eq!(search("Paper Comet", Some("Paper Comet")), None);
        assert_eq!(search("Paper Comet", Some("  ")), None);
        assert_eq!(search("Paper Comet", None), None);
    }

    fn airings(title: &str, times: Vec<(u32, i64, bool)>, state: State) -> Airings {
        Airings {
            show: Show {
                id: 1,
                anilist: 0,
                title: title.into(),
                query: None,
                poster: None,
                mine: true,
                far: false,
            },
            season: None,
            times,
            state: Box::new(move |_| state),
            loading: BTreeSet::new(),
            known: i64::MAX,
        }
    }

    #[test]
    fn a_file_before_its_time_plays() {
        let days = [0, DAY];
        let all = vec![
            (
                airings("Quiet Harbour", vec![(4, 5000, true)], State::Ready),
                None,
            ),
            (
                airings("Fern Street", vec![(9, 6000, false)], State::Missing),
                None,
            ),
        ];
        let s = cut(all, &days, 100, 0);
        let got: Vec<State> = s.days[0].iter().map(|i| i.state).collect();
        assert_eq!(got, vec![State::Ready, State::Soon]);
    }

    /// Get stays off an episode already downloading, and off a drop only while all of its
    /// missing episodes are.
    #[test]
    fn an_episode_downloading_is_not_offered_again() {
        let days = [0, DAY];
        let mut one = airings(
            "Fern Street",
            vec![
                (1, 100, false),
                (2, 200, false),
                (3, 200, false),
                (4, 300, false),
                (5, 300, false),
            ],
            State::Missing,
        );
        one.loading = [1, 2, 3, 4].into_iter().collect();
        let s = cut(vec![(one, None)], &days, DAY, 0);
        let got: Vec<(u32, bool)> = s.days[0].iter().map(|i| (i.episode, i.loading)).collect();
        assert_eq!(got, vec![(1, true), (2, true), (4, false)]);
    }

    /// A guess past its time after the last episode known, not here and not on its way, leads
    /// today, even one due before the first day asked; one before the last known, or
    /// downloading, stays where it was.
    #[test]
    fn a_late_guess_waits_on_today() {
        let days = [DAY, 2 * DAY, 3 * DAY];
        let now = 2 * DAY + 500;
        let mut late = airings(
            "Low Tide Radio",
            vec![(2, 100, true), (3, 300, true), (4, DAY + 400, true)],
            State::Missing,
        );
        late.known = 200;
        late.loading = [4].into_iter().collect();
        let early = airings(
            "Fern Street",
            vec![(9, 2 * DAY + 100, false)],
            State::Missing,
        );
        let s = cut(vec![(late, None), (early, None)], &days, now, 0);
        let day0: Vec<(u32, bool)> = s.days[0].iter().map(|i| (i.episode, i.overdue)).collect();
        assert_eq!(day0, vec![(4, false)]);
        assert!(s.days[0][0].loading);
        let day1: Vec<(u32, bool)> = s.days[1].iter().map(|i| (i.episode, i.overdue)).collect();
        assert_eq!(day1, vec![(3, true), (9, false)]);
        assert_eq!(s.days[1][0].when(days[1]), 300);
    }

    /// A show whose next episode was guessed two hours ago and has not come: the guess counts
    /// as late, though the core's own guess names it, and today lists it though it was due
    /// before. (A day late, the core moves its guess on a week.)
    #[test]
    fn the_cores_missed_guess_is_late_today() {
        let (core, _dir) = core();
        let now = secs(std::time::SystemTime::now());
        core.store()
            .write(move |c| {
                c.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, ?1)",
                    (now,),
                )?;
                let source = c.last_insert_rowid();
                c.execute(
                    "INSERT INTO anilist_media (id, media_type, title_romaji, format, status, episodes, fetched_at)
                     VALUES (2002, 'ANIME', 'Fern Street', 'TV', 'RELEASING', 12, ?1)",
                    (now,),
                )?;
                c.execute(
                    "INSERT INTO series (source_id, kind, path, folder_name, added_at, provider, anilist_id, confirmed, matched_at)
                     VALUES (?1, 'show', '/lib/Fern Street', 'Fern Street', ?2, 'anilist', 2002, 1, ?2)",
                    (source, now),
                )?;
                // Held here, so it is the person's own
                c.execute(
                    "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, sidecars, seen_at)
                     VALUES (?1, '/lib/Fern Street/01.mkv', 0, ?2, 'episode', 1, '01', '01', '[]', ?2)",
                    (c.last_insert_rowid(), now),
                )?;
                for (n, at) in [(1, now - 14 * DAY - 7200), (2, now - 7 * DAY - 7200)] {
                    c.execute(
                        "INSERT INTO anilist_episodes (anilist_id, number, title, aired_at) VALUES (2002, ?1, NULL, ?2)",
                        (n, at),
                    )?;
                }
                Ok(())
            })
            .unwrap();
        let days = vec![now - 100, now + DAY];
        let ask = Ask {
            all: false,
            days: days.clone(),
        };
        let s = read_at(&core, &ask, days[0], days[1], now).unwrap();
        let got: Vec<(u32, bool, bool)> = s.days[0]
            .iter()
            .map(|i| (i.episode, i.guess, i.overdue))
            .collect();
        assert_eq!(got, vec![(3, true, true)], "{s:?}");
        assert_eq!(s.days[0][0].when(days[0]), now - 7200);
    }

    #[test]
    fn days_hold_their_own_and_a_drop_is_one() {
        let days = [0, DAY, 2 * DAY, 3 * DAY];
        let now = DAY + 100;
        let all = vec![
            (
                airings(
                    "Paper Comet",
                    vec![(1, 50, false), (2, DAY + 10, false), (3, DAY + 10, false)],
                    State::Ready,
                ),
                None,
            ),
            (
                airings(
                    "Low Tide Radio",
                    vec![(7, DAY + 5000, true), (8, 4 * DAY, true)],
                    State::Missing,
                ),
                Some((7, DAY + 5000, true)),
            ),
        ];
        let s = cut(all, &days, now, 0);
        assert_eq!(s.days.len(), 3);
        assert_eq!(s.days[0].len(), 1);
        assert_eq!(s.days[1].len(), 2, "two drops on day two: {:?}", s.days[1]);
        assert_eq!(s.days[1][0].through, Some(3));
        assert_eq!(s.days[1][0].state, State::Ready);
        assert_eq!(s.days[1][1].state, State::Soon);
        assert_eq!(s.days[1][1].when(days[1]), DAY + 5000);
        assert_eq!(s.days[1][1].off, 5000);
        assert!(s.days[1][1].guess);
        assert!(s.days[2].is_empty());
        assert_eq!(s.shows.len(), 2);
        assert_eq!(s.next.as_ref().unwrap().episode, 7);
    }

    fn core() -> (std::sync::Arc<Core>, std::path::PathBuf) {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("anibeam-schedule-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (crate::open::core(&dir).unwrap(), dir)
    }

    /// A show on air this phone holds with no date this week or next is listed apart, only
    /// under days that hold today.
    #[test]
    fn a_show_with_no_date_is_listed_apart() {
        let (core, _dir) = core();
        let now = secs(std::time::SystemTime::now());
        core.store()
            .write(move |c| {
                c.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, ?1)",
                    (now,),
                )?;
                let source = c.last_insert_rowid();
                c.execute(
                    "INSERT INTO anilist_media (id, media_type, title_romaji, format, status, episodes, fetched_at)
                     VALUES (2003, 'ANIME', 'Orchard of Glass', 'TV', 'RELEASING', NULL, ?1)",
                    (now,),
                )?;
                c.execute(
                    "INSERT INTO series (source_id, kind, path, folder_name, added_at, provider, anilist_id, confirmed, matched_at)
                     VALUES (?1, 'show', '/lib/Orchard of Glass', 'Orchard of Glass', ?2, 'anilist', 2003, 1, ?2)",
                    (source, now),
                )?;
                c.execute(
                    "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, sidecars, seen_at)
                     VALUES (?1, '/lib/Orchard of Glass/01.mkv', 0, ?2, 'episode', 1, '01', '01', '[]', ?2)",
                    (c.last_insert_rowid(), now),
                )?;
                Ok(())
            })
            .unwrap();
        let days = vec![now - DAY, now + DAY];
        let ask = Ask {
            all: false,
            days: days.clone(),
        };
        let s = read_at(&core, &ask, days[0], days[1], now).unwrap();
        assert!(s.days.iter().all(Vec::is_empty), "{s:?}");
        let later: Vec<&str> = s
            .later
            .iter()
            .map(|&i| s.shows[i as usize].title.as_str())
            .collect();
        assert_eq!(later, ["Orchard of Glass"]);

        let past = vec![now - 40 * DAY, now - 39 * DAY];
        let ask = Ask {
            all: false,
            days: past.clone(),
        };
        let s = read_at(&core, &ask, past[0], past[1], now).unwrap();
        assert!(s.later.is_empty(), "{s:?}");
    }

    /// A show this phone holds two episodes of, matched to a schedule: two out and here, one
    /// out and nowhere, one to come, and the rest guessed a week apart.
    #[test]
    fn a_held_show_reads_off_its_own_schedule() {
        let (core, _dir) = core();
        let now = secs(std::time::SystemTime::now());
        let series = core
            .store()
            .write(move |c| {
                c.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, ?1)",
                    (now,),
                )?;
                let source = c.last_insert_rowid();
                c.execute(
                    "INSERT INTO anilist_media (id, media_type, title_romaji, format, status, episodes, fetched_at)
                     VALUES (2001, 'ANIME', 'Paper Comet', 'TV', 'RELEASING', 6, ?1)",
                    (now,),
                )?;
                c.execute(
                    "INSERT INTO series (source_id, kind, path, folder_name, added_at, provider, anilist_id, confirmed, matched_at)
                     VALUES (?1, 'show', '/lib/Paper Comet', 'Paper Comet', ?2, 'anilist', 2001, 1, ?2)",
                    (source, now),
                )?;
                let series = c.last_insert_rowid();
                for n in 1..=2_i64 {
                    c.execute(
                        "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, sidecars, seen_at)
                         VALUES (?1, ?2, 0, ?3, 'episode', ?4, ?5, ?5, '[]', ?3)",
                        (series, format!("/lib/Paper Comet/{n:02}.mkv"), now, n as f64, format!("{n:02}")),
                    )?;
                }
                for (n, at) in [(1, now - 14 * DAY), (2, now - 7 * DAY), (3, now - 3600), (4, now + 6 * DAY)] {
                    c.execute(
                        "INSERT INTO anilist_episodes (anilist_id, number, title, aired_at) VALUES (2001, ?1, NULL, ?2)",
                        (n, at),
                    )?;
                }
                Ok(series as u64)
            })
            .unwrap();
        let days: Vec<i64> = (0..=30).map(|d| now - 15 * DAY + d * DAY).collect();
        let ask = Ask {
            all: false,
            days: days.clone(),
        };
        let s = read_at(&core, &ask, days[0], days[30], now).unwrap();
        assert_eq!(s.shows.len(), 1, "{s:?}");
        assert_eq!(s.shows[0].id, series);
        assert!(s.shows[0].mine);
        let items: Vec<&Item> = s.days.iter().flatten().collect();
        let got: Vec<(u32, State, bool)> = items
            .iter()
            .map(|i| (i.episode, i.state, i.guess))
            .collect();
        assert_eq!(
            got,
            vec![
                (1, State::Ready, false),
                (2, State::Ready, false),
                (3, State::Missing, false),
                (4, State::Soon, false),
                (5, State::Soon, true),
            ],
        );
        assert_eq!(s.days[28][0].episode, 5);
        assert_eq!(s.days[28][0].when(days[28]), now + 13 * DAY);
        assert_eq!(s.next.as_ref().map(|n| n.episode), Some(4));
        // Each day holds only its own
        for (d, list) in s.days.iter().enumerate() {
            assert!(
                list.iter()
                    .all(|i| i.when(days[d]) >= days[d] && i.when(days[d]) < days[d + 1])
            );
        }
        let bytes = serde_json::to_vec(&s).unwrap().len();
        assert!(bytes < 400, "{bytes} bytes");

        let f = file(
            &core,
            FileAsk {
                series,
                episode: 2,
                season: None,
            },
        )
        .unwrap();
        assert!(f.file > 0);
        assert!(
            file(
                &core,
                FileAsk {
                    series,
                    episode: 3,
                    season: None
                }
            )
            .is_err()
        );
    }

    /// A library of 300 airing shows: how long a week and a month take to read, and how many
    /// bytes cross. `cargo test -- --nocapture big` prints the numbers.
    #[test]
    fn a_big_library_reads_in_a_blink() {
        let (core, _dir) = core();
        let now = secs(std::time::SystemTime::now());
        core.store()
            .write(move |c| {
                c.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/big', 1, ?1)",
                    (now,),
                )?;
                let source = c.last_insert_rowid();
                for s in 0..300_i64 {
                    let anilist = 5000 + s;
                    c.execute(
                        "INSERT INTO anilist_media (id, media_type, title_romaji, format, status, episodes, fetched_at)
                         VALUES (?1, 'ANIME', ?2, 'TV', 'RELEASING', 24, ?3)",
                        (anilist, format!("Invented Show Number {s}"), now),
                    )?;
                    c.execute(
                        "INSERT INTO series (source_id, kind, path, folder_name, added_at, provider, anilist_id, confirmed, matched_at)
                         VALUES (?1, 'show', ?2, ?3, ?4, 'anilist', ?5, 1, ?4)",
                        (source, format!("/big/Show {s}"), format!("Invented Show Number {s}"), now, anilist),
                    )?;
                    let series = c.last_insert_rowid();
                    // Twelve out, a week apart and staggered by the hour, twelve to come
                    let first = now - 12 * WEEK + (s % 168) * 3600;
                    for n in 1..=24_i64 {
                        c.execute(
                            "INSERT INTO anilist_episodes (anilist_id, number, title, aired_at) VALUES (?1, ?2, NULL, ?3)",
                            (anilist, n, first + (n - 1) * WEEK),
                        )?;
                    }
                    for n in 1..=10_i64 {
                        c.execute(
                            "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, sidecars, seen_at)
                             VALUES (?1, ?2, 0, ?3, 'episode', ?4, ?5, ?5, '[]', ?3)",
                            (series, format!("/big/Show {s}/{n:02}.mkv"), now, n as f64, format!("{n:02}")),
                        )?;
                    }
                }
                Ok(())
            })
            .unwrap();
        for (name, span) in [("week", 7), ("month", 42)] {
            let days: Vec<i64> = (0..=span).map(|d| now - 3 * DAY + d * DAY).collect();
            let ask = Ask {
                all: false,
                days: days.clone(),
            };
            let _ = read_at(&core, &ask, days[0], days[span as usize], now).unwrap();
            let t = std::time::Instant::now();
            let s = read_at(&core, &ask, days[0], days[span as usize], now).unwrap();
            let took = t.elapsed();
            let bytes = serde_json::to_vec(&s).unwrap().len();
            let items: usize = s.days.iter().map(Vec::len).sum();
            eprintln!(
                "schedule {name}: {items} episodes of {} shows, {bytes} bytes, {took:?}",
                s.shows.len()
            );
            assert!(items >= 300 * span as usize / 7 - 300, "{name}: {items}");
            assert!(
                bytes < items * 40 + s.shows.len() * 60,
                "{name}: {bytes} bytes"
            );
        }
    }
}
