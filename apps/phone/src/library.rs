//! The Library page's shows, filtered, with each franchise stacked and cut into sections by
//! the desktop's rules (its `library_view.rs`, #1665).

use std::collections::HashMap;

use anibeam_core::{ListStatus, SeriesCard, WatchedState};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Filter {
    #[default]
    All,
    Series,
    Movies,
    /// The shows the user is done with, which the others leave out.
    Watched,
}

impl Filter {
    pub const EVERY: [Filter; 4] = [Filter::All, Filter::Series, Filter::Movies, Filter::Watched];

    pub fn word(self) -> String {
        match self {
            Filter::All => tr!("library-tab-all"),
            Filter::Series => tr!("library-tab-series"),
            Filter::Movies => tr!("library-tab-movies"),
            Filter::Watched => tr!("library-tab-watched"),
        }
    }

    /// The shows it holds, of the ones kept and the ones done with.
    pub fn cards<'a>(self, cards: &'a [SeriesCard], done: &'a [SeriesCard]) -> Vec<&'a SeriesCard> {
        let from = if self == Filter::Watched { done } else { cards };
        from.iter()
            .filter(|c| match self {
                Filter::All | Filter::Watched => true,
                Filter::Series => !c.film,
                Filter::Movies => c.film,
            })
            .collect()
    }
}

/// What the sections are cut by, in the order the menu lists them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Group {
    #[default]
    Nothing,
    Season,
    Type,
    Genre,
    WatchState,
}

impl Group {
    pub const EVERY: [Group; 5] = [
        Group::Nothing,
        Group::Season,
        Group::Type,
        Group::Genre,
        Group::WatchState,
    ];

    /// The section a show goes in: where it stands among them, and its title.
    fn section(self, c: &SeriesCard) -> (i64, String) {
        match self {
            Group::Nothing => (0, String::new()),
            Group::Season => match &c.season {
                Some(season) => (-season_rank(season), season.clone()),
                None => (1, tr!("library-view-no-date")),
            },
            Group::Type => match c.format.as_deref() {
                _ if c.film => (1, tr!("library-view-type-movies")),
                Some("TV" | "TV_SHORT") => (0, tr!("library-view-type-tv")),
                Some("OVA" | "ONA" | "SPECIAL") => (2, tr!("library-view-type-extras")),
                Some("MUSIC") => (3, tr!("library-view-type-music")),
                _ => (4, tr!("library-view-type-unknown")),
            },
            Group::Genre => match c.genres.first() {
                Some(genre) => (0, genre.clone()),
                None => (1, tr!("library-view-no-genre")),
            },
            Group::WatchState => {
                if c.list_status == Some(ListStatus::Paused) {
                    return (3, tr!("status-on-hold"));
                }
                match c.watched_state {
                    WatchedState::CaughtUp => (1, tr!("library-view-state-caught-up")),
                    WatchedState::Behind => (0, tr!("library-view-state-in-progress")),
                    _ if c.watched.is_some_and(|w| w > 0) => {
                        (0, tr!("library-view-state-in-progress"))
                    }
                    _ => (2, tr!("library-view-state-not-started")),
                }
            }
        }
    }
}

/// "Fall 2025" as a number that grows with time.
fn season_rank(season: &str) -> i64 {
    let (word, year) = season.split_once(' ').unwrap_or(("", season));
    let quarter = ["Winter", "Spring", "Summer", "Fall"]
        .iter()
        .position(|w| *w == word)
        .unwrap_or(0);
    year.parse::<i64>().unwrap_or(0) * 4 + quarter as i64
}

/// One poster: a show, or a franchise's shows with the one that leads them.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry<'a> {
    pub lead: &'a SeriesCard,
    /// The franchise and how many of its shows are here, for two or more.
    pub stack: Option<(&'a str, &'a str, usize)>,
}

/// Each franchise of two or more as one entry where its first show stood.
pub fn stacked<'a>(cards: &[&'a SeriesCard]) -> Vec<Entry<'a>> {
    let tag = |c: &'a SeriesCard| {
        c.franchise
            .as_ref()
            .filter(|_| c.list_status != Some(ListStatus::Dropped))
    };
    let mut sizes: HashMap<&str, usize> = HashMap::new();
    for f in cards.iter().filter_map(|c| tag(c)) {
        *sizes.entry(&f.id).or_default() += 1;
    }
    cards
        .iter()
        .filter_map(|&lead| {
            let stack = tag(lead).and_then(|f| {
                let size = sizes.get_mut(f.id.as_str())?;
                let count = std::mem::take(size);
                Some((f.id.as_str(), f.title.as_str(), count))
            });
            match stack {
                // Already in the stack its first show stands for.
                Some((_, _, 0)) => None,
                Some((_, _, 1)) | None => Some(Entry { lead, stack: None }),
                stack => Some(Entry { lead, stack }),
            }
        })
        .collect()
}

/// The sections, each under its title; one without a title when nothing cuts them. Dropped
/// shows come last, under their own.
pub fn sections<'a>(cards: &[&'a SeriesCard], group: Group) -> Vec<(String, Vec<Entry<'a>>)> {
    let mut out: Vec<((i64, String), Vec<Entry<'a>>)> = Vec::new();
    for entry in stacked(cards) {
        let dropped = entry.lead.list_status == Some(ListStatus::Dropped);
        let at = if group != Group::Nothing && dropped {
            (i64::MAX, tr!("status-dropped"))
        } else {
            group.section(entry.lead)
        };
        match out.iter_mut().find(|(k, _)| *k == at) {
            Some((_, entries)) => entries.push(entry),
            None => out.push((at, vec![entry])),
        }
    }
    out.sort_by(|(a, _), (b, _)| a.0.cmp(&b.0));
    out.into_iter().map(|((_, t), e)| (t, e)).collect()
}

/// A franchise's shows, in the order they came out.
pub fn franchise<'a>(cards: &[&'a SeriesCard], id: &str) -> Vec<&'a SeriesCard> {
    let mut of: Vec<&SeriesCard> = cards
        .iter()
        .copied()
        .filter(|c| c.list_status != Some(ListStatus::Dropped))
        .filter(|c| c.franchise.as_ref().is_some_and(|f| f.id == id))
        .collect();
    of.sort_by_key(|c| {
        let season = c.season.as_deref().map_or(0, season_rank);
        season.max(i64::from(c.year.unwrap_or(0)) * 4)
    });
    of
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn show(id: u64, season: &str, franchise: Option<&str>) -> SeriesCard {
        let then = json!({ "secs_since_epoch": 0, "nanos_since_epoch": 0 });
        serde_json::from_value(json!({
            "id": id, "kind": "Show", "path": "", "title": format!("Show {id}"),
            "titles": { "folder": "" }, "genres": [], "hidden": false, "missing": false,
            "episodes_on_disk": 1, "extras_on_disk": 0, "total_is_estimate": false,
            "watched_state": "Unknown",
            "strip": { "watched": 0.0, "aired_unwatched": 0.0, "unknown": 1.0 },
            "latest_activity_at": then, "season": season,
            "franchise": franchise.map(|f| json!({ "id": f, "title": f, "size": 2 })),
        }))
        .unwrap()
    }

    fn ids(entries: &[Entry]) -> Vec<u64> {
        entries.iter().map(|e| e.lead.id).collect()
    }

    #[test]
    fn a_franchise_is_one_entry_where_its_first_show_stood() {
        let shows = [
            show(1, "Fall 2025", None),
            show(2, "Fall 2025", Some("a")),
            show(3, "Winter 2024", Some("b")),
            show(4, "Spring 2024", Some("a")),
        ];
        let cards: Vec<&SeriesCard> = shows.iter().collect();
        let entries = stacked(&cards);
        assert_eq!(ids(&entries), [1, 2, 3]);
        assert_eq!(entries[1].stack, Some(("a", "a", 2)));
        // One show of a franchise here is a show like any other.
        assert_eq!(entries[2].stack, None);
        let order: Vec<u64> = franchise(&cards, "a").iter().map(|c| c.id).collect();
        assert_eq!(order, [4, 2]);
    }

    #[test]
    fn seasons_go_newest_first_and_dropped_shows_last() {
        let mut shows = [
            show(1, "Winter 2024", None),
            show(2, "Fall 2025", None),
            show(3, "Fall 2025", None),
            show(4, "Winter 2025", None),
        ];
        shows[2].list_status = Some(ListStatus::Dropped);
        let cards: Vec<&SeriesCard> = shows.iter().collect();
        let sections = super::sections(&cards, Group::Season);
        let order: Vec<Vec<u64>> = sections.iter().map(|(_, e)| ids(e)).collect();
        assert_eq!(order, [[2], [4], [1], [3]]);
        assert_eq!(sections[0].0, "Fall 2025");
        assert_eq!(super::sections(&cards, Group::Nothing).len(), 1);
    }
}
