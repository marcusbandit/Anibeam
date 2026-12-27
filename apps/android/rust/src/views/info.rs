//! Show info: every series in the library cut into the sections a librarian works in order,
//! as the desktop's Show info page cuts them (`pages/MetadataPage.qml`): Not recognised,
//! Missing episodes, Not downloaded, Airing, Complete, Previously tracked.
//!
//! The core filters and counts (`ListMetadata`); this cuts the filtered rows into sections
//! and the figures off the whole library, so the figures agree with the library whatever
//! the filter. An airing series is measured against what has aired so far, never the
//! record's total: a show two episodes in is not ten episodes short.

use std::time::{SystemTime, UNIX_EPOCH};

use anibeam_core::{
    AiringStatus, Call, Core, CoreError, FilterCounts, MetadataFilter, MetadataRow, Reply,
};
use serde::{Deserialize, Serialize};

use super::card::secs;

fn no(b: &bool) -> bool {
    !b
}

fn zero(n: &u64) -> bool {
    *n == 0
}

/// How Complete is ordered: the folder first seen, newest first; the season, newest first;
/// or by title.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum Order {
    #[default]
    Added,
    Season,
    Title,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Ask {
    pub filter: MetadataFilter,
    pub query: String,
    pub complete: Order,
}

impl Default for Ask {
    fn default() -> Self {
        Self {
            filter: MetadataFilter::All,
            query: String::new(),
            complete: Order::Added,
        }
    }
}

/// The section a series works in, in the order a person takes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Key {
    Unmatched,
    Incomplete,
    Empty,
    Airing,
    Complete,
    Missing,
}

const ORDER: [Key; 6] = [
    Key::Unmatched,
    Key::Incomplete,
    Key::Empty,
    Key::Airing,
    Key::Complete,
    Key::Missing,
];

#[derive(Debug, Serialize)]
pub struct Info {
    pub counts: Counts,
    pub figures: Figures,
    pub sections: Vec<Section>,
    /// Whether the library has a folder at all, read only when it holds nothing.
    #[serde(skip_serializing_if = "no")]
    pub folders: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Counts {
    pub all: u64,
    pub series: u64,
    pub movies: u64,
    pub missing: u64,
}

impl From<FilterCounts> for Counts {
    fn from(c: FilterCounts) -> Self {
        Self {
            all: c.all,
            series: c.series,
            movies: c.movies,
            missing: c.missing_files,
        }
    }
}

/// Each section's count off the whole library, and the files on disk against those expected.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Figures {
    pub unmatched: u64,
    pub incomplete: u64,
    pub empty: u64,
    pub airing: u64,
    pub complete: u64,
    pub missing: u64,
    pub have: u64,
    pub expected: u64,
}

#[derive(Debug, Serialize)]
pub struct Section {
    pub key: Key,
    pub rows: Vec<Row>,
}

/// One tile: what it shows and the numbers of its state line.
#[derive(Debug, Serialize)]
pub struct Row {
    pub id: u64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    #[serde(skip_serializing_if = "no")]
    pub film: bool,
    /// Files here, at most what has aired on an airing series.
    pub have: u64,
    /// What it is measured against: the episodes aired on an airing series, else the total,
    /// 0 when nobody knows.
    #[serde(skip_serializing_if = "zero")]
    pub of: u64,
    /// Files past the total.
    #[serde(skip_serializing_if = "zero")]
    pub extra: u64,
    /// When the next episode lands, while it is ahead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,
}

pub fn read(core: &Core, ask: Ask) -> Result<Info, CoreError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (rows, counts) = list(core, ask.filter, &ask.query)?;
    // The figures are the library's whatever the filter: one more read only when the
    // filtered list is not already the whole library. Should that read fail, the figures
    // come from the list in hand rather than the page failing.
    let whole = if ask.filter == MetadataFilter::All && ask.query.is_empty() {
        None
    } else {
        list(core, MetadataFilter::All, "").ok().map(|l| l.0)
    };
    let items: Vec<Item> = rows.iter().map(|r| Item::of(r, now)).collect();
    let figures = match &whole {
        Some(all) => figures(&all.iter().map(|r| Item::of(r, now)).collect::<Vec<_>>()),
        None => figures(&items),
    };
    let folders = counts.all == 0
        && matches!(core.call(Call::ListSources)?, Reply::Sources { sources } if !sources.is_empty());
    Ok(Info {
        counts: counts.into(),
        figures,
        sections: cut(items, ask.complete),
        folders,
    })
}

fn list(
    core: &Core,
    filter: MetadataFilter,
    query: &str,
) -> Result<(Vec<MetadataRow>, FilterCounts), CoreError> {
    match core.call(Call::ListMetadata {
        filter,
        query: query.to_string(),
        reveal_hidden: false,
    })? {
        Reply::Metadata { rows, counts } => Ok((rows, counts)),
        _ => Err(CoreError::internal("ListMetadata answered something else")),
    }
}

/// What a row is, read once for the figures, the sections and the tiles.
#[derive(Debug, Clone, Default)]
struct Item {
    id: u64,
    title: String,
    poster: Option<String>,
    film: bool,
    missing: bool,
    matched: bool,
    /// Releasing, or a next episode still ahead.
    airing: bool,
    /// The next episode and when, while it is ahead.
    next: Option<(u32, i64)>,
    have: u64,
    expected: u64,
    added: i64,
    season: Option<String>,
    year: Option<u32>,
}

impl Item {
    fn of(r: &MetadataRow, now: i64) -> Self {
        let c = &r.series;
        let next = c
            .next_airing
            .as_ref()
            .map(|n| (n.episode, secs(n.at)))
            .filter(|(_, at)| *at > now);
        let matched = c.match_info.as_ref().is_some_and(|m| {
            m.anilist_id.is_some()
                || m.mal_id.is_some()
                || m.tvmaze_id.is_some()
                || m.tmdb_id.is_some()
        });
        Self {
            id: c.id,
            title: if c.title.is_empty() {
                c.titles.folder.clone()
            } else {
                c.title.clone()
            },
            poster: c.poster.clone(),
            film: c.film,
            missing: c.missing,
            matched,
            airing: c.status == Some(AiringStatus::Releasing) || next.is_some(),
            next,
            have: r.have,
            expected: r.expected.unwrap_or(u64::from(c.film)),
            added: secs(c.added_at),
            season: c.season.clone(),
            year: c.year,
        }
    }

    /// What an airing series can be measured against: the episodes out so far, one short
    /// of the next when the record says when that lands, else what is on disk.
    fn aired(&self) -> u64 {
        match self.next {
            Some((episode, _)) => u64::from(episode.saturating_sub(1)),
            None => self.have,
        }
    }

    /// A gone folder is past matching, so Previously tracked wins over Not recognised; an
    /// unmatched folder has no count to be short of; an airing series is never short of a
    /// total that has not aired; nothing on disk is not a shortfall to chase.
    fn key(&self) -> Key {
        if self.missing {
            Key::Missing
        } else if !self.matched {
            Key::Unmatched
        } else if self.airing {
            Key::Airing
        } else if self.expected > 0 && self.have == 0 {
            Key::Empty
        } else if self.expected > 0 && self.have < self.expected {
            Key::Incomplete
        } else {
            Key::Complete
        }
    }

    /// When the record aired, as one number that sorts: the year four times plus the
    /// season's place in it, a bare year as its winter, nothing last.
    fn when(&self) -> i64 {
        const SEASONS: [&str; 4] = ["Winter", "Spring", "Summer", "Fall"];
        let mut year = self.year.map(i64::from);
        let mut place = 0;
        if let Some(s) = &self.season {
            let mut words = s.split(' ');
            if let Some(w) = words.next() {
                place = SEASONS.iter().position(|x| *x == w).unwrap_or(0) as i64;
            }
            if let Some(y) = s.rsplit(' ').next().and_then(|y| y.parse().ok()) {
                year = Some(y);
            }
        }
        year.map_or(-1, |y| y * 4 + place)
    }

    fn row(self, key: Key) -> Row {
        let (have, of, extra) = match key {
            Key::Airing => {
                let aired = self.aired();
                (self.have.min(aired), aired, 0)
            }
            _ if self.expected > 0 => (
                self.have,
                self.expected,
                self.have.saturating_sub(self.expected),
            ),
            _ => (self.have, 0, 0),
        };
        Row {
            id: self.id,
            title: self.title,
            poster: self.poster,
            film: self.film,
            have,
            of,
            extra,
            next: self.next.map(|(_, at)| at),
            season: self.season,
            year: self.year,
        }
    }
}

fn figures(items: &[Item]) -> Figures {
    let mut f = Figures::default();
    for i in items {
        match i.key() {
            Key::Unmatched => f.unmatched += 1,
            Key::Incomplete => f.incomplete += 1,
            Key::Empty => f.empty += 1,
            Key::Airing => f.airing += 1,
            Key::Complete => f.complete += 1,
            Key::Missing => f.missing += 1,
        }
        f.have += i.have;
        f.expected += if i.airing { i.aired() } else { i.expected };
    }
    f
}

/// The sections, an empty one left out. Airing goes by the next episode, soonest first;
/// Complete by [`Order`]; every other section by season, newest first, then by title.
fn cut(items: Vec<Item>, complete: Order) -> Vec<Section> {
    let mut sections = Vec::new();
    let mut keyed: Vec<(Key, Item)> = items.into_iter().map(|i| (i.key(), i)).collect();
    for key in ORDER {
        let mut list: Vec<Item> = Vec::new();
        keyed.retain(|(k, i)| {
            if *k == key {
                list.push(i.clone());
                false
            } else {
                true
            }
        });
        if list.is_empty() {
            continue;
        }
        let by_title = |a: &Item, b: &Item| a.title.to_lowercase().cmp(&b.title.to_lowercase());
        list.sort_by(|a, b| {
            let first = match (key, complete) {
                (Key::Airing, _) => {
                    let at = |i: &Item| i.next.map_or(i64::MAX, |(_, at)| at);
                    at(a).cmp(&at(b))
                }
                (Key::Complete, Order::Title) => by_title(a, b),
                (Key::Complete, Order::Added) => b.added.cmp(&a.added),
                _ => std::cmp::Ordering::Equal,
            };
            first
                .then_with(|| b.when().cmp(&a.when()))
                .then_with(|| by_title(a, b))
        });
        sections.push(Section {
            key,
            rows: list.into_iter().map(|i| i.row(key)).collect(),
        });
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, title: &str) -> Item {
        Item {
            id,
            title: title.into(),
            matched: true,
            ..Item::default()
        }
    }

    #[test]
    fn each_series_lands_in_the_section_it_works_in() {
        let gone = Item {
            missing: true,
            matched: false,
            ..item(1, "Gone")
        };
        let unknown = Item {
            matched: false,
            ..item(2, "Unknown")
        };
        let airing = Item {
            airing: true,
            expected: 12,
            have: 1,
            next: Some((4, 500)),
            ..item(3, "Airing")
        };
        let empty = Item {
            expected: 12,
            ..item(4, "Empty")
        };
        let short = Item {
            expected: 12,
            have: 9,
            ..item(5, "Short")
        };
        let done = Item {
            expected: 12,
            have: 14,
            ..item(6, "Done")
        };
        let keys: Vec<Key> = [&gone, &unknown, &airing, &empty, &short, &done]
            .iter()
            .map(|i| i.key())
            .collect();
        assert_eq!(
            keys,
            [
                Key::Missing,
                Key::Unmatched,
                Key::Airing,
                Key::Empty,
                Key::Incomplete,
                Key::Complete
            ]
        );
        // Measured against what aired, never the total
        let row = airing.clone().row(Key::Airing);
        assert_eq!((row.have, row.of, row.extra), (1, 3, 0));
        let row = done.clone().row(Key::Complete);
        assert_eq!((row.have, row.of, row.extra), (14, 12, 2));

        let f = figures(&[gone, unknown, airing, empty, short, done]);
        assert_eq!(
            (
                f.unmatched,
                f.incomplete,
                f.empty,
                f.airing,
                f.complete,
                f.missing
            ),
            (1, 1, 1, 1, 1, 1)
        );
        assert_eq!((f.have, f.expected), (24, 3 + 12 + 12 + 12));
    }

    #[test]
    fn sections_keep_their_order_and_their_own_sorts() {
        let soon = Item {
            airing: true,
            next: Some((2, 100)),
            ..item(1, "Later title")
        };
        let late = Item {
            airing: true,
            next: Some((2, 900)),
            ..item(2, "Earlier title")
        };
        // Each order puts a different show first
        let old = Item {
            expected: 1,
            have: 1,
            added: 10,
            season: Some("Spring 2020".into()),
            ..item(3, "Alpha")
        };
        let new = Item {
            expected: 1,
            have: 1,
            added: 30,
            season: Some("Spring 2021".into()),
            ..item(4, "Bravo")
        };
        let mid = Item {
            expected: 1,
            have: 1,
            added: 20,
            season: Some("Fall 2024".into()),
            ..item(6, "Charlie")
        };
        let lost = Item {
            matched: false,
            ..item(5, "Delta")
        };
        let items = vec![old.clone(), late, mid, new.clone(), soon, lost];
        let cut_by = |o| cut(items.clone(), o);
        let ids = |s: &Section| -> Vec<u64> { s.rows.iter().map(|r| r.id).collect() };

        let s = cut_by(Order::Added);
        let keys: Vec<Key> = s.iter().map(|s| s.key).collect();
        assert_eq!(keys, [Key::Unmatched, Key::Airing, Key::Complete]);
        assert_eq!(ids(&s[1]), [1, 2]);
        assert_eq!(ids(&s[2]), [4, 6, 3]);
        assert_eq!(ids(&cut_by(Order::Title)[2]), [3, 4, 6]);
        assert_eq!(ids(&cut_by(Order::Season)[2]), [6, 4, 3]);
        // By title when the season ties
        let tie = vec![
            Item {
                season: Some("Fall 2024".into()),
                ..new.clone()
            },
            Item {
                season: Some("Fall 2024".into()),
                title: "Zulu".into(),
                id: 9,
                ..old
            },
        ];
        assert_eq!(ids(&cut(tie, Order::Season)[0]), [4, 9]);
    }

    #[test]
    fn a_season_sorts_by_year_then_its_place() {
        let at = |s: &str| {
            Item {
                season: Some(s.into()),
                ..Item::default()
            }
            .when()
        };
        assert!(at("Fall 2024") > at("Winter 2024"));
        assert!(at("Winter 2025") > at("Fall 2024"));
        assert_eq!(Item::default().when(), -1);
        assert_eq!(
            Item {
                year: Some(2020),
                ..Item::default()
            }
            .when(),
            2020 * 4
        );
    }
}
