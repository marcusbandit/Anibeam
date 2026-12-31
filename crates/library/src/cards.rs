//! A card, and the pure rules a card is drawn from. The rules at the top
//! are ports of Electron's `airingUtils.ts` and `SeriesDetailPage.tsx`; the
//! assembly below turns a `Snapshot`'s rows into the contract's records,
//! and every job builds its `SeriesChanged` batch through `cards_for`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use rusqlite::Connection;

use crate::labels;
use crate::readings::specials_are_episodes;
use crate::schedule::{NoteRow, When};
use crate::snapshot::{AiringRow, FileRow, NextEpisode, SeriesRow, Snapshot, season_of};
use anibeam_contract::*;
use anibeam_foundation::time;
use anibeam_foundation::titles;

// ---------------------------------------------------------------------------
// The pure rules
// ---------------------------------------------------------------------------

/// The fraction of the strip reserved for the dark "total unknown" cap, so a
/// bar without a published episode count can never read as complete.
/// Electron's `UNKNOWN_TAIL_PCT = 15`.
pub const UNKNOWN_TAIL: f64 = 0.15;

/// The most cubes a row draws: past this a count says more than a row.
pub const CUBES_MAX: u32 = 400;

/// The seasons a tracker's progress counts, among episodes given as season and number: the
/// first one, and a later one whose numbers run on from the seasons before it. Season 0 only
/// where there is no other and the entry, of `format`, is not a TV show's: beside one of those
/// the count is of episodes that are not here (#2155). [`on_the_entry`] is the same rule for
/// what a mark sends.
pub(crate) fn counted_seasons(
    episodes: impl Iterator<Item = (u32, f64)>,
    format: Option<&str>,
) -> BTreeSet<u32> {
    let mut spans: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    let mut specials = false;
    for (season, n) in episodes.filter(|(_, n)| *n > 0.0) {
        if season == 0 {
            specials = true;
            continue;
        }
        let span = spans.entry(season).or_insert((n, n));
        *span = (span.0.min(n), span.1.max(n));
    }
    let mut last = 0.0;
    let mut counted = BTreeSet::new();
    for (season, (from, to)) in spans {
        if from > last {
            counted.insert(season);
        }
        last = to.max(last);
    }
    if counted.is_empty() {
        let own = specials && format.is_some_and(|f| f != "TV");
        counted.insert(if own { 0 } else { 1 });
    }
    counted
}

/// Whether a mark within `season` is about what the list entry holds, among every episode the
/// show has on any device (#2165): a season the entry's count goes through, or one before all
/// of them. Specials alone go to an entry of any format but TV, one not known included.
pub fn on_the_entry(episodes: &[(u32, f64)], format: Option<&str>, season: u32) -> bool {
    let real = episodes.iter().any(|(s, n)| *s > 0 && *n > 0.0);
    if season == 0 {
        return !real && format != Some("TV");
    }
    let counted = counted_seasons(episodes.iter().copied(), format);
    !real || counted.contains(&season) || counted.first().is_some_and(|first| season < *first)
}

/// Every device's episodes of one show, as [`on_the_entry`] reads them: `ours`, this device's
/// own, and `theirs`, with the season None where the file names none. Such a one may be of any
/// season, so it says nothing beside episodes of this device's own, and is season 1's without.
pub fn on_every_device(
    mut ours: Vec<(u32, f64)>,
    theirs: impl IntoIterator<Item = (Option<u32>, f64)>,
) -> Vec<(u32, f64)> {
    let real = ours.iter().any(|(s, n)| *s > 0 && *n > 0.0);
    let placed = |(season, n): (Option<u32>, f64)| Some((season.or((!real).then_some(1))?, n));
    ours.extend(theirs.into_iter().filter_map(placed));
    ours
}

/// [`SeriesDetail::on_entry`] of a page whose show has `episodes`, over every device.
pub(crate) fn seasons_on_entry(detail: &SeriesDetail, episodes: &[(u32, f64)]) -> Vec<u32> {
    let files = detail.episodes.iter().chain(&detail.unmatched_files);
    let absent = detail.absent.iter().map(|a| a.season);
    let rows: BTreeSet<u32> = (files.map(|e| e.season).chain(absent))
        .map(|season| season.unwrap_or(1))
        .collect();
    let format = detail.card.format.as_deref();
    rows.into_iter()
        .filter(|season| on_the_entry(episodes, format, *season))
        .collect()
}

/// Whether the card's match has an entry on a tracker's list.
pub(crate) fn has_entry(card: &SeriesCard) -> bool {
    let m = card.match_info.as_ref();
    m.is_some_and(|m| m.anilist_id.is_some() || m.mal_id.is_some())
}

/// The season a mark on an episode with no file goes with, where that is not `season`: its
/// number is the list entry's own, and `season` only the newest one on disk (#2165).
pub(crate) fn counts_in(counted: &BTreeSet<u32>, season: Option<u32>) -> Option<u32> {
    let apart = !counted.contains(&season.unwrap_or(1));
    counted.first().copied().filter(|_| apart)
}

/// Which episodes a tracker's progress says are watched: those of the seasons it counts, from
/// episode 1 and never past the provider's own count (#2155). Any progress at all covers a
/// film, whatever number its file reads as.
pub(crate) struct Tracked {
    pub progress: Option<u32>,
    pub film: bool,
    /// The provider's count, never a guessed one.
    pub total: Option<u32>,
    /// The seasons it counts ([`counted_seasons`]).
    pub seasons: BTreeSet<u32>,
}

impl Tracked {
    pub(crate) fn covers(&self, season: u32, number: f64) -> bool {
        let Some(progress) = self.progress else {
            return false;
        };
        if self.film {
            return progress >= 1;
        }
        self.seasons.contains(&season)
            && number >= 1.0
            && number <= f64::from(progress)
            && self.total.is_none_or(|t| number <= f64::from(t))
    }
}

/// What decides whether a file of one series is watched (#266): played to the end here,
/// whichever season it is, or covered by the tracker's progress. An extra never is.
/// [`Snapshot::ticks_of`] reads it for the pages, [`Snapshot::watched_of`] for the deletes.
pub struct Watched<'a> {
    done: HashSet<&'a str>,
    tracked: Tracked,
}

impl Watched<'_> {
    /// Whether the episode was played to the end here.
    pub(crate) fn here(&self, f: &FileRow) -> bool {
        f.is_episode && self.done.contains(f.episode_key.as_str())
    }

    /// Whether the tracker's progress covers the episode.
    pub(crate) fn tracked(&self, f: &FileRow) -> bool {
        f.is_episode && self.tracked.covers(season_of(f), f.number)
    }

    pub(crate) fn file(&self, f: &FileRow) -> bool {
        self.here(f) || self.tracked(f)
    }
}

/// A series' share of the disk (#266).
pub(crate) struct Usage {
    pub bytes: u64,
    pub watched_bytes: u64,
    pub watched_episodes: u64,
    pub finished: bool,
}

/// The inputs of one series' cube row, gathered in `card_of`.
pub struct CubeFacts<'a> {
    pub total: Option<u32>,
    pub latest_aired: u32,
    pub next_scheduled: Option<u32>,
    pub status: Option<AiringStatus>,
    /// Tracker progress: episodes 1 to this are watched and synced.
    pub tracked: Option<u32>,
    /// Distinct whole episode numbers on disk.
    pub on_disk: &'a BTreeSet<u32>,
    /// Episode numbers finished here, in the `completed` table.
    pub watched_here: &'a BTreeSet<u32>,
}

/// One state code per episode from 1 to the total, the cube row every
/// surface draws (the shell's `Tokens.cubeStates` holds the colours). A new
/// state is a new code here and a new entry there. Precedence, high first:
///   w  watched and tracked online (tracker progress covers it)
///   l  watched here, not tracked
///   d  on disk, untouched
///   m  missing: aired, not on disk, and a later episode is
///   g  not downloaded: aired, not on disk, nothing later is
///   f  not aired yet
/// Downloading (t) and error (e) are client states; the Downloads page lays
/// them over this row, the core does not know them per card.
pub fn cubes(f: &CubeFacts) -> String {
    let last_disk = f.on_disk.iter().next_back().copied().unwrap_or(0);
    let tracked = f.tracked.unwrap_or(0);
    let total = match f.total.filter(|t| *t > 0) {
        Some(t) => t,
        None => f.latest_aired.max(last_disk).max(tracked),
    }
    .min(CUBES_MAX);
    if total == 0 {
        return String::new();
    }
    let still_airing = f.next_scheduled.is_some()
        || matches!(
            f.status,
            Some(AiringStatus::Releasing | AiringStatus::NotYetReleased | AiringStatus::Hiatus)
        );
    let aired = if still_airing {
        f.latest_aired
            .max(f.next_scheduled.map_or(0, |n| n.saturating_sub(1)))
            .max(last_disk)
            .max(tracked)
    } else {
        total
    };
    (1..=total)
        .map(|n| {
            if n <= tracked {
                'w'
            } else if f.watched_here.contains(&n) {
                'l'
            } else if f.on_disk.contains(&n) {
                'd'
            } else if n <= aired && n < last_disk {
                'm'
            } else if n <= aired {
                'g'
            } else {
                'f'
            }
        })
        .collect()
}

const DAY: i64 = 86_400;
const WEEK: i64 = 7 * DAY;
/// How far a list's stamp may trail the finish that wrote it: the two are read
/// off different clocks.
const LIST_LAG: i64 = 3_600;
/// How long after someone said they are not rewatching a play still belongs to
/// that answer.
const SITTING: i64 = 12 * 3_600;

/// The next episode and when it should air, for an airing series whose
/// record names no date ahead (a real schedule always wins; `card_of` asks
/// only without one): a date a schedule note gives, else a guess from the
/// episodes already out, `(number, at, predicted)`. The first entry
/// `upcoming` makes that the record does not schedule.
pub fn predict_next(
    airing: &[AiringRow],
    notes: &[NoteRow],
    released: u32,
    total: Option<u32>,
    status: Option<AiringStatus>,
    now: i64,
) -> Option<(u32, i64, bool)> {
    plan(airing, notes, released, total, status, now, true)
        .into_iter()
        .find(|u| {
            u.2 || !airing
                .iter()
                .any(|a| a.number == u.0 && a.aired_at == Some(u.1))
        })
}

/// The episodes still to come and when each lands, `(number, at,
/// predicted)` in number order: every one up to the total when the record
/// has one, else the scheduled ones, else just the next. A date the record
/// schedules is kept as it is. Every other is a guess, made only while the
/// series is airing and one dated episode is out: one cadence on from the
/// date before it. The cadence is the gap between the first two consecutive
/// dated episodes in whole weeks, at least one, else one week; a later break
/// never changes it. `released` is the furthest episode known out, a file
/// on disk counts. A first guess a full day in the past with nothing
/// released moves a week later, as many weeks as it takes, and every guess
/// after it moves with it.
///
/// Schedule notes (#418) come in under the record: a dated note counts as
/// scheduled for an episode the record gives no date, and an episode a note
/// without a date covers is never guessed, nor is any after it until a date
/// is known, so a season on a break shows nothing made up.
pub fn upcoming(
    airing: &[AiringRow],
    notes: &[NoteRow],
    released: u32,
    total: Option<u32>,
    status: Option<AiringStatus>,
    now: i64,
) -> Vec<(u32, i64, bool)> {
    plan(airing, notes, released, total, status, now, false)
}

/// `upcoming`, stopping at the first guess when `first_guess` is set.
fn plan(
    airing: &[AiringRow],
    notes: &[NoteRow],
    released: u32,
    total: Option<u32>,
    status: Option<AiringStatus>,
    now: i64,
    first_guess: bool,
) -> Vec<(u32, i64, bool)> {
    let mut dated: Vec<(u32, i64)> = airing
        .iter()
        .filter_map(|a| a.aired_at.map(|at| (a.number, at)))
        .collect();
    for note in notes {
        let When::On(at) = note.when else { continue };
        for n in note.first..=note.last.min(note.first.saturating_add(CUBES_MAX)) {
            if !dated.iter().any(|d| d.0 == n) {
                dated.push((n, at));
            }
        }
    }
    dated.sort_unstable();
    let held = |n: u32| {
        notes
            .iter()
            .any(|x| !matches!(x.when, When::On(_)) && x.covers(n))
    };
    let aired: Vec<(u32, i64)> = dated.iter().copied().filter(|(_, at)| *at <= now).collect();
    let released = released.max(aired.last().map_or(0, |a| a.0));
    let scheduled: Vec<(u32, i64)> = dated
        .iter()
        .copied()
        .filter(|(n, at)| *at > now && *n > released)
        .collect();
    let total = total.filter(|t| *t > 0);
    let last = match total {
        Some(t) => t,
        None => scheduled.last().map_or(released + 1, |s| s.0),
    };
    let cadence = aired
        .windows(2)
        .find(|w| w[1].0 == w[0].0 + 1)
        .map_or(WEEK, |w| {
            let weeks = ((w[1].1 - w[0].1) as f64 / WEEK as f64).round() as i64;
            weeks.max(1) * WEEK
        });
    let can_guess = status == Some(AiringStatus::Releasing);
    // The date each guess counts on from: the newest one before it
    let mut anchor = aired.last().copied();
    let mut out = Vec::new();
    for n in released + 1..=last.min(released + CUBES_MAX) {
        if let Some(&(_, at)) = scheduled.iter().find(|s| s.0 == n) {
            out.push((n, at, false));
            anchor = Some((n, at));
            continue;
        }
        if held(n) {
            anchor = None;
            continue;
        }
        let Some((an, aat)) = anchor.filter(|_| can_guess) else {
            continue;
        };
        let mut at = aat + i64::from(n - an) * cadence;
        if at + DAY <= now {
            at += ((now - at - DAY) / WEEK + 1) * WEEK;
        }
        out.push((n, at, true));
        if first_guess {
            break;
        }
        anchor = Some((n, at));
    }
    out
}

/// The three segments of the strip on a card, as fractions of 0 to 1. The
/// port of `computeCardProgress`: watched, aired but unwatched (only while
/// the show is still releasing), and the unknown-total cap.
pub fn strip(
    watched: Option<u32>,
    total: Option<u32>,
    latest_aired: u32,
    next_scheduled: Option<u32>,
    latest_downloaded: u32,
    status: Option<AiringStatus>,
) -> Strip {
    let mut released = latest_aired
        .max(next_scheduled.map_or(0, |n| n.saturating_sub(1)))
        .max(latest_downloaded);
    let known_total = total.filter(|t| *t > 0);
    let finished = status == Some(AiringStatus::Finished);
    if let (true, Some(t)) = (finished, known_total) {
        released = t;
    }
    let fully_released = finished || known_total.is_some_and(|t| released >= t);
    // No tracker entry means there is no watch progress to be behind on, so
    // an untracked card never paints the aired-unwatched segment.
    let show_behind = watched.is_some() && !fully_released;

    if let Some(t) = known_total {
        let t = f64::from(t);
        let pct = |n: u32| (f64::from(n) / t).clamp(0.0, 1.0);
        return Strip {
            watched: pct(watched.unwrap_or(0)),
            aired_unwatched: if show_behind { pct(released) } else { 0.0 },
            unknown: 0.0,
        };
    }

    let extent = released.max(watched.unwrap_or(0));
    if extent == 0 {
        return Strip {
            watched: 0.0,
            aired_unwatched: 0.0,
            unknown: 0.0,
        };
    }
    let usable = 1.0 - UNKNOWN_TAIL;
    let pct = |n: u32| (f64::from(n) / f64::from(extent) * usable).clamp(0.0, usable);
    Strip {
        watched: pct(watched.unwrap_or(0)),
        aired_unwatched: if show_behind { pct(released) } else { 0.0 },
        unknown: UNKNOWN_TAIL,
    }
}

/// The port of `classifyWatchProgress`. Reachable is the highest episode
/// that could be played today: the later of the latest aired one and the
/// latest one on disk, because plenty of shows carry no air dates at all.
pub fn watched_state(
    watched: Option<u32>,
    total: Option<u32>,
    latest_aired: u32,
    latest_downloaded: u32,
) -> WatchedState {
    let Some(w) = watched else {
        return WatchedState::Unknown;
    };
    let known_total = total.filter(|t| *t > 0);
    if known_total.is_some_and(|t| w >= t) {
        return WatchedState::CaughtUp;
    }
    let reachable = latest_aired.max(latest_downloaded);
    if reachable > 0 && w < reachable {
        return WatchedState::Behind;
    }
    if known_total.is_none() {
        return WatchedState::Unknown;
    }
    WatchedState::CaughtUp
}

/// The known total, else the aired estimate (the later of aired and
/// watched) marked as one. The port of `formatWatchedLabel`'s denominator.
pub fn total_with_estimate(
    total: Option<u32>,
    latest_aired: u32,
    watched: Option<u32>,
) -> (Option<u32>, bool) {
    if let Some(t) = total.filter(|t| *t > 0) {
        return (Some(t), false);
    }
    if latest_aired > 0 {
        return (Some(latest_aired.max(watched.unwrap_or(0))), true);
    }
    (None, false)
}

/// Done with it: nothing left to see and nothing more coming, the state a
/// non-rewatcher files a series away under. The tracker's own COMPLETED
/// outranks everything: the user said done, and a stale stored status that
/// still says releasing must not second-guess them (the airing refresh's
/// status write may not have landed yet), so a completed series leaves the
/// grid and the airing rail the same day they mark it. Without the
/// tracker's word, a still-releasing series is never done with: caught up
/// is current, not finished, however little there is left to wait for.
/// Otherwise the watched count has to reach a published total. An
/// estimated total never counts: it is the later of aired and watched, so
/// it only says how far the user has got, and reaching the newest episode
/// on hand is not the same as the show being over. A film is the one
/// exception that needs no total, since seeing it once is all there is.
pub fn watched_out(c: &SeriesCard) -> bool {
    if c.list_status == Some(ListStatus::Completed) {
        return true;
    }
    if c.status == Some(AiringStatus::Releasing) {
        return false;
    }
    let Some(w) = c.watched.filter(|w| *w > 0) else {
        return false;
    };
    if is_film(c) {
        return true;
    }
    if c.total_is_estimate {
        return false;
    }
    c.total_episodes.is_some_and(|t| w >= t)
}

/// A rewatch of a Completed series under way here (#1677), on this
/// device's own clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rewatch {
    /// When the watch before it ended: what was finished after this is
    /// the rewatch's own.
    pub after: i64,
    /// The rewatch's first trace here, its first finish or the play: a
    /// resume point written before it is left from earlier.
    pub began: i64,
}

/// The rewatch of a Completed series, or None when it is not being
/// rewatched (#1677). Episodes are given by their place in the order on
/// disk, `last` the place of the last one.
///
/// A rewatch is the last play here, `view` (the episode and when), within
/// the week before `now`, of an episode the watch log shows finished before
/// that play began: an episode played again. The play that finishes a
/// series the first time is of an episode not finished before, and so is
/// the last play before a finish on another device, so neither counts.
/// Playing only the last episode again is no rewatch either (CONTEXT.md,
/// Rewatch), unless the rewatch has already finished something.
///
/// When the first watch was elsewhere the log has no finish from it. The list
/// has: `listed` is when its entry last changed, on the tracker's clock, and a
/// play well after a show was completed is a play of a show already seen
/// (#1915). What was finished here since then is then the rewatch's own, the
/// furthest episode with it, which would otherwise read as the watch before.
/// Closer than [`LIST_LAG`] is the write that followed the last finish.
///
/// The watch before ended with the newest finish, before the play, of the
/// furthest episode finished here: the last one, or the furthest this
/// device saw when the rest was watched elsewhere. Going back to an earlier
/// episode mid-rewatch leaves that end where it was. The rewatch ends once
/// the last episode is finished after it. A play stamped after `now` is a
/// clock that ran ahead, not a rewatch.
pub fn rewatch_since(
    status: Option<ListStatus>,
    view: Option<(usize, i64)>,
    finishes: &[(usize, i64)],
    listed: Option<i64>,
    last: usize,
    now: i64,
) -> Option<Rewatch> {
    let (played, viewed) =
        view.filter(|(_, v)| status == Some(ListStatus::Completed) && *v <= now && now - v < WEEK)?;
    let before = || finishes.iter().filter(|(_, when)| *when < viewed);
    let after = if before().any(|(at, _)| *at == played) {
        let top = before().map(|(at, _)| *at).max()?;
        let ended = before()
            .filter(|(at, _)| *at == top)
            .map(|(_, when)| *when)
            .max()?;
        // A finish of the last one ended a watch whatever the list's date says
        listed
            .filter(|l| top < last && ended - l > LIST_LAG)
            .unwrap_or(ended)
    } else {
        listed.filter(|l| viewed - l > LIST_LAG)?
    };
    let first_own = finishes
        .iter()
        .filter(|(_, when)| *when > after)
        .map(|(_, when)| *when)
        .min();
    if played >= last && first_own.is_none() {
        return None;
    }
    let ended = finishes
        .iter()
        .any(|(at, when)| *at == last && *when > after);
    (!ended).then_some(Rewatch {
        after,
        began: first_own.map_or(viewed, |w| w.min(viewed)),
    })
}

/// Every card being rewatched, newest play first; a hidden or missing
/// series is none of Continue's business.
pub fn rewatch_shelf(cards: &[SeriesCard]) -> Vec<SeriesCard> {
    let mut out: Vec<SeriesCard> = cards
        .iter()
        .filter(|c| !c.hidden && !c.missing && c.rewatching)
        .cloned()
        .collect();
    out.sort_by_key(|c| std::cmp::Reverse(c.last_viewed_at));
    out
}

/// A film, by our own kind or the provider's format.
pub fn is_film(c: &SeriesCard) -> bool {
    c.kind == SeriesKind::Movie || c.format.as_deref() == Some("MOVIE")
}

/// The season label the library groups by: "Fall 2025". `word` is the
/// provider's own season (AniList's WINTER, SPRING, SUMMER, FALL, any
/// case), title-cased and joined with `year`, else with the start date's
/// year. Without a word the season comes from the start date's month
/// (Jan to Mar Winter, Apr to Jun Spring, Jul to Sep Summer, Oct to Dec
/// Fall) and the year from the same date. A year alone is not a season,
/// and a word with no year anywhere is not one either.
pub fn season_label(
    word: Option<&str>,
    start_date: Option<&str>,
    year: Option<u32>,
) -> Option<String> {
    let date_year = start_date
        .and_then(|d| d.get(..4))
        .and_then(|y| y.parse::<u32>().ok())
        .filter(|y| *y > 0);
    let date_month = start_date
        .and_then(|d| d.get(5..7))
        .and_then(|m| m.parse::<u32>().ok())
        .filter(|m| (1..=12).contains(m));
    let from_word = word.map(str::trim).filter(|w| !w.is_empty()).and_then(|w| {
        let mut chars = w.chars();
        let first = chars.next()?.to_uppercase().collect::<String>();
        let rest = chars.as_str().to_lowercase();
        Some(format!("{first}{rest}"))
    });
    let (name, label_year) = match from_word {
        Some(name) => (name, year.or(date_year)?),
        None => {
            let name = match date_month? {
                1..=3 => "Winter",
                4..=6 => "Spring",
                7..=9 => "Summer",
                _ => "Fall",
            };
            (name.to_string(), date_year?)
        }
    };
    Some(format!("{name} {label_year}"))
}

/// `episodes` is (file id, season, number) in season then number order.
/// `last_completed` is the most recently completed episode's season and
/// number. A tracker's progress counts episodes of the first season on
/// disk, since AniList numbers one season per entry and a folder matched to
/// a second season's entry holds that season's files: progress 2 against
/// S02E01 to S02E03 is S02E02, not S01E02. With something watched, the episode after it in
/// (season, number) order: the next number of the same season, else the
/// first episode past it, which is how finishing S01E10 lands on S02E01.
/// With nothing watched, the first one on disk, above zero when a tracker
/// entry says the series has been started at all.
pub fn next_up(
    episodes: &[(u64, u32, f64)],
    last_completed: Option<(u32, f64)>,
    tracker_progress: Option<u32>,
) -> Option<u64> {
    let first_season = episodes
        .iter()
        .find(|(_, s, n)| *s > 0 && *n > 0.0)
        .map_or(1, |(_, s, _)| *s);
    let progress = tracker_progress
        .filter(|p| *p > 0)
        .map(|p| (first_season, f64::from(p)));
    let last = match (last_completed.filter(|(_, n)| *n > 0.0), progress) {
        (Some(a), Some(b)) => Some(if after(a, b) { a } else { b }),
        (a, b) => a.or(b),
    };
    if let Some((season, number)) = last {
        return episodes
            .iter()
            .find(|(_, s, n)| *s == season && *n == number + 1.0)
            .or_else(|| {
                episodes
                    .iter()
                    .find(|(_, s, n)| after((*s, *n), (season, number)))
            })
            .map(|(f, _, _)| *f);
    }
    if tracker_progress.is_some() {
        return episodes
            .iter()
            .find(|(_, _, n)| *n > 0.0)
            .map(|(f, _, _)| *f);
    }
    episodes.first().map(|(f, _, _)| *f)
}

/// The schedule around now, three days back to eight ahead, soonest first:
/// what Home's week lays on its days (#236). Episodes sharing one instant are
/// one drop, the first carrying the last as `through`. `here` holds the
/// episode numbers of the drop's season on disk, plus the tracker's progress.
pub(super) fn week_airings(
    airing: &[AiringRow],
    season: Option<u32>,
    here: &BTreeSet<u32>,
    watched: Option<u32>,
    now: i64,
) -> Vec<WeekDrop> {
    let mut near: Vec<(i64, u32)> = airing
        .iter()
        .filter_map(|a| a.aired_at.map(|at| (at, a.number)))
        .filter(|(at, _)| *at >= now - 3 * DAY && *at < now + 8 * DAY)
        .collect();
    near.sort_unstable();
    let landed = |n: u32| here.contains(&n) || watched.is_some_and(|w| w >= n);
    let mut out: Vec<WeekDrop> = Vec::new();
    for (at, number) in near {
        if let Some(last) = out.last_mut().filter(|l| time::to_secs(l.at) == at) {
            last.through = Some(number);
            last.here = last.here && landed(number);
            continue;
        }
        out.push(WeekDrop {
            episode: number,
            through: None,
            season,
            at: time::from_secs(at),
            here: landed(number),
        });
    }
    out
}

/// Whether `a` comes after `b` in (season, number) order.
fn after(a: (u32, f64), b: (u32, f64)) -> bool {
    a.0 > b.0 || (a.0 == b.0 && a.1 > b.1)
}
/// The highest episode that has aired, and the earliest one still to come.
/// An AniList schedule carries no season.
pub(super) fn aired_and_scheduled(airing: &[AiringRow], now: i64) -> (u32, Option<NextEpisode>) {
    let mut latest_aired = 0;
    let mut next_scheduled: Option<NextEpisode> = None;
    for a in airing {
        let Some(at) = a.aired_at else { continue };
        if at <= now {
            latest_aired = latest_aired.max(a.number);
        } else if next_scheduled.is_none_or(|n| at < n.at) {
            next_scheduled = Some(NextEpisode {
                season: None,
                number: a.number,
                at,
            });
        }
    }
    (latest_aired, next_scheduled)
}

impl Snapshot {
    /// The furthest episode known out, the count the upcoming list starts
    /// past: aired by date, one short of the next scheduled, within the
    /// tracker's progress, or on disk. Only the card's own season counts
    /// for a TVmaze match, whose numbers restart, so there what aired is
    /// read off that season rather than `latest_aired`, which counts every
    /// season on disk; a file numbered past a known total is a stray, not a
    /// release.
    pub(crate) fn released_of(
        &self,
        row: &SeriesRow,
        episodes: &[&FileRow],
        total: Option<u32>,
        latest_aired: u32,
        next_scheduled: Option<NextEpisode>,
        tracked: Option<u32>,
    ) -> u32 {
        let season = self.card_season(row);
        let total = total.filter(|t| *t > 0);
        let latest_aired = match season {
            Some(_) => {
                let now = time::to_secs(self.now);
                self.airing_of(row)
                    .iter()
                    .filter(|a| a.aired_at.is_some_and(|at| at <= now))
                    .map(|a| a.number)
                    .max()
                    .unwrap_or(0)
            }
            None => latest_aired,
        };
        let on_disk = episodes
            .iter()
            .filter(|f| season.is_none_or(|s| f.season.unwrap_or(1) == s))
            .filter(|f| f.number >= 1.0 && f.number.fract() == 0.0)
            .map(|f| f.number as u32)
            .filter(|n| total.is_none_or(|t| *n <= t))
            .max()
            .unwrap_or(0);
        let before_next = next_scheduled
            .filter(|n| n.season == season)
            .map_or(0, |n| n.number.saturating_sub(1));
        latest_aired
            .max(on_disk)
            .max(before_next)
            .max(tracked.unwrap_or(0))
    }

    /// What ticks an episode of `row` on the series page and in a host's read.
    pub(crate) fn ticks_of(&self, row: &SeriesRow) -> Watched<'_> {
        self.watched_in(row, self.counted_seasons(row))
    }

    /// What counts as watched for the disk counts and the deletes across the library, where
    /// nobody has looked at the ticks first. A folder with more than one season may be matched
    /// to any of them, so there the tracker's progress counts for nothing and only what was
    /// finished here does. So it is with specials alone, but for an entry of specials or OVAs.
    pub fn watched_of(&self, row: &SeriesRow) -> Watched<'_> {
        let episodes = self.files_of(row.id).iter().filter(|f| f.is_episode);
        let on_disk: BTreeSet<u32> = episodes.map(season_of).collect();
        let format = row.media.as_ref().and_then(|m| m.format.as_deref());
        let specials = on_disk.contains(&0);
        let sure = on_disk.len() <= 1 && (!specials || specials_are_episodes(format));
        let seasons = sure.then(|| self.counted_seasons(row));
        self.watched_in(row, seasons.unwrap_or_default())
    }

    pub(crate) fn counted_seasons(&self, row: &SeriesRow) -> BTreeSet<u32> {
        let episodes = self.files_of(row.id).iter().filter(|f| f.is_episode);
        let format = row.media.as_ref().and_then(|m| m.format.as_deref());
        counted_seasons(episodes.map(|f| (season_of(f), f.number)), format)
    }

    /// The files of `row` played to the end here, in a rewatch under way or before it.
    pub(crate) fn finished_here(&self, row: &SeriesRow) -> HashSet<u64> {
        let done = self.completed.get(&row.id).into_iter().flatten();
        let done: HashSet<&str> = done.map(|(key, _)| key.as_str()).collect();
        let files = self.files_of(row.id).iter();
        files
            .filter(|f| f.is_episode && done.contains(f.episode_key.as_str()))
            .map(|f| f.id)
            .collect()
    }

    fn watched_in(&self, row: &SeriesRow, seasons: BTreeSet<u32>) -> Watched<'_> {
        let media = row.media.as_ref();
        Watched {
            done: self.done_keys(row),
            tracked: Tracked {
                progress: self.tracker(row).map(|e| e.progress),
                film: row.kind == SeriesKind::Movie,
                total: media.and_then(|m| m.episodes).filter(|t| *t > 0),
                seasons,
            },
        }
    }

    /// [`Self::watched_of`] over the whole history: an episode a rewatch has
    /// not got back to yet was still watched.
    pub fn ever_watched_of(&self, row: &SeriesRow) -> Watched<'_> {
        let mut watched = self.watched_of(row);
        let done = self.completed.get(&row.id).into_iter().flatten();
        watched.done.extend(done.map(|(key, _)| key.as_str()));
        watched
    }

    /// What a series takes on disk, how much of it is watched, and whether it is confirmed
    /// done with (`SeriesCard::finished_watched`).
    pub(crate) fn usage_of(&self, row: &SeriesRow) -> Usage {
        let files = self.files_of(row.id);
        let w = self.watched_of(row);
        let watched: Vec<&FileRow> = files.iter().filter(|f| w.file(f)).collect();
        let mut keys: Vec<&str> = watched.iter().map(|f| f.episode_key.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        Usage {
            bytes: files.iter().map(|f| f.size).sum(),
            watched_bytes: watched.iter().map(|f| f.size).sum(),
            watched_episodes: keys.len() as u64,
            finished: !files.is_empty() && self.finished_watched(row, &w),
        }
    }

    /// Confirmed done with: the provider says Finished, and every episode of the provider's
    /// own count is watched. A guessed or hand-set count never counts, nor does a show still
    /// airing, on hiatus or with no status at all. Only the seasons a list entry counts add up
    /// to the provider's count, and a later season with an episode still to watch keeps the
    /// show from being done with, numbered on from the first or not (#2136). A stray file past
    /// the count, in a season the count reaches, does not.
    pub fn finished_watched(&self, row: &SeriesRow, w: &Watched) -> bool {
        let finished = row
            .media
            .as_ref()
            .and_then(|m| m.status.as_deref())
            .and_then(AiringStatus::from_provider)
            == Some(AiringStatus::Finished);
        if !finished {
            return false;
        }
        let files = self.files_of(row.id);
        if w.tracked.film {
            return files.iter().any(|f| w.file(f));
        }
        let Some(total) = w.tracked.total else {
            return false;
        };
        let counted = self.counted_seasons(row);
        let past = |f: &FileRow| f.number > f64::from(total);
        let reached: BTreeSet<u32> = files
            .iter()
            .filter(|f| f.is_episode && f.number > 0.0 && !past(f))
            .map(season_of)
            .filter(|season| counted.contains(season))
            .collect();
        let later = |f: &&FileRow| {
            let season = season_of(f);
            let stray = past(f) && reached.contains(&season);
            f.is_episode && counted.first() < Some(&season) && !stray
        };
        if files.iter().filter(later).any(|f| !w.file(f)) {
            return false;
        }
        let watched_here: HashSet<u32> = files
            .iter()
            .filter(|f| counted.contains(&season_of(f)) && w.file(f))
            .filter(|f| f.number >= 1.0 && f.number.fract() == 0.0)
            .map(|f| f.number as u32)
            .collect();
        let tracked = |n: u32| {
            let n = f64::from(n);
            counted.iter().any(|s| w.tracked.covers(*s, n))
        };
        (1..=total).all(|n| tracked(n) || watched_here.contains(&n))
    }

    pub fn card(&self, id: u64) -> Option<SeriesCard> {
        self.row(id).map(|row| self.card_of(row))
    }

    pub fn cards(&self) -> Vec<SeriesCard> {
        self.series.iter().map(|row| self.card_of(row)).collect()
    }

    /// [`rewatch_since`] for this series: its list status, its last play
    /// here, and its watch log, each episode by its place among the
    /// episode keys on disk, so two releases of one episode share a place.
    /// The last episode is the last whole-numbered one not past the end of
    /// the list: a trailing recap or a stray file is not the finale. When
    /// the last play was of an extra, the rewatch reads the newest episode
    /// it touched instead, a resume point or a finish.
    pub fn rewatch_since(&self, row: &SeriesRow) -> Option<Rewatch> {
        let now = time::to_secs(self.now);
        let (key, viewed) = self.views.get(&row.id)?;
        // Nothing a week old is a rewatch, whatever the rest says, nor
        // anything from before the person said they are not rewatching, or
        // from the sitting they said it for
        let stopped = self.rewatches.get(&row.id).and_then(|r| r.stopped_at);
        if now - viewed >= WEEK || stopped.is_some_and(|at| *viewed <= at + SITTING) {
            return None;
        }
        let status = self.list_of(row).0;
        if status != Some(ListStatus::Completed) {
            return None;
        }
        let eps = self.episodes_on_disk(row.id);
        let mut keys: Vec<&str> = Vec::new();
        for f in &eps {
            if !keys.contains(&f.episode_key.as_str()) {
                keys.push(&f.episode_key);
            }
        }
        let place = |key: &str| keys.iter().position(|k| *k == key);
        let total = match row.kind {
            SeriesKind::Show => row
                .media
                .as_ref()
                .and_then(|m| m.episodes)
                .filter(|t| *t > 0),
            SeriesKind::Movie => None,
        };
        let last = eps
            .iter()
            .rev()
            .find(|f| {
                f.number.fract() == 0.0 && total.is_none_or(|t| !self.past_the_end(row, f, t))
            })
            .and_then(|f| place(&f.episode_key))?;
        let finishes: Vec<(usize, i64)> = self
            .finishes
            .get(&row.id)
            .into_iter()
            .flatten()
            .filter_map(|(key, at)| Some((place(key)?, *at)))
            .collect();
        let view = place(key).map(|p| (p, *viewed)).or_else(|| {
            let resumes = keys.iter().enumerate().filter_map(|(p, k)| {
                let at = self.resume_at.get(&(row.id, (*k).to_string()))?;
                Some((p, *at))
            });
            resumes
                .chain(finishes.iter().copied())
                .max_by_key(|(_, at)| *at)
        });
        rewatch_since(status, view, &finishes, self.listed_at(row), last, now)
    }

    pub(super) fn card_of(&self, row: &SeriesRow) -> SeriesCard {
        let now = time::to_secs(self.now);
        let files = self.files_of(row.id);
        let episodes = self.episodes_on_disk(row.id);
        let airing = self.airing_of(row);
        let media = row.media.as_ref();
        let imdb = self.imdb.get(&row.id);

        let latest_downloaded = episodes.last().map_or(0.0, |f| f.number).max(0.0) as u32;
        let (latest_aired, next_scheduled) = self.aired_and_next(row, now);
        let status = media
            .and_then(|m| m.status.as_deref())
            .and_then(AiringStatus::from_provider);
        let total = media.and_then(|m| m.episodes);
        // A TVmaze count set by hand runs within the card's season (#283)
        let plan_total = self.season_total(row, total);
        let entry = self.tracker(row);
        let watched = entry.map(|e| e.progress);
        let list = match entry {
            Some(e) => (e.status, e.score),
            None => self.local_list(row),
        };
        let (total_episodes, total_is_estimate) = total_with_estimate(total, latest_aired, watched);

        let code = match row.kind {
            SeriesKind::Movie => Some("Movie".to_string()),
            SeriesKind::Show => episodes
                .last()
                .map(|f| labels::episode_code(f.season, f.number)),
        };

        let on_disk: BTreeSet<u32> = episodes
            .iter()
            .filter(|f| f.number >= 1.0 && f.number.fract() == 0.0)
            .map(|f| f.number as u32)
            .collect();
        let usage = self.usage_of(row);
        // Episodes finished on this device. With no tracker they are all the watched state
        // has to go on: a show watched to its end here reads caught up (#102).
        let done = self.done_keys(row);
        // Counted within the season the card is at, the latest on disk, so a run watched in
        // season 1 never reads as season 2's
        let season_now = episodes.last().map(|f| season_of(f));
        let watched_here: BTreeSet<u32> = episodes
            .iter()
            .filter(|f| Some(season_of(f)) == season_now)
            .filter(|f| f.number >= 1.0 && done.contains(f.episode_key.as_str()))
            .map(|f| f.number as u32)
            .collect();
        let watched_run_here = if row.kind == SeriesKind::Movie {
            None
        } else {
            (1..).take_while(|n| watched_here.contains(n)).last()
        };
        // With no tracker, every episode on disk finished here is caught up, whatever the
        // provider says has aired: the series page's All watched reads the same files, and a
        // show with no final count (TVmaze's To Be Determined) or a second season counted
        // apart would otherwise sit in Catch up with nothing to play (#323)
        let all_here_watched = watched.is_none()
            && !episodes.is_empty()
            && episodes
                .iter()
                .all(|f| done.contains(f.episode_key.as_str()));
        // Each season counts its own episodes and a second release of one counts once
        let distinct_episodes = episodes
            .iter()
            .map(|f| (season_of(f), f.number.to_bits()))
            .collect::<HashSet<_>>()
            .len() as u64;
        let mut card = SeriesCard {
            places: Vec::new(),
            id: row.id,
            film: false,
            kind: row.kind,
            path: row.path.clone(),
            title: self.title_of(row),
            titles: Titles {
                romaji: media.and_then(|m| m.title_romaji.clone()),
                english: media.and_then(|m| m.title_english.clone()),
                native: media.and_then(|m| m.title_native.clone()),
                folder: row.folder_name.clone(),
            },
            poster: row.poster_path.clone(),
            format: media.and_then(|m| m.format.clone()),
            genres: media.map(|m| m.genres.clone()).unwrap_or_default(),
            status,
            hidden: row.hidden,
            missing: row.missing,
            match_info: row.provider.map(|provider| MatchInfo {
                provider,
                anilist_id: row.anilist_id,
                mal_id: row.mal_id,
                tmdb_id: row.tmdb_id,
                tmdb_kind: row.tmdb_kind,
                tvmaze_id: row.tvmaze_id,
                confirmed: row.confirmed,
            }),
            episodes_on_disk: episodes.len() as u64,
            extras_on_disk: (files.len() - episodes.len()) as u64,
            total_episodes,
            total_is_estimate,
            episodes_set: row.episodes_set,
            episodes_set_applied: row.episodes_set_applied,
            count_season: self.card_season(row),
            bytes_on_disk: usage.bytes,
            watched_bytes: usage.watched_bytes,
            watched_on_disk: usage.watched_episodes,
            finished_watched: usage.finished,
            code,
            watched,
            watched_state: if all_here_watched {
                WatchedState::CaughtUp
            } else {
                watched_state(
                    watched.or(watched_run_here),
                    total,
                    latest_aired,
                    latest_downloaded,
                )
            },
            distinct_episodes,
            episodes_here: on_disk.iter().copied().collect(),
            cubes: if row.kind == SeriesKind::Movie {
                String::new()
            } else {
                cubes(&CubeFacts {
                    total,
                    latest_aired,
                    next_scheduled: next_scheduled.map(|n| n.number),
                    status,
                    tracked: watched,
                    on_disk: &on_disk,
                    watched_here: &watched_here,
                })
            },
            strip: strip(
                watched,
                total,
                latest_aired,
                next_scheduled.map(|n| n.number),
                latest_downloaded,
                status,
            ),
            community_score: media
                .and_then(|m| m.average_score)
                .map(|s| f64::from(s) / 10.0),
            my_score: list.1,
            list_status: list.0,
            next_airing: match next_scheduled {
                Some(n) => Some(Airing {
                    episode: n.number,
                    at: time::from_secs(n.at),
                    season: n.season,
                    predicted: false,
                    through: airing
                        .iter()
                        .filter(|a| a.aired_at == Some(n.at) && a.number > n.number)
                        .map(|a| a.number)
                        .max(),
                }),
                None => predict_next(
                    airing,
                    &self.notes_of(row),
                    self.released_of(row, &episodes, plan_total, latest_aired, None, watched),
                    plan_total,
                    status,
                    now,
                )
                .map(|(episode, at, predicted)| Airing {
                    episode,
                    at: time::from_secs(at),
                    season: self.card_season(row),
                    predicted,
                    through: None,
                }),
            },
            week_airings: {
                // Only the card's own season's files count for a TVmaze match
                let season = self.card_season(row);
                let here: BTreeSet<u32> = episodes
                    .iter()
                    .filter(|f| season.is_none_or(|s| f.season.unwrap_or(1) == s))
                    .filter(|f| f.number >= 1.0 && f.number.fract() == 0.0)
                    .map(|f| f.number as u32)
                    .collect();
                week_airings(
                    airing,
                    season,
                    &here,
                    watched.filter(|_| season.is_none()),
                    now,
                )
            },
            last_viewed_at: self.views.get(&row.id).map(|(_, at)| time::from_secs(*at)),
            rewatching: self.rewatch_since(row).is_some(),
            previous_season_finished_at: self.led_into.get(&row.id).map(|at| time::from_secs(*at)),
            added_at: time::from_secs(row.added_at),
            downloaded_at: files.iter().map(|f| f.mtime).max().map(time::from_secs),
            downloading: Vec::new(),
            latest_activity_at: time::from_secs(self.latest_activity(
                row,
                &self.card_episodes(row, &episodes),
                airing,
                files,
                now,
            )),
            franchise: self.franchises.get(&row.id).cloned(),
            year: media.and_then(|m| m.year),
            season: season_label(
                media.and_then(|m| m.season.as_deref()),
                media.and_then(|m| m.start_date.as_deref()),
                media.and_then(|m| m.year),
            ),
            imdb_id: imdb.map(|p| format!("tt{:07}", p.id)),
            imdb_score: imdb.and_then(|p| p.rating).map(|t| f64::from(t) / 10.0),
            imdb_votes: imdb.and_then(|p| p.votes),
            mal_score: self.mal_scores.get(&row.id).copied(),
        };
        card.film = is_film(&card);
        card
    }

    fn title_of(&self, row: &SeriesRow) -> String {
        let media = row.media.as_ref();
        titles::resolve(
            self.lang,
            media.and_then(|m| m.title_romaji.as_deref()),
            media.and_then(|m| m.title_english.as_deref()),
            media.and_then(|m| m.title_native.as_deref()),
            &row.folder_name,
        )
    }

    /// The port of `getAiringSortInfo`: the shown episode's own past air
    /// date, else the latest past-aired on-disk episode's, else the newest
    /// file's mtime, else the day the series was added.
    fn latest_activity(
        &self,
        row: &SeriesRow,
        episodes: &[&FileRow],
        airing: &[AiringRow],
        files: &[FileRow],
        now: i64,
    ) -> i64 {
        let mut best_aired: Option<(i64, u32)> = None;
        for a in airing {
            let Some(at) = a.aired_at else { continue };
            if at > now || !episodes.iter().any(|f| f.number == f64::from(a.number)) {
                continue;
            }
            if best_aired.is_none_or(|(t, _)| at > t) {
                best_aired = Some((at, a.number));
            }
        }
        let highest_on_disk = episodes.last().map_or(0.0, |f| f.number).max(0.0) as u32;
        let shown = highest_on_disk.max(best_aired.map_or(0, |(_, e)| e));
        let shown_air = airing
            .iter()
            .find(|a| a.number == shown)
            .and_then(|a| a.aired_at);
        match shown_air.filter(|t| *t <= now) {
            Some(t) => t,
            None => match best_aired {
                Some((t, _)) => t,
                None => files.iter().map(|f| f.mtime).max().unwrap_or(row.added_at),
            },
        }
    }

    /// The metadata table's row: what is on disk against what is expected.
    pub fn metadata_row(&self, id: u64) -> Option<MetadataRow> {
        let row = self.row(id)?;
        let card = self.card_of(row);
        let media = row.media.as_ref();
        let have = card.episodes_on_disk;
        let expected = media
            .and_then(|m| m.episodes)
            .filter(|t| *t > 0)
            .map(u64::from)
            .or_else(|| match self.episodes_listed(row) as u64 {
                0 => None,
                n => Some(n),
            })
            .or(match row.kind {
                SeriesKind::Movie => Some(1),
                SeriesKind::Show => None,
            });
        let alt_title = media
            .and_then(|m| m.title_romaji.clone())
            .filter(|r| !r.trim().is_empty() && *r != card.title);
        Some(MetadataRow {
            series: card,
            alt_title,
            provider: row.provider,
            have,
            expected,
            extra_on_disk: expected.map_or(0, |e| have.saturating_sub(e)),
        })
    }
}

/// What every job uses to build a `SeriesChanged` batch: the cards for
/// exactly these series, in the order asked for.
pub fn cards_for(
    conn: &Connection,
    images_dir: &Path,
    ids: &[u64],
) -> Result<Vec<SeriesCard>, CoreError> {
    let snap = Snapshot::load(conn, images_dir, time::now(), Some(ids))?;
    Ok(ids.iter().filter_map(|id| snap.card(*id)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tracker_counts_the_first_season_and_the_ones_that_run_on() {
        let counted = |rows: &[(u32, f64)]| {
            let seasons = counted_seasons(rows.iter().copied(), Some("TV"));
            seasons.into_iter().collect::<Vec<_>>()
        };
        assert_eq!(counted(&[(1, 1.0), (1, 12.0), (2, 1.0), (2, 12.0)]), [1]);
        assert_eq!(counted(&[(1, 1.0), (1, 12.0), (2, 13.0)]), [1, 2]);
        assert_eq!(counted(&[(2, 1.0), (2, 2.0)]), [2]);
        // Season 3 starts again, and neither a special nor an episode 0 is a start
        assert_eq!(counted(&[(1, 12.0), (2, 13.0), (3, 1.0)]), [1, 2]);
        assert_eq!(counted(&[(0, 1.0), (1, 0.0), (2, 1.0)]), [2]);
        // Specials alone are counted by an entry of their own, and not by a TV show's
        let specials = [(0, 1.0), (0, 2.0)];
        assert_eq!(counted(&specials), [1]);
        for (format, season) in [
            ("SPECIAL", 0),
            ("OVA", 0),
            ("ONA", 0),
            ("TV_SHORT", 0),
            ("TV", 1),
        ] {
            let seasons = counted_seasons(specials.into_iter(), Some(format));
            assert_eq!(seasons, BTreeSet::from([season]), "{format}");
        }
        assert_eq!(counted(&[]), [1]);
    }

    #[test]
    fn a_mark_is_on_the_entry_in_the_seasons_it_counts() {
        let two = [(1, 1.0), (1, 12.0), (2, 1.0), (2, 12.0)];
        let on = |rows: &[(u32, f64)], season| on_the_entry(rows, Some("TV"), season);
        assert!(on(&two, 1) && !on(&two, 2) && !on(&two, 0));
        assert!(on(&two[2..], 2) && on(&two[2..], 1));
        assert!(on(&[(1, 12.0), (2, 13.0)], 2));
        // A season with no episode anywhere, and a show with none at all
        assert!(!on(&two[..2], 2));
        assert!(on(&[], 1) && on(&[], 2));
        let specials = [(0, 1.0), (0, 2.0)];
        for (format, counts) in [(Some("TV"), false), (Some("ONA"), true), (None, true)] {
            assert_eq!(on_the_entry(&specials, format, 0), counts, "{format:?}");
        }
    }

    #[test]
    fn a_file_elsewhere_that_names_no_season_says_nothing_beside_our_own() {
        let theirs = [(None, 1.0), (Some(3), 1.0)];
        let ours = vec![(2, 1.0)];
        assert_eq!(on_every_device(ours, theirs), [(2, 1.0), (3, 1.0)]);
        // A special is no season to go by
        let special = vec![(0, 1.0)];
        let all = [(0, 1.0), (1, 1.0), (3, 1.0)];
        assert_eq!(on_every_device(special, theirs), all);
    }

    #[test]
    fn season_label_rules() {
        // AniList's word wins, title-cased, with its seasonYear.
        assert_eq!(
            season_label(Some("FALL"), Some("2012-10-09"), Some(2012)),
            Some("Fall 2012".into())
        );
        // A word without seasonYear takes the year off the start date.
        assert_eq!(
            season_label(Some("WINTER"), Some("2018-01-11"), None),
            Some("Winter 2018".into())
        );
        // seasonYear outranks the date's year: a Winter season that starts
        // in December belongs to the next year.
        assert_eq!(
            season_label(Some("winter"), Some("2023-12-28"), Some(2024)),
            Some("Winter 2024".into())
        );
        // No word: the month decides, the date supplies the year.
        assert_eq!(
            season_label(None, Some("2016-01-06"), None),
            Some("Winter 2016".into())
        );
        assert_eq!(
            season_label(None, Some("2016-03-31"), None),
            Some("Winter 2016".into())
        );
        assert_eq!(
            season_label(None, Some("2016-04-01"), None),
            Some("Spring 2016".into())
        );
        assert_eq!(
            season_label(None, Some("2016-07-12"), None),
            Some("Summer 2016".into())
        );
        assert_eq!(
            season_label(None, Some("2016-09-30"), None),
            Some("Summer 2016".into())
        );
        assert_eq!(
            season_label(None, Some("2016-10-01"), None),
            Some("Fall 2016".into())
        );
        assert_eq!(
            season_label(None, Some("2016-12-31"), None),
            Some("Fall 2016".into())
        );
        // Without a word the date's year is the label's year even when
        // `year` disagrees: the date is the only thing that named the season.
        assert_eq!(
            season_label(None, Some("2019-07-08"), Some(2020)),
            Some("Summer 2019".into())
        );
        // Nothing to derive from: a year alone, a word alone, or no date.
        assert_eq!(season_label(None, None, Some(2016)), None);
        assert_eq!(season_label(Some("FALL"), None, None), None);
        assert_eq!(season_label(None, None, None), None);
        assert_eq!(season_label(Some(""), None, Some(2016)), None);
        // Garbage dates derive nothing.
        assert_eq!(season_label(None, Some("2016"), None), None);
        assert_eq!(season_label(None, Some("0000-00-00"), None), None);
        assert_eq!(season_label(None, Some("2016-13-01"), None), None);
    }

    /// A rewatch is the last play, within the week, of an episode finished
    /// before; it began after the watch before it ended, and ends when the
    /// last episode is finished again.
    #[test]
    fn a_rewatch_is_a_play_of_an_episode_finished_before() {
        let now = 100 * DAY;
        let done = Some(ListStatus::Completed);
        // Twelve episodes, places 0 to 11, all finished a month ago
        let first: Vec<(usize, i64)> = (0..12).map(|n| (n, now - 30 * DAY + n as i64)).collect();
        let end = now - 30 * DAY + 11;
        let with = |more: &[(usize, i64)]| [first.as_slice(), more].concat();
        let at = |view: Option<(usize, i64)>, log: &[(usize, i64)]| {
            rewatch_since(done, view, log, None, 11, now).map(|r| r.after)
        };

        // Episode one played again two days ago: a rewatch since the first watch ended
        assert_eq!(at(Some((0, now - 2 * DAY)), &first), Some(end));
        // Finished, and the next not started yet: still the same rewatch
        let one = with(&[(0, now - DAY)]);
        assert_eq!(at(Some((0, now - 2 * DAY)), &one), Some(end));
        // On to episode two; a score edit or any other list write changes nothing here
        assert_eq!(at(Some((1, now - 60)), &one), Some(end));
        // The last episode finished again: the rewatch is over
        let all = with(
            &(0..12)
                .map(|n| (n, now - DAY + n as i64))
                .collect::<Vec<_>>(),
        );
        assert_eq!(at(Some((11, now - DAY)), &all), None);
        // Nothing played here, played more than a week ago, or a clock that ran ahead
        assert_eq!(at(None, &first), None);
        assert_eq!(at(Some((0, now - WEEK)), &first), None);
        assert_eq!(at(Some((0, now - WEEK + 60)), &first), Some(end));
        assert_eq!(at(Some((0, now + DAY)), &first), None);

        // A first watch is no rewatch: the play that finished it was of an episode not finished before
        let straight: Vec<(usize, i64)> = (0..12).map(|n| (n, now - DAY + n as i64 * 60)).collect();
        assert_eq!(at(Some((11, now - DAY + 11 * 60 - 30)), &straight), None);
        // Nor the last play before a finish elsewhere: one to ten here, then the tracker says done
        let ten: Vec<(usize, i64)> = (0..10).map(|n| (n, now - DAY + n as i64 * 60)).collect();
        assert_eq!(at(Some((9, now - DAY + 9 * 60 - 30)), &ten), None);
        // Nor the last two finished out of order, twelve and then eleven
        let swapped = [&straight[..10], &[(11, now - 120), (10, now - 60)]].concat();
        assert_eq!(at(Some((10, now - 90)), &swapped), None);
        // A series never finished here has no watch before to play again
        assert_eq!(at(Some((0, now - DAY)), &[]), None);

        // Back to an earlier episode mid-rewatch: one and two finished
        // again, three stopped short, then two opened again. The rewatch
        // still began where the first watch ended, so three is still its place
        let back = with(&[(0, now - 3 * DAY), (1, now - 2 * DAY)]);
        assert_eq!(at(Some((1, now - 60)), &back), Some(end));
        // It began with its first finish, which the play came after
        assert_eq!(
            rewatch_since(done, Some((1, now - 60)), &back, None, 11, now),
            Some(Rewatch {
                after: end,
                began: now - 3 * DAY
            })
        );
        // Nothing finished again yet: it began with the play
        assert_eq!(
            rewatch_since(done, Some((3, now - 60)), &first, None, 11, now),
            Some(Rewatch {
                after: end,
                began: now - 60
            })
        );

        // Playing only the last episode again is no rewatch (CONTEXT.md)
        assert_eq!(at(Some((11, now - DAY)), &first), None);
        // Within a rewatch that has finished the rest, the finale is part of it
        let to_eleven = with(
            &(0..11)
                .map(|n| (n, now - 2 * DAY + n as i64))
                .collect::<Vec<_>>(),
        );
        assert_eq!(at(Some((11, now - DAY)), &to_eleven), Some(end));

        // Ten here and the last two elsewhere: the watch before ended with
        // ten, the furthest this device finished, and a step back keeps it
        let ten_end = now - 30 * DAY + 9;
        let here: Vec<(usize, i64)> = first[..10].to_vec();
        let again = [here.as_slice(), &[(0, now - 2 * DAY), (1, now - DAY)]].concat();
        assert_eq!(at(Some((0, now - 60)), &again), Some(ten_end));

        // Only Completed counts
        for status in [
            None,
            Some(ListStatus::Watching),
            Some(ListStatus::Repeating),
            Some(ListStatus::Dropped),
            Some(ListStatus::Paused),
        ] {
            assert_eq!(
                rewatch_since(status, Some((0, now - DAY)), &first, None, 11, now),
                None,
                "{status:?}"
            );
        }
    }

    /// The first watch was elsewhere: the list says when the show was
    /// completed, and what is played well after that is a rewatch (#1915).
    #[test]
    fn a_play_long_after_the_list_was_completed_is_a_rewatch() {
        let now = 100 * DAY;
        let listed = now - 30 * DAY;
        let at = |view: (usize, i64), log: &[(usize, i64)], listed: i64| {
            rewatch_since(
                Some(ListStatus::Completed),
                Some(view),
                log,
                Some(listed),
                11,
                now,
            )
            .map(|r| r.after)
        };
        let four: Vec<(usize, i64)> = (0..4).map(|n| (n, now - 2 * DAY + n as i64)).collect();
        // Four finished here, the fifth being played
        assert_eq!(at((4, now - 60), &four, listed), Some(listed));
        // The furthest one opened again: its finish is the rewatch's, not the first watch's
        assert_eq!(at((3, now - 60), &four, listed), Some(listed));
        // The mark that completed the show lands seconds off the last finish, either side
        let all: Vec<(usize, i64)> = (0..12).map(|n| (n, now - 9 * DAY + n as i64)).collect();
        let end = now - 9 * DAY + 11;
        assert_eq!(at((0, now - 60), &all, end - 5), Some(end));
        assert_eq!(at((0, now - 60), &all, end + 5), Some(end));
        // Watched to the end here since the list was completed: the next one starts over
        assert_eq!(at((0, now - 60), &all, now - 400 * DAY), Some(end));
        // Completed on the list after the play: the play was the first watch's
        assert_eq!(at((4, now - 60), &four, now - 30), None);
        // Only the last episode played again is no rewatch
        assert_eq!(at((11, now - 60), &[], listed), None);
    }

    /// Two seasons on disk: the episode after S02E03 is S02E04, never
    /// S01E04; finishing season 1 lands on season 2's first; a tracker's
    /// progress is season 1's and never outranks a later season's history.
    #[test]
    fn next_up_walks_within_the_season_then_into_the_next() {
        let mut disk: Vec<(u64, u32, f64)> = (1..=10u32)
            .map(|n| (u64::from(n), 1, f64::from(n)))
            .collect();
        disk.extend((1..=8u32).map(|n| (20 + u64::from(n), 2, f64::from(n))));
        assert_eq!(next_up(&disk, Some((2, 3.0)), None), Some(24));
        assert_eq!(next_up(&disk, Some((1, 10.0)), None), Some(21));
        assert_eq!(next_up(&disk, Some((1, 3.0)), None), Some(4));
        assert_eq!(next_up(&disk, Some((2, 3.0)), Some(10)), Some(24));
        assert_eq!(next_up(&disk, Some((2, 8.0)), None), None);
        assert_eq!(next_up(&disk, None, None), Some(1));
    }

    /// A folder matched to a second season's AniList entry: the tracker's
    /// progress counts that season's episodes, so progress 2 resumes at
    /// S02E03, and a finished season has nothing next rather than S02E01.
    #[test]
    fn next_up_reads_tracker_progress_against_the_season_on_disk() {
        let disk: Vec<(u64, u32, f64)> = (1..=3u32)
            .map(|n| (578 + u64::from(n), 2, f64::from(n)))
            .collect();
        assert_eq!(next_up(&disk, None, Some(2)), Some(581));
        assert_eq!(next_up(&disk, None, Some(3)), None);
        assert_eq!(next_up(&disk, None, Some(0)), Some(579));
        // Local history in the same season still wins when it is further on.
        assert_eq!(next_up(&disk, Some((2, 2.0)), Some(1)), Some(581));
        // Season 0 specials never decide which season the progress counts.
        let mut with_specials = vec![(1u64, 0, 1.0)];
        with_specials.extend(disk.iter().copied());
        assert_eq!(next_up(&with_specials, None, Some(2)), Some(581));
    }

    #[cfg(test)]
    fn card() -> SeriesCard {
        use std::time::UNIX_EPOCH;
        SeriesCard {
            places: Vec::new(),
            id: 1,
            kind: SeriesKind::Show,
            path: String::new(),
            title: String::new(),
            titles: Titles {
                romaji: None,
                english: None,
                native: None,
                folder: String::new(),
            },
            poster: None,
            format: None,
            film: false,
            genres: Vec::new(),
            status: Some(AiringStatus::Finished),
            hidden: false,
            missing: false,
            match_info: None,
            episodes_on_disk: 12,
            extras_on_disk: 0,
            total_episodes: Some(12),
            total_is_estimate: false,
            episodes_set: None,
            episodes_set_applied: false,
            count_season: None,
            bytes_on_disk: 0,
            watched_bytes: 0,
            watched_on_disk: 0,
            finished_watched: false,
            code: None,
            watched: Some(12),
            watched_state: WatchedState::CaughtUp,
            strip: Strip {
                watched: 1.0,
                aired_unwatched: 0.0,
                unknown: 0.0,
            },
            cubes: String::new(),
            episodes_here: Vec::new(),
            distinct_episodes: 0,
            community_score: None,
            my_score: None,
            list_status: None,
            next_airing: None,
            week_airings: Vec::new(),
            last_viewed_at: None,
            rewatching: false,
            latest_activity_at: UNIX_EPOCH,
            added_at: UNIX_EPOCH,
            downloaded_at: None,
            downloading: Vec::new(),
            franchise: None,
            previous_season_finished_at: None,
            year: None,
            season: None,
            imdb_id: None,
            imdb_score: None,
            imdb_votes: None,
            mal_score: None,
        }
    }

    #[test]
    fn watched_out_rules() {
        let mut c = card();
        assert!(watched_out(&c));

        // Mid-way or untracked is not done, whatever the status says.
        c.watched = Some(5);
        assert!(!watched_out(&c));
        c.watched = None;
        assert!(!watched_out(&c));

        // Caught up on a releasing show without the completed mark is
        // current, not finished with.
        c.watched = Some(12);
        c.status = Some(AiringStatus::Releasing);
        assert!(!watched_out(&c));
        // But the tracker's word outranks a stale status: the user said
        // done, and the airing refresh's status write may not have
        // landed yet.
        c.list_status = Some(ListStatus::Completed);
        assert!(watched_out(&c));

        // No published total: the estimate (the later of aired and
        // watched) only says how far the user has got, so reaching it is
        // never done with, whatever the status says. This is the case of
        // having watched the newest episode on hand of a show with no
        // published total.
        for status in [
            Some(AiringStatus::Finished),
            Some(AiringStatus::Hiatus),
            Some(AiringStatus::NotYetReleased),
            None,
        ] {
            let mut c = card();
            c.status = status;
            c.total_episodes = Some(8);
            c.total_is_estimate = true;
            c.watched = Some(5);
            assert!(!watched_out(&c));
            c.watched = Some(8);
            assert!(!watched_out(&c));
            c.watched = Some(9);
            assert!(!watched_out(&c));
            // Only the tracker's word files it away.
            c.list_status = Some(ListStatus::Completed);
            assert!(watched_out(&c));
        }

        // A published total reached on a show with no status (unmatched
        // status, or a provider without one) is done with.
        let mut c = card();
        c.status = None;
        assert!(watched_out(&c));

        // Nothing knowable at all is not done, short of the tracker's word.
        let mut c = card();
        c.total_episodes = None;
        c.watched = Some(3);
        assert!(!watched_out(&c));
        c.list_status = Some(ListStatus::Completed);
        assert!(watched_out(&c));

        // A film seen once is done with.
        let mut c = card();
        c.kind = SeriesKind::Movie;
        c.format = Some("MOVIE".to_string());
        c.total_episodes = Some(1);
        c.watched = Some(1);
        assert!(watched_out(&c));
        // Also when the total is only an estimate or unknown, as with a
        // film matched somewhere that publishes no episode count.
        c.total_is_estimate = true;
        assert!(watched_out(&c));
        c.total_episodes = None;
        c.total_is_estimate = false;
        c.format = None;
        assert!(watched_out(&c));
        c.watched = Some(0);
        assert!(!watched_out(&c));

        // Hidden is a separate drawer; watched does not decide for it.
        let mut c = card();
        c.hidden = true;
        assert!(watched_out(&c));
    }

    fn set(ns: &[u32]) -> BTreeSet<u32> {
        ns.iter().copied().collect()
    }

    #[test]
    fn cubes_mark_every_state_in_precedence() {
        // 12 episodes, 7 aired, tracker at 2, 3 watched here, 1 to 5 minus 4
        // on disk: 4 is a hole before 5, 6 and 7 aired with nothing after
        let disk = set(&[1, 2, 3, 5]);
        let here = set(&[3]);
        let row = cubes(&CubeFacts {
            total: Some(12),
            latest_aired: 7,
            next_scheduled: Some(8),
            status: Some(AiringStatus::Releasing),
            tracked: Some(2),
            on_disk: &disk,
            watched_here: &here,
        });
        assert_eq!(row, "wwlmdggfffff");
    }

    fn dated(rows: &[(u32, i64)]) -> Vec<AiringRow> {
        rows.iter()
            .map(|(number, at)| AiringRow {
                number: *number,
                title: None,
                aired_at: Some(*at),
            })
            .collect()
    }

    const T0: i64 = 1_790_000_000;

    #[test]
    fn a_missed_guess_moves_a_week_at_a_time() {
        let rows = dated(&[(1, T0), (2, T0 + WEEK)]);
        // Episode 3 was due at T0 + 2 weeks; it is now a day and a bit past
        let late = T0 + 2 * WEEK + DAY + 1;
        let got = predict_next(&rows, &[], 2, None, Some(AiringStatus::Releasing), late);
        assert_eq!(got, Some((3, T0 + 3 * WEEK, true)));
        // Within its own day it stands
        let same_day = T0 + 2 * WEEK + 3600;
        let got = predict_next(&rows, &[], 2, None, Some(AiringStatus::Releasing), same_day);
        assert_eq!(got, Some((3, T0 + 2 * WEEK, true)));
        // Three weeks overdue: three weeks later
        let far = T0 + 4 * WEEK + 2 * DAY;
        let got = predict_next(&rows, &[], 2, None, Some(AiringStatus::Releasing), far);
        assert_eq!(got, Some((3, T0 + 5 * WEEK, true)));
    }

    #[test]
    fn no_guess_without_a_date_past_the_end_or_off_air() {
        let none: Vec<AiringRow> = Vec::new();
        assert_eq!(
            predict_next(&none, &[], 3, None, Some(AiringStatus::Releasing), T0),
            None
        );
        let rows = dated(&[(11, T0), (12, T0 + WEEK)]);
        let now = T0 + WEEK + DAY;
        assert_eq!(
            predict_next(&rows, &[], 12, Some(12), Some(AiringStatus::Releasing), now),
            None
        );
        assert_eq!(
            predict_next(&rows, &[], 12, None, Some(AiringStatus::Finished), now),
            None
        );
        assert_eq!(
            predict_next(&rows, &[], 12, None, Some(AiringStatus::Hiatus), now),
            None
        );
    }

    #[test]
    fn a_known_total_guesses_every_episode_after_the_schedule() {
        // 12 episodes, 1 to 3 out weekly, 4 and 5 scheduled, the rest guessed
        let mut rows = dated(&[(1, T0), (2, T0 + WEEK), (3, T0 + 2 * WEEK)]);
        rows.extend(dated(&[(4, T0 + 3 * WEEK), (5, T0 + 4 * WEEK + 3600)]));
        let now = T0 + 2 * WEEK + DAY;
        let got = upcoming(&rows, &[], 3, Some(12), Some(AiringStatus::Releasing), now);
        assert_eq!(got.len(), 9);
        assert_eq!(got[0], (4, T0 + 3 * WEEK, false));
        assert_eq!(got[1], (5, T0 + 4 * WEEK + 3600, false));
        assert_eq!(got[2], (6, T0 + 5 * WEEK + 3600, true));
        assert_eq!(got[8], (12, T0 + 11 * WEEK + 3600, true));
    }

    #[test]
    fn a_tbc_note_stops_the_weekly_guess() {
        // Helluva Boss S3 (#418): two drops a week apart, then a break to 2027
        let rows = dated(&[(1, T0), (2, T0), (3, T0 + WEEK), (4, T0 + WEEK)]);
        let now = T0 + WEEK + DAY;
        let tbc = [NoteRow {
            first: 5,
            last: 15,
            when: When::Year(2027),
        }];
        let ahead = [Some(AiringStatus::Releasing)];
        assert_eq!(
            predict_next(&rows, &[], 4, None, ahead[0], now),
            Some((5, T0 + 2 * WEEK, true))
        );
        assert_eq!(predict_next(&rows, &tbc, 4, None, ahead[0], now), None);
        assert!(upcoming(&rows, &tbc, 4, Some(15), ahead[0], now).is_empty());
    }

    #[test]
    fn a_dated_note_schedules_and_guessing_goes_on_from_it() {
        let rows = dated(&[(1, T0), (2, T0 + WEEK)]);
        let now = T0 + WEEK + DAY;
        let notes = [
            NoteRow {
                first: 3,
                last: 3,
                when: When::On(T0 + 5 * WEEK),
            },
            NoteRow {
                first: 6,
                last: 6,
                when: When::Unknown,
            },
        ];
        let got = upcoming(
            &rows,
            &notes,
            2,
            Some(8),
            Some(AiringStatus::Releasing),
            now,
        );
        assert_eq!(
            got,
            vec![
                (3, T0 + 5 * WEEK, false),
                (4, T0 + 6 * WEEK, true),
                (5, T0 + 7 * WEEK, true),
            ]
        );
        assert_eq!(
            predict_next(
                &rows,
                &notes,
                2,
                Some(8),
                Some(AiringStatus::Releasing),
                now
            ),
            Some((3, T0 + 5 * WEEK, false))
        );
        // The record's own date wins over the note's
        let real = dated(&[(1, T0), (2, T0 + WEEK), (3, T0 + 2 * WEEK)]);
        let got = upcoming(
            &real,
            &notes,
            2,
            Some(3),
            Some(AiringStatus::Releasing),
            now,
        );
        assert_eq!(got, vec![(3, T0 + 2 * WEEK, false)]);
    }

    #[test]
    fn the_week_keeps_what_aired_today_and_folds_a_drop() {
        // Aired four days back (out), this morning, two at once tomorrow, nine days on (out)
        let rows = dated(&[
            (1, T0 - 4 * DAY),
            (2, T0 - 3 * 3600),
            (3, T0 + DAY),
            (4, T0 + DAY),
            (5, T0 + 9 * DAY),
        ]);
        let here: BTreeSet<u32> = [1, 2, 3].into_iter().collect();
        let got = week_airings(&rows, None, &here, None, T0);
        let short: Vec<(u32, i64, Option<u32>, bool)> = got
            .iter()
            .map(|a| (a.episode, time::to_secs(a.at), a.through, a.here))
            .collect();
        assert_eq!(
            short,
            vec![
                (2, T0 - 3 * 3600, None, true),
                // 3 is here, 4 is not: the drop is not whole yet
                (3, T0 + DAY, Some(4), false)
            ]
        );
    }
}
