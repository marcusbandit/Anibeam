//! Episodes and dates (`show-dates`): the desktop's schedule sheet, as the Slint app ported
//! it. A season is told what its provider does not say: every episode is a tile with its date
//! under its number, the last one is marked, and nothing past it is predicted. Tap tiles (Pick
//! a run takes everything between two taps), then one row of actions dates them, ends the
//! season there or clears them. A pasted release list is read onto the tiles. Save runs the
//! desktop's own calls: `SetScheduleNotes`, then `SetEpisodeCount` when the end moved. The
//! desktop's Ask an agent is left out: a phone has no coding agent.
//!
//! The draft lives here; the sheet sends each tap and draws the answer.

use std::collections::BTreeMap;
use std::sync::Mutex;

use anibeam_core::i18n::{Arg, tr};
use anibeam_core::library::schedule::{NoteRow, When};
use anibeam_core::time::to_secs;
use anibeam_core::{Call, Core, CoreError, Provider, Reply, SeriesDetail, provider_name};
use serde::{Deserialize, Serialize};

/// The most tiles the sheet draws, the desktop's limit.
const MOST: u32 = 200;
const WEEK: i64 = 7 * 86_400;

/// One tap on the sheet: `act` is open, tap, typed, set, no-date, weekly, run, last, clear,
/// more, paste or save.
#[derive(Debug, Deserialize)]
pub struct Ask {
    series: u64,
    act: String,
    #[serde(default)]
    ep: Option<u32>,
    #[serde(default)]
    text: Option<String>,
}

/// The sheet as it stands.
#[derive(Debug, Default, Serialize)]
pub struct Dates {
    /// "Lantern Harbour · Season 2", for a show that numbers within seasons; else empty.
    line: String,
    tiles: Vec<Tile>,
    picked: usize,
    /// "Episode 4:" or "3 episodes:".
    picked_word: String,
    /// The typed date reads as one.
    typed_ok: bool,
    weekly: bool,
    run: bool,
    /// The one picked episode is the marked last.
    is_last: bool,
    can_clear: bool,
    summary: String,
    dirty: bool,
    /// The grid can grow by a row.
    more: bool,
    /// Saved: what to say, and the sheet closes.
    #[serde(skip_serializing_if = "Option::is_none")]
    saved: Option<String>,
    /// The core refused the save, in its words; the draft stays.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Tile {
    ep: u32,
    /// What it says under its number: "17 Oct", "≈ 24 Oct", "Mar 2027", "Last", "Out".
    date: String,
    /// 0 none, 1 a day, 2 a month, 3 a year, 4 no date yet.
    kind: u8,
    picked: bool,
    /// Out already.
    out: bool,
    /// The season's marked last.
    end: bool,
    /// Past the marked last.
    past: bool,
    /// The date is the record's, not the person's.
    record: bool,
}

/// What the show's page holds as the sheet opens.
#[derive(Clone, Debug, Default, PartialEq)]
struct Page {
    series: u64,
    title: String,
    season: Option<u32>,
    notes: Vec<NoteRow>,
    up_to: u32,
    aired: Vec<u32>,
    end_at: u32,
    /// What the record says, by episode: its air date and whether that is a guess.
    known: BTreeMap<u32, (i64, bool)>,
    site: String,
}

/// The draft, the desktop sheet's properties.
#[derive(Clone, Debug, Default)]
struct Sheet {
    series: u64,
    line: String,
    season: Option<u32>,
    saved: Vec<NoteRow>,
    draft: Vec<NoteRow>,
    up_to: u32,
    aired: Vec<u32>,
    picked: Vec<u32>,
    anchor: u32,
    weekly: bool,
    run: bool,
    typed: Option<When>,
    end_at: u32,
    saved_end: u32,
    known: BTreeMap<u32, (i64, bool)>,
    site: String,
}

/// The open sheet. One at a time: a phone shows one show's sheet.
static SHEET: Mutex<Option<Sheet>> = Mutex::new(None);

/// The desktop's `expand`: one entry an episode.
fn expand(notes: &[NoteRow]) -> BTreeMap<u32, When> {
    let mut by = BTreeMap::new();
    for n in notes {
        for e in n.first..=n.last {
            by.insert(e, n.when);
        }
    }
    by
}

/// The desktop's `collapse`: runs of neighbours with the same date as one note.
fn collapse(by: &BTreeMap<u32, When>) -> Vec<NoteRow> {
    let mut out: Vec<NoteRow> = Vec::new();
    for (&e, &when) in by {
        match out.last_mut() {
            Some(last) if last.last + 1 == e && last.when == when => last.last = e,
            _ => out.push(NoteRow {
                first: e,
                last: e,
                when,
            }),
        }
    }
    out
}

fn note_for(draft: &[NoteRow], ep: u32) -> Option<&NoteRow> {
    draft.iter().find(|n| n.covers(ep))
}

fn kind_of(note: Option<&NoteRow>) -> u8 {
    match note.map(|n| n.when) {
        None => 0,
        Some(When::On(_)) => 1,
        Some(When::Month(..)) => 2,
        Some(When::Year(_)) => 3,
        Some(When::Unknown) => 4,
    }
}

/// "17 Oct", in the language the app speaks.
fn local(at: i64) -> String {
    anibeam_companion::format::day_month(at)
}

/// A month by a catalog pattern, in the language the app speaks: "Oct 2026", "October 2026".
fn month_name(year: i32, month: u8, id: &str, fallback: &str) -> String {
    chrono::NaiveDate::from_ymd_opt(year, u32::from(month), 1)
        .map(|d| anibeam_companion::format::day(d, id, fallback))
        .unwrap_or_else(|| year.to_string())
}

impl Sheet {
    fn open(page: &Page) -> Sheet {
        let draft = collapse(&expand(&page.notes));
        let top = page.notes.iter().map(|n| n.last).max().unwrap_or(0);
        Sheet {
            series: page.series,
            line: page.season.map_or_else(String::new, |s| {
                tr(
                    "dates-season-line",
                    &[("title", page.title.as_str().into()), ("season", s.into())],
                )
            }),
            season: page.season,
            saved: page.notes.clone(),
            draft,
            // A count set past the grid's limit keeps its tile, so it can still be moved
            up_to: page.up_to.max(top).clamp(12, MOST).max(page.end_at),
            aired: page.aired.clone(),
            end_at: page.end_at,
            saved_end: page.end_at,
            known: page.known.clone(),
            site: page.site.clone(),
            ..Sheet::default()
        }
    }

    fn out(&self, ep: u32) -> bool {
        self.aired.contains(&ep)
    }

    /// The record's real dates, without its guesses.
    fn record_dates(&self) -> BTreeMap<u32, i64> {
        self.known
            .iter()
            .filter(|(_, (_, guess))| !guess)
            .map(|(&e, &(at, _))| (e, at))
            .collect()
    }

    /// The desktop's preview of the weekly guesses the core makes from what is set here.
    fn guesses(&self) -> BTreeMap<u32, i64> {
        let mut out = BTreeMap::new();
        let by = expand(&self.draft);
        let mut dated = self.record_dates();
        for (&e, &when) in &by {
            if let When::On(at) = when {
                dated.insert(e, at);
            }
        }
        let nums: Vec<u32> = dated.keys().copied().collect();
        let (Some(&first), Some(&last)) = (nums.first(), nums.last()) else {
            return out;
        };
        // The cadence: the first gap between two neighbours, in whole weeks, at least one
        let mut step = WEEK;
        for pair in nums.windows(2) {
            if pair[1] == pair[0] + 1 {
                let gap = (dated[&pair[1]] - dated[&pair[0]]) as f64 / WEEK as f64;
                step = (gap.round() as i64).max(1) * WEEK;
                break;
            }
        }
        let to = if self.end_at > 0 {
            self.end_at
        } else {
            last + 1
        };
        let mut anchor: Option<(u32, i64)> = None;
        for n in first..=to {
            if let Some(&at) = dated.get(&n) {
                anchor = Some((n, at));
                continue;
            }
            if by.contains_key(&n) {
                anchor = None;
                continue;
            }
            if let Some((a, at)) = anchor
                && !self.out(n)
            {
                out.insert(n, at + i64::from(n - a) * step);
            }
        }
        out
    }

    fn tile_text(
        &self,
        ep: u32,
        record: &BTreeMap<u32, i64>,
        guesses: &BTreeMap<u32, i64>,
    ) -> String {
        if self.end_at > 0 && ep > self.end_at {
            return String::new();
        }
        let note = note_for(&self.draft, ep);
        if note.is_none()
            && let Some(&at) = record.get(&ep)
            && !self.out(ep)
        {
            return local(at);
        }
        if note.is_none()
            && let Some(&at) = guesses.get(&ep)
        {
            return tr("dates-tile-guess", &[("date", local(at).into())]);
        }
        if let Some(n) = note {
            return match n.when {
                When::On(at) => local(at),
                When::Month(y, m) => month_name(y, m, "dates-month-short", "%b %Y"),
                When::Year(y) => y.to_string(),
                When::Unknown => tr("dates-tile-none", &[]),
            };
        }
        if self.end_at == ep {
            return tr("dates-tile-last", &[]);
        }
        if self.out(ep) {
            tr("dates-tile-out", &[])
        } else {
            String::new()
        }
    }

    fn tiles(&self, record: &BTreeMap<u32, i64>, guesses: &BTreeMap<u32, i64>) -> Vec<Tile> {
        (1..=self.up_to)
            .map(|ep| Tile {
                ep,
                date: self.tile_text(ep, record, guesses),
                kind: kind_of(note_for(&self.draft, ep)),
                picked: self.picked.contains(&ep),
                out: self.out(ep),
                end: self.end_at == ep,
                past: self.end_at > 0 && ep > self.end_at,
                record: record.contains_key(&ep) && !self.out(ep),
            })
            .collect()
    }

    /// The footer's one line: where the season ends and how much is dated.
    fn summary(&self, record: &BTreeMap<u32, i64>, guesses: &BTreeMap<u32, i64>) -> String {
        let set: u32 = self.draft.iter().map(|n| n.last - n.first + 1).sum();
        let mut bits = Vec::new();
        if self.end_at > 0 {
            bits.push(tr("dates-summary-ends", &[("episode", self.end_at.into())]));
        }
        let from_record = record
            .keys()
            .filter(|&&e| !self.out(e) && note_for(&self.draft, e).is_none())
            .count();
        if from_record > 0 {
            let count: Arg = from_record.into();
            bits.push(if self.site.is_empty() {
                tr("dates-summary-record-unnamed", &[("count", count)])
            } else {
                tr(
                    "dates-summary-record",
                    &[("count", count), ("site", self.site.as_str().into())],
                )
            });
        }
        if set > 0 {
            bits.push(tr("dates-summary-set", &[("count", set.into())]));
        }
        let guessed = guesses.len();
        if guessed > 0 {
            bits.push(tr("dates-summary-guessed", &[("count", guessed.into())]));
        }
        if bits.is_empty() {
            tr("dates-summary-none", &[])
        } else {
            bits.join(" · ")
        }
    }

    fn dirty(&self) -> bool {
        self.draft != collapse(&expand(&self.saved)) || self.end_at != self.saved_end
    }

    /// A tap toggles one; with Pick a run on, a tap picks the run from the last tap.
    fn tap(&mut self, ep: u32) {
        if let Some(at) = self.picked.iter().position(|&e| e == ep) {
            self.picked.remove(at);
        } else if self.run && self.anchor > 0 {
            let (a, b) = (self.anchor.min(ep), self.anchor.max(ep));
            for e in a..=b {
                if !self.picked.contains(&e) {
                    self.picked.push(e);
                }
            }
        } else {
            self.picked.push(ep);
        }
        self.anchor = ep;
        self.picked.sort_unstable();
    }

    /// Gives the picked episodes a date; weekly spreads a day one week apart.
    fn apply(&mut self, when: When) {
        if self.picked.is_empty() {
            return;
        }
        let mut by = expand(&self.draft);
        for (i, &ep) in self.picked.iter().enumerate() {
            let when = match when {
                When::On(at) if self.weekly => When::On(at + i as i64 * WEEK),
                other => other,
            };
            by.insert(ep, when);
        }
        self.draft = collapse(&by);
        self.done_picking();
        self.typed = None;
    }

    /// The picked episodes are dealt with: a run starts afresh from the next tap.
    fn done_picking(&mut self) {
        self.picked.clear();
        self.anchor = 0;
    }

    fn unset(&mut self) {
        let mut by = expand(&self.draft);
        for ep in &self.picked {
            by.remove(ep);
        }
        self.draft = collapse(&by);
        self.done_picking();
    }

    /// Marks the one picked episode as the season's last, or clears the mark when it is.
    fn mark_last(&mut self) {
        let [ep] = self.picked[..] else { return };
        self.end_at = if self.end_at == ep { 0 } else { ep };
        // Nothing past the end keeps a date
        let mut by = expand(&self.draft);
        if self.end_at > 0 {
            by.retain(|&e, _| e <= self.end_at);
        }
        self.draft = collapse(&by);
        self.done_picking();
    }

    /// A paste replaces the draft with what it reads; picking then fixes what it missed.
    fn pasted(&mut self, notes: &[NoteRow]) {
        self.draft = collapse(&expand(notes));
        let top = self.draft.iter().map(|n| n.last).max().unwrap_or(0);
        // A list naming episodes past the marked end moves the end out of their way
        if self.end_at > 0 && top > self.end_at {
            self.end_at = 0;
        }
        self.up_to = self.up_to.max((top + 1).min(MOST));
    }

    fn more(&mut self) {
        self.up_to = self.up_to.max((self.up_to + 12).min(MOST));
    }

    fn view(&self) -> Dates {
        let record = self.record_dates();
        let guesses = self.guesses();
        let n = self.picked.len();
        Dates {
            line: self.line.clone(),
            tiles: self.tiles(&record, &guesses),
            picked: n,
            picked_word: match self.picked[..] {
                [one] => tr("dates-picked-one", &[("episode", one.into())]),
                _ => tr("dates-picked-many", &[("count", n.into())]),
            },
            typed_ok: self.typed.is_some(),
            weekly: self.weekly,
            run: self.run,
            is_last: matches!(self.picked[..], [one] if one == self.end_at),
            can_clear: self
                .picked
                .iter()
                .any(|&e| note_for(&self.draft, e).is_some()),
            summary: self.summary(&record, &guesses),
            dirty: self.dirty(),
            more: self.up_to < MOST,
            saved: None,
            error: None,
        }
    }
}

/// What the show's page holds, as the sheet opens from it: the desktop's `openSchedule`.
/// Rows run over the card's season.
fn page(detail: &SeriesDetail) -> Page {
    let card = &detail.card;
    let season = card.count_season;
    let ours = |s: Option<u32>| season.is_none_or(|own| s.unwrap_or(1) == own);
    let notes: Vec<NoteRow> = detail
        .schedule_notes
        .iter()
        .map(NoteRow::from_wire)
        .collect();
    let noted = |n: u32| notes.iter().any(|x| x.covers(n));
    let mut top = 0;
    let mut aired = Vec::new();
    let mut known = BTreeMap::new();
    let mut mark = |n: u32, at: Option<i64>, guess: bool| {
        // A date from the person's own notes is not the record's
        if let Some(at) = at
            && !noted(n)
        {
            known.insert(n, (at, guess));
        }
    };
    for e in detail.episodes.iter().filter(|e| ours(e.season)) {
        let n = e.number.max(0.0).floor() as u32;
        top = top.max(n);
        aired.push(n);
        mark(n, e.air_date.map(to_secs), false);
    }
    let absent = detail.absent.iter();
    for a in absent.filter(|a| ours(a.listed_in.or(a.season))) {
        top = top.max(a.number);
        aired.push(a.number);
        mark(a.number, a.air_date.map(to_secs), false);
    }
    for u in detail.upcoming.iter().filter(|u| ours(u.season)) {
        top = top.max(u.number);
        mark(u.number, Some(to_secs(u.at)), u.predicted);
    }
    aired.sort_unstable();
    aired.dedup();
    let end_at = card.episodes_set.unwrap_or(0);
    let up_to = card
        .total_episodes
        .unwrap_or(0)
        .max(top + 8)
        .max(16)
        .max(end_at + 2);
    let provider = card
        .match_info
        .as_ref()
        .map(|m| m.provider)
        .unwrap_or(Provider::Anilist);
    Page {
        series: card.id,
        title: card.title.clone(),
        season,
        notes,
        up_to,
        aired,
        end_at,
        known,
        site: provider_name(provider).to_string(),
    }
}

/// The page's line on what the person told the season: the episode count set by hand and a
/// break in the schedule, the desktop's `countRow` text. None when neither is set.
pub(super) fn told(detail: &SeriesDetail) -> Option<String> {
    let card = &detail.card;
    let held = detail
        .schedule_notes
        .iter()
        .find(|n| n.at.is_none())
        .map(|n| {
            let episodes: Arg = if n.first == n.last {
                tr("dates-told-one", &[("episode", n.first.into())])
            } else {
                tr(
                    "dates-told-many",
                    &[("first", n.first.into()), ("last", n.last.into())],
                )
            }
            .into();
            let when = match (n.year, n.month.and_then(|m| u8::try_from(m).ok())) {
                (None, _) => return tr("dates-told-undated", &[("episodes", episodes)]),
                (Some(y), Some(m)) if (1..=12).contains(&m) => {
                    month_name(y, m, "dates-month-long", "%B %Y")
                }
                (Some(y), _) => y.to_string(),
            };
            tr(
                "dates-told-due",
                &[("episodes", episodes), ("when", when.into())],
            )
        })
        .unwrap_or_default();
    let by_you = |told: String| tr("dates-told-by-you", &[("told", told.into())]);
    let Some(set) = card.episodes_set else {
        return (!held.is_empty()).then(|| by_you(held));
    };
    let gave_way = !card.episodes_set_applied;
    if gave_way && held.is_empty() {
        return Some(tr("dates-told-gave-way", &[("count", set.into())]));
    }
    let count = if gave_way {
        String::new()
    } else {
        match card.count_season {
            Some(s) => tr(
                "dates-told-season-ends",
                &[("season", s.into()), ("episode", set.into())],
            ),
            None => tr("dates-told-ends", &[("episode", set.into())]),
        }
    };
    let words: Vec<&str> = [count.as_str(), held.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    Some(by_you(words.join(" · ")))
}

/// Reads text by the core's own rules, the call the desktop's paste box and date field run.
fn parse(core: &Core, text: &str) -> Option<Vec<NoteRow>> {
    match core.call(Call::ParseSchedule {
        text: text.to_string(),
    }) {
        Ok(Reply::Schedule { notes, .. }) => Some(notes.iter().map(NoteRow::from_wire).collect()),
        _ => None,
    }
}

/// A typed date, read by the same parser as a paste: "7 Jan", "March 2027", "TBC".
fn read_typed(core: &Core, text: &str) -> Option<When> {
    if text.is_empty() {
        return None;
    }
    parse(core, &format!("Episode 1 - {text}")) // i18n: none
        .and_then(|notes| notes.first().map(|n| n.when))
}

/// `show-dates`: one tap on the sheet, and the sheet after it.
pub fn act(core: &Core, ask: Ask) -> Result<Dates, CoreError> {
    let mut held = SHEET.lock().unwrap_or_else(|e| e.into_inner());
    // Open, or a tap on a sheet this side no longer holds, starts from the page
    if ask.act == "open" || held.as_ref().is_none_or(|s| s.series != ask.series) {
        let detail = super::detail(core, ask.series)?;
        *held = Some(Sheet::open(&page(&detail)));
    }
    let Some(s) = held.as_mut() else {
        return Err(CoreError::internal("no dates sheet"));
    };
    let text = ask.text.as_deref().unwrap_or("").trim();
    match ask.act.as_str() {
        "tap" => {
            if let Some(ep) = ask.ep.filter(|&e| (1..=s.up_to).contains(&e)) {
                s.tap(ep);
            }
        }
        // A typed date read by the same parser as a paste: "7 Jan", "March 2027", "TBC"
        "typed" => s.typed = read_typed(core, text),
        // The field as it stands when Set is pressed, not the last read of it
        "set" => {
            s.typed = read_typed(core, text);
            if let Some(when) = s.typed {
                s.apply(when);
            }
        }
        "no-date" => s.apply(When::Unknown),
        "weekly" => s.weekly = !s.weekly,
        "run" => {
            s.run = !s.run;
            s.anchor = s.picked.last().copied().unwrap_or(0);
        }
        "last" => s.mark_last(),
        "clear" => s.unset(),
        "more" => s.more(),
        "paste" => {
            // Text that reads as nothing yet leaves the draft alone
            if !text.is_empty()
                && let Some(notes) = parse(core, text).filter(|n| !n.is_empty())
            {
                s.pasted(&notes);
            }
        }
        "save" => return Ok(save(core, &mut held)),
        _ => {}
    }
    Ok(s.view())
}

/// Saves the draft through the desktop's calls. The sheet closes once the core took it; a
/// refusal stays on the sheet with the draft kept.
fn save(core: &Core, held: &mut Option<Sheet>) -> Dates {
    let Some(s) = held.as_mut() else {
        return Dates::default();
    };
    let notes: Vec<_> = s.draft.iter().map(|n| n.to_wire()).collect();
    let any = !notes.is_empty() || s.end_at > 0;
    let mut failed = core
        .call(Call::SetScheduleNotes {
            series: s.series,
            // Always the season the page is about, the one its count and tiles belong to
            season: s.season,
            notes,
        })
        .err();
    // The notes are kept now: a retry sends only the count, and the error says so
    let kept = failed.is_none() && s.saved != s.draft;
    if failed.is_none() {
        s.saved = s.draft.clone();
    }
    if failed.is_none() && s.end_at != s.saved_end {
        failed = core
            .call(Call::SetEpisodeCount {
                series: s.series,
                count: (s.end_at > 0).then_some(s.end_at),
            })
            .err();
    }
    if let Some(error) = failed {
        let mut view = s.view();
        view.error = Some(if kept {
            tr(
                "find-join-sentences",
                &[
                    ("a", tr("dates-saved", &[]).into()),
                    ("b", error.to_string().into()),
                ],
            )
        } else {
            error.to_string()
        });
        return view;
    }
    *held = None;
    Dates {
        saved: Some(tr(if any { "dates-saved" } else { "dates-cleared" }, &[])),
        ..Dates::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;
    /// A Monday, noon UTC: 2 Nov 2026.
    const T0: i64 = 1_793_620_800;

    fn note(first: u32, last: u32, when: When) -> NoteRow {
        NoteRow { first, last, when }
    }

    fn sheet(up_to: u32) -> Sheet {
        Sheet::open(&Page {
            series: 1,
            up_to,
            ..Page::default()
        })
    }

    #[test]
    fn expand_and_collapse_join_neighbours_with_one_date() {
        let notes = vec![
            note(1, 2, When::Year(2027)),
            note(3, 3, When::Year(2027)),
            note(5, 5, When::Year(2027)),
            note(6, 6, When::Unknown),
        ];
        assert_eq!(
            collapse(&expand(&notes)),
            vec![
                note(1, 3, When::Year(2027)),
                note(5, 5, When::Year(2027)),
                note(6, 6, When::Unknown),
            ]
        );
    }

    #[test]
    fn a_run_starts_afresh_once_its_episodes_are_dated_and_a_picked_tile_unpicks() {
        let mut s = sheet(12);
        s.run = true;
        s.tap(2);
        s.tap(6);
        s.apply(When::Year(2027));
        s.tap(10);
        assert_eq!(s.picked, vec![10]);
        s.tap(12);
        assert_eq!(s.picked, vec![10, 11, 12]);
        s.tap(11);
        assert_eq!(s.picked, vec![10, 12]);
    }

    #[test]
    fn weekly_spreads_a_day_one_week_apart() {
        let mut s = sheet(12);
        for e in [4, 5, 6] {
            s.tap(e);
        }
        s.weekly = true;
        s.apply(When::On(T0));
        assert_eq!(
            s.draft,
            vec![
                note(4, 4, When::On(T0)),
                note(5, 5, When::On(T0 + WEEK)),
                note(6, 6, When::On(T0 + 2 * WEEK)),
            ]
        );
        assert!(s.picked.is_empty());
        assert!(s.dirty());
    }

    #[test]
    fn the_last_episode_drops_every_date_past_it_and_a_second_tap_clears_it() {
        let mut s = sheet(12);
        s.draft = vec![note(8, 11, When::Year(2027))];
        s.tap(9);
        s.mark_last();
        assert_eq!(s.end_at, 9);
        assert_eq!(s.draft, vec![note(8, 9, When::Year(2027))]);
        let tiles = s.view().tiles;
        assert!(tiles[8].end && tiles[9].past && tiles[9].date.is_empty());
        s.tap(9);
        s.mark_last();
        assert_eq!(s.end_at, 0);
    }

    #[test]
    fn clearing_picked_episodes_keeps_the_rest() {
        let mut s = sheet(12);
        s.draft = vec![note(1, 4, When::Unknown)];
        s.tap(2);
        assert!(s.view().can_clear);
        s.unset();
        assert_eq!(
            s.draft,
            vec![note(1, 1, When::Unknown), note(3, 4, When::Unknown)]
        );
    }

    #[test]
    fn guesses_run_weekly_from_the_last_date_to_the_end_and_stop_at_a_held_note() {
        let mut s = sheet(12);
        s.known.insert(1, (T0, false));
        s.known.insert(2, (T0 + WEEK, false));
        s.aired = vec![1, 2];
        s.end_at = 5;
        let g = s.guesses();
        assert_eq!(g.get(&3), Some(&(T0 + 2 * WEEK)));
        assert_eq!(g.get(&5), Some(&(T0 + 4 * WEEK)));
        assert_eq!(g.get(&6), None);
        // A note with no day holds the run until the next date
        s.draft = vec![note(4, 4, When::Unknown)];
        let g = s.guesses();
        assert_eq!(g.get(&3), Some(&(T0 + 2 * WEEK)));
        assert_eq!(g.get(&4), None);
        assert_eq!(g.get(&5), None);
    }

    #[test]
    fn the_record_s_own_guesses_are_not_dates() {
        let mut s = sheet(12);
        s.known.insert(3, (T0, true));
        assert!(s.record_dates().is_empty());
        assert_eq!(
            s.summary(&s.record_dates(), &s.guesses()),
            tr("dates-summary-none", &[])
        );
    }

    #[test]
    fn a_paste_past_the_end_moves_the_end_and_grows_the_grid() {
        let mut s = sheet(12);
        s.end_at = 10;
        s.pasted(&[note(14, 15, When::On(T0 + DAY))]);
        assert_eq!(s.end_at, 0);
        assert_eq!(s.up_to, 16);
    }
}
