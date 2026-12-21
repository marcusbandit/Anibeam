//! Where an episode sent here belongs in this library (#1779): the folder its file goes
//! into, and the series and episode its progress merges onto.
//!
//! The two libraries lay the same show out differently, and the walk reads the layout: a
//! show with one season folder on disk is the series `Show`, with two it is `Show/Season 1`
//! and `Show/Season 2`, and with loose episodes beside a season folder it is `Show` again,
//! holding both. So nothing here compares series paths. Both sides are read as a show's own
//! folder ([`Spot::top`]) and the part of the show an episode is in ([`Part`]), and a match
//! made on a series that holds several parts is taken for the first one's alone.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use anibeam_contract::*;
use anibeam_foundation::names::is_video;
use anibeam_foundation::services::Services;
use anibeam_library::classifier;
use anibeam_library::walk::{self, Part};

use crate::history::{self, last_segment};
use crate::transfer::format::SeriesEntry;

/// A file the library lists.
#[derive(Clone, Debug)]
pub(crate) struct Held {
    pub path: PathBuf,
    pub extra: bool,
    pub number: Option<f64>,
    pub season: Option<u32>,
}

/// A series with the library folder that holds it and its files.
#[derive(Clone, Debug)]
pub(crate) struct Shelf {
    pub local: history::Local,
    /// The library's own name for it, from its folders.
    pub name: String,
    pub source: String,
    /// Its library folder was there at the last scan.
    pub available: bool,
    pub missing: bool,
    pub files: Vec<Held>,
}

/// Every series here, or the one asked for.
pub(crate) fn shelves(services: &Services, only: Option<u64>) -> Result<Vec<Shelf>, CoreError> {
    services.store.read(|c| {
        let mut files: HashMap<i64, Vec<Held>> = HashMap::new();
        {
            let mut stmt = c.prepare(
                "SELECT series_id, path, kind, number, season FROM files
                 WHERE ?1 IS NULL OR series_id = ?1 ORDER BY path",
            )?;
            let mut rows = stmt.query([only.map(|id| id as i64)])?;
            while let Some(r) = rows.next()? {
                files.entry(r.get(0)?).or_default().push(Held {
                    path: PathBuf::from(r.get::<_, String>(1)?),
                    extra: r.get::<_, String>(2)? != "episode",
                    number: r.get(3)?,
                    season: r
                        .get::<_, Option<i64>>(4)?
                        .and_then(|s| u32::try_from(s).ok()),
                });
            }
        }
        let mut stmt = c.prepare(
            "SELECT s.id, s.folder_name, s.missing_since IS NOT NULL, o.path, o.available
             FROM series s JOIN sources o ON o.id = s.source_id",
        )?;
        let mut held: HashMap<u64, (String, bool, String, bool)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)? as u64,
                    (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?),
                ))
            })?
            .collect::<Result<_, _>>()?;
        Ok(history::locals(c)?
            .into_iter()
            .filter(|local| only.is_none_or(|id| id == local.id))
            .filter_map(|local| {
                let (name, missing, source, available) = held.remove(&local.id)?;
                Some(Shelf {
                    files: files.remove(&(local.id as i64)).unwrap_or_default(),
                    local,
                    name,
                    source,
                    available,
                    missing,
                })
            })
            .collect())
    })
}

/// The names from one folder down to a path under it.
pub(crate) fn names_below(path: &str, root: &str) -> Vec<String> {
    path.strip_prefix(root.trim_end_matches(std::path::is_separator))
        .unwrap_or_default()
        .split(std::path::is_separator)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// A series' folder under its library folder. A library folder that is itself the show,
/// or holds nothing but its seasons, gives its own name first.
pub(crate) fn under_library(series: &str, source: &str) -> Vec<String> {
    let mut names = names_below(series, source);
    let root = last_segment(source.trim_end_matches(std::path::is_separator)).to_string();
    if names
        .first()
        .is_none_or(|first| walk::is_part_folder(first, &root))
    {
        names.insert(0, root);
    }
    names
}

/// How many of a series' folders are the show's own: the folders of its parts under it
/// are not, nor is a folder the walk read straight through, which leaves the series the
/// name of the folder above.
fn top_len(names: &[String], name: &str) -> usize {
    let mut n = names.len();
    while n > 1 && walk::is_part_folder(&names[n - 1], &names[n - 2]) {
        n -= 1;
    }
    if n > 0
        && names[n - 1].trim() != name
        && let Some(at) = names[..n - 1].iter().rposition(|s| s.trim() == name)
    {
        n = at + 1;
    }
    n
}

/// The part of a show a file is in: what the folders between the show and it say when they
/// say more than a season, then the season its name or folder gave it. None says nothing.
fn part_of(below: &[String], season: Option<u32>) -> Option<Part> {
    let label = below.iter().rev().find_map(|f| walk::part_named(f));
    match label {
        Some(Part::Ova | Part::Special) => label,
        _ => season.map(Part::of_season).or(label),
    }
}

/// A file that says no part is in the first season.
fn first(part: Option<Part>) -> Part {
    part.unwrap_or(Part::Season(1))
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn same_names(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_name(a, b))
}

fn conflict(message: String) -> CoreError {
    CoreError::service("host", "conflict", message)
}

/// A series here as a place: its show's folder, and the parts it holds.
pub(crate) struct Spot<'a> {
    pub shelf: &'a Shelf,
    /// Its show's folder under the library folder.
    top: Vec<String>,
    /// Its show's folder.
    top_dir: PathBuf,
    /// The names of its own folder below the show's.
    below: Vec<String>,
}

impl<'a> Spot<'a> {
    pub fn of(shelf: &'a Shelf) -> Spot<'a> {
        let mut names = under_library(&shelf.local.path, &shelf.source);
        let top = top_len(&names, &shelf.name);
        let below = names.split_off(top);
        let mut top_dir = PathBuf::from(&shelf.local.path);
        for _ in &below {
            top_dir.pop();
        }
        Spot {
            shelf,
            top: names,
            top_dir,
            below,
        }
    }

    pub fn part(&self, file: &Held) -> Option<Part> {
        let mut below: Vec<String> = file
            .path
            .strip_prefix(&self.top_dir)
            .map(|rest| {
                rest.iter()
                    .map(|s| s.to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        below.pop();
        part_of(&below, file.season)
    }

    fn episodes(&self) -> impl Iterator<Item = &'a Held> {
        self.shelf.files.iter().filter(|f| !f.extra)
    }

    /// The parts its episodes are in; one with none is the part its folder names.
    fn parts(&self) -> BTreeSet<Part> {
        let mut parts: BTreeSet<Part> = self.episodes().map(|f| first(self.part(f))).collect();
        if parts.is_empty() {
            parts.insert(first(part_of(&self.below, None)));
        }
        parts
    }

    /// Whether it holds several parts of its show, so its match is the first one's.
    pub fn spans(&self) -> bool {
        self.parts().len() > 1
    }

    fn says_no_part(&self) -> bool {
        self.episodes().all(|f| self.part(f).is_none()) && part_of(&self.below, None).is_none()
    }

    fn same_top(&self, other: &Spot) -> bool {
        self.shelf.source == other.shelf.source && same_names(&self.top, &other.top)
    }

    /// The folder its files of one part are in, or all its episodes' for None.
    fn folder(&self, part: Option<Part>) -> PathBuf {
        let own = Path::new(&self.shelf.local.path);
        let mut common: Option<PathBuf> = None;
        let of_part = self
            .episodes()
            .filter(|f| part.is_none_or(|p| first(self.part(f)) == p));
        for dir in of_part.filter_map(|f| f.path.parent()) {
            common = Some(match common {
                None => dir.to_path_buf(),
                Some(mut c) => {
                    while !dir.starts_with(&c) && c.pop() {}
                    c
                }
            });
        }
        let mut dir = common.unwrap_or_else(|| own.to_path_buf());
        // One episode in the folder its torrent brought: the next goes beside that folder.
        while dir != own && dir.starts_with(own) && is_episode_folder(&dir) {
            dir.pop();
        }
        if dir.starts_with(own) {
            dir
        } else {
            own.to_path_buf()
        }
    }
}

fn is_episode_folder(dir: &Path) -> bool {
    dir.file_name()
        .is_some_and(|n| walk::names_one_episode(&n.to_string_lossy()))
}

/// An offered episode as the device that sent it holds it.
pub(crate) struct Sent<'a> {
    entry: &'a SeriesEntry,
    top: Vec<String>,
    /// The folders from the show's own to the file, then the file.
    below: Vec<String>,
    file: String,
    size: u64,
    number: Option<f64>,
    extra: bool,
    part: Option<Part>,
    /// Its series there holds several parts.
    spans: bool,
    /// Its match is only the other device's guess.
    guessed: bool,
}

impl<'a> Sent<'a> {
    /// `folder` is the series' folder there and `file` the file's place under it, as names
    /// already found safe ([`crate::send::segments`]); a film's folder may be empty.
    pub fn of(
        entry: &'a SeriesEntry,
        offer: &anibeam_host_api::Offer,
        folder: Vec<String>,
        file: Vec<String>,
    ) -> Sent<'a> {
        let mut top = folder;
        let n = top_len(&top, offer.name.trim());
        let mut below = top.split_off(n);
        below.extend(file);
        let file = below.pop().unwrap_or_default();
        Sent {
            entry,
            // A numbered special's season 0 is how its name reads, not where it is kept.
            part: part_of(&below, offer.season.filter(|s| !offer.extra || *s > 0)),
            top,
            below,
            file,
            size: offer.size,
            number: offer.number,
            extra: offer.extra,
            spans: offer.spans,
            guessed: offer.guessed,
        }
    }

    fn film(&self) -> bool {
        self.entry.kind == "movie"
    }

    /// Whether the sender's match is this episode's: one series of several parts is
    /// matched as its first.
    fn match_is_its(&self) -> bool {
        !self.spans || first(self.part) == Part::Season(1)
    }

    /// Whether the match may be kept here: the person chose it, and it is this episode's.
    pub fn match_is_kept(&self) -> bool {
        !self.guessed && self.match_is_its()
    }

    /// Whether the series here holds the part of the show this episode is in.
    fn held_by(&self, spot: &Spot) -> bool {
        (self.extra && self.part.is_none() && !spot.spans())
            || spot.parts().contains(&first(self.part))
    }

    /// The same, when both devices name the series by one provider's id: a series kept as a
    /// show of its own here says no season, or counts its own from one.
    fn held_by_id(&self, spot: &Spot) -> bool {
        spot.shelf.local.shares_id(self.entry)
            && (self.held_by(spot)
                || (self.match_is_its()
                    && !spot.spans()
                    && (self.part.is_none()
                        || spot.says_no_part()
                        || (!self.guessed && spot.shelf.local.confirmed()))))
    }

    /// Whether both devices' people matched this part of the show, and to two shows.
    fn at_odds(&self, spot: &Spot) -> bool {
        self.match_is_kept()
            && spot.shelf.local.at_odds(self.entry)
            && self.held_by(spot)
            && (!spot.spans() || first(self.part) == Part::Season(1))
    }
}

/// What the history that comes with an episode lands on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Onto {
    /// The file at this path, by the key the library here gave it.
    File(PathBuf),
    /// An episode with no file here, by its number and the season this library says its
    /// neighbours are.
    Episode { number: f64, season: Option<u32> },
}

/// Where an offered episode goes here.
#[derive(Clone, Debug)]
pub(crate) struct Place {
    pub dest: PathBuf,
    /// The library folder it goes under.
    pub root: PathBuf,
    /// Its show's folder: what a scan has to read again once it landed, since a new season
    /// folder can change what the folders beside it are. A film's is the film.
    pub top: PathBuf,
}

/// The series here that is the offered episode's, and what of it the history lands on.
pub(crate) fn progress(sent: &Sent, here: &[Shelf]) -> Option<(u64, Onto)> {
    if sent.film() {
        let film = film_here(sent, here)?;
        return Some((film.local.id, Onto::File(film.local.path.clone().into())));
    }
    let spots = spots(here);
    let (spot, by_part) = holding(sent, &spots)?;
    let part = by_part.then(|| first(sent.part));
    let files = spot.shelf.files.iter();
    let onto = if sent.extra {
        // Two seasons can each have an extra of one name.
        let same: Vec<&Held> = files
            .filter(|f| f.extra && has_name(&f.path, &sent.file))
            .collect();
        let its = same
            .iter()
            .find(|f| first(spot.part(f)) == first(sent.part))
            .or(match &same[..] {
                [one] => Some(one),
                _ => None,
            });
        Onto::File(its.map_or_else(
            || extras_folder(sent, spot, part).join(&sent.file),
            |f| f.path.clone(),
        ))
    } else {
        let number = sent.number?;
        let mut of_part = files
            .filter(|f| !f.extra && part.is_none_or(|p| first(spot.part(f)) == p))
            .peekable();
        let season = of_part.peek().map_or_else(
            || match sent.part {
                Some(Part::Season(n)) => Some(n),
                _ => None,
            },
            |f| f.season,
        );
        match of_part.find(|f| f.number == Some(number)) {
            Some(f) => Onto::File(f.path.clone()),
            None => Onto::Episode { number, season },
        }
    };
    Some((spot.shelf.local.id, onto))
}

fn has_name(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|n| same_name(&n.to_string_lossy(), name))
}

fn spots(here: &[Shelf]) -> Vec<Spot<'_>> {
    here.iter()
        .filter(|s| !s.local.is_film())
        .map(Spot::of)
        .collect()
}

/// The shows of a name here: the series whose show folder is that name, without those of a
/// show both people matched to another one. `whole` compares the folders above it too.
fn named<'s, 'a>(sent: &Sent, spots: &'s [Spot<'a>], whole: bool) -> Vec<&'s Spot<'a>> {
    let mut out: Vec<&Spot> = spots
        .iter()
        .filter(|s| {
            if whole {
                same_names(&s.top, &sent.top)
            } else {
                matches!((s.top.last(), sent.top.last()), (Some(a), Some(b)) if same_name(a, b))
            }
        })
        .collect();
    let other: Vec<&Spot> = out.iter().copied().filter(|s| sent.at_odds(s)).collect();
    out.retain(|s| !other.iter().any(|o| o.same_top(s)));
    out
}

/// Of several, the ones whose folder is there when any is.
fn present<'s, 'a>(mut among: Vec<&'s Spot<'a>>) -> Vec<&'s Spot<'a>> {
    if among.iter().any(|s| !s.shelf.missing) {
        among.retain(|s| !s.shelf.missing);
    }
    among
}

/// The series here that holds the part of the show the episode is in: in the same folders,
/// then under the same provider id, then the only one in a folder of that name. The flag
/// says it was found by that part, rather than only by the id.
fn holding<'s, 'a>(sent: &Sent, spots: &'s [Spot<'a>]) -> Option<(&'s Spot<'a>, bool)> {
    let held =
        |among: Vec<&'s Spot<'a>>| present(among.into_iter().filter(|s| sent.held_by(s)).collect());
    if let Some(spot) = held(named(sent, spots, true)).first() {
        return Some((spot, true));
    }
    let by_id = present(spots.iter().filter(|s| sent.held_by_id(s)).collect());
    let nearest = by_id
        .iter()
        .find(|s| sent.held_by(s))
        .or_else(|| by_id.first());
    if let Some(spot) = nearest {
        return Some((spot, sent.held_by(spot)));
    }
    match held(named(sent, spots, false))[..] {
        [one] => Some((one, true)),
        _ => None,
    }
}

/// The show here a part it does not hold yet belongs to.
fn beside<'s, 'a>(sent: &Sent, spots: &'s [Spot<'a>]) -> Option<&'s Spot<'a>> {
    if let Some(spot) = present(named(sent, spots, true)).first() {
        return Some(spot);
    }
    let by_id = present(
        spots
            .iter()
            .filter(|s| s.shelf.local.shares_id(sent.entry))
            .collect(),
    );
    if let Some(spot) = by_id.first() {
        return Some(spot);
    }
    let named = present(named(sent, spots, false));
    let one = named.first()?;
    named.iter().all(|s| s.same_top(one)).then_some(*one)
}

/// The folder an extra goes into beside a part's episodes. One only its folder says is an
/// extra keeps that folder, or the library would read it as an episode.
fn extras_folder(sent: &Sent, spot: &Spot, part: Option<Part>) -> PathBuf {
    let dir = spot.folder(part);
    let Some(own) = sent
        .below
        .last()
        .filter(|f| walk::part_named(f).is_none() && walk::is_part_folder(f, ""))
    else {
        return dir;
    };
    let there = dir.join(own);
    let used = spot
        .shelf
        .files
        .iter()
        .any(|f| f.path.parent() == Some(&there));
    if used || classifier::classify(&sent.file).extra.is_none() {
        there
    } else {
        dir
    }
}

/// The name of the folder a part gets here: the sender's own when the scan reads the part
/// from it, else a plain one.
fn part_folder(sent: &Sent) -> String {
    let part = first(sent.part);
    let own = sent.below.iter().rev().find(|f| {
        walk::part_named(f) == Some(part)
            && match part {
                Part::Season(n) => walk::extract_season_number(f) == Some(n),
                _ => true,
            }
    });
    own.cloned().unwrap_or_else(|| match part {
        Part::Season(n) => format!("Season {n}"),
        Part::Ova => "OVA".into(),
        Part::Special => "Specials".into(),
    })
}

/// Whether the file's own name says its part, so it reads the same beside other seasons.
fn name_says_part(sent: &Sent, spot: &Spot) -> bool {
    let read = classifier::classify(&sent.file);
    if sent.extra {
        return read.extra.is_some();
    }
    match first(sent.part) {
        Part::Season(1) => match read.season {
            Some(s) => s == 1,
            None => spot
                .top
                .last()
                .and_then(|top| walk::extract_season_number(top))
                .is_none_or(|s| s == 1),
        },
        Part::Season(n) => read.season == Some(n),
        Part::Special => read.season == Some(0),
        Part::Ova => false,
    }
}

/// The folder a part the show does not have yet goes into. A show kept loose in its folder
/// stays loose where the file's name says its season. A folder beside a single loose
/// episode would have the scan read that episode as a film, so that is refused.
fn new_part(sent: &Sent, spot: &Spot, spots: &[Spot]) -> Result<PathBuf, CoreError> {
    let top = &spot.top_dir;
    let files = || {
        spots
            .iter()
            .filter(|s| s.same_top(spot))
            .flat_map(|s| s.shelf.files.iter())
            .filter_map(|f| f.path.parent())
    };
    let loose = files().filter(|dir| dir == top).count();
    let foldered = files().any(|dir| dir.parent() == Some(top) && is_episode_folder(dir));
    if (loose > 0 || foldered) && name_says_part(sent, spot) {
        return Ok(top.clone());
    }
    if loose == 1 || (loose == 0 && foldered) {
        return Err(conflict(i18n::tr("core-send-would-split", &[])));
    }
    Ok(top.join(part_folder(sent)))
}

/// Where an offered episode's file goes: with its season when the host holds that, beside
/// the seasons it has, or in a folder of its own.
pub(crate) fn place(
    sent: &Sent,
    here: &[Shelf],
    sources: &[(String, bool)],
) -> Result<Place, CoreError> {
    if sent.film() {
        return place_film(sent, here, sources);
    }
    let spots = spots(here);
    let found = match holding(sent, &spots) {
        Some((spot, by_part)) => {
            let part = by_part.then(|| first(sent.part));
            let dir = if sent.extra {
                extras_folder(sent, spot, part)
            } else {
                spot.folder(part)
            };
            Some((spot, dir))
        }
        None => match beside(sent, &spots) {
            Some(spot) => Some((spot, new_part(sent, spot, &spots)?)),
            None => None,
        },
    };
    if let Some((spot, dir)) = found {
        there(spot.shelf)?;
        return Ok(Place {
            dest: dir.join(&sent.file),
            root: PathBuf::from(&spot.shelf.source),
            top: spot.top_dir.clone(),
        });
    }
    let root = root(sources, |s| !walk::is_movies_folder_name(last_segment(s)))?;
    // The folders above the show come along only where this library sorts shows into them
    // too: a folder with one show in it is that show.
    let (above, own) = sent.top.split_at(sent.top.len().saturating_sub(1));
    let sorted = root.join(above.iter().collect::<PathBuf>());
    let sorts = !above.is_empty()
        && here.iter().any(|s| {
            let path = Path::new(&s.local.path);
            path != sorted && path.starts_with(&sorted)
        });
    let mut top = if sorts { sorted } else { root.clone() };
    top.extend(own);
    // A show here that is not this one has the folder, or one above or below it.
    if spots.iter().any(|s| {
        let path = Path::new(&s.shelf.local.path);
        path.starts_with(&top) || top.starts_with(path)
    }) {
        return Err(conflict(i18n::tr("core-send-other-show", &[])));
    }
    let mut dest = top.clone();
    dest.extend(&sent.below);
    dest.push(&sent.file);
    Ok(Place { dest, root, top })
}

/// Refuses a series whose library folder is not there now: it may be the empty mount point
/// of a drive that is not plugged in, where a file would land under it and out of sight.
fn there(shelf: &Shelf) -> Result<(), CoreError> {
    if shelf.available && Path::new(&shelf.source).is_dir() {
        Ok(())
    } else {
        Err(conflict(i18n::tr("core-send-offline", &[])))
    }
}

/// The first library folder that is there and fits.
fn root(sources: &[(String, bool)], fits: impl Fn(&str) -> bool) -> Result<PathBuf, CoreError> {
    sources
        .iter()
        .filter(|(path, available)| *available && fits(path) && Path::new(path).is_dir())
        .map(|(path, _)| PathBuf::from(path))
        .next()
        .ok_or_else(|| conflict(i18n::tr("core-send-no-folder", &[])))
}

/// The film here that is the offered one: by a provider's id, else by its file's name, in a
/// folder of the same name when it has its own there.
fn film_here<'a>(sent: &Sent, here: &'a [Shelf]) -> Option<&'a Shelf> {
    let films = || here.iter().filter(|s| s.local.is_film());
    let named = |s: &Shelf| has_name(Path::new(&s.local.path), &sent.file);
    let best = |mut among: Vec<&'a Shelf>| {
        // The same file first, then one that is there.
        among.sort_by_key(|s| (!named(s), s.missing));
        among.first().copied()
    };
    best(films().filter(|s| s.local.shares_id(sent.entry)).collect()).or_else(|| {
        best(
            films()
                .filter(|s| named(s) && (sent.guessed || !s.local.at_odds(sent.entry)))
                .filter(|s| {
                    sent.top.last().is_none_or(|own| {
                        Path::new(&s.local.path)
                            .parent()
                            .is_some_and(|dir| has_name(dir, own))
                    })
                })
                .collect(),
        )
    })
}

/// A film goes where this library keeps the film it had, else into its Movies folder, in a
/// folder of its own when it has one there.
fn place_film(sent: &Sent, here: &[Shelf], sources: &[(String, bool)]) -> Result<Place, CoreError> {
    if let Some(film) = film_here(sent, here) {
        there(film)?;
        let path = PathBuf::from(&film.local.path);
        if has_name(&path, &sent.file) {
            return Ok(Place {
                root: PathBuf::from(&film.source),
                top: path.clone(),
                dest: path,
            });
        }
        if path.is_file() {
            return Err(conflict(i18n::tr("core-send-has-film", &[])));
        }
        // Its file is gone: the new one takes its folder, under its own name.
        if let Some(folder) = path.parent() {
            let dest = folder.join(&sent.file);
            return Ok(Place {
                root: PathBuf::from(&film.source),
                top: dest.clone(),
                dest,
            });
        }
    }
    let there: Vec<&String> = sources
        .iter()
        .filter(|(path, available)| *available && Path::new(path).is_dir())
        .map(|(path, _)| path)
        .collect();
    let (root, movies) = match there
        .iter()
        .find_map(|source| Some((PathBuf::from(source), movies_folder(source, here)?)))
    {
        Some(found) => found,
        None => {
            let root = root(sources, |_| true)?;
            let movies = root.join("Movies");
            (root, movies)
        }
    };
    let mut dest = movies;
    dest.extend(&sent.top);
    dest.push(&sent.file);
    Ok(Place {
        top: dest.clone(),
        dest,
        root,
    })
}

/// The folder a library folder keeps its films in: itself, the one its films are in, or the
/// one named so directly in it.
fn movies_folder(source: &str, here: &[Shelf]) -> Option<PathBuf> {
    let root = PathBuf::from(source);
    let is_movies = |p: &Path| {
        p.file_name()
            .is_some_and(|n| walk::is_movies_folder_name(&n.to_string_lossy()))
    };
    if is_movies(&root) {
        return Some(root);
    }
    here.iter()
        .filter(|s| s.local.is_film() && s.source == source && !s.missing)
        .find_map(|s| {
            Path::new(&s.local.path)
                .ancestors()
                .skip(1)
                .take_while(|dir| *dir != root && dir.starts_with(&root))
                .filter(|dir| is_movies(dir))
                .last()
                .map(Path::to_path_buf)
        })
        .or_else(|| {
            std::fs::read_dir(&root)
                .ok()?
                .flatten()
                .map(|e| e.path())
                .find(|p| is_movies(p) && p.is_dir())
        })
}

/// Whether the file at a place is the offered one already, as far as its size says.
pub(crate) fn already_there(place: &Place, sent: &Sent) -> bool {
    std::fs::metadata(&place.dest).is_ok_and(|m| m.is_file() && m.len() == sent.size)
}

/// The folder a film has to itself in a Movies folder, None when it shares one.
pub(crate) fn films_own_folder(film: &str, source: &str) -> Option<String> {
    let dir = Path::new(film).parent()?;
    let name = dir.file_name()?.to_string_lossy().into_owned();
    let in_movies = dir
        .ancestors()
        .skip(1)
        .take_while(|d| d.starts_with(source))
        .any(|d| {
            d.file_name()
                .is_some_and(|n| walk::is_movies_folder_name(&n.to_string_lossy()))
        });
    if !in_movies || walk::is_movies_folder_name(&name) || dir == Path::new(source) {
        return None;
    }
    let others = std::fs::read_dir(dir).ok()?.flatten().any(|e| {
        let own = e.file_name().to_string_lossy().into_owned();
        !has_name(Path::new(film), &own) && is_video(&own)
    });
    (!others).then_some(name)
}
