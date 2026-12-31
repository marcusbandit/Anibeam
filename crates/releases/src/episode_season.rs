//! Which season an episode is of, by the names it goes under. Replacing an episode moves
//! files to the trash, so old files, new files and releases are all read here (#2197), and
//! a name whose season is in doubt matches nothing: a second download costs less than the
//! wrong season's file.
//!
//! A file's own name comes first, then its nearest folder's, then the torrent's or the
//! show's. What a release title says is read by [`facts`]; this adds what the names left
//! unsaid, by the show they stand beside: `Example Show II - 03` states no season
//! `facts` reads, and is not the first season's either.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use anibeam_contract::CoreError;
use anibeam_foundation::names::without_video_extension;
use anibeam_library::walk::{Part, part_named};

use crate::{facts, grid};

/// One season of a show. A code (`S02`) counts as the TV listings do and words (`Season 2`)
/// as AniList's names do, and the two can differ (`facts::season_in_words`), so past the
/// first season one is never taken for the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Season {
    /// The same however it is counted: the first season, the specials, a folder that is only
    /// `Season 2`, a season the person gave the file.
    Number(u32),
    Code(u32),
    Words(u32),
    /// The show's own, where its folder says it is a later one but not which: `Example Show
    /// Final Season`.
    Own,
}

impl Season {
    fn stated(number: u32, words: bool) -> Season {
        match (number, words) {
            (0 | 1, _) => Season::Number(number),
            (n, true) => Season::Words(n),
            (n, false) => Season::Code(n),
        }
    }

    fn number(self) -> Option<u32> {
        match self {
            Season::Number(n) | Season::Code(n) | Season::Words(n) => Some(n),
            Season::Own => None,
        }
    }

    /// Whether the two are surely one season.
    pub fn same(self, other: Season) -> bool {
        self == other
            || (self.number().is_some()
                && self.number() == other.number()
                && (matches!(self, Season::Number(_)) || matches!(other, Season::Number(_))))
    }

    /// Every season that is the `same` as this one.
    fn alike(self) -> Vec<Season> {
        match self {
            Season::Number(n) if n > 1 => vec![self, Season::Code(n), Season::Words(n)],
            Season::Code(n) | Season::Words(n) => vec![Season::Number(n), self],
            _ => vec![self],
        }
    }
}

/// Its key, as the shells hold it.
impl fmt::Display for Season {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Season::Number(n) => write!(f, "{n}"),
            Season::Code(n) => write!(f, "s{n}"),
            Season::Words(n) => write!(f, "w{n}"),
            Season::Own => f.write_str("own"),
        }
    }
}

impl From<Season> for String {
    fn from(s: Season) -> String {
        s.to_string()
    }
}

impl TryFrom<String> for Season {
    type Error = CoreError;
    fn try_from(key: String) -> Result<Season, CoreError> {
        key.parse()
    }
}

impl FromStr for Season {
    type Err = CoreError;
    fn from_str(key: &str) -> Result<Season, CoreError> {
        let read = match key.as_bytes().first() {
            _ if key == "own" => Some(Season::Own),
            Some(b's') => key[1..].parse().ok().map(Season::Code),
            Some(b'w') => key[1..].parse().ok().map(Season::Words),
            _ => key.parse().ok().map(Season::Number),
        };
        read.ok_or_else(|| CoreError::invalid("season", format!("no season reads {key:?}")))
    }
}

/// What a name says of its season.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Nothing,
    One(Season),
    /// A pack of these: `S01-S03`.
    Several(BTreeSet<Season>),
    /// A pack of the whole show that names no season: `Complete Series`.
    Every,
    /// A season it does not name in a way that can be read: `Final Season`, `Season 2 Part 2`,
    /// a sequel's subtitle.
    Unclear,
}

impl Said {
    /// Whether a release that says this brings `season`.
    pub fn brings(&self, season: Season) -> bool {
        match self {
            Said::One(s) => s.same(season),
            Said::Several(all) => all.iter().any(|s| s.same(season)),
            Said::Every => true,
            Said::Nothing | Said::Unclear => false,
        }
    }

    /// The seasons it brings, None for all of them.
    pub fn seasons(&self) -> Option<BTreeSet<Season>> {
        match self {
            Said::Every => None,
            Said::One(s) => Some(s.alike().into_iter().collect()),
            Said::Several(all) => Some(all.iter().flat_map(|s| s.alike()).collect()),
            Said::Nothing | Said::Unclear => Some(BTreeSet::new()),
        }
    }

    /// The one season a file under this name is of; None when that is in doubt.
    fn one(&self) -> Option<Season> {
        match self {
            Said::One(s) => Some(*s),
            _ => None,
        }
    }
}

/// `[Group]`, `(1080p)` or `+ OVA`, and all after it.
static BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\[(]|\s\+").expect("bracket compiles"));
/// The first word that is a release's and not a show's.
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\b)(?:[0-9]{3,4}[pi]|4k|uhd|web|web-?dl|web-?rip|bd|bd-?rip|blu-?ray|dvd|dvd-?rip|hdtv|[xh][ .]?26[45]|hevc|batch|complete|all seasons|season pack|dual audio|multi)(?-u:\b)",
    )
    .expect("tag compiles")
});
/// `02x03`, as the library's classifier reads it.
static SEASON_X_EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[\s-]([0-9]{1,2})x[0-9]{2,3}(?-u:\b)").expect("season x episode compiles")
});
/// An episode's number where no marker leads it in: padded, as a sequel's never is.
static PADDED_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|\s)0[0-9]{1,2}(?:v[0-9])?(?:\s|$)").expect("padded number compiles")
});
/// In a file's name, one that ends it or stands before a dash and the episode's title as well.
static LOOSE_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|\s)[0-9]{1,4}(?:v[0-9])?(?:\s-\s|\s*$)").expect("loose number compiles")
});
/// The later part of a season, whose episodes may start again at 1.
static LATER_PART: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:(?:part|cour|pt)\s*(?:[2-9]|II|III|IV)|(?:2nd|3rd|second|third)\s+(?:part|cour))(?-u:\b)")
        .expect("later part compiles")
});
/// A folder's name that is a season and nothing else.
static ONLY_A_SEASON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:season|s)\s*[0-9]{1,2}|[0-9]{1,2}(?:st|nd|rd|th)\s+season)\s*$")
        .expect("only a season compiles")
});

/// A name without its leading `[group]` and video extension, `_` and the dots between words
/// as spaces. A decimal keeps its dot: `6.5`.
fn body(name: &str) -> String {
    let name = without_video_extension(name);
    let name = match name.trim_start().strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or(name, |(_, after)| after),
        None => name,
    };
    let chars: Vec<char> = name.chars().collect();
    let digit = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(char::is_ascii_digit)
    };
    chars
        .iter()
        .enumerate()
        .map(|(i, c)| match c {
            '_' => ' ',
            '.' if !(digit(i.checked_sub(1)) && digit(Some(i + 1)) && !digit(Some(i + 2))) => ' ',
            c => *c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// The show a body names, with any season in it: all before its episode and its tags. A
/// `file` has an episode's number, so a bare one is that; a folder's or a release's is as
/// often a sequel's (`Example Show 2`).
fn show_part(body: &str, file: bool) -> &str {
    let marked = [
        &*facts::SEASON_EPISODE,
        &*facts::DASH_EPISODE,
        &*facts::WORD_EPISODE,
        &*SEASON_X_EPISODE,
    ]
    .iter()
    .filter_map(|re| re.find(body))
    .chain(facts::RANGE.captures(body).and_then(|c| {
        // `Example Show 2 - 03` is its episode 3, where `01 - 12` is a range
        let range = c[1].starts_with('0') || !facts::DASH_EPISODE.is_match(body);
        c.get(0).filter(|_| range)
    }))
    .map(|m| m.start())
    .min();
    let tags = [&*BRACKET, &*TAG]
        .iter()
        .filter_map(|re| re.find(body))
        .map(|m| m.start())
        .min()
        .unwrap_or(body.len());
    let end = match marked {
        Some(at) => at.min(tags),
        None => {
            let head = &body[..tags];
            [Some(&*PADDED_NUMBER), file.then_some(&*LOOSE_NUMBER)]
                .into_iter()
                .flatten()
                .filter_map(|re| re.find(head))
                .map(|m| m.start())
                .min()
                .unwrap_or(tags)
        }
    };
    body[..end].trim_end_matches([' ', '-', '~'])
}

/// A show's name as compared: its words in lower case, without years.
fn words(name: &str) -> Vec<String> {
    grid::YEAR_RE
        .replace_all(name, " ")
        .to_lowercase()
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// Whether a show's name says it is a later part of something: a numeral, a number small
/// enough to be a season's, `Final`, `Part`, a non-Latin season mark.
fn hints(name: &str) -> bool {
    numeral(name).is_some()
        || grid::SEASON_WORD_RE.is_match(name)
        || grid::SEASON_SCRIPT_RE.is_match(name)
        || words(name)
            .iter()
            .any(|w| w.parse::<u32>().is_ok_and(|n| (2..=20).contains(&n)))
}

fn numeral(name: &str) -> Option<u32> {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .skip(1)
        .find_map(grid::numeral)
}

/// What a name states outright, whatever show it stands beside.
fn stated(body: &str) -> Said {
    let coded: BTreeSet<u32> = facts::SEASON_EPISODE
        .captures_iter(body)
        .chain(SEASON_X_EPISODE.captures_iter(body))
        .filter_map(|c| c[1].parse().ok())
        .collect();
    if let (Some(&first), Some(&last)) = (coded.first(), coded.last()) {
        return if first == last {
            Said::One(Season::stated(first, false))
        } else {
            // `S01E01-S03E12`
            Said::Several((first..=last).map(|n| Season::stated(n, false)).collect())
        };
    }
    let all = facts::seasons_said(body);
    // Past the episode's number it is the episode's title
    let to_episode = facts::DASH_EPISODE
        .find(body)
        .map_or(body, |m| &body[..m.start()]);
    if LATER_PART.is_match(to_episode) {
        return Said::Unclear;
    }
    let seasons: BTreeSet<Season> = all.iter().map(|(n, w)| Season::stated(*n, *w)).collect();
    match seasons.first() {
        None => Said::Nothing,
        Some(only) if seasons.len() == 1 => Said::One(*only),
        // A season said both ways, and not alike: `Season 2 (S03)`
        Some(_) if !facts::spans_seasons(body) => {
            if all.iter().map(|(_, w)| w).collect::<BTreeSet<_>>().len() > 1 {
                Said::Unclear
            } else {
                Said::Several(seasons)
            }
        }
        Some(_) => Said::Several(seasons),
    }
}

/// One of a show's files on disk.
pub struct OnDisk<'a> {
    pub path: &'a str,
    /// The season the library stored for it.
    pub stored: Option<u32>,
    /// The person said what this file is, so `stored` is theirs and not the scan's.
    pub fixed: bool,
}

/// Reads names beside one show.
pub struct Reader {
    /// The show's folder, and its name's words.
    folder: String,
    own_words: Vec<String>,
    /// What the show is called besides, where that says nothing of a season.
    names: Vec<Vec<String>>,
    /// The season of a name that states none; None when that is in doubt.
    own: Option<Season>,
}

impl Reader {
    /// The reader for a show that is not in the library.
    pub fn new_show() -> Reader {
        Reader {
            folder: String::new(),
            own_words: Vec::new(),
            names: Vec::new(),
            own: Some(Season::Number(1)),
        }
    }

    /// The reader for the show in `folder` that is called `titles` and has `files`.
    pub fn of(folder: &str, titles: &[String], files: &[OnDisk]) -> Reader {
        let folder = folder.trim_end_matches(['/', '\\']);
        let body = body(last_part(folder));
        let part = show_part(&body, false);
        let said = only_a_season(&body).unwrap_or_else(|| stated(&body));
        // `Example Show/Season 2` goes by the folder above
        let above = folder[..folder.len() - last_part(folder).len()].trim_end_matches(['/', '\\']);
        let above = only_a_season(&body).map(|_| self::body(last_part(above)));
        let mut reader = Reader {
            folder: folder.to_string(),
            own_words: match said {
                // The pack the folder came as is no name a single release goes by
                Said::Several(_) | Said::Every => Vec::new(),
                _ => words(above.as_deref().map_or(part, |a| show_part(a, false))),
            },
            names: titles
                .iter()
                .filter(|t| stated(t) == Said::Nothing && !hints(t))
                .map(|t| words(t))
                .filter(|w| !w.is_empty())
                .collect(),
            own: None,
        };
        // The seasons the files' own names state, and those the scan gave the rest by the
        // folders above the show
        let (mut named, mut stored) = (BTreeSet::new(), BTreeSet::new());
        for f in files.iter().filter(|f| !f.fixed) {
            match reader.in_folders(f.path) {
                Said::One(Season::Number(0)) => {}
                // The scan makes every episode 0 a special
                Said::Nothing if f.stored == Some(0) => {}
                Said::Nothing => {
                    stored.insert(f.stored.unwrap_or(1));
                }
                s => {
                    named.insert(s.one().and_then(Season::number));
                }
            }
        }
        let only = |set: &BTreeSet<u32>| set.first().copied().filter(|_| set.len() == 1);
        let later = hints(part) || said == Said::Unclear;
        reader.own = match said {
            // The folder and every file agree on the number, so here both count alike
            Said::One(s) if named.len() == 1 && named.contains(&s.number()) => {
                s.number().map(Season::Number)
            }
            Said::One(s) => Some(s),
            Said::Several(_) | Said::Every => None,
            Said::Nothing if !later => match only(&stored) {
                Some(n) => Some(Season::Number(n)),
                None if stored.is_empty() => Some(Season::Number(1)),
                None => None,
            },
            Said::Nothing | Said::Unclear => match (named.len(), named.first().copied()) {
                (1, Some(n)) => n.map(Season::Number),
                (0, _) => match only(&stored) {
                    // The scan reads a numeral or `Final Season` as nothing at all
                    Some(n) if n > 1 => Some(Season::Number(n)),
                    None if stored.len() > 1 => None,
                    _ => Some(numeral(part).map_or(Season::Own, Season::Words)),
                },
                _ => None,
            },
        };
        reader
    }

    /// What one name says, a `file`'s, or else a folder's, a torrent's or a release's.
    fn says(&self, name: &str, file: bool) -> Said {
        let body = body(name);
        // A title can carry the show's other name after a slash
        let part = show_part(&body, file);
        let first = part.split(['/', '|']).next().unwrap_or(part);
        let name = words(first);
        let said = stated(&body);
        let whole = facts::COMPLETE_PACK_WORD.is_match(&body);
        if said == Said::Nothing && self.has_a_mark(first) {
            return Said::Unclear;
        }
        // It is the show's own name, whatever that says of a season
        if !name.is_empty() && name == self.own_words && said == stated(first) {
            let every = whole && said == Said::Nothing && !hints(first);
            return if every { Said::Every } else { Said::Nothing };
        }
        if said != Said::Nothing {
            return said;
        }
        if let Some(n) = numeral(part) {
            return Said::One(Season::stated(n, true));
        }
        if hints(part) || self.goes_on(&name) {
            return Said::Unclear;
        }
        if whole { Said::Every } else { Said::Nothing }
    }

    /// Whether a name is one of the show's with more after it: `Example Show Second Wind`
    /// beside `Example Show`, which may be a season known by its subtitle.
    fn goes_on(&self, name: &[String]) -> bool {
        let known = || std::iter::once(&self.own_words).chain(&self.names);
        !known().any(|k| k == name)
            && known().any(|k| {
                !k.is_empty()
                    && name.strip_prefix(k.as_slice()).is_some_and(|rest| {
                        rest.iter()
                            .any(|w| !matches!(w.as_str(), "tv" | "uncensored" | "uncut"))
                    })
            })
    }

    /// Whether a name has a sequel's mark the show's folder lacks: `Example Show'`.
    fn has_a_mark(&self, name: &str) -> bool {
        !self.folder.is_empty()
            && grid::MARKS_RE.is_match(name)
            && !grid::MARKS_RE.is_match(last_part(&self.folder))
    }

    /// What a path says: its file's name, else its nearest folder's that says anything.
    fn path_says(&self, path: &str) -> Said {
        let mut parts = path.rsplit(['/', '\\']);
        let name = parts.next().unwrap_or(path);
        let said = self.says(name, true);
        if said != Said::Nothing {
            return said;
        }
        parts
            .map(|folder| folder_says(folder).unwrap_or_else(|| self.says(folder, false)))
            .find(|said| *said != Said::Nothing)
            .unwrap_or(Said::Nothing)
    }

    /// `path_says` for a file on disk, up to the show's folder.
    fn in_folders(&self, path: &str) -> Said {
        let inside = path.strip_prefix(&self.folder).unwrap_or_else(|| {
            // Listed under another path than its show: only its own name is sure
            last_part(path)
        });
        self.path_says(inside.trim_start_matches(['/', '\\']))
    }

    /// The season of a file the library has; None when it is in doubt.
    pub fn on_disk(&self, file: &OnDisk) -> Option<Season> {
        if file.fixed {
            return file.stored.map(Season::Number).or(self.own);
        }
        match self.in_folders(file.path) {
            Said::Nothing => self.own,
            said => said.one(),
        }
    }

    /// The season of the file at `path` in the torrent `name`, which came as the release
    /// `title` where that is known; None when it is in doubt.
    pub fn in_torrent(&self, path: &str, name: &str, title: Option<&str>) -> Option<Season> {
        let said = std::iter::once(self.path_says(path))
            .chain(
                [Some(name), title]
                    .into_iter()
                    .flatten()
                    .map(|n| self.says(n, false)),
            )
            .find(|said| *said != Said::Nothing);
        match said {
            None => self.own,
            Some(said) => said.one(),
        }
    }

    /// The seasons a release brings.
    pub fn release(&self, title: &str) -> Said {
        match self.says(title, false) {
            Said::Nothing => self.own.map_or(Said::Unclear, Said::One),
            said => said,
        }
    }
}

/// What a folder that is only a part of a show says: `Season 2`, `Specials`, `OVA`.
fn folder_says(name: &str) -> Option<Said> {
    let body = body(name);
    if let Some(said) = only_a_season(&body) {
        return Some(said);
    }
    // `Example Show S01 + Specials` holds the season as well
    match part_named(&body).filter(|_| !body.contains(['+', '&'])) {
        // Its episodes are numbered apart from every season's
        Some(Part::Special) if stated(&body) == Said::Nothing => Some(Said::One(Season::Number(0))),
        Some(Part::Ova | Part::Special) => Some(Said::Unclear),
        _ => None,
    }
}

/// The season a folder named `Season 2` holds: a library's own layout, which goes by either
/// count.
fn only_a_season(body: &str) -> Option<Said> {
    let number = ONLY_A_SEASON
        .is_match(body)
        .then(|| facts::seasons_said(body).first().map(|(n, _)| *n))??;
    Some(Said::One(Season::Number(number)))
}

fn last_part(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::Season::{Code, Number, Own, Words};
    use super::*;

    /// The reader for a show with these files in its folder, none with a stored season.
    fn show(folder: &str, files: &[&str]) -> Reader {
        let paths: Vec<String> = files.iter().map(|f| format!("{folder}/{f}")).collect();
        let files: Vec<OnDisk> = paths.iter().map(|p| disk(p, None)).collect();
        Reader::of(folder, &[], &files)
    }

    fn disk(path: &str, stored: Option<u32>) -> OnDisk<'_> {
        OnDisk {
            path,
            stored,
            fixed: false,
        }
    }

    fn several(list: &[Season]) -> Said {
        Said::Several(list.iter().copied().collect())
    }

    #[test]
    fn a_release_is_read_beside_its_show() {
        let two = show(
            "/lib/Example Show",
            &["Example Show S01E03.mkv", "Example Show S02E03.mkv"],
        );
        for (title, said) in [
            ("Example.Show.S02E03.1080p.WEB.x264-GRP", Said::One(Code(2))),
            ("[Lumen] Example Show S2 - 03 (1080p)", Said::One(Code(2))),
            ("[Lumen]_Example_Show_S02E03v2", Said::One(Code(2))),
            ("Example Show S01E03", Said::One(Number(1))),
            ("Example Show Season 3 - 03", Said::One(Words(3))),
            ("Example Show 2nd Season - 03", Said::One(Words(2))),
            (
                "[Lumen] Example Show (Season 2) - 03.mkv",
                Said::One(Words(2)),
            ),
            ("[Lumen] Example Show - 03 (1080p)", Said::One(Number(1))),
            ("[S9 Subs] Example Show - 03", Said::One(Number(1))),
            ("Example.Show.03.1080p.WEB.x264-GRP", Said::One(Number(1))),
            ("[Lumen] Example Show 01 - 12 [Batch]", Said::One(Number(1))),
            // Later seasons no number is read from, which are never the first one
            ("[Lumen] Example Show II - 03", Said::One(Words(2))),
            ("[Lumen] Example Show 2 - 03", Said::Unclear),
            ("Example Show Second Season - 03", Said::Unclear),
            ("Example Show Final Season - 03", Said::Unclear),
            ("Example Show The Final Season 03", Said::Unclear),
            ("Example Show The Final Season 01-16", Said::Unclear),
            ("Example Show Season 2 Part 2 - 03", Said::Unclear),
            ("Example Show: The Harbour Arc - 03", Said::Unclear),
            ("Example Show' - 03", Said::Unclear),
            ("Example Show Season 2 (S03) - 03", Said::Unclear),
            // Packs
            ("Example Show S02 Complete Series", Said::One(Code(2))),
            ("Example Show Complete Season 2", Said::One(Words(2))),
            ("Example Show Complete Series", Said::Every),
            (
                "Example Show S01-S03",
                several(&[Number(1), Code(2), Code(3)]),
            ),
            ("Example Show S01+S03", several(&[Number(1), Code(3)])),
            (
                "Example Show (Seasons 1-3 + OVAs) [Batch]",
                several(&[Number(1), Words(2), Words(3)]),
            ),
            ("Example Show S01E01-S02E12", several(&[Number(1), Code(2)])),
        ] {
            assert_eq!(two.release(title), said, "{title}");
        }
    }

    #[test]
    fn a_code_and_words_are_one_season_only_where_they_must_be() {
        assert!(Code(2).same(Code(2)));
        assert!(!Code(2).same(Words(2)));
        assert!(Number(2).same(Words(2)) && Code(2).same(Number(2)));
        assert!(!Number(1).same(Number(2)) && !Own.same(Number(1)));
        for s in [Number(1), Number(2), Code(2), Words(3), Own] {
            assert_eq!(s.to_string().parse::<Season>().unwrap(), s);
            for other in [Number(1), Number(2), Code(2), Words(2), Words(3), Own] {
                assert_eq!(s.alike().contains(&other), s.same(other), "{s} {other}");
            }
        }
        assert!("two".parse::<Season>().is_err());
    }

    #[test]
    fn a_file_on_disk_goes_by_its_own_name_then_its_folders() {
        let read = |folder: &str, file: &str, stored| {
            let path = format!("{folder}/{file}");
            Reader::of(folder, &[], &[]).on_disk(&disk(&path, stored))
        };
        let show = "/lib/Example Show";
        assert_eq!(
            read(show, "Example Show S02E03.mkv", Some(2)),
            Some(Code(2))
        );
        assert_eq!(
            read(show, "Example Show - 02x03.mkv", Some(2)),
            Some(Code(2))
        );
        assert_eq!(read(show, "Example Show - 03.mkv", None), Some(Number(1)));
        assert_eq!(read(show, "03.mkv", None), Some(Number(1)));
        assert_eq!(read(show, "12 - The Final Part.mkv", None), Some(Number(1)));
        assert_eq!(
            read(show, "Season 2/Example Show - 03.mkv", Some(2)),
            Some(Number(2))
        );
        // The scan reads no ordinal, so nothing was stored
        assert_eq!(
            read(show, "2nd Season/Example Show - 03.mkv", None),
            Some(Number(2))
        );
        assert_eq!(read(show, "Example Show II/03.mkv", None), Some(Words(2)));
        assert_eq!(read(show, "Example Show 2/03.mkv", None), None);
        assert_eq!(read(show, "Example Show 2.mkv", None), Some(Number(1)));
        // Past its number a name is the episode's title
        assert_eq!(
            read(show, "Example Show - 03 - Part 2.mkv", None),
            Some(Number(1))
        );
        assert_eq!(
            read(show, "Example Show The Final Season 03.mkv", Some(3)),
            None
        );
        assert_eq!(
            read(show, "Specials/Example Show - 03.mkv", None),
            Some(Number(0))
        );
        // The scan gave both files of a pack's folder its first season
        let pack = "/lib/[Lumen] Example Show S01-S02 [BD]";
        assert_eq!(
            read(pack, "Example Show S1 - 03.mkv", Some(1)),
            Some(Number(1))
        );
        assert_eq!(
            read(pack, "Example Show S2 - 03.mkv", Some(1)),
            Some(Code(2))
        );
        assert_eq!(read(pack, "Example Show - 03.mkv", Some(1)), None);
        // What the person said of a file stands
        let fixed = OnDisk {
            path: "/lib/Example Show/Example Show S01E03.mkv",
            stored: Some(2),
            fixed: true,
        };
        assert_eq!(Reader::of(show, &[], &[]).on_disk(&fixed), Some(Number(2)));
    }

    #[test]
    fn a_later_seasons_folder_speaks_for_the_names_that_state_none() {
        let own = |folder: &str, files: &[&str]| show(folder, files).own;
        assert_eq!(own("/lib/Example Show", &[]), Some(Number(1)));
        assert_eq!(
            own("/lib/Example Show", &["Example Show S02E03.mkv"]),
            Some(Number(1))
        );
        assert_eq!(own("/lib/Example Show/Season 3", &[]), Some(Number(3)));
        assert_eq!(own("/lib/Example Show 2nd Season", &[]), Some(Words(2)));
        assert_eq!(
            own("/lib/Example Show II", &["Example Show II - 03.mkv"]),
            Some(Words(2))
        );
        assert_eq!(
            own("/lib/Example Show Final Season", &["03.mkv"]),
            Some(Own)
        );
        // Files that state one season settle which it is
        let sequel = show("/lib/Example Show II", &["Example Show S02E03.mkv"]);
        assert_eq!(sequel.own, Some(Number(2)));
        assert_eq!(
            sequel.release("[Lumen] Example Show II - 03"),
            Said::One(Number(2))
        );
        assert_eq!(sequel.release("Example Show S03E03"), Said::One(Code(3)));
        let last = show(
            "/lib/Example Show Final Season",
            &["Example Show S04E03.mkv"],
        );
        assert_eq!(
            last.release("Example Show Final Season - 03"),
            Said::One(Number(4))
        );
        // and files of two leave it in doubt
        let both = ["Example Show S02E03.mkv", "Example Show S03E03.mkv"];
        assert_eq!(own("/lib/Example Show Final Season", &both), None);
        // An episode 0, which the scan stores as a special, puts nothing in doubt
        let zero = "/lib/Example Show/Example Show - 00.mkv";
        let first = "/lib/Example Show/Example Show - 01.mkv";
        let files = [disk(zero, Some(0)), disk(first, None)];
        let whole = Reader::of("/lib/Example Show", &[], &files);
        assert_eq!(whole.own, Some(Number(1)));
        let second = show("/lib/Example Show 2", &["Example Show 2 - 03.mkv"]);
        assert_eq!(second.own, Some(Own));
        let title = "[Lumen] Example Show 2 - 03";
        assert_eq!(second.release(title), Said::One(Own));
        // `Show/Show 2`: the scan numbered it after the folder it sits in
        let path = "/lib/Example Show/Example Show 2/Example Show 2 - 03.mkv";
        let numbered = Reader::of(
            "/lib/Example Show/Example Show 2",
            &[],
            &[disk(path, Some(2))],
        );
        assert_eq!(numbered.on_disk(&disk(path, Some(2))), Some(Number(2)));
    }

    #[test]
    fn another_title_of_the_show_is_the_show() {
        let titles = ["Example Show: The Long Way Home".to_string()];
        let titled = Reader::of("/lib/Example Show", &titles, &[]);
        let title = "[Lumen] Example Show - The Long Way Home - 03";
        assert_eq!(titled.release(title), Said::One(Number(1)));
        assert_eq!(show("/lib/Example Show", &[]).release(title), Said::Unclear);
        assert_eq!(
            titled.release("[Lumen] Rei no Bangumi - 03"),
            Said::One(Number(1))
        );
    }

    #[test]
    fn a_torrents_file_goes_by_its_path_then_the_torrent() {
        let r = show("/lib/Example Show", &[]);
        let at = |path: &str, torrent: &str| r.in_torrent(path, torrent, None);
        assert_eq!(
            at("Example Show/Season 2/Example Show - 03.mkv", "x"),
            Some(Number(2))
        );
        assert_eq!(
            at("Example Show S01/Example Show S02E03.mkv", "x"),
            Some(Code(2))
        );
        assert_eq!(
            at("Example Show - 03.mkv", "Example Show S02 [1080p]"),
            Some(Code(2))
        );
        assert_eq!(at("Example Show - 03.mkv", "Example Show"), Some(Number(1)));
        assert_eq!(
            at("Example Show S02 + Specials/Example Show - 03.mkv", "x"),
            Some(Code(2))
        );
        assert_eq!(
            at("Example Show S02/Specials/Example Show - 03.mkv", "x"),
            Some(Number(0))
        );
        // A pack of two seasons says nothing of a file that names neither
        let pack = "[Lumen] Example Show S01+S02";
        assert_eq!(
            at(
                "[Lumen] Example Show S01+S02/Example Show/Example Show - 03.mkv",
                pack
            ),
            None
        );
        assert_eq!(at("Example Show - 03.mkv", pack), None);
        assert_eq!(
            at(
                "[Lumen] Example Show S01+S02/Example Show II/Example Show II - 03.mkv",
                pack
            ),
            Some(Words(2))
        );
        // A client can rename the torrent; the release it came as still speaks
        let title = Some("Example Show S02E03");
        assert_eq!(r.in_torrent("03.mkv", "renamed", title), Some(Code(2)));
    }
}
