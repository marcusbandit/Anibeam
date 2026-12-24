//! The Library page: every series in one tab, sorted, cut into the desktop's sections
//! (`apps/desktop/src/library_view.rs`), wherever its episodes are.
//!
//! A thousand series cross as columns, one array a field, so a name is written once and
//! not a thousand times; posters as names under one folder. Each choice left out of an
//! ask is the one kept in the preferences, and each one made is kept there.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::SystemTime;

use anibeam_core::{
    Arrange, Call, Core, CoreError, Direction, Holder, ListStatus, Preferences, Reply, SeriesCard,
    Sort, Tab, TabCounts, WatchedState,
};
use serde::{Deserialize, Serialize};

use super::card::secs;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Ask {
    tab: Option<Tab>,
    query: String,
    sort: Option<Sort>,
    direction: Option<Direction>,
    arrange: Option<Arrange>,
    /// Franchises together in one stack.
    group: Option<bool>,
    /// Watched series in the main tabs too.
    watched: Option<bool>,
    /// Only series of this genre; empty for all.
    genre: String,
    /// Unix seconds, for a test; now when left out.
    now: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Library {
    tab: Tab,
    sort: Sort,
    direction: Direction,
    arrange: Arrange,
    group: bool,
    watched: bool,
    counts: TabCounts,
    /// Every genre the tab holds, A to Z, for the filter.
    genres: Vec<String>,
    /// The genre this read was cut to; absent for all.
    #[serde(skip_serializing_if = "String::is_empty")]
    genre: String,
    /// A tracker is connected, so a pick can be rated and listed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    tracked: bool,
    sections: Vec<Section>,
    /// The franchises stacked into one tile; an item `-1 - n` in a section is stack `n`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    stacks: Vec<Stack>,
    /// Where a long flat grid's fast scroll stops, and what it says there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    marks: Vec<Mark>,
    cards: Columns,
}

/// One section: what the code calls it (a box the shell words, a season, a genre; empty
/// for the one flat grid), and its tiles, each a card's place in the columns or a stack.
#[derive(Debug, Serialize)]
pub struct Section {
    #[serde(rename = "box")]
    key: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    airing: bool,
    /// How many series, a stack counting each of its own.
    count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    fact: Option<Fact>,
    items: Vec<i32>,
}

/// What a section's head says beside its count: what its name and count do not.
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "k", rename_all = "lowercase")]
pub enum Fact {
    /// The soonest next episode, at Unix seconds.
    Next {
        at: i64,
    },
    Going {
        n: usize,
    },
    Fresh {
        n: usize,
    },
    Seen,
    Files {
        n: u64,
    },
    /// Dropped: the files still on disk.
    Kept {
        n: u64,
    },
}

#[derive(Debug, Serialize)]
pub struct Stack {
    /// The franchise's stable id.
    id: String,
    title: String,
    /// Places in the columns, in release order.
    members: Vec<u32>,
}

/// A stop on the fast scroll: the tile's place in the grid's one section, and a letter,
/// a time (Unix seconds, which the shell words as a month) or a score.
#[derive(Debug, Serialize, PartialEq)]
pub struct Mark {
    at: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time: Option<i64>,
}

/// Bits of [`Columns::flags`].
pub mod flag {
    pub const FILM: u32 = 1;
    /// Some of it is on this phone.
    pub const HERE: u32 = 1 << 1;
    /// An episode is out and not seen.
    pub const NEW: u32 = 1 << 2;
    pub const DOWNLOADING: u32 = 1 << 3;
    pub const HIDDEN: u32 = 1 << 4;
    pub const MISSING: u32 = 1 << 5;
    /// It has a match, so a tracker can take it.
    pub const MATCHED: u32 = 1 << 6;
    /// The next episode's time is a guess.
    pub const GUESS: u32 = 1 << 7;
    /// The score is the person's own.
    pub const MINE: u32 = 1 << 8;
    /// The total is a guess.
    pub const ESTIMATE: u32 = 1 << 9;
}

/// Every card, a field an array, in the order the sections name them.
#[derive(Debug, Default, Serialize)]
pub struct Columns {
    /// The folder most posters are in; a poster not in it is its whole path.
    dir: String,
    id: Vec<u64>,
    title: Vec<String>,
    /// The poster's name in `dir`, its whole path, or empty for none.
    poster: Vec<String>,
    cubes: Vec<String>,
    flags: Vec<u32>,
    /// -1 with no tracker entry or count.
    watched: Vec<i32>,
    total: Vec<i32>,
    /// Different episodes that can be played, wherever they are.
    have: Vec<u32>,
    /// Out of ten, tenths, -1 for none.
    score: Vec<i32>,
    /// 0 none, then Watching, Planning, Completed, Paused, Dropped, Repeating.
    list: Vec<u8>,
    /// The next episode, and when, 0 for none.
    next: Vec<u32>,
    next_at: Vec<i64>,
    /// How many computers hold it, and the first one's name in `devices`, -1 for none.
    hosts: Vec<u8>,
    on: Vec<i32>,
    devices: Vec<String>,
    /// What its place tag says, one of [`place`]: only where it differs from the usual.
    place: Vec<u8>,
    /// Where most of the tab's shows are, None when they are spread out.
    #[serde(skip)]
    usual: Option<Where>,
}

/// Where a show is: on this phone, and on which computers, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
struct Where {
    here: bool,
    hosts: Vec<String>,
}

impl Where {
    fn of(c: &SeriesCard) -> Self {
        let mut hosts: Vec<String> = c
            .places
            .iter()
            .filter(|p| p.holder == Holder::Host)
            .map(|p| p.device.clone())
            .collect();
        hosts.sort();
        hosts.dedup();
        let here = c
            .places
            .iter()
            .any(|p| p.holder == Holder::Here && p.episodes > 0)
            || (hosts.is_empty() && c.episodes_on_disk > 0);
        Self { here, hosts }
    }
}

/// What a poster's place tag says (#1919). Most people keep a library in one place, so a
/// show where most are has none and the rest say what differs.
pub mod place {
    pub const NONE: u8 = 0;
    /// "On this phone": on no computer.
    pub const HERE: u8 = 1;
    /// "Also on this phone": on the usual computers, and here too.
    pub const ALSO_HERE: u8 = 2;
    /// "On Study", "On 2 computers", by `hosts` and `on`.
    pub const HOSTS: u8 = 3;
    /// "Also on Study", "Also on 2 computers": here and on computers.
    pub const ALSO_HOSTS: u8 = 4;
}

/// The place most shows share, when more than half do; else the library is spread out and
/// every show says where it is.
fn usual(all: &[Where]) -> Option<Where> {
    let mut counts: HashMap<&Where, usize> = HashMap::new();
    for w in all {
        *counts.entry(w).or_default() += 1;
    }
    let (most, n) = counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.hosts.cmp(&a.0.hosts)))?;
    (n * 2 > all.len()).then(|| most.clone())
}

fn place_of(w: &Where, usual: Option<&Where>) -> u8 {
    if !w.here && w.hosts.is_empty() {
        return place::NONE;
    }
    match usual {
        Some(u) if u == w => place::NONE,
        _ if w.hosts.is_empty() => place::HERE,
        // The usual computers, with this phone besides or without it
        Some(u) if u.hosts == w.hosts => {
            if w.here {
                place::ALSO_HERE
            } else {
                place::HOSTS
            }
        }
        _ if w.here => place::ALSO_HOSTS,
        _ => place::HOSTS,
    }
}

impl Columns {
    fn push(&mut self, c: &SeriesCard, devices: &mut HashMap<String, i32>) {
        let mut flags = 0;
        let mut set = |on: bool, bit: u32| {
            if on {
                flags |= bit;
            }
        };
        let at = Where::of(c);
        let here = at.here;
        let hosts = &at.hosts;
        set(c.film, flag::FILM);
        set(here, flag::HERE);
        set(c.watched_state == WatchedState::Behind, flag::NEW);
        set(!c.downloading.is_empty(), flag::DOWNLOADING);
        set(c.hidden, flag::HIDDEN);
        set(c.missing, flag::MISSING);
        set(c.match_info.is_some(), flag::MATCHED);
        set(
            c.next_airing.as_ref().is_some_and(|n| n.predicted),
            flag::GUESS,
        );
        set(c.my_score.is_some(), flag::MINE);
        set(c.total_is_estimate, flag::ESTIMATE);
        self.id.push(c.id);
        self.title.push(c.title.clone());
        self.poster.push(match &c.poster {
            Some(p) => p.strip_prefix(&self.dir).unwrap_or(p).to_string(),
            None => String::new(),
        });
        self.cubes.push(c.cubes.clone());
        self.flags.push(flags);
        self.watched
            .push(c.watched.and_then(|w| i32::try_from(w).ok()).unwrap_or(-1));
        self.total.push(
            c.total_episodes
                .and_then(|w| i32::try_from(w).ok())
                .unwrap_or(-1),
        );
        let held = c.places.iter().map(|p| u64::from(p.episodes)).max();
        self.have
            .push(u32::try_from(held.unwrap_or(0).max(c.distinct_episodes)).unwrap_or(u32::MAX));
        self.score.push(
            c.my_score
                .or(c.community_score)
                .map_or(-1, |s| (s * 10.0).round() as i32),
        );
        self.list.push(match c.list_status {
            None => 0,
            Some(ListStatus::Watching) => 1,
            Some(ListStatus::Planning) => 2,
            Some(ListStatus::Completed) => 3,
            Some(ListStatus::Paused) => 4,
            Some(ListStatus::Dropped) => 5,
            Some(ListStatus::Repeating) => 6,
        });
        self.next
            .push(c.next_airing.as_ref().map_or(0, |n| n.episode));
        self.next_at
            .push(c.next_airing.as_ref().map_or(0, |n| secs(n.at)));
        self.hosts
            .push(u8::try_from(hosts.len()).unwrap_or(u8::MAX));
        self.on.push(match hosts.first() {
            Some(name) => {
                let n = devices.len() as i32;
                *devices.entry(name.clone()).or_insert_with(|| {
                    self.devices.push(name.clone());
                    n
                })
            }
            None => -1,
        });
        self.place.push(place_of(&at, self.usual.as_ref()));
    }
}

pub fn read(core: &Core, ask: Ask) -> Result<Library, CoreError> {
    let prefs = match core.call(Call::GetPreferences)? {
        Reply::Preferences { preferences } => preferences,
        _ => {
            return Err(CoreError::internal(
                "GetPreferences answered something else",
            ));
        }
    };
    let tab = ask.tab.unwrap_or(prefs.library_tab);
    let sort = ask.sort.unwrap_or(prefs.library_sort);
    let direction = ask.direction.unwrap_or(prefs.library_direction);
    // The cut before franchises had a switch of their own is Season with them together
    let arrange = match ask.arrange.unwrap_or(prefs.library_arrange) {
        Arrange::Related => Arrange::Season,
        a => a,
    };
    let group = ask.group.unwrap_or(prefs.library_group_franchises);
    let watched = ask.watched.unwrap_or(prefs.library_show_watched);
    keep(core, &prefs, tab, sort, direction, arrange, group, watched)?;

    let Reply::Library {
        series,
        airing,
        counts,
        ..
    } = core.call(Call::ListLibrary {
        tab,
        query: ask.query,
        sort,
        direction,
        reveal_hidden: tab == Tab::Hidden,
    })?
    else {
        return Err(CoreError::internal("ListLibrary answered something else"));
    };
    let tracked = match core.call(Call::GetTrackers) {
        Ok(Reply::Trackers { state }) => state.anilist.connected || state.mal.connected,
        _ => false,
    };
    let now = ask.now.unwrap_or_else(|| secs(SystemTime::now()));
    let genres: BTreeSet<&str> = series
        .iter()
        .flat_map(|c| c.genres.iter().map(String::as_str))
        .collect();
    let genres = genres.into_iter().map(str::to_string).collect();

    let kept: Vec<&SeriesCard> = series
        .iter()
        .filter(|c| ask.genre.is_empty() || c.genres.contains(&ask.genre))
        .collect();
    let airing: HashSet<u64> = airing.iter().map(|c| c.id).collect();
    let cut = Cut {
        arrange,
        group,
        now,
        season: season_now(now),
    };
    let (sections, stacks) = cut.sections(&kept, &airing);
    let marks = if arrange == Arrange::Flat {
        marks(&kept, &sections, &stacks, sort)
    } else {
        Vec::new()
    };

    // The columns, in the order the sections first name each card
    // The usual place is the whole tab's, whatever the genre
    let wheres: Vec<Where> = series.iter().map(Where::of).collect();
    let mut cards = Columns {
        dir: poster_dir(&kept),
        usual: usual(&wheres),
        ..Columns::default()
    };
    let mut devices = HashMap::new();
    let mut place: HashMap<u64, i32> = HashMap::new();
    let mut index = |c: &SeriesCard, cards: &mut Columns| -> i32 {
        *place.entry(c.id).or_insert_with(|| {
            cards.push(c, &mut devices);
            cards.id.len() as i32 - 1
        })
    };
    let mut wire_stacks = Vec::with_capacity(stacks.len());
    for s in &stacks {
        let members = s
            .members
            .iter()
            .map(|c| index(c, &mut cards) as u32)
            .collect();
        wire_stacks.push(Stack {
            id: s.id.clone(),
            title: s.title.clone(),
            members,
        });
    }
    let sections = sections
        .into_iter()
        .map(|s| Section {
            key: s.key,
            airing: s.airing,
            count: s.count,
            fact: s.fact,
            items: s
                .entries
                .iter()
                .map(|e| match e {
                    Entry::Series(c) => index(c, &mut cards),
                    Entry::Stack(n) => -1 - *n as i32,
                })
                .collect(),
        })
        .collect();

    Ok(Library {
        tab,
        sort,
        direction,
        arrange,
        group,
        watched,
        counts,
        genres,
        genre: ask.genre,
        tracked,
        sections,
        stacks: wire_stacks,
        marks,
        cards,
    })
}

/// Keeps every choice that changed, in one write. The Hidden tab is never kept, as on the
/// desktop: a library opens on what is shown.
#[allow(clippy::too_many_arguments)]
fn keep(
    core: &Core,
    prefs: &Preferences,
    tab: Tab,
    sort: Sort,
    direction: Direction,
    arrange: Arrange,
    group: bool,
    watched: bool,
) -> Result<(), CoreError> {
    let mut p = prefs.clone();
    if tab != Tab::Hidden {
        p.library_tab = tab;
    }
    p.library_sort = sort;
    p.library_direction = direction;
    if !(prefs.library_arrange == Arrange::Related && arrange == Arrange::Season) {
        p.library_arrange = arrange;
    }
    p.library_group_franchises = group;
    p.library_show_watched = watched;
    if p != *prefs {
        core.call(Call::SetPreferences { preferences: p })?;
    }
    Ok(())
}

/// The folder most posters share.
fn poster_dir(cards: &[&SeriesCard]) -> String {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for p in cards.iter().filter_map(|c| c.poster.as_deref()) {
        if let Some(at) = p.rfind('/') {
            *counts.entry(&p[..=at]).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(dir, n)| (*n, std::cmp::Reverse(dir.len())))
        .map(|(dir, _)| dir.to_string())
        .unwrap_or_default()
}

/// The season now, as a card's label reads it ("Fall 2026"), by the UTC month.
fn season_now(now: i64) -> String {
    let (year, month) = civil(now);
    format!("{} {year}", SEASONS[((month - 1) / 3) as usize])
}

/// The UTC year and month (1 to 12) of a Unix time.
fn civil(now: i64) -> (i64, i64) {
    let days = now.div_euclid(86400);
    // Civil from days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month)
}

const SEASONS: [&str; 4] = ["Winter", "Spring", "Summer", "Fall"];

/// What a library section is cut by.
struct Cut {
    arrange: Arrange,
    group: bool,
    now: i64,
    season: String,
}

enum Entry<'a> {
    Series(&'a SeriesCard),
    Stack(usize),
}

struct Franchise<'a> {
    id: String,
    title: String,
    /// The member at whose place the stack sits, first in the sort; it files the stack
    lead: &'a SeriesCard,
    /// In release order, when every member has a year
    members: Vec<&'a SeriesCard>,
}

struct Cutting<'a> {
    key: String,
    airing: bool,
    count: usize,
    fact: Option<Fact>,
    entries: Vec<Entry<'a>>,
}

fn dropped(c: &SeriesCard) -> bool {
    c.list_status == Some(ListStatus::Dropped)
}

impl Cut {
    fn sections<'a>(
        &self,
        series: &[&'a SeriesCard],
        airing: &HashSet<u64>,
    ) -> (Vec<Cutting<'a>>, Vec<Franchise<'a>>) {
        let mut stacks = Vec::new();
        if series.is_empty() {
            return (Vec::new(), stacks);
        }
        if self.arrange == Arrange::Flat {
            let entries = self.stack(series, &mut stacks);
            let s = self.section(String::new(), entries, &stacks, airing, false);
            return (vec![s], stacks);
        }
        let mut out = Vec::new();
        let now_airing: Vec<Entry> = series
            .iter()
            .copied()
            .filter(|c| airing.contains(&c.id))
            .map(Entry::Series)
            .collect();
        if !now_airing.is_empty() {
            out.push(self.section("Airing".into(), now_airing, &stacks, airing, false));
        }
        let kept: Vec<&SeriesCard> = series.iter().copied().filter(|c| !dropped(c)).collect();
        let gone: Vec<Entry> = series
            .iter()
            .copied()
            .filter(|c| dropped(c))
            .map(Entry::Series)
            .collect();
        let entries = self.stack(&kept, &mut stacks);
        let lead = |e: &Entry<'a>, stacks: &[Franchise<'a>]| -> &'a SeriesCard {
            match e {
                Entry::Series(c) => c,
                Entry::Stack(n) => stacks[*n].lead,
            }
        };
        let mut keys: Vec<String> = Vec::new();
        let mut boxes: HashMap<String, Vec<Entry>> = HashMap::new();
        let mut undated = Vec::new();
        for e in entries {
            let c = lead(&e, &stacks);
            let key = match self.arrange {
                Arrange::Season => {
                    let Some(s) = c.season.clone().filter(|s| !s.is_empty()) else {
                        undated.push(e);
                        continue;
                    };
                    // A lone airing series of this season already sits under Airing
                    if matches!(e, Entry::Series(_)) && s == self.season && airing.contains(&c.id) {
                        continue;
                    }
                    s
                }
                Arrange::Type => type_of(c).to_string(),
                Arrange::Genre => c.genres.first().cloned().unwrap_or_else(|| NO_GENRE.into()),
                _ => state_of_entry(&e, &stacks).to_string(),
            };
            if !boxes.contains_key(&key) {
                keys.push(key.clone());
            }
            boxes.entry(key).or_default().push(e);
        }
        match self.arrange {
            Arrange::Season => {
                let rank = |k: &str, boxes: &HashMap<String, Vec<Entry<'a>>>| {
                    boxes[k]
                        .first()
                        .map_or(-1, |e| season_rank(lead(e, &stacks)))
                };
                keys.sort_by_key(|k| std::cmp::Reverse(rank(k, &boxes)));
            }
            Arrange::WatchState => keys.sort_by_key(|k| state_rank(k)),
            _ => {
                if let Some(i) = keys.iter().position(|k| k == "On hold") {
                    let k = keys.remove(i);
                    keys.push(k);
                }
            }
        }
        for k in keys {
            let entries = boxes.remove(&k).unwrap_or_default();
            out.push(self.section(k, entries, &stacks, airing, false));
        }
        if !undated.is_empty() {
            out.push(self.section("No date".into(), undated, &stacks, airing, false));
        }
        if !gone.is_empty() {
            out.push(self.section("Dropped".into(), gone, &stacks, airing, true));
        }
        (out, stacks)
    }

    fn section<'a>(
        &self,
        key: String,
        entries: Vec<Entry<'a>>,
        stacks: &[Franchise<'a>],
        airing: &HashSet<u64>,
        gone: bool,
    ) -> Cutting<'a> {
        let cards: Vec<&SeriesCard> = entries
            .iter()
            .flat_map(|e| match e {
                Entry::Series(c) => vec![*c],
                Entry::Stack(n) => stacks[*n].members.clone(),
            })
            .collect();
        let fact = if gone {
            Some(Fact::Kept {
                n: cards.iter().map(|c| c.episodes_on_disk).sum(),
            })
        } else if matches!(
            key.as_str(),
            "In progress" | "Caught up" | "Not started" | "On hold" | "Completed"
        ) {
            // Watch state's boxes say it all in their names
            None
        } else {
            fact_of(&cards, self.now)
        };
        Cutting {
            airing: cards.iter().any(|c| airing.contains(&c.id)),
            count: cards.len(),
            key,
            fact,
            entries,
        }
    }

    /// Franchises of two or more kept series as one stack each, at their lead's place.
    fn stack<'a>(
        &self,
        list: &[&'a SeriesCard],
        stacks: &mut Vec<Franchise<'a>>,
    ) -> Vec<Entry<'a>> {
        if !self.group {
            return list.iter().copied().map(Entry::Series).collect();
        }
        let mut by: HashMap<&str, Vec<&'a SeriesCard>> = HashMap::new();
        for &c in list.iter().filter(|c| !dropped(c)) {
            if let Some(f) = &c.franchise {
                by.entry(f.id.as_str()).or_default().push(c);
            }
        }
        let mut seen = HashSet::new();
        let mut out = Vec::with_capacity(list.len());
        for &c in list {
            let f = c.franchise.as_ref().filter(|_| !dropped(c));
            // A later member of a stack already placed goes with it
            if f.is_some_and(|f| seen.contains(f.id.as_str())) {
                continue;
            }
            let Some(f) = f.filter(|f| by.get(f.id.as_str()).is_some_and(|m| m.len() > 1)) else {
                out.push(Entry::Series(c));
                continue;
            };
            seen.insert(f.id.as_str());
            let mut members = by.remove(f.id.as_str()).unwrap_or_default();
            if members.iter().all(|m| m.year.is_some()) {
                members.sort_by_key(|m| (m.year, season_rank(m)));
            }
            out.push(Entry::Stack(stacks.len()));
            stacks.push(Franchise {
                id: f.id.clone(),
                title: f.title.clone(),
                lead: c,
                members,
            });
        }
        out
    }
}

/// The box a series goes in under Type.
fn type_of(c: &SeriesCard) -> &'static str {
    match c.format.as_deref() {
        Some("TV" | "TV_SHORT") => "TV",
        Some("MOVIE") => "Movies",
        None if c.film => "Movies",
        Some("OVA" | "ONA" | "SPECIAL") => "OVA, ONA and specials",
        Some("MUSIC") => "Music",
        _ => "Unknown",
    }
}

const NO_GENRE: &str = "Unmatched";

/// The box a series goes in under Watch state (`library_view::state_of`).
fn state_of(c: &SeriesCard) -> &'static str {
    match c.list_status {
        Some(ListStatus::Paused) => return "On hold",
        Some(ListStatus::Completed) => return "Completed",
        _ => {}
    }
    match c.watched_state {
        WatchedState::CaughtUp if completed(c) => "Completed",
        WatchedState::CaughtUp => "Caught up",
        WatchedState::Behind => "In progress",
        _ if c.watched.unwrap_or(0) > 0 => "In progress",
        _ => "Not started",
    }
}

/// Every episode there will be is watched (`library_view::completed`).
fn completed(c: &SeriesCard) -> bool {
    let total = f64::from(c.total_episodes.unwrap_or(0));
    let watched = c
        .watched
        .map(f64::from)
        .unwrap_or(c.distinct_episodes as f64);
    let row_seen = !c.cubes.is_empty()
        && c.cubes.len() as f64 >= total
        && c.cubes.chars().all(|x| matches!(x, 'w' | 'l'));
    let all_seen = row_seen || (watched > 0.0 && watched >= total && !c.cubes.contains('f'));
    let counted = total > 0.0 && !c.total_is_estimate;
    let between = c.next_airing.as_ref().is_some_and(|n| n.episode == 1);
    let over = between
        || matches!(
            c.status,
            Some(anibeam_core::AiringStatus::Finished | anibeam_core::AiringStatus::Cancelled)
        );
    if total == 0.0 && !between {
        return over;
    }
    all_seen && (counted || over)
}

/// A franchise goes with the member there is most to go on with.
fn state_of_entry(e: &Entry, stacks: &[Franchise]) -> &'static str {
    let states: Vec<&str> = match e {
        Entry::Series(c) => vec![state_of(c)],
        Entry::Stack(n) => stacks[*n].members.iter().map(|c| state_of(c)).collect(),
    };
    match states.iter().min_by_key(|s| state_rank(s)) {
        Some(&"Not started") if states.contains(&"Completed") => "In progress",
        Some(s) => s,
        None => "Not started",
    }
}

fn state_rank(state: &str) -> u8 {
    match state {
        "In progress" => 0,
        "Caught up" => 1,
        "Not started" => 2,
        "On hold" => 3,
        "Completed" => 4,
        _ => 5,
    }
}

fn season_rank(c: &SeriesCard) -> i64 {
    let label = c.season.as_deref().unwrap_or("");
    let mut parts = label.split(' ');
    let word = parts
        .next()
        .and_then(|w| SEASONS.iter().position(|s| *s == w))
        .unwrap_or(0) as i64;
    let year = c
        .year
        .map(i64::from)
        .or_else(|| label.rsplit(' ').next().and_then(|y| y.parse().ok()));
    year.map_or(-1, |y| y * 4 + word)
}

/// A section's one fact (`library_view::fact_of`).
fn fact_of(list: &[&SeriesCard], now: i64) -> Option<Fact> {
    let (mut going, mut fresh, mut done, mut files) = (0, 0, 0, 0u64);
    let mut soon: Option<i64> = None;
    for c in list {
        files += c.episodes_on_disk;
        let airs = c.next_airing.is_some();
        if c.watched_state == WatchedState::CaughtUp && !airs {
            done += 1;
        } else if c.watched.unwrap_or(0) > 0 || c.watched_state == WatchedState::Behind {
            going += 1;
        } else {
            fresh += 1;
        }
        if let Some(n) = &c.next_airing {
            let at = secs(n.at);
            if at > now && soon.is_none_or(|s| at < s) {
                soon = Some(at);
            }
        }
    }
    let n = list.len();
    if let Some(at) = soon {
        Some(Fact::Next { at })
    } else if going > 0 && going < n {
        Some(Fact::Going { n: going })
    } else if fresh > 0 && fresh < n {
        Some(Fact::Fresh { n: fresh })
    } else if n > 0 && done == n {
        Some(Fact::Seen)
    } else if files > 0 {
        Some(Fact::Files { n: files })
    } else {
        None
    }
}

/// The fast scroll's stops over the one flat section: each new letter of a title, each
/// new month of a date, each whole score. Progress has none to give.
fn marks(
    series: &[&SeriesCard],
    sections: &[Cutting],
    stacks: &[Franchise],
    sort: Sort,
) -> Vec<Mark> {
    const LEAST: usize = 40;
    let Some(section) = sections.first() else {
        return Vec::new();
    };
    if series.len() < LEAST {
        return Vec::new();
    }
    let mut out: Vec<Mark> = Vec::new();
    let mut last: Option<String> = None;
    for (at, e) in section.entries.iter().enumerate() {
        let c = match e {
            Entry::Series(c) => *c,
            Entry::Stack(n) => stacks[*n].lead,
        };
        let (key, mark) = match sort {
            Sort::Alpha => {
                let first = c
                    .title
                    .chars()
                    .find(|ch| ch.is_alphanumeric())
                    .map(|ch| {
                        if ch.is_ascii_digit() {
                            '#'
                        } else {
                            ch.to_uppercase().next().unwrap_or(ch)
                        }
                    })
                    .unwrap_or('#')
                    .to_string();
                (first.clone(), (Some(first), None))
            }
            Sort::LastViewed | Sort::Downloaded => {
                let t = if sort == Sort::LastViewed {
                    c.last_viewed_at
                } else {
                    c.downloaded_at
                };
                let t = t.map_or(0, secs);
                // One stop a calendar month, which the shell words; never seen is one stop too
                let (year, month) = civil(t);
                let key = if t == 0 { -1 } else { year * 12 + month };
                (format!("{key}"), (None, Some(t)))
            }
            Sort::CommunityScore | Sort::MyScore => {
                let s = if sort == Sort::MyScore {
                    c.my_score
                } else {
                    c.community_score
                };
                let s = s.map_or("-".to_string(), |s| format!("{}", s.floor() as i64));
                (s.clone(), (Some(s), None))
            }
            Sort::Progress => return Vec::new(),
        };
        if last.as_ref() != Some(&key) {
            out.push(Mark {
                at: at as u32,
                text: mark.0,
                time: mark.1,
            });
            last = Some(key);
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{Value, json};

    pub(crate) fn at(secs: u64) -> Value {
        json!({ "secs_since_epoch": secs, "nanos_since_epoch": 0 })
    }

    pub(crate) fn card(id: u64, fields: Value) -> SeriesCard {
        let mut base = json!({
            "id": id, "kind": "Show", "path": "", "title": format!("Show {id}"), "titles": { "folder": "" },
            "genres": [], "hidden": false, "missing": false, "episodes_on_disk": 12,
            "extras_on_disk": 0, "total_is_estimate": false, "watched_state": "CaughtUp",
            "strip": { "watched": 0.0, "aired_unwatched": 0.0, "unknown": 0.0 },
            "distinct_episodes": 12, "episodes_here": [], "week_airings": [], "downloading": [],
            "rewatching": false, "latest_activity_at": at(0), "added_at": at(0),
        });
        base.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        serde_json::from_value(base).unwrap()
    }

    fn cut(arrange: Arrange) -> Cut {
        Cut {
            arrange,
            group: true,
            now: 1000,
            season: "Fall 2026".into(),
        }
    }

    fn keys(s: &[Cutting]) -> Vec<String> {
        s.iter().map(|s| s.key.clone()).collect()
    }

    #[test]
    fn airing_leads_dropped_closes_and_seasons_run_newest_first() {
        let cards = [
            card(1, json!({ "season": "Spring 2024", "year": 2024 })),
            card(2, json!({ "season": "Fall 2025", "year": 2025 })),
            card(3, json!({ "season": "Fall 2026", "year": 2026 })),
            card(
                4,
                json!({ "list_status": "Dropped", "episodes_on_disk": 3 }),
            ),
            card(5, json!({})),
        ];
        let list: Vec<&SeriesCard> = cards.iter().collect();
        let (s, _) = cut(Arrange::Season).sections(&list, &HashSet::from([3]));
        assert_eq!(
            keys(&s),
            ["Airing", "Fall 2025", "Spring 2024", "No date", "Dropped"]
        );
        assert_eq!(s[4].fact, Some(Fact::Kept { n: 3 }));
    }

    #[test]
    fn a_franchise_of_two_is_one_stack_in_its_lead_section() {
        let f = json!({ "id": "7", "title": "Saga", "size": 2 });
        let cards = [
            card(
                1,
                json!({ "franchise": f, "year": 2020, "watched": 3, "watched_state": "Behind" }),
            ),
            card(2, json!({ "franchise": f, "year": 2017, "watched": 12 })),
            card(3, json!({ "watched": 1, "watched_state": "Behind" })),
        ];
        let list: Vec<&SeriesCard> = cards.iter().collect();
        let (s, stacks) = cut(Arrange::WatchState).sections(&list, &HashSet::new());
        assert_eq!(keys(&s), ["In progress"]);
        assert_eq!((s[0].entries.len(), s[0].count), (2, 3));
        let ids: Vec<u64> = stacks[0].members.iter().map(|c| c.id).collect();
        assert_eq!(ids, [2, 1], "a stack runs in release order");
    }

    #[test]
    fn a_stack_is_filed_by_the_member_first_in_the_sort() {
        let f = json!({ "id": "7", "title": "Saga", "size": 2 });
        let cards = [
            card(
                1,
                json!({ "franchise": f, "year": 2020, "season": "Fall 2020" }),
            ),
            card(
                2,
                json!({ "franchise": f, "year": 2025, "season": "Fall 2025" }),
            ),
        ];
        // Watched last first: the later season leads
        let list: Vec<&SeriesCard> = vec![&cards[1], &cards[0]];
        let (s, stacks) = cut(Arrange::Season).sections(&list, &HashSet::new());
        assert_eq!(keys(&s), ["Fall 2025"]);
        let ids: Vec<u64> = stacks[0].members.iter().map(|c| c.id).collect();
        assert_eq!(ids, [1, 2]);
    }

    #[test]
    fn a_month_is_one_stop_however_its_days_fall() {
        let viewed = |t: u64| json!({ "last_viewed_at": at(t) });
        // 2026-03-02, 2026-03-30, 2026-04-01, never
        let cards: Vec<SeriesCard> = [1_772_409_600u64, 1_774_828_800, 1_775_001_600]
            .iter()
            .cycle()
            .take(42)
            .enumerate()
            .map(|(i, t)| card(i as u64 + 1, viewed(*t)))
            .chain([card(99, json!({}))])
            .collect();
        let mut list: Vec<&SeriesCard> = cards.iter().collect();
        list.sort_by_key(|c| std::cmp::Reverse(c.last_viewed_at.map_or(0, secs)));
        let (s, stacks) = cut(Arrange::Flat).sections(&list, &HashSet::new());
        let m = marks(&list, &s, &stacks, Sort::LastViewed);
        let stops: Vec<u32> = m.iter().map(|m| m.at).collect();
        assert_eq!(stops, [0, 14, 42], "April, March, never");
    }

    #[test]
    fn a_long_title_sort_stops_at_each_letter() {
        let cards: Vec<SeriesCard> = (0..60)
            .map(|i| {
                let t = format!("{} show", ["Apple", "Birch", "cedar", "9 lives"][i / 15]);
                card(i as u64 + 1, json!({ "title": t }))
            })
            .collect();
        let list: Vec<&SeriesCard> = cards.iter().collect();
        let (s, stacks) = cut(Arrange::Flat).sections(&list, &HashSet::new());
        let m = marks(&list, &s, &stacks, Sort::Alpha);
        let said: Vec<(u32, String)> = m.into_iter().map(|m| (m.at, m.text.unwrap())).collect();
        assert_eq!(
            said,
            [
                (0, "A".into()),
                (15, "B".into()),
                (30, "C".into()),
                (45, "#".into())
            ]
        );
    }

    #[test]
    fn the_season_now_is_read_from_the_clock() {
        assert_eq!(season_now(1_798_761_600), "Winter 2027"); // 2027-01-01
        assert_eq!(season_now(1_790_000_000), "Summer 2026"); // 2026-09-21
        assert_eq!(season_now(1_792_000_000), "Fall 2026"); // 2026-10-14
    }

    #[test]
    fn a_thousand_series_cross_small() {
        let cards: Vec<SeriesCard> = (0..1000u64)
            .map(|i| {
                card(
                    i + 1,
                    json!({
                        "title": format!("A made up show called number {i}"),
                        "poster": format!("/data/user/0/com.example/files/core/cache/posters/{i}.jpg"),
                        "cubes": "wwwwwwwwddddffff", "watched": 8, "total_episodes": 16,
                        "community_score": 7.6, "list_status": "Watching",
                    }),
                )
            })
            .collect();
        let list: Vec<&SeriesCard> = cards.iter().collect();
        let mut cols = Columns {
            dir: poster_dir(&list),
            ..Columns::default()
        };
        let mut devices = HashMap::new();
        for c in &list {
            cols.push(c, &mut devices);
        }
        let columns = serde_json::to_vec(&cols).unwrap().len();
        let rows = serde_json::to_vec(
            &cards
                .into_iter()
                .map(crate::views::card::Card::from)
                .collect::<Vec<_>>(),
        )
        .unwrap()
        .len();
        eprintln!("1000 series: rows {rows} bytes, columns {columns} bytes");
        assert!(columns * 10 < rows * 6, "{columns} against {rows}");
    }

    fn at(here: bool, hosts: &[&str]) -> Where {
        Where {
            here,
            hosts: hosts.iter().map(|h| (*h).to_string()).collect(),
        }
    }

    #[test]
    fn with_one_computer_only_what_is_on_this_phone_is_tagged() {
        let mut all = vec![at(false, &["Study"]); 24];
        all.push(at(true, &["Study"]));
        all.push(at(true, &[]));
        let u = usual(&all);
        assert_eq!(u, Some(at(false, &["Study"])));
        let tags: Vec<u8> = all.iter().map(|w| place_of(w, u.as_ref())).collect();
        assert_eq!(tags.iter().filter(|t| **t == place::NONE).count(), 24);
        assert_eq!(tags[24], place::ALSO_HERE);
        assert_eq!(tags[25], place::HERE);
    }

    #[test]
    fn a_library_on_this_phone_tags_only_what_a_computer_holds() {
        let mut all = vec![at(true, &[]); 10];
        all.push(at(false, &["Study"]));
        all.push(at(true, &["Study", "Den"]));
        let u = usual(&all);
        let tags: Vec<u8> = all.iter().map(|w| place_of(w, u.as_ref())).collect();
        assert_eq!(tags[0], place::NONE);
        assert_eq!(tags[10], place::HOSTS);
        assert_eq!(tags[11], place::ALSO_HOSTS);
        // A show nowhere, gone from every disk, says nothing of a place
        assert_eq!(place_of(&at(false, &[]), u.as_ref()), place::NONE);
    }

    #[test]
    fn a_spread_library_tags_every_show_by_its_computers() {
        let all = vec![
            at(false, &["Study"]),
            at(false, &["Study"]),
            at(false, &["Den"]),
            at(false, &["Den"]),
            at(true, &[]),
        ];
        assert_eq!(usual(&all), None);
        let tags: Vec<u8> = all.iter().map(|w| place_of(w, None)).collect();
        assert_eq!(
            tags,
            [
                place::HOSTS,
                place::HOSTS,
                place::HOSTS,
                place::HOSTS,
                place::HERE
            ]
        );
    }
}
