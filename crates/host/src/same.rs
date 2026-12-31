//! Which series here each series of another computer is (#2172), and where each row of its
//! history lands.
//!
//! Without an id in common, two series are one show only when the show's own folder and the
//! part of the show (a season, OVA, specials) both agree. A path does not say that: one
//! season folder on disk is the series `Show`, two are `Show/Season 1` and `Show/Season 2`.
//! So each side is read the way [`crate::place`] reads it, and the document says it for each
//! series ([`PlaceEntry`]). An older version says no more than its paths do; a plain `Show`
//! of one is taken for the whole folder, and meets only a series that is that here too.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use anibeam_foundation::paths::normalise;
use anibeam_library::classifier;
use anibeam_library::walk::{self, Part};

use crate::history::{joined, last_segment, segments_below};
use crate::place::{self, Shelf, Spot};
use crate::transfer::file_name;
use crate::transfer::format::{PlaceEntry, SeriesEntry};

/// A series of either computer, as its show's folder and the parts it holds.
#[derive(Clone, Debug)]
struct Side {
    film: bool,
    /// The show's folder, or a film's file, without case.
    show: String,
    /// The series' own folder, without case.
    own: String,
    /// The folders from the show's to its own.
    below: Vec<String>,
    /// It is the show's folder, not one of a part of it.
    whole: bool,
    /// The part a history row's season means here. A part another one shares its season
    /// with is not told apart in the history, so only the first is in it. Empty when the
    /// series lists no episode and its folder names no part.
    parts: BTreeMap<u32, Part>,
}

fn plain(name: &str) -> String {
    name.trim().to_lowercase()
}

impl Side {
    fn film(path: &str) -> Side {
        Side {
            film: true,
            show: plain(path),
            own: plain(path),
            below: Vec::new(),
            whole: true,
            parts: BTreeMap::new(),
        }
    }

    fn show(show: &str, own: &str, below: Vec<String>, mut parts: BTreeMap<u32, Part>) -> Side {
        let label = below
            .iter()
            .rev()
            .find_map(|f| walk::part_named(f).map(|p| (f, p)));
        if parts.is_empty()
            && let Some((folder, part)) = label
        {
            parts.insert(walk::extract_season_number(folder).unwrap_or(1), part);
        }
        Side {
            film: false,
            show: plain(show),
            own: plain(own),
            whole: !below.iter().any(|f| walk::is_part_folder(f, show)),
            below,
            parts,
        }
    }

    fn here(spot: &Spot) -> Side {
        let path = &spot.shelf.local.path;
        if spot.shelf.local.is_film() {
            return Side::film(&file_name(path));
        }
        Side::show(
            spot.show(),
            &file_name(path),
            spot.below().to_vec(),
            spot.seasons(),
        )
    }

    fn there(entry: &SeriesEntry) -> Side {
        let path = normalise(&entry.path);
        let own = last_segment(&path);
        if entry.kind == "movie" {
            return Side::film(own);
        }
        let mut names: Vec<String> = path
            .split(['/', '\\'])
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        let told = entry.place.as_ref();
        let top = told
            .and_then(|p| names.iter().rposition(|n| plain(n) == plain(&p.show)))
            .map_or_else(|| place::top_len(&names, ""), |at| at + 1);
        let below = names.split_off(top);
        let show = names.pop().unwrap_or_default();
        let parts = told.map(PlaceEntry::parts).unwrap_or_default();
        Side::show(&show, own, below, parts)
    }

    fn holds(&self, part: Part) -> bool {
        if self.parts.is_empty() {
            self.whole
        } else {
            self.parts.values().any(|p| *p == part)
        }
    }

    /// The part its match is for: a series of several parts is matched as the first.
    fn first(&self) -> Option<Part> {
        self.parts.values().min().copied()
    }

    fn one_part(&self) -> bool {
        self.parts.values().collect::<BTreeSet<_>>().len() == 1
    }

    fn same_show(&self, other: &Side) -> bool {
        self.film == other.film && self.show == other.show
    }

    /// Whether `other` is this show by its folder, and the same part of it: the one asked
    /// for, or for None the folder this one is.
    fn agrees(&self, other: &Side, part: Option<Part>) -> bool {
        self.same_show(other)
            && match part {
                Some(part) => other.holds(part),
                None => self.whole == other.whole && (self.whole || self.own == other.own),
            }
    }

    /// The season a row of `part` carries here, when it carries `season` there. None when
    /// that season is another part's here.
    fn season_of(&self, part: Part, season: u32) -> Option<u32> {
        match self.parts.get(&season) {
            Some(p) if *p == part => Some(season),
            taken => self
                .parts
                .iter()
                .find(|(_, p)| **p == part)
                .map(|(s, _)| *s)
                .or(taken.is_none().then_some(season)),
        }
    }
}

/// What the document says of a series here.
pub(crate) fn place_entry(spot: &Spot) -> Option<PlaceEntry> {
    (!spot.shelf.local.is_film()).then(|| PlaceEntry::of(spot.show(), &spot.seasons()))
}

/// Where the history and the match of one series there land here.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Landing {
    /// By the season a row carries there: the series here, and the season it carries here.
    seasons: BTreeMap<u32, (usize, u32)>,
    /// The series here of each part it holds.
    parts: BTreeMap<Part, usize>,
    /// Where every row goes when the parts are not known, as for a film.
    all: Option<usize>,
    /// The series here that is the one its match is for.
    pub matched: Option<usize>,
    /// As [`Side`] has them.
    below: Vec<String>,
    whole: bool,
}

impl Landing {
    fn nowhere(&self) -> bool {
        self.all.is_none() && self.seasons.is_empty() && self.parts.is_empty()
    }

    /// Where a row with a number lands: the series here, and its season as a row says it.
    pub fn numbered(&self, season: Option<u32>) -> Option<(usize, Option<u32>)> {
        if let Some(i) = self.all {
            return Some((i, season));
        }
        let (i, season) = *self.seasons.get(&season.unwrap_or(1))?;
        Some((i, (season != 1).then_some(season)))
    }

    /// Where a row that names a file of the series `there` lands: the series here, and the
    /// file's path under it.
    pub fn file(&self, file: &str, there: &str, here: &Here) -> Option<(usize, String)> {
        let below = segments_below(file, there)?;
        if let Some(i) = self.all {
            return Some((i, joined(here.path(i), &below)));
        }
        let folders = &below[..below.len().saturating_sub(1)];
        let label = folders.iter().rposition(|f| walk::part_named(f).is_some());
        let part = label.and_then(|at| walk::part_named(&folders[at]));
        let its = part.and_then(|p| self.parts.get(&p)).copied();
        let first = its.or_else(|| self.parts.values().next().copied())?;
        // The parts of a show are told apart here by the series, there by a folder in it,
        // or the other way round.
        let at = |i: usize| -> Vec<String> {
            let own = here.path(i);
            match (self.whole, here.sides[i].whole) {
                (true, false) => vec![joined(own, &below[label.map_or(0, |at| at + 1)..])],
                (false, true) => vec![
                    joined(&joined(own, &self.below), &below),
                    joined(own, &below),
                ],
                _ => vec![joined(own, &below)],
            }
        };
        let others = self.parts.values().copied().filter(|i| *i != first);
        for i in std::iter::once(first).chain(others) {
            if let Some(path) = at(i).into_iter().find(|p| here.lists(i, p)) {
                return Some((i, path));
            }
        }
        // No file here says where: with its part, or in the show's own folder.
        if part.is_some() && its.is_none() && !here.sides[first].whole {
            return None;
        }
        at(first).pop().map(|path| (first, path))
    }
}

/// The series here, as they are compared.
pub(crate) struct Here<'a> {
    shelves: &'a [Shelf],
    sides: Vec<Side>,
    by_show: HashMap<(bool, String), Vec<usize>>,
}

fn by_show(sides: &[Side]) -> HashMap<(bool, String), Vec<usize>> {
    let mut out: HashMap<_, Vec<usize>> = HashMap::new();
    for (i, side) in sides.iter().enumerate() {
        out.entry((side.film, side.show.clone()))
            .or_default()
            .push(i);
    }
    out
}

impl<'a> Here<'a> {
    pub fn of(shelves: &'a [Shelf]) -> Here<'a> {
        let sides: Vec<Side> = shelves.iter().map(|s| Side::here(&Spot::of(s))).collect();
        Here {
            shelves,
            by_show: by_show(&sides),
            sides,
        }
    }

    pub fn path(&self, i: usize) -> &str {
        &self.shelves[i].local.path
    }

    fn named(&self, side: &Side) -> &[usize] {
        self.by_show
            .get(&(side.film, side.show.clone()))
            .map_or(&[], Vec::as_slice)
    }

    /// Whether the library lists the extra a history row names by this path.
    fn lists(&self, i: usize, path: &str) -> bool {
        let path = Path::new(path);
        let key = |p: &Path| classifier::key_of_file_name(&file_name(&p.to_string_lossy()));
        self.shelves[i]
            .files
            .iter()
            .any(|f| f.extra && f.path.parent() == path.parent() && key(&f.path) == key(path))
    }
}

/// Where each series there lands here, by its path there: on the one series here of its
/// kind that shares a provider id with it, else on the one of its show's folder and its
/// part. Several that fit are told apart by their own folder, and when that does not do it
/// the series lands nowhere. `rows` are the seasons the history there has rows of, by
/// series, which can be more than it still holds files of.
pub(crate) fn map(
    remote: &[SeriesEntry],
    rows: &HashMap<String, BTreeSet<u32>>,
    here: &Here,
) -> HashMap<String, Landing> {
    let there: Vec<Side> = remote.iter().map(Side::there).collect();
    let search = Search {
        remote,
        here,
        by_show: by_show(&there),
        disputed: disputed(remote, &there, here),
        there: &there,
    };
    let mut out = HashMap::new();
    for (e, entry) in remote.iter().enumerate() {
        let path = normalise(&entry.path);
        let landing = search.landing(e, rows.get(&path));
        if !landing.nowhere() {
            out.insert(path, landing);
        }
    }
    out
}

/// The shows of one name whose people chose different matches for the same part: not the
/// same show, so no part of them is taken for the other's by its name.
fn disputed(remote: &[SeriesEntry], there: &[Side], here: &Here) -> HashSet<(bool, String)> {
    let mut out = HashSet::new();
    for (entry, side) in remote.iter().zip(there) {
        let odds = here.named(side).iter().any(|&i| {
            let same_part = match (side.first(), here.sides[i].first()) {
                (Some(a), Some(b)) => a == b,
                _ => side.whole == here.sides[i].whole,
            };
            same_part && here.shelves[i].local.at_odds(entry)
        });
        if odds {
            out.insert((side.film, side.show.clone()));
        }
    }
    out
}

struct Search<'a> {
    remote: &'a [SeriesEntry],
    there: &'a [Side],
    here: &'a Here<'a>,
    by_show: HashMap<(bool, String), Vec<usize>>,
    disputed: HashSet<(bool, String)>,
}

impl Search<'_> {
    /// The series here that is one part of the series `e` there, or all of it for None.
    fn find(&self, e: usize, part: Option<Part>) -> Option<usize> {
        let (entry, side) = (&self.remote[e], &self.there[e]);
        let holds = |i: usize| part.is_none_or(|p| self.here.sides[i].holds(p));
        // Its match is for its first part, and one id can be a whole show's.
        let ids: Vec<usize> = (0..self.here.sides.len())
            .filter(|&i| {
                let ours = &self.here.sides[i];
                self.here.shelves[i].local.shares_id(entry)
                    && ours.film == side.film
                    && (holds(i) || (part == side.first() && !side.same_show(ours)))
            })
            .collect();
        match ids[..] {
            [one] => Some(one),
            [] => {
                let key = (side.film, side.show.clone());
                (!self.disputed.contains(&key))
                    .then(|| self.by_name(e, part, self.here.named(side)))?
            }
            _ => self.by_name(e, part, &ids).or_else(|| {
                part?;
                let mut held = ids.iter().copied().filter(|&i| holds(i));
                held.next().filter(|_| held.next().is_none())
            }),
        }
    }

    /// The only one `among` the series here that is this show and part, when no other
    /// series there is as well.
    fn by_name(&self, e: usize, part: Option<Part>, among: &[usize]) -> Option<usize> {
        let side = &self.there[e];
        let named = &self.by_show[&(side.film, side.show.clone())];
        [true, false].into_iter().find_map(|own_folder| {
            let fits =
                |other: &Side| side.agrees(other, part) && (!own_folder || side.own == other.own);
            let alone = named.iter().all(|&o| o == e || !fits(&self.there[o]));
            let mut hits = among.iter().copied().filter(|&i| fits(&self.here.sides[i]));
            hits.next().filter(|_| alone && hits.next().is_none())
        })
    }

    fn landing(&self, e: usize, rows: Option<&BTreeSet<u32>>) -> Landing {
        let side = &self.there[e];
        let sides = &self.here.sides;
        let mut out = Landing {
            below: side.below.clone(),
            whole: side.whole,
            ..Landing::default()
        };
        let Some(first) = side.first() else {
            out.all = self.find(e, None);
            out.matched = out.all;
            return out;
        };
        for (&season, &part) in &side.parts {
            let Some(i) = self.find(e, Some(part)) else {
                continue;
            };
            out.parts.insert(part, i);
            // One entry both list as a show of its own, or as a season of another.
            let by_id = !sides[i].holds(part) && side.one_part() && sides[i].one_part();
            let to = if by_id {
                Some(season)
            } else {
                sides[i].season_of(part, season)
            };
            if let Some(to) = to {
                out.seasons.insert(season, (i, to));
            }
        }
        out.matched = out.parts.get(&first).copied().filter(|&i| {
            self.here.shelves[i].local.shares_id(&self.remote[e])
                || match sides[i].first() {
                    Some(part) => part == first,
                    None => side.whole,
                }
        });
        // Episodes of a part one of them holds no file of: with that part where a series
        // here has it, else kept with the show when both are its own folder.
        let same_shape: BTreeSet<usize> = out
            .parts
            .values()
            .copied()
            .filter(|&i| sides[i].whole == side.whole)
            .collect();
        let rest = same_shape
            .first()
            .copied()
            .filter(|_| same_shape.len() == 1);
        for &season in rows.into_iter().flatten().chain(side.parts.keys()) {
            if out.seasons.contains_key(&season) {
                continue;
            }
            let part = side
                .parts
                .get(&season)
                .copied()
                .unwrap_or(Part::of_season(season));
            let elsewhere = || {
                self.here
                    .named(side)
                    .iter()
                    .any(|&i| sides[i].holds(part) && Some(i) != rest)
            };
            let found = side
                .whole
                .then(|| self.find(e, Some(part)))
                .flatten()
                .or_else(|| rest.filter(|_| !elsewhere()));
            if let Some(i) = found
                && let Some(to) = sides[i].season_of(part, season)
            {
                out.seasons.insert(season, (i, to));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::made::{entry, shelf};

    /// A series there as this version sends it, read off a library of its own.
    fn told(shelf: &Shelf, confirmed: Option<u64>) -> SeriesEntry {
        let kind = if shelf.local.is_film() {
            "movie"
        } else {
            "series"
        };
        let mut out = entry(kind, &shelf.local.path, confirmed);
        out.place = place_entry(&Spot::of(shelf));
        out
    }

    fn there(folder: &str, name: &str, files: &[&str], confirmed: Option<u64>) -> SeriesEntry {
        told(
            &shelf(1, "/mnt/media", folder, name, files, None, false),
            confirmed,
        )
    }

    fn here(id: u64, folder: &str, name: &str, files: &[&str]) -> Shelf {
        shelf(id, "/srv/anime", folder, name, files, None, false)
    }

    fn land(there: &[SeriesEntry], here: &[Shelf], path: &str, rows: &[u32]) -> Landing {
        let rows = HashMap::from([(path.to_string(), rows.iter().copied().collect())]);
        map(there, &rows, &Here::of(here))
            .remove(path)
            .unwrap_or_default()
    }

    /// The series here a series there is, by its path there.
    fn found(there: &[SeriesEntry], here: &[Shelf]) -> HashMap<String, usize> {
        map(there, &HashMap::new(), &Here::of(here))
            .into_iter()
            .filter_map(|(path, l)| Some((path, l.numbered(None)?.0)))
            .collect()
    }

    #[test]
    fn a_series_there_is_found_here_by_its_id_then_by_its_folder_never_by_a_guess() {
        let known = |id, source, folder, anilist, confirmed| {
            shelf(id, source, folder, folder, &["01.mkv"], anilist, confirmed)
        };
        let ours = [
            known(1, "/home/user/anime", "Moon Garden", Some(7001), true),
            known(2, "/home/user/anime", "Show", None, false),
            known(3, "/home/user/anime", "Twice", None, false),
            known(4, "/home/user/other", "Twice", None, false),
        ];
        let theirs = [
            entry("series", "D:\\Anime\\Tsuki no Niwa", Some(7001)),
            entry("series", "/mnt/media/Show", Some(1)),
            entry("series", "/mnt/media/Twice", None),
            entry("movie", "/mnt/media/Show", None),
            entry("series", "/mnt/media/Elsewhere", None),
        ];
        let at = found(&theirs, &ours);
        assert_eq!(at.get("D:\\Anime\\Tsuki no Niwa"), Some(&0));
        assert_eq!(at.get("/mnt/media/Show"), Some(&1));
        assert!(!at.contains_key("/mnt/media/Twice"), "two folders here");
        assert_eq!(at.len(), 2, "{at:?}");

        // Two confirmed matches that differ are two shows; unconfirmed here,
        // the folder still finds it and its match can come over.
        let other = [entry("series", "/b/Show", Some(20))];
        assert!(found(&other, &[known(1, "/a", "Show", Some(10), true)]).is_empty());
        let unsure = [known(1, "/a", "Show", Some(10), false)];
        assert_eq!(land(&other, &unsure, "/b/Show", &[]).matched, Some(0));

        // A folder name two series there share decides nothing.
        let theirs = [
            entry("series", "/mnt/a/Twice", None),
            entry("series", "/mnt/b/Twice", None),
        ];
        assert!(found(&theirs, &[known(1, "/home/user", "Twice", None, false)]).is_empty());

        // An id only finds a series of the same kind.
        let show = [known(1, "/srv/anime", "Show", Some(7), true)];
        assert!(found(&[entry("movie", "/m/Film.mkv", Some(7))], &show).is_empty());

        // Two series here with the id are told apart by the folder.
        let two = [
            known(1, "/srv/anime", "Show", Some(7), true),
            known(2, "/home/user", "Show [BD]", Some(7), true),
        ];
        let at = found(&[entry("series", "/mnt/Show [BD]", Some(7))], &two);
        assert_eq!(at.get("/mnt/Show [BD]"), Some(&1));
    }

    #[test]
    fn a_season_folder_is_its_shows_and_never_another_shows() {
        let ours = [
            here(1, "Moon Garden/Season 1", "Moon Garden", &["01.mkv"]),
            here(
                2,
                "Moon Garden/Season 2",
                "Moon Garden Season 2",
                &["01.mkv"],
            ),
        ];
        // As this version says it, and as an older one leaves it to the path.
        let new =
            |show: &str, season: &str| there(&format!("{show}/{season}"), show, &["01.mkv"], None);
        let old = |show: &str, season: &str| {
            entry("series", &format!("/mnt/media/{show}/{season}"), None)
        };
        for of in [&new as &dyn Fn(&str, &str) -> SeriesEntry, &old] {
            let comet = [of("Paper Comet", "Season 1"), of("Paper Comet", "Season 2")];
            for path in [
                "/mnt/media/Paper Comet/Season 1",
                "/mnt/media/Paper Comet/Season 2",
            ] {
                assert_eq!(
                    land(&comet, &ours, path, &[1, 2]),
                    Landing::default(),
                    "{path}"
                );
            }
            let both = [
                of("Paper Comet", "Season 2"),
                of("moon garden", "Season 1"),
                of("moon garden", "Season 2"),
            ];
            let first = land(&both, &ours, "/mnt/media/moon garden/Season 1", &[1]);
            assert_eq!(first.numbered(None), Some((0, None)));
            assert_eq!(first.matched, Some(0));
            let second = land(&both, &ours, "/mnt/media/moon garden/Season 2", &[2]);
            assert_eq!(second.numbered(Some(2)), Some((1, Some(2))));
            assert_eq!(second.matched, Some(1));
        }
    }

    #[test]
    fn a_lone_season_there_meets_that_season_of_two_here() {
        let ours = [
            here(1, "Show/Season 1", "Show", &["01.mkv", "NCOP1.mkv"]),
            here(
                2,
                "Show/Season 2",
                "Show Season 2",
                &["01.mkv", "NCOP1.mkv"],
            ),
        ];
        let lone = [there("Show", "Show", &["Season 2/01.mkv"], None)];
        // It still has finishes of the season it no longer has files of.
        let l = land(&lone, &ours, "/mnt/media/Show", &[1, 2]);
        assert_eq!(l.numbered(Some(2)), Some((1, Some(2))));
        assert_eq!(l.numbered(None), Some((0, None)));
        assert_eq!(l.matched, Some(1), "its match is season 2's");

        // The other way round: only season 2 there is the series here.
        let lone = [here(1, "Show", "Show", &["Season 2/01.mkv"])];
        let two = [
            there("Show/Season 1", "Show", &["01.mkv"], None),
            there("Show/Season 2", "Show Season 2", &["01.mkv"], None),
        ];
        assert_eq!(
            land(&two, &lone, "/mnt/media/Show/Season 1", &[1]),
            Landing::default()
        );
        let l = land(&two, &lone, "/mnt/media/Show/Season 2", &[2]);
        assert_eq!(
            (l.numbered(Some(2)), l.matched),
            (Some((0, Some(2))), Some(0))
        );

        // An older version does not say which season a plain folder holds.
        let old = [entry("series", "/mnt/media/Show", None)];
        assert_eq!(
            land(&old, &ours, "/mnt/media/Show", &[1, 2]),
            Landing::default()
        );
        assert_eq!(
            land(&old, &lone, "/mnt/media/Show", &[2]).numbered(Some(2)),
            Some((0, Some(2)))
        );
    }

    #[test]
    fn a_folder_of_several_seasons_spreads_over_their_folders() {
        let ours = [
            here(1, "Show/Season 1", "Show", &["01.mkv", "Show NCOP1.mkv"]),
            here(
                2,
                "Show/Season 2",
                "Show Season 2",
                &["01.mkv", "Show NCED2.mkv"],
            ),
        ];
        let files = ["01.mkv", "02.mkv", "Season 2/01.mkv"];
        let all = [there("Show", "Show", &files, None)];
        let l = land(&all, &ours, "/mnt/media/Show", &[1, 2, 3]);
        assert_eq!(l.numbered(None), Some((0, None)));
        assert_eq!(l.numbered(Some(2)), Some((1, Some(2))));
        assert_eq!(l.numbered(Some(3)), None, "no series here has season 3");
        assert_eq!(l.matched, Some(0), "its match is the first season's");

        let shelves = Here::of(&ours);
        let file = |name: &str| {
            l.file(
                &format!("/mnt/media/Show/{name}"),
                "/mnt/media/Show",
                &shelves,
            )
        };
        let at = |i: usize, name: &str| Some((i, joined(&ours[i].local.path, &[name.into()])));
        assert_eq!(file("Show NCOP1.mkv"), at(0, "Show NCOP1.mkv"));
        assert_eq!(file("Show NCED2.mkv"), at(1, "Show NCED2.mkv"));
        assert_eq!(file("Season 2/SP1.mkv"), at(1, "SP1.mkv"));
        assert_eq!(file("Season 3/SP1.mkv"), None);

        // And back: each season onto the one folder, the first one's match alone.
        let one = [here(
            1,
            "Show",
            "Show",
            &["01.mkv", "02.mkv", "Season 2/01.mkv", "Season 2/SP1.mkv"],
        )];
        let two = [
            there("Show/Season 1", "Show", &["01.mkv"], Some(10)),
            there("Show/Season 2", "Show Season 2", &["01.mkv"], Some(20)),
        ];
        let first = land(&two, &one, "/mnt/media/Show/Season 1", &[1]);
        assert_eq!(
            (first.numbered(None), first.matched),
            (Some((0, None)), Some(0))
        );
        let path = "/mnt/media/Show/Season 2";
        let second = land(&two, &one, path, &[2]);
        assert_eq!(
            (second.numbered(Some(2)), second.matched),
            (Some((0, Some(2))), None)
        );
        assert_eq!(
            second.file(&format!("{path}/SP1.mkv"), path, &Here::of(&one)),
            Some((0, joined("/srv/anime/Show/Season 2", &["SP1.mkv".into()])))
        );
    }

    /// A folder can say a season its files' keys do not: `2nd Season` keys by the bare
    /// number, `Season 2` by S02.
    #[test]
    fn a_row_takes_the_season_its_part_has_here() {
        let ours = [here(1, "Show/Season 2", "Show Season 2", &["01.mkv"])];
        let theirs = [there("Show/2nd Season", "Show Season 2", &["01.mkv"], None)];
        let l = land(&theirs, &ours, "/mnt/media/Show/2nd Season", &[1]);
        assert_eq!(l.numbered(None), Some((0, Some(2))));
    }

    #[test]
    fn an_ova_never_lands_on_the_first_season() {
        let ours = [here(1, "Show", "Show", &["01.mkv", "02.mkv", "OVA/01.mkv"])];
        let theirs = [there("Show/OVA", "Show OVA", &["01.mkv"], None)];
        assert_eq!(
            land(&theirs, &ours, "/mnt/media/Show/OVA", &[1]),
            Landing::default()
        );
        let ours = [
            here(1, "Show/Season 1", "Show", &["01.mkv"]),
            here(2, "Show/OVA", "Show OVA", &["01.mkv"]),
        ];
        assert_eq!(
            land(&theirs, &ours, "/mnt/media/Show/OVA", &[1]).numbered(None),
            Some((1, None))
        );
    }

    #[test]
    fn shows_their_people_matched_apart_share_none_of_their_seasons() {
        let mut ours = [
            here(1, "Moon/Season 1", "Moon", &["01.mkv"]),
            here(2, "Moon/Season 2", "Moon Season 2", &["01.mkv"]),
        ];
        let theirs = [
            there("Moon/Season 1", "Moon", &["01.mkv"], Some(20)),
            there("Moon/Season 2", "Moon Season 2", &["01.mkv"], None),
        ];
        let path = "/mnt/media/Moon/Season 2";
        assert_eq!(land(&theirs, &ours, path, &[2]).matched, Some(1));
        ours[0] = shelf(
            1,
            "/srv/anime",
            "Moon/Season 1",
            "Moon",
            &["01.mkv"],
            Some(10),
            true,
        );
        assert_eq!(land(&theirs, &ours, path, &[2]), Landing::default());
    }

    #[test]
    fn one_id_for_a_whole_show_joins_no_two_seasons() {
        let season = |n: u32| {
            let folder = format!("Show/Season {n}");
            shelf(
                n.into(),
                "/srv/anime",
                &folder,
                "Show",
                &["01.mkv"],
                Some(21),
                true,
            )
        };
        let first = [there("Show/Season 1", "Show", &["01.mkv"], Some(21))];
        let path = "/mnt/media/Show/Season 1";
        assert_eq!(land(&first, &[season(2)], path, &[1]), Landing::default());
        let l = land(&first, &[season(2), season(1)], path, &[1]);
        assert_eq!(l.numbered(None), Some((1, None)));

        // In a folder of another name, the season tells which of the two it is.
        let renamed = [there(
            "Another Name/Season 1",
            "Another Name",
            &["01.mkv"],
            Some(21),
        )];
        let l = land(
            &renamed,
            &[season(2), season(1)],
            "/mnt/media/Another Name/Season 1",
            &[1],
        );
        assert_eq!(l.numbered(None), Some((1, None)));
    }

    #[test]
    fn a_show_kept_whole_on_both_sides_keeps_rows_of_seasons_with_no_file_here() {
        let ours = [here(1, "Show", "Show", &["01.mkv"])];
        let theirs = [there(
            "Show",
            "Show",
            &["01.mkv", "02.mkv", "Season 2/01.mkv"],
            None,
        )];
        let l = land(&theirs, &ours, "/mnt/media/Show", &[1, 2]);
        assert_eq!(l.numbered(None), Some((0, None)));
        assert_eq!(l.numbered(Some(2)), Some((0, Some(2))));
    }

    #[test]
    fn a_place_reads_back_as_it_was_written() {
        let files = ["01.mkv", "02.mkv", "Season 2/01.mkv", "Specials/S00E01.mkv"];
        let sent = there("Show", "Show", &files, None);
        let text = serde_json::to_string(&sent).unwrap();
        let read: SeriesEntry = serde_json::from_str(&text).unwrap();
        assert!(read.extra.is_empty(), "{:?}", read.extra);
        assert_eq!(read.place, sent.place);
        assert_eq!(
            read.place.unwrap().parts(),
            BTreeMap::from([
                (0, Part::Special),
                (1, Part::Season(1)),
                (2, Part::Season(2))
            ])
        );
    }
}
