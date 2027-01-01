//! Folder classification and the walk of one source. The walk decides what
//! each folder is by its structure alone, in three contexts: the source
//! itself, a Movies context, and everything else. Carried from
//! src/main/handlers/folderHandler.ts.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;

use regex::Regex;

use super::classifier::{
    Classified, classify, clean_episode_title, episode_key, follows_release_year,
    leads_release_tail, names_a_number, opens_release_tail, strip_brackets_and_ext,
};
use super::labels::extra_label;
use super::sidecar::{is_subtitle, match_sidecars};
use super::{BRACKETS, SPACES, mounts};
use anibeam_contract::ExtraKind;
use anibeam_contract::{CoreError, SeriesKind, Sidecar};
use anibeam_foundation::names::{is_video, title_key};
use anibeam_foundation::paths::under;

#[derive(Clone, Debug, PartialEq)]
pub struct ScannedFile {
    pub path: String,
    pub size: u64,
    pub mtime: i64,
    pub classified: Classified,
    pub label: String,
    pub episode_key: String,
    pub sidecars: Vec<Sidecar>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScannedSeries {
    pub kind: SeriesKind,
    pub path: String,
    pub name: String,
    pub season_hint: Option<u32>,
    pub files: Vec<ScannedFile>,
}

/// The folders Windows, Synology and QNAP keep deleted files in. The bins of
/// Linux, a Mac and Samba start with a dot.
const RECYCLE_BINS: [&str; 3] = ["$recycle.bin", "#recycle", "@recycle"];

/// Dot entries, recycle bins and the names a downloader gives an unfinished file.
pub fn is_ignored_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    name.starts_with('.')
        || RECYCLE_BINS.contains(&lower.as_str())
        || lower.ends_with(".part")
        || lower.ends_with(".crdownload")
        || lower.ends_with(".tmp")
}

pub fn is_movies_folder_name(name: &str) -> bool {
    name.to_lowercase() == "movies"
}

static SEASON_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        Regex::new(r"(?i)Season\s*([0-9]+)").unwrap(),
        Regex::new(r"(?i)\bS([0-9]+)\b").unwrap(),
    ]
});
static EPISODE_RANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s+-\s+[0-9]+\s*[~\x{2013}-]\s*[0-9]+(\s+END)?\s*$").unwrap()
});
static TRAILING_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s+-?\s*END\s*$").unwrap());
static OVA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:OVA|OAD|ONA)s?\b").unwrap());
static SPECIAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bSpecials?\b").unwrap());
static ORDINAL_SEASON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b([0-9]+)(?:st|nd|rd|th)\s+Season\b").unwrap());
/// A season at the start of a name, alone or with an episode of it (`S01E05`).
static SEASON_AT_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:Season[\s._-]*([0-9]+)|S([0-9]{1,2})[\s._]?E[0-9]{1,4}|S([0-9]+)(?:\b|_)|([0-9]+)(?:st|nd|rd|th)[\s._]+Season(?:\b|_))",
    )
    .unwrap()
});
/// The episodes a folder has, right after its title: ` - 05`, `E05`, ` 01-12`, ` - 01~12`.
static EPISODES_AT_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:\W*?\s-\s+[0-9]{1,4}(?:v[0-9])?|[\s._-]+E(?:p[\s.]?)?[0-9]{1,4}|[\s._-]+[0-9]{1,4}[~\x{2013}-][0-9]{1,4})(?:[\s._~\x{2013}-]|$)",
    )
    .unwrap()
});
/// The second half of a season, or a later one.
static LATER_PART: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:(?:Part|Cour)[\s._]*(?:[2-9]|II+|IV|Two|Three|Four)|(?:2nd|3rd|[4-9]th|Second|Third|Fourth)[\s._]*(?:Part|Cour|Half))\b",
    )
    .unwrap()
});
/// What is beside a season's episodes. Not an ONA, which is a kind of show (`S01 (ONA)`).
static BESIDE_EPISODES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:(OVAs?|OADs?)|(Specials?|SPs?)|Extras?|Bonus|Movies?|Films?|NC(?:OP|ED)s?|Creditless)[0-9]*\b",
    )
    .unwrap()
});
/// `Special Edition` is a release, and no special.
static EDITION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[\s._-]*Edition\b").unwrap());
/// Said after what comes with the episodes: `S01 (OVA included)`.
static INCLUDED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[\s._-]*(?:incl|included)\b").unwrap());
/// The episodes a bracket starts with: `(01-12+SP)`, `(01-26 + OVA)`.
static EPISODES_IN_BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9]{1,4}\s*[~\x{2013}-]\s*[0-9]{1,4}(?:[^0-9]|$)").unwrap());
/// What tells a sequel right after the title: `Show 2`, `Show III`, `Show Final Season`.
static SEQUEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:[2-9]|[1-9][0-9]|I{2,3}|IV|VI{0,3}|Second|Third|Final)\b").unwrap()
});
static FILM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:\b|_)(?:Movie|Film)(?:\b|_)").unwrap());
static START_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\s._(-]*(?:19|20)[0-9]{2}(?:[\s._)-]|$)").unwrap());
static END_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\s._(-]+(?:19|20)[0-9]{2}\)?$").unwrap());
static PARENS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\(.*?\)\s*").unwrap());
static DOT_YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.[0-9]{4}\.").unwrap());
static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:19|20)[0-9]{2}$").unwrap());
/// `H.264`, which the split at the dots would leave as two words that name nothing.
static SPLIT_CODEC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bh[\s._](26[45])\b").unwrap());
static PURE_NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([0-9]+)$").unwrap());
static EXTRAS_FOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:extras?|bonus|featurettes?)$").unwrap());
/// One episode named in a folder: `S01E11`, or `Show - 11` the way an anime
/// release names it. A range (`S01E01-E12`, `01-12`) or a season alone is
/// no episode. Group 1 is the title before the marker.
static ONE_EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(.*?)(?:\bS[0-9]{1,2}E[0-9]{1,4}(?:$|[^-0-9]|-(?:$|[^E0-9]|E[^0-9]))|\s-\s[0-9]{1,4}(?:v[0-9])?(?:\s|$|\[|\())",
    )
    .unwrap()
});

fn first_number(patterns: &[Regex], s: &str) -> Option<u32> {
    patterns
        .iter()
        .find_map(|re| re.captures(s).and_then(|m| m[1].parse().ok()))
}

pub fn extract_season_number(folder_name: &str) -> Option<u32> {
    first_number(&SEASON_PATTERNS, folder_name)
}

/// Release-group brackets, a trailing episode range and a trailing END gone.
pub fn clean_folder_title(name: &str) -> String {
    let s = BRACKETS.replace_all(name, " ");
    let s = EPISODE_RANGE.replace(&s, "");
    let s = TRAILING_END.replace(&s, "");
    SPACES.replace_all(&s, " ").trim().to_string()
}

enum SubfolderLabel {
    Season(u32),
    Ova,
    Special,
}

fn classify_subfolder_label(folder_name: &str) -> Option<SubfolderLabel> {
    let cleaned = clean_folder_title(folder_name);
    if OVA.is_match(&cleaned) {
        return Some(SubfolderLabel::Ova);
    }
    if SPECIAL.is_match(&cleaned) {
        return Some(SubfolderLabel::Special);
    }
    if let Some(m) = ORDINAL_SEASON.captures(&cleaned) {
        return m[1].parse().ok().map(SubfolderLabel::Season);
    }
    extract_season_number(&cleaned).map(SubfolderLabel::Season)
}

/// A part of a show that has a folder or a season number of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    Season(u32),
    Ova,
    Special,
}

impl Part {
    /// The part a season number names: season 0 is the specials.
    pub fn of_season(n: u32) -> Part {
        if n == 0 {
            Part::Special
        } else {
            Part::Season(n)
        }
    }
}

/// The part of a show a folder's name says it holds (`Season 2`, `Show OVA`, `Specials`).
pub fn part_named(folder_name: &str) -> Option<Part> {
    classify_subfolder_label(folder_name).map(|label| match label {
        SubfolderLabel::Season(n) => Part::of_season(n),
        SubfolderLabel::Ova => Part::Ova,
        SubfolderLabel::Special => Part::Special,
    })
}

/// Whether a folder is only a part of the show in the folder above it: `Season 2`, `OVA`
/// or `Extras`, bare or after that folder's own title. A label after some other title
/// (`Other Show OVA`, `Special A`) names a show.
pub fn is_part_folder(folder_name: &str, above: &str) -> bool {
    is_bare_label(folder_name, &title_key(&clean_folder_title(above)))
}

/// The part of the show in the folder above that a folder holds by its name, whatever the
/// release says after it: `Season 1`, `Show (2019) S01 1080p`, `S01E05`. One with the show's
/// title alone (`[Group] Show (1080p)`) or its episode numbers (`Show - 01-12`) holds the
/// first season, and one with a season and the OVA beside it (`Show S01+OVA`) that season.
/// None for some other title (`Other Show S01`), or the show's own with a year or a word that
/// tells it from another of that title (`Show (2011)`, `Show (Movie)`).
pub(crate) fn part_of_show(folder_name: &str, above: &str) -> Option<Part> {
    // The show's own title first, since it can have a label's word in it (`Special A`).
    if let Some(part) = part_after_title(folder_name, above) {
        return part;
    }
    let (part, rest) = label_at_start(&clean_folder_title(folder_name))
        .map(|(part, rest)| (part, rest.to_string()))?;
    let names_nothing_else = || {
        before_tail(&PARENS.replace_all(&rest, " "))
            .iter()
            .all(|w| !w.contains(char::is_alphabetic) || opens_release_tail(w))
    };
    // `Special A` is a title, `Specials 1080p` is not
    (matches!(part, Part::Season(_)) || names_nothing_else()).then_some(part)
}

/// The part of a show a folder holds by what comes after the show's title in its name. None
/// when that title is not at the start of it.
fn part_after_title(folder_name: &str, show: &str) -> Option<Option<Part>> {
    let rest = rest_after_title(folder_name, show)?;
    let (own, shows) = (Told::by(folder_name), Told::by(show));
    let undated = START_YEAR.replace(&rest, " ");
    let label = label_at_start(&undated).map(|(part, _)| part);
    if !own.years.is_subset(&shows.years) && (label.is_none() || !shows.years.is_empty()) {
        return Some(None);
    }
    if label.is_some() || !own.words.is_subset(&shows.words) {
        return Some(label);
    }
    let undated = PARENS.replace_all(&undated, " ");
    if let Some(m) = EPISODES_AT_START.find(&undated) {
        return Some(only_beside(&undated[m.end()..]).unwrap_or(Some(Part::Season(1))));
    }
    Some(is_release_tail(&undated).then_some(Part::Season(1)))
}

/// Whether a folder goes by the show's title and by words after it that say nothing known
/// (`Show The Complete Series`, `Show (Netflix)`), so that it may well be the show. Not for a
/// film, a sequel, half a season or what is beside the episodes.
pub(crate) fn may_be_of_show(folder_name: &str, show: &str) -> bool {
    let Some(rest) = rest_after_title(folder_name, show) else {
        return false;
    };
    let undated = START_YEAR.replace(&rest, " ");
    let plain = PARENS.replace_all(&undated, " ");
    let start = |name: &str| {
        name.trim_start_matches(|c: char| !c.is_alphanumeric())
            .to_string()
    };
    part_after_title(folder_name, show) == Some(None)
        && Told::by(folder_name).years.is_subset(&Told::by(show).years)
        && !SEASON_AT_START.is_match(&start(&undated))
        && !SEQUEL.is_match(&start(&plain))
        && !LATER_PART.is_match(&undated)
        && only_beside(&undated).is_none()
}

/// What a folder's name says after the show's title. None when that is not at the start of it.
fn rest_after_title(folder_name: &str, show: &str) -> Option<String> {
    let names = [clean_folder_title(show), folder_title(show)];
    let undated = names.iter().map(|t| END_YEAR.replace(t, "").into_owned());
    let titles: Vec<String> = undated
        .chain(names.iter().cloned())
        .map(|t| title_key(&t))
        .collect();
    let cleaned = clean_folder_title(folder_name).replace('_', " ");
    after_title(&cleaned, &titles).map(str::to_string)
}

/// Whether two folders are releases of one title: the same but for the release's own words
/// (`[A] Gundam Wing [720p]`, `[B] Gundam Wing (BD 1080p)`), or one with the first season or
/// episodes of it in its name (`Gundam Wing S01`).
pub(crate) fn is_same_title(a: &str, b: &str) -> bool {
    let told = [Told::by(a), Told::by(b)];
    let title = |name: &str| title_key(&END_YEAR.replace(&folder_title(name), ""));
    let first_of = |folder, show| part_after_title(folder, show) == Some(Some(Part::Season(1)));
    told[0].words == told[1].words
        && told[0].part.unwrap_or(Part::Season(1)) == told[1].part.unwrap_or(Part::Season(1))
        && (told[0].years == told[1].years && !title(a).is_empty() && title(a) == title(b)
            || first_of(a, b)
            || first_of(b, a))
}

/// Whether the years, or the words or the part in round brackets, of two folders' names, where
/// both have them, are not the same (`Show (2001) S01`, `Show (2019) S01`).
pub(crate) fn are_told_apart(a: &str, b: &str) -> bool {
    let (a, b) = (Told::by(a), Told::by(b));
    let differ =
        |a: &HashSet<String>, b: &HashSet<String>| !a.is_empty() && !b.is_empty() && a != b;
    differ(&a.years, &b.years)
        || differ(&a.words, &b.words)
        || a.part.zip(b.part).is_some_and(|(a, b)| a != b)
}

/// What tells a folder's show from another of the same title: the years in its name, and in
/// round brackets the part of it (`Show (Season 2)`) or words that are not the release's
/// (`Show (TV)`, `Show (Movie)`).
struct Told {
    years: HashSet<String>,
    words: HashSet<String>,
    part: Option<Part>,
}

impl Told {
    fn by(folder_name: &str) -> Told {
        let cleaned = clean_folder_title(folder_name);
        let is_word = |c: char| c.is_alphanumeric() || c == '-';
        let years = cleaned
            .split(|c| !is_word(c))
            .filter(|w| !w.is_empty())
            .skip(1)
            .filter(|w| YEAR.is_match(w))
            .map(str::to_string)
            .collect();
        let groups: Vec<&str> = PARENS
            .find_iter(&cleaned)
            .map(|m| m.as_str().trim().trim_matches(['(', ')']).trim())
            .collect();
        let part_of = |group: &str| label_at_start(group).map(|(part, _)| part);
        let words = groups
            .iter()
            .filter(|group| part_of(group).is_none() && !EPISODES_IN_BRACKET.is_match(group))
            .map(|group| words_of(group).collect::<Vec<_>>())
            // `(1080p)`, `(01-12)` and `(Eng Sub)` say nothing of the show
            .filter(|group| {
                let is_word =
                    |w: &&str| w.contains(char::is_alphabetic) && !is_release_word(w, true);
                !group.iter().any(|w| opens_release_tail(w)) && group.iter().any(is_word)
            })
            .flatten()
            .filter(|w| !YEAR.is_match(w))
            .map(str::to_lowercase)
            .collect();
        Told {
            years,
            words,
            part: groups.iter().find_map(|group| part_of(group)),
        }
    }
}

/// Whether nothing but the release's own words is left of a name. Some of them are plain
/// words (`Extended`, `Dual`), which count only before a resolution, a source or a codec.
fn is_release_tail(rest: &str) -> bool {
    // Not the bracket a title's own year ended in
    let words = || words_of(rest).filter(|w| w.contains(char::is_alphanumeric));
    let has_tail = words().any(opens_release_tail);
    words()
        .take_while(|w| !opens_release_tail(w))
        .all(|w| is_release_word(w, has_tail))
}

/// Plain words a release has beside those of `follows_release_year`.
const IN_TAIL: [&str; 9] = [
    "dvd",
    "dub",
    "dubs",
    "sub",
    "subs",
    "uncensored",
    "ep",
    "eps",
    "episodes",
];

fn is_release_word(word: &str, in_tail: bool) -> bool {
    word.split('-').all(|w| {
        w.is_empty()
            || ["bd", "complete", "batch"].contains(&w.to_lowercase().as_str())
            || leads_release_tail(w)
            || (in_tail
                && (follows_release_year(w) || IN_TAIL.contains(&w.to_lowercase().as_str())))
    })
}

/// Whether a file's name says it is a film (`Show Movie 1.mkv`), read after the title of the
/// show it is in.
pub(crate) fn names_a_film(file_name: &str, show: &str) -> bool {
    let cleaned = clean_folder_title(file_name);
    let title = [title_key(&folder_title(show))];
    FILM.is_match(after_title(&cleaned, &title).unwrap_or(&cleaned))
}

/// What a name says after one of these titles, given by their keys, at its start.
fn after_title<'a>(name: &'a str, titles: &[String]) -> Option<&'a str> {
    let mut key = String::new();
    let mut rest = None;
    for (i, c) in name.char_indices() {
        key.extend(c.to_lowercase().filter(|c| c.is_alphanumeric()));
        let after = &name[i + c.len_utf8()..];
        if c.is_alphanumeric() && !after.starts_with(char::is_alphanumeric) && titles.contains(&key)
        {
            rest = Some(after);
        }
    }
    rest
}

/// The part a name's first words are the label of, and what comes after them. None for a
/// season cut in two (`Season 1 Part 2`).
fn label_at_start(name: &str) -> Option<(Part, &str)> {
    let name = name.trim_start_matches(|c: char| !c.is_alphanumeric());
    if let Some(m) = SEASON_AT_START.captures(name) {
        let n = m.iter().skip(1).flatten().next()?.as_str().parse().ok()?;
        let rest = &name[m[0].len()..];
        if LATER_PART.is_match(rest) {
            return None;
        }
        return match only_beside(rest) {
            Some(part) => Some((part?, "")),
            None => Some((Part::of_season(n), rest)),
        };
    }
    if let Some(m) = OVA.find(name).filter(|m| m.start() == 0) {
        let rest = &name[m.end()..];
        let part = rest
            .trim_start()
            .strip_prefix(['+', '&'])
            .and_then(ova_season)
            .map_or(Part::Ova, Part::of_season);
        return Some((part, rest));
    }
    let m = SPECIAL
        .find(name)
        .filter(|m| m.start() == 0 && !EDITION.is_match(&name[m.end()..]))?;
    Some((Part::Special, &name[m.end()..]))
}

/// What a folder holds of a season in place of its episodes, by the name after the season:
/// `S01 OVA`, `S01 NCOP`. What is added to them (`S01+OVA`, `S01 (OVA included)`) does not
/// count. The inner None is for what is no part of its own.
fn only_beside(rest: &str) -> Option<Option<Part>> {
    let m = BESIDE_EPISODES.captures_iter(rest).find(|m| {
        let (start, end) = m.get(0).map_or((0, 0), |m| (m.start(), m.end()));
        let (before, after) = (rest[..start].trim_end(), &rest[end..]);
        let word = before.rsplit(|c: char| !c.is_alphanumeric()).next();
        let adds = ["and", "with", "plus", "incl", "including"];
        !before.ends_with(['+', '&', ','])
            && !before.to_lowercase().ends_with("incl.")
            && !word.is_some_and(|w| adds.contains(&w.to_lowercase().as_str()))
            && !INCLUDED.is_match(after)
            && !(m.get(2).is_some() && EDITION.is_match(after))
    })?;
    Some(if m.get(1).is_some() {
        Some(Part::Ova)
    } else {
        m.get(2).map(|_| Part::Special)
    })
}

/// Whether a folder is named for one episode, as a torrent of one brings it.
pub fn names_one_episode(folder_name: &str) -> bool {
    ONE_EPISODE.is_match(folder_name)
}

/// Whether nothing but a label is left of a folder's name, or the show's own title.
fn is_bare_label(folder_name: &str, show: &str) -> bool {
    let cleaned = clean_folder_title(folder_name);
    if EXTRAS_FOLDER.is_match(&cleaned) {
        return true;
    }
    if classify_subfolder_label(folder_name).is_none() {
        return false;
    }
    let rest = [&*OVA, &*SPECIAL, &*ORDINAL_SEASON]
        .into_iter()
        .chain(SEASON_PATTERNS.iter())
        .fold(cleaned, |s, re| re.replace_all(&s, " ").into_owned());
    let rest = title_key(&rest);
    rest.is_empty() || rest == show
}

fn ova_season(cleaned: &str) -> Option<u32> {
    ORDINAL_SEASON
        .captures(cleaned)
        .and_then(|m| m[1].parse().ok())
        .or_else(|| extract_season_number(cleaned))
}

/// The byte range of `needle` in `haystack`, matched case-insensitively.
/// Walks `haystack` a character at a time and compares the lowercase of a
/// same-char-count window against the lowercase needle, so the returned
/// range always falls on `haystack`'s own char boundaries: a naive
/// `haystack.to_lowercase().find(&needle.to_lowercase())` instead returns a
/// byte offset into the LOWERCASED string, which drifts from the original
/// the moment a character's lowercase form has a different UTF-8 length
/// (`İ` lowercases to two chars, `ẞ` to a shorter one), producing an offset
/// that can split a multi-byte character or run past the string's end.
fn find_case_insensitive(haystack: &str, needle: &str) -> Option<std::ops::Range<usize>> {
    let needle_lower = needle.to_lowercase();
    let needle_chars = needle.chars().count();
    if needle_chars == 0 {
        return None;
    }
    let positions: Vec<usize> = haystack.char_indices().map(|(i, _)| i).collect();
    let total_chars = positions.len();
    if needle_chars > total_chars {
        return None;
    }
    for start in 0..=(total_chars - needle_chars) {
        let start_byte = positions[start];
        let end_byte = positions
            .get(start + needle_chars)
            .copied()
            .unwrap_or(haystack.len());
        if haystack[start_byte..end_byte].to_lowercase() == needle_lower {
            return Some(start_byte..end_byte);
        }
    }
    None
}

/// A wrapper's subfolder named from the wrapper, which the user named and
/// which is treated as canonical.
pub fn derive_subfolder_series_name(
    subfolder_name: &str,
    wrapper_name: &str,
) -> (String, Option<u32>) {
    let cleaned_sub = clean_folder_title(subfolder_name);
    let wrapper = wrapper_name.trim();
    if let Some(range) = find_case_insensitive(&cleaned_sub, wrapper) {
        let suffix = cleaned_sub.get(range.end..).unwrap_or("").trim();
        if suffix.is_empty() {
            return (wrapper.to_string(), None);
        }
        if let Some(m) = PURE_NUMBER.captures(suffix) {
            let n: u32 = m[1].parse().unwrap_or(0);
            return (format!("{wrapper} {n}"), Some(n));
        }
        return (format!("{wrapper} {suffix}"), None);
    }
    match classify_subfolder_label(subfolder_name) {
        Some(SubfolderLabel::Season(n)) if n <= 1 => (wrapper.to_string(), Some(n)),
        Some(SubfolderLabel::Season(n)) => (format!("{wrapper} Season {n}"), Some(n)),
        Some(SubfolderLabel::Ova) => match ova_season(&cleaned_sub) {
            // A later season's OVAs search apart from the first run's.
            Some(n) if n >= 2 => (format!("{wrapper} Season {n} OVA"), None),
            _ => (format!("{wrapper} OVA"), None),
        },
        Some(SubfolderLabel::Special) => (format!("{wrapper} Specials"), None),
        None => (
            if cleaned_sub.is_empty() {
                wrapper.to_string()
            } else {
                cleaned_sub
            },
            None,
        ),
    }
}

/// Extension, brackets and parentheses gone, dots and underscores to spaces, and
/// the release tail (`1080p NF WEB-DL H 264-GRP`) cut off. A name that separates
/// its words with dots puts the release year right before the tail, so the title
/// ends at the last year with nothing but release tags after it:
/// `Some.Film.2049.2017.PROPER.1080p` is "Some Film 2049". Any other `.YYYY.` is
/// dropped where it stands, and the words after it stay. The first word is the
/// title's whatever it is, so a name is never left empty.
pub fn clean_movie_title(file_name: &str) -> String {
    without_release_tail(&strip_brackets_and_ext(file_name))
}

/// The same for a folder, which has no extension: `Dr. Stone` is all title.
fn folder_title(name: &str) -> String {
    without_release_tail(&clean_folder_title(name))
}

fn without_release_tail(s: &str) -> String {
    let dotted = !s.contains(' ');
    let s = PARENS.replace_all(s, " ");
    let s = SPLIT_CODEC.replace_all(&s, "H$1");
    let mut words = before_tail(&s);
    let has_tail = words.len() < words_of(&s).count();
    let year = words
        .iter()
        .rposition(|w| YEAR.is_match(w))
        .filter(|&i| i > 0 && dotted && has_tail)
        .filter(|&i| words[i + 1..].iter().all(|w| follows_release_year(w)));
    let undated = DOT_YEAR.replace_all(&s, " ");
    if let Some(year) = year {
        words.truncate(year);
    } else {
        words = before_tail(&undated);
        while has_tail && words.len() > 1 && words.last().is_some_and(|w| leads_release_tail(w)) {
            words.pop();
        }
    }
    words.join(" ").trim_end_matches([' ', '-']).to_string()
}

fn words_of(name: &str) -> impl Iterator<Item = &str> {
    name.split(|c: char| c.is_whitespace() || c == '.' || c == '_')
        .filter(|w| !w.is_empty())
}

/// A film name's words up to its release tail, the first one whatever it is.
fn before_tail(name: &str) -> Vec<&str> {
    words_of(name)
        .enumerate()
        .take_while(|(i, w)| *i == 0 || !opens_release_tail(w))
        .map(|(_, w)| w)
        .collect()
}

/// A release's `Sample/` folder, a clip of the episode beside it.
fn is_sample_dir(name: &str) -> bool {
    matches!(name.to_lowercase().as_str(), "sample" | "samples")
}

/// `Show.S01E11-sample.mkv`: a clip a release ships beside the episode.
fn is_sample_video(name: &str) -> bool {
    let lower = name.to_lowercase();
    let stem = lower.rsplit_once('.').map_or(lower.as_str(), |(s, _)| s);
    ["-sample", ".sample", "_sample"]
        .iter()
        .any(|tail| stem.len() > tail.len() && stem.ends_with(tail))
}

#[derive(Default)]
struct Listing {
    dirs: Vec<PathBuf>,
    videos: Vec<PathBuf>,
    subtitles: Vec<String>,
    /// The drive failed before it named anything.
    nothing: bool,
}

/// Whether a read failed because of the drive or the server, as when it is
/// pulled, and not because of what is there.
fn drive_failed(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound, PermissionDenied};
    // Links in a loop have no stable `ErrorKind`.
    let looped = if cfg!(windows) {
        1921
    } else if cfg!(target_vendor = "apple") {
        62
    } else {
        40
    };
    !matches!(e.kind(), NotFound | PermissionDenied | NotADirectory)
        && e.raw_os_error() != Some(looped)
}

/// The same for what is at `path`: autofs says "not there" of a drive or a share it
/// could not mount. `automounts` is read the first time it is asked for.
fn did_not_give(path: &Path, e: &io::Error, automounts: &OnceCell<Vec<PathBuf>>) -> bool {
    if drive_failed(e) {
        return true;
    }
    let automounts = || automounts.get_or_init(mounts::automounts);
    if e.kind() != io::ErrorKind::NotFound || automounts().is_empty() {
        return false;
    }
    let real = path.parent().and_then(|dir| dir.canonicalize().ok());
    let real = real.zip(path.file_name()).map(|(dir, name)| dir.join(name));
    real.is_some_and(|real| automounts().contains(&real))
}

/// What is in a folder, without what is in `skip`. Whether the drive did not give
/// something is for `failed` to say, and a file it named without giving the rest is
/// still the video its name says.
fn list(
    dir: &Path,
    skip: &HashSet<PathBuf>,
    mut failed: impl FnMut(&Path, &io::Error) -> bool,
) -> Listing {
    let mut out = Listing::default();
    let mut entries: Vec<PathBuf> = Vec::new();
    let read = fs::read_dir(dir).and_then(|all| {
        for entry in all {
            entries.push(entry?.path());
        }
        Ok(())
    });
    if read.is_err_and(|e| failed(dir, &e)) {
        out.nothing = entries.is_empty();
    }
    entries.sort();
    for p in entries {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if is_ignored_name(&name) || skip.contains(&p) {
            continue;
        }
        let meta = match fs::metadata(&p) {
            Ok(meta) => meta,
            Err(e) => {
                if failed(&p, &e) && is_video(&name) && !is_sample_video(&name) {
                    out.videos.push(p);
                }
                continue;
            }
        };
        if meta.is_dir() {
            if !is_sample_dir(&name) {
                out.dirs.push(p);
            }
        } else if meta.is_file() && is_video(&name) {
            if !is_sample_video(&name) {
                out.videos.push(p);
            }
        } else if meta.is_file() && is_subtitle(&name) {
            out.subtitles.push(p.to_string_lossy().into_owned());
        }
    }
    out
}

/// A path's canonical form, symlinks and `..` resolved; the path itself when
/// canonicalisation fails (gone, a permission error), so a transient error
/// never hides a directory rather than merely failing to dedupe it.
fn canonical_path(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// One walk's memo. `listings` maps a literal path to the `Listing` already
/// read from it, so `classify_folder`'s shallow lookahead into a subfolder,
/// `collect`'s own listing of it moments later and a film's revisit of its
/// parent for sidecars all land on the same entry: a directory is only ever
/// read off disk once per walk.
///
/// `visited` is every directory's canonical identity, recorded the moment it
/// is accepted into some `Listing.dirs`. `list` drops a directory whose
/// canonical form is already in the set from the `dirs` it returns, before
/// anything classifies or recurses into it, so a `link -> ..` loop (ordinary
/// on a media share) can never regrow itself into the tree: the loop's
/// target is always an ancestor that was entered first, so the second sight
/// of it is filtered out at the source, and every consumer of `Listing.dirs`
/// (`has_videos_shallow`, `classify_folder`, `collect`, `collect_videos_in_subtree`)
/// sees a tree with no cycle to overflow the stack on.
struct WalkState {
    listings: HashMap<PathBuf, Rc<Listing>>,
    visited: HashSet<PathBuf>,
    /// The paths below it that the drive did not give.
    unread: Vec<String>,
    automounts: OnceCell<Vec<PathBuf>>,
    /// Folders not to look in, and every file on record in the source. A folder
    /// is read by what is beside it, so what is on record in one of these is
    /// taken to be there still, and so is what a folder that failed did not name.
    alone: Vec<String>,
    known: Vec<String>,
    /// Folders that failed, and then so did one below them: a server that is down
    /// takes seconds to say so each time, so the rest of them is not asked for.
    silent: Vec<String>,
    /// Folders that failed after they had named something.
    partly: HashSet<String>,
    /// The files on record that were taken to be there so far.
    unsure: HashSet<String>,
    /// A video read as if it were there already ([`scan_with`]).
    planned: Option<PathBuf>,
}

impl WalkState {
    fn new(root: &Path) -> Self {
        let mut visited = HashSet::new();
        visited.insert(canonical_path(root));
        Self {
            listings: HashMap::new(),
            visited,
            unread: Vec::new(),
            automounts: OnceCell::new(),
            alone: Vec::new(),
            known: Vec::new(),
            silent: Vec::new(),
            partly: HashSet::new(),
            unsure: HashSet::new(),
            planned: None,
        }
    }

    /// The files on record at or below `dir` that its listing does not answer for,
    /// `failed` being what failed in it.
    fn not_given(&mut self, dir: &str, listing: &Listing, failed: &[String]) -> Vec<String> {
        self.unsure.retain(|file| !under(file, dir));
        if failed.is_empty() {
            return Vec::new();
        }
        let named: HashSet<&Path> = listing.videos.iter().map(PathBuf::as_path).collect();
        let not_given = |file: &&String| {
            under(file, dir)
                && failed.iter().any(|f| under(file, f))
                && (!named.contains(Path::new(file)) || failed.contains(file))
        };
        let files: Vec<String> = self.known.iter().filter(not_given).cloned().collect();
        self.unsure.extend(files.iter().cloned());
        files
    }

    fn list(&mut self, dir: &Path) -> Rc<Listing> {
        if let Some(l) = self.listings.get(dir) {
            return Rc::clone(l);
        }
        let text = dir.to_string_lossy();
        let before = self.unread.len();
        let left = |s: &Self| s.alone.iter().chain(&s.silent).any(|a| under(&text, a));
        let mut raw = if left(self) {
            Listing::default()
        } else {
            let (unread, automounts) = (&mut self.unread, &self.automounts);
            list(dir, &HashSet::new(), |at, e| {
                let failed = did_not_give(at, e, automounts);
                if failed {
                    unread.push(at.to_string_lossy().into_owned());
                }
                failed
            })
        };
        if raw.nothing {
            let above = self.unread[..before].iter();
            let mut above = above.filter(|a| under(&text, a) && !self.partly.contains(*a));
            if let Some(above) = above.next().cloned() {
                self.silent.push(above);
            }
        } else if self.unread[before..].iter().any(|u| *u == text) {
            self.partly.insert(text.to_string());
        }
        // Only what failed here: a folder below one that failed answers for itself.
        let alone = self.alone.iter().chain(&self.silent);
        let alone = alone.filter(|a| under(&text, a) || under(a, &text));
        let failed: Vec<String> = self.unread[before..].iter().chain(alone).cloned().collect();
        let on_record = self.not_given(&text, &raw, &failed);
        let on_record = on_record.iter().map(Path::new);
        for rest in self.planned.as_deref().into_iter().chain(on_record) {
            let Ok(rest) = rest.strip_prefix(dir) else {
                continue;
            };
            let Some(name) = rest.iter().next() else {
                continue;
            };
            let next = dir.join(name);
            let into = if rest.components().count() == 1 {
                &mut raw.videos
            } else {
                &mut raw.dirs
            };
            if !into.contains(&next) {
                into.push(next);
                into.sort();
            }
        }
        let mut dirs = Vec::with_capacity(raw.dirs.len());
        for d in raw.dirs {
            let real = if left(self) {
                d.clone()
            } else {
                fs::canonicalize(&d).unwrap_or_else(|e| {
                    if raw.nothing && drive_failed(&e) {
                        self.silent.push(text.to_string());
                    }
                    d.clone()
                })
            };
            if self.visited.insert(real) {
                dirs.push(d);
            }
        }
        let l = Rc::new(Listing {
            dirs,
            videos: raw.videos,
            subtitles: raw.subtitles,
            nothing: raw.nothing,
        });
        self.listings.insert(dir.to_path_buf(), Rc::clone(&l));
        l
    }
}

/// True when `dir` holds a video directly or one level down.
fn has_videos_shallow(state: &mut WalkState, dir: &Path) -> bool {
    let l = state.list(dir);
    if !l.videos.is_empty() {
        return true;
    }
    l.dirs.iter().any(|d| !state.list(d).videos.is_empty())
}

fn has_loose_videos(state: &mut WalkState, dir: &Path) -> bool {
    !state.list(dir).videos.is_empty()
}

enum Shape {
    Series,
    Wrapper(Vec<PathBuf>),
    Passthrough(PathBuf),
}

/// The show a torrent's folder around one episode belongs to, as a key:
/// `Show.S01E11.1080p-GRP/` holding that one video and nothing else that
/// plays. A show's folder fills with these when
/// single-episode torrents each bring their own folder, and they are
/// episodes of it, never shows of their own.
fn episode_folder_show(state: &mut WalkState, dir: &Path) -> Option<String> {
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let title = ONE_EPISODE.captures(&name)?.get(1)?.as_str();
    let key = title_key(&BRACKETS.replace_all(title, " "));
    let l = state.list(dir);
    let only_one = l.videos.len() == 1 && !l.dirs.iter().any(|d| has_videos_shallow(state, d));
    only_one.then_some(key)
}

/// A folder a show keeps beside its episodes: `Season 1`, `Specials`, `OVA`
/// or `Extras`, bare or after the show's own title. A later season, or a
/// label after some other title, is not one.
fn is_companion_folder(dir: &Path, show: &str) -> bool {
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let later = matches!(
        classify_subfolder_label(&name),
        Some(SubfolderLabel::Season(n)) if n > 1
    );
    is_bare_label(&name, show) && (!later || EXTRAS_FOLDER.is_match(&clean_folder_title(&name)))
}

/// A folder that holds one part of a show rather than the show itself:
/// Specials, OVA, Extras or a second or later season.
/// An episode folder is never one, whatever its title says ("Special A - 05").
pub(crate) fn is_side_folder(name: &str) -> bool {
    !ONE_EPISODE.is_match(name)
        && (EXTRAS_FOLDER.is_match(&clean_folder_title(name))
            || match classify_subfolder_label(name) {
                Some(SubfolderLabel::Season(n)) => n >= 2,
                Some(SubfolderLabel::Ova | SubfolderLabel::Special) => true,
                None => false,
            })
}

/// At least one video-bearing subfolder is an episode folder, every other
/// one an episode folder of the same show or a folder it keeps beside them.
fn episode_folders_of_one_show(state: &mut WalkState, dirs: &[PathBuf]) -> bool {
    let mut show: Option<String> = None;
    let mut others: Vec<&PathBuf> = Vec::new();
    for d in dirs {
        match (episode_folder_show(state, d), &show) {
            (None, _) => others.push(d),
            (Some(k), Some(s)) if &k != s => return false,
            (Some(k), _) => show = Some(k),
        }
    }
    show.is_some_and(|show| others.iter().all(|d| is_companion_folder(d, &show)))
}

fn classify_folder(state: &mut WalkState, loose_videos: usize, dirs: &[PathBuf]) -> Shape {
    let video_bearing: Vec<PathBuf> = dirs
        .iter()
        .filter(|d| has_videos_shallow(state, d))
        .cloned()
        .collect();
    // Episodes loose in the folder make it the show itself: a pack or a
    // season folder saved in beside them belongs to it, and reading the
    // folder as a wrapper would turn every loose episode into a film
    if episode_folders_of_one_show(state, &video_bearing) || loose_videos >= 2 {
        return Shape::Series;
    }
    if video_bearing.len() >= 2 {
        return Shape::Wrapper(video_bearing);
    }
    if !video_bearing.is_empty() && loose_videos >= 1 {
        return Shape::Wrapper(video_bearing);
    }
    if video_bearing.len() == 1 && loose_videos == 0 && !has_loose_videos(state, &video_bearing[0])
    {
        return Shape::Passthrough(video_bearing[0].clone());
    }
    Shape::Series
}

fn file_meta(p: &Path) -> (u64, i64) {
    fs::metadata(p)
        .map(|m| {
            (
                m.len(),
                m.modified()
                    .ok()
                    .map(anibeam_foundation::time::to_secs)
                    .unwrap_or(0),
            )
        })
        .unwrap_or((0, 0))
}

fn scanned_file(
    state: &WalkState,
    p: &Path,
    folder_season: Option<u32>,
    subtitles: &[String],
) -> ScannedFile {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut classified = classify(&name);
    if classified.season.is_none() {
        classified.season = folder_season;
    }
    // A file in an Extras folder is an extra even when its name says nothing, so it
    // never reads as episode 1.
    let in_extras = p
        .parent()
        .and_then(|d| d.file_name())
        .is_some_and(|d| EXTRAS_FOLDER.is_match(&clean_folder_title(&d.to_string_lossy())));
    if in_extras && classified.extra.is_none() {
        classified.extra = Some(ExtraKind::Other);
        classified.number = 0.0;
    }
    let label = match classified.extra {
        Some(kind) => extra_label(
            kind,
            classified.extra_index,
            classified.extra_variant.as_deref(),
            classified.raw_label.as_deref(),
        ),
        None => clean_episode_title(&name),
    };
    let path = p.to_string_lossy().into_owned();
    // The record has them for one that was taken to be there.
    let (size, mtime) = if state.unsure.contains(&path) {
        (0, 0)
    } else {
        file_meta(p)
    };
    ScannedFile {
        path,
        size,
        mtime,
        episode_key: episode_key(&classified, &name),
        classified,
        label,
        sidecars: match_sidecars(p, subtitles),
    }
}

/// One video as a series of its own. `in_movies` says it sits in a Movies folder,
/// so it is a real film; a loose video at the source root or beside a wrapper's
/// subfolders may as well be an episode dropped there.
fn film(state: &mut WalkState, p: &Path, use_folder_title: bool, in_movies: bool) -> ScannedSeries {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder = p
        .parent()
        .and_then(|d| d.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let title = if use_folder_title {
        clean_movie_title(&folder)
    } else {
        clean_movie_title(&name)
    };
    let listing = p.parent().map(|d| state.list(d));
    let subtitles: &[String] = listing
        .as_deref()
        .map(|l| l.subtitles.as_slice())
        .unwrap_or(&[]);
    let mut f = scanned_file(state, p, None, subtitles);
    f.classified.season = None;
    // A film in a Movies folder is its one file, so a number its name happens to
    // carry is no episode of it: it reads as episode 1, the way a film record reads
    // the one file in a show's folder (#1479, #1655). A loose video elsewhere keeps
    // its number, since `[Group] Show - 05.mkv` dropped at the root is episode 5.
    // An extra its name says it is stays one, and the key stays the name, so its
    // history never moves.
    if in_movies && f.classified.extra.is_none() {
        f.classified.number = 1.0;
    }
    f.episode_key = name;
    ScannedSeries {
        kind: SeriesKind::Movie,
        path: p.to_string_lossy().into_owned(),
        name: title,
        season_hint: None,
        files: vec![f],
    }
}

/// Every video under `root`, the folder's season hint passing to the files
/// beneath it, a `Season 2` subfolder overriding it. `WalkState.list` has
/// already dropped any subdirectory whose canonical form was seen before, so
/// this recursion always terminates even on a symlink loop back to an
/// ancestor.
fn collect_videos_in_subtree(
    state: &mut WalkState,
    root: &Path,
    inherited: Option<u32>,
) -> Vec<ScannedFile> {
    fn visit(
        state: &mut WalkState,
        dir: &Path,
        parent_season: Option<u32>,
        out: &mut Vec<ScannedFile>,
        seen: &mut HashSet<String>,
    ) {
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let season_here = extract_season_number(&name).or(parent_season);
        let l = state.list(dir);
        for v in &l.videos {
            let f = scanned_file(state, v, season_here, &l.subtitles);
            if seen.insert(f.path.clone()) {
                out.push(f);
            }
        }
        for d in &l.dirs {
            visit(state, d, season_here, out, seen);
        }
    }
    let mut out = Vec::new();
    visit(state, root, inherited, &mut out, &mut HashSet::new());
    out
}

#[derive(Clone)]
struct Context {
    name: String,
    season_hint: Option<u32>,
}

fn collect(
    state: &mut WalkState,
    folder: &Path,
    results: &mut Vec<ScannedSeries>,
    is_root: bool,
    in_movies: bool,
    wrapper: Option<Context>,
    passthrough: Option<Context>,
) {
    let folder_name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let is_movies_container = is_movies_folder_name(&folder_name);
    let movies = in_movies || is_movies_container;
    let l = state.list(folder);

    if is_root {
        for v in &l.videos {
            results.push(film(state, v, false, movies));
        }
        for d in &l.dirs {
            collect(state, d, results, false, movies, None, None);
        }
        return;
    }
    if movies {
        let use_folder = !is_movies_container && l.videos.len() == 1 && l.dirs.is_empty();
        for v in &l.videos {
            results.push(film(state, v, use_folder, true));
        }
        for d in &l.dirs {
            collect(state, d, results, false, true, None, None);
        }
        return;
    }
    let canonical = passthrough
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| folder_name.clone());
    match classify_folder(state, l.videos.len(), &l.dirs) {
        Shape::Passthrough(sub) => {
            let hint = passthrough
                .as_ref()
                .and_then(|p| p.season_hint)
                .or_else(|| extract_season_number(&folder_name));
            collect(
                state,
                &sub,
                results,
                false,
                false,
                None,
                Some(Context {
                    name: canonical,
                    season_hint: hint,
                }),
            );
        }
        Shape::Wrapper(subs) => {
            for v in &l.videos {
                results.push(film(state, v, false, false));
            }
            for sub in subs {
                let sub_name = sub
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let (name, season_hint) = derive_subfolder_series_name(&sub_name, &canonical);
                collect(
                    state,
                    &sub,
                    results,
                    false,
                    false,
                    Some(Context { name, season_hint }),
                    None,
                );
            }
        }
        Shape::Series => {
            let context = wrapper.or(passthrough);
            let season = extract_season_number(&folder_name)
                .or_else(|| context.as_ref().and_then(|c| c.season_hint));
            let mut files = collect_videos_in_subtree(state, folder, season);
            // A film saved beside numbered episodes (`Show - Movie.mkv` in a season
            // pack) names no episode, so it is a film of its own rather than another
            // copy of episode 1 (#1768). A folder where nothing names a number keeps
            // every file, since there no number tells an episode from a film.
            let unnumbered = |f: &ScannedFile| {
                f.classified.extra.is_none()
                    && !names_a_number(
                        &Path::new(&f.path)
                            .file_name()
                            .map(|n| n.to_string_lossy())
                            .unwrap_or_default(),
                    )
            };
            if files
                .iter()
                .any(|f| f.classified.extra.is_none() && !unnumbered(f))
            {
                let (films, episodes): (Vec<_>, Vec<_>) = files.into_iter().partition(unnumbered);
                files = episodes;
                for f in films {
                    results.push(film(state, Path::new(&f.path), false, false));
                }
            }
            if files.is_empty() {
                return;
            }
            files.sort_by(|a, b| {
                let sa = a.classified.season.unwrap_or(0);
                let sb = b.classified.season.unwrap_or(0);
                sa.cmp(&sb)
                    .then(
                        a.classified
                            .number
                            .partial_cmp(&b.classified.number)
                            .unwrap_or(std::cmp::Ordering::Equal),
                    )
                    .then(a.path.cmp(&b.path))
            });
            let name = context
                .map(|c| c.name)
                .unwrap_or_else(|| folder_name.trim().to_string());
            results.push(ScannedSeries {
                kind: SeriesKind::Show,
                path: folder.to_string_lossy().into_owned(),
                name,
                season_hint: season,
                files,
            });
        }
    }
}

/// The walk of one source. Blocking; the scan job runs it on a blocking thread.
///
/// The root's own listing is read here rather than left to `list`, which
/// treats a directory it cannot read as a directory with nothing in it.
/// That reading is right for a folder deep inside a library and wrong for
/// the root: a mount point whose drive is gone is still a directory, and an
/// empty answer from one would mark every series under it missing.
pub fn scan_source(root: &Path) -> Result<Vec<ScannedSeries>, CoreError> {
    scan_with(root, None)
}

/// What the scan job makes of a source.
pub(crate) struct Walked {
    pub series: Vec<ScannedSeries>,
    /// Folders and files the drive or the server failed to give. What is in
    /// them is not known, which is not the same as gone.
    pub unread: Vec<String>,
    /// Those, the folders that were left alone, and each file on record that is in
    /// `series` for that alone, or in none and still not known to be gone.
    pub unknown: Vec<String>,
    /// Another folder was at the root by the end, as when a drive is unmounted
    /// under the walk: some of this is from one and some from the other.
    pub swapped: bool,
}

/// [`scan_source`], and how far to trust it. `known` is every file on record in
/// the source, and `alone` the folders in it that are not looked in.
pub(crate) fn read_source(
    root: &Path,
    known: Vec<String>,
    alone: Vec<String>,
) -> Result<Walked, CoreError> {
    let before = folder_id(root);
    // The folder itself failed, which is a thing to ask for again as well.
    if let Err(e) = fs::read_dir(root)
        && drive_failed(&e)
    {
        let unread = vec![root.to_string_lossy().into_owned()];
        return Ok(Walked {
            series: Vec::new(),
            unknown: unread.iter().cloned().chain(known).collect(),
            unread,
            swapped: false,
        });
    }
    let mut state = WalkState::new(root);
    (state.known, state.alone) = (known, alone);
    let series = scan(root, &mut state)?;
    let mut unknown = state.unread.clone();
    unknown.extend(state.alone);
    unknown.extend(state.unsure);
    Ok(Walked {
        series,
        unread: state.unread,
        unknown,
        swapped: folder_id(root) != before,
    })
}

/// Whether a walk of `root` that leaves the folders `alone` would find a video it can
/// look at, or get to the end without a failure.
pub(crate) fn gives_a_video(root: &Path, alone: Vec<String>) -> bool {
    if fs::read_dir(root).is_err() {
        return false;
    }
    let mut state = WalkState::new(root);
    state.alone = alone;
    let mut next = vec![root.to_path_buf()];
    while let Some(dir) = next.pop() {
        let here = state.list(&dir);
        let failed = |v: &PathBuf| state.unread.iter().any(|u| Path::new(u) == v);
        if here.videos.iter().any(|v| !failed(v)) {
            return true;
        }
        next.extend(here.dirs.iter().cloned());
    }
    state.unread.is_empty()
}

/// What tells a folder from another one put at its path.
#[cfg(unix)]
fn folder_id(dir: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(dir).ok().map(|m| (m.dev(), m.ino()))
}

#[cfg(not(unix))]
fn folder_id(dir: &Path) -> Option<()> {
    dir.is_dir().then_some(())
}

/// The walk of one source as it would be with the video `planned` in it: what a file about
/// to land there would be read as, and what it would make of the folders around it.
pub fn scan_with(root: &Path, planned: Option<&Path>) -> Result<Vec<ScannedSeries>, CoreError> {
    let mut state = WalkState::new(root);
    state.planned = planned.map(Path::to_path_buf);
    scan(root, &mut state)
}

fn scan(root: &Path, state: &mut WalkState) -> Result<Vec<ScannedSeries>, CoreError> {
    let meta = fs::metadata(root).map_err(|e| CoreError::io_at(root.to_string_lossy(), e))?;
    if !meta.is_dir() {
        return Err(CoreError::Io {
            path: Some(root.to_string_lossy().into_owned()),
            message: "not a directory".into(),
        });
    }
    fs::read_dir(root).map_err(|e| CoreError::io_at(root.to_string_lossy(), e))?;
    let mut results = Vec::new();
    collect(state, root, &mut results, true, false, None, None);
    Ok(results)
}

/// The names in a folder, each with something behind it: a link to a drive that
/// is out is not there. One listing, with no look at the files themselves.
pub(crate) fn names(dir: &Path) -> HashSet<std::ffi::OsString> {
    let Ok(entries) = fs::read_dir(dir) else {
        return HashSet::new();
    };
    entries
        .filter_map(|e| e.ok())
        .filter(|e| !e.file_type().is_ok_and(|t| t.is_symlink()) || e.path().exists())
        .map(|e| e.file_name())
        .collect()
}

/// The path, and the size and modified time, of every video the walk would
/// take from a show's folder, or of a film.
pub(crate) fn videos(show: &Path) -> Vec<(String, (u64, i64))> {
    if show.is_file() {
        return vec![(show.to_string_lossy().into_owned(), file_meta(show))];
    }
    collect_videos_in_subtree(&mut WalkState::new(show), show, None)
        .into_iter()
        .map(|f| (f.path, (f.size, f.mtime)))
        .collect()
}

/// Every folder named Movies under the source, never descending into one.
/// `visited` is this call's own canonical-path memo (root registered up
/// front), so a symlink loop back to an ancestor is dropped rather than
/// recursed into forever. What is in `skip` is not looked at.
pub fn find_movie_folders(root: &Path, skip: &HashSet<PathBuf>) -> Vec<String> {
    fn walk(
        dir: &Path,
        skip: &HashSet<PathBuf>,
        found: &mut Vec<String>,
        visited: &mut HashSet<PathBuf>,
    ) {
        for d in list(dir, skip, |_, _| false).dirs {
            if !visited.insert(canonical_path(&d)) {
                continue;
            }
            let name = d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if is_movies_folder_name(&name) {
                found.push(d.to_string_lossy().into_owned());
                continue;
            }
            walk(&d, skip, found, visited);
        }
    }
    let mut found = Vec::new();
    if fs::metadata(root).is_ok_and(|m| m.is_dir()) {
        let mut visited = HashSet::new();
        visited.insert(canonical_path(root));
        walk(root, skip, &mut found, &mut visited);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    #[test]
    fn a_part_of_a_show_is_told_by_the_title_before_its_label() {
        for (folder, part) in [
            ("Season 1", Some(Part::Season(1))),
            ("Show S01 1080p", Some(Part::Season(1))),
            ("[Group] Show - 2nd Season [BD]", Some(Part::Season(2))),
            ("Show OVA", Some(Part::Ova)),
            ("Show S01 Specials", Some(Part::Special)),
            ("Show S01+OVA", Some(Part::Season(1))),
            ("Show.S01E11-GRP", Some(Part::Season(1))),
            ("Show", Some(Part::Season(1))),
            ("[Group] Show (1080p)", Some(Part::Season(1))),
            ("Show S01+Specials", Some(Part::Season(1))),
            ("[Group] Show - 01-12 [1080p]", Some(Part::Season(1))),
            ("[Group] Show - 01-12 (1080p)", Some(Part::Season(1))),
            ("[Group] Show - 05 [1080p]", Some(Part::Season(1))),
            ("S01E05", Some(Part::Season(1))),
            ("Show.2019.S01.1080p.BluRay-GRP", Some(Part::Season(1))),
            ("Show.2019.S01E05.1080p-GRP", Some(Part::Season(1))),
            ("Show (2019) S01 [1080p]", Some(Part::Season(1))),
            ("Show (2019) - 05 [1080p]", None),
            ("Show (2019)", None),
            ("Show.2019.1080p.BluRay-GRP", None),
            ("Show (Movie)", None),
            ("Show (TV) [1080p]", None),
            ("Show (OVA)", Some(Part::Ova)),
            ("Show (Season 2)", Some(Part::Season(2))),
            ("Season 1 OVA", Some(Part::Ova)),
            ("Show S01 OVA", Some(Part::Ova)),
            ("Show OVA + S01", Some(Part::Season(1))),
            ("Season 1 Extras", None),
            ("Season 1 Movie", None),
            ("Show S01 NCOP", None),
            ("Show S01 1080p + NCOP", Some(Part::Season(1))),
            ("Show S01 (with Specials)", Some(Part::Season(1))),
            ("Show S01 Special Edition 1080p", Some(Part::Season(1))),
            ("Show S01 (OVA included)", Some(Part::Season(1))),
            ("Show S01 (incl. OVA)", Some(Part::Season(1))),
            ("Show S01, OVA", Some(Part::Season(1))),
            ("Show S01 (ONA) [1080p]", Some(Part::Season(1))),
            ("Show (Season 1 + OVA)", Some(Part::Season(1))),
            ("[Group] Show (01-12+SP) [BD 1080p]", Some(Part::Season(1))),
            ("Show (01-26 + OVA)", Some(Part::Season(1))),
            ("[Group]_Show_-_01_[1080p]", Some(Part::Season(1))),
            ("Show - 01-02 OVA [BD]", Some(Part::Ova)),
            ("Show E01-E02 Specials", Some(Part::Special)),
            ("Show 2 - 05 [1080p]", None),
            ("Show 2 - 01-12 (1080p)", None),
            ("Show - 01 ~ 12 (1080p)", Some(Part::Season(1))),
            (
                "[Group] Show (01-12) (1080p) [Batch]",
                Some(Part::Season(1)),
            ),
            ("Show (Uncensored)", Some(Part::Season(1))),
            ("Show (Eng Sub)", Some(Part::Season(1))),
            ("Show (DVD)", Some(Part::Season(1))),
            ("Show Season 1 Part 2", None),
            ("Show S01 Part Two", None),
            ("Show S01 2nd Cour [1080p]", None),
            ("Show.S01.Second.Half.1080p", None),
            ("Show Season 1 Part 1", Some(Part::Season(1))),
            ("[Group] Show BD [1080p]", Some(Part::Season(1))),
            ("Show Dual Audio 1080p", Some(Part::Season(1))),
            ("Show (Dual-Audio)", Some(Part::Season(1))),
            ("Show Extended", None),
            ("Show Complete", Some(Part::Season(1))),
            ("Show.COMPLETE.1080p.BluRay-GRP", Some(Part::Season(1))),
            ("Show 1-12 [1080p]", Some(Part::Season(1))),
            ("Show 01~12 (1080p)", Some(Part::Season(1))),
            ("Show.E01-E12.1080p", Some(Part::Season(1))),
            ("Show.Season.2.1080p", Some(Part::Season(2))),
            ("Specials [1080p]", Some(Part::Special)),
            ("Special A", None),
            ("Show 2", None),
            ("Show 2 S01", None),
            ("Show 2019", None),
            ("Showtime S01", None),
            ("Seed", None),
            ("Seed Season 1", None),
            ("Seed.S01E11-GRP", None),
        ] {
            assert_eq!(part_of_show(folder, "Show"), part, "{folder}");
        }
        for (folder, above, part) in [
            ("[Group] Special A (1080p)", "Special A", Part::Season(1)),
            ("Special A S01 1080p", "Special A", Part::Season(1)),
            ("Special A Specials", "Special A", Part::Special),
            ("Show S01", "Show (2019)", Part::Season(1)),
            ("Show (2019) S01", "Show (2019)", Part::Season(1)),
            ("Show S01", "Show 2019", Part::Season(1)),
            (
                "[Group] Show (2019) [1080p]",
                "Show (2019)",
                Part::Season(1),
            ),
            ("[Group] Show (TV) - 01", "Show (TV)", Part::Season(1)),
        ] {
            assert_eq!(part_of_show(folder, above), Some(part), "{folder}");
        }
        assert_eq!(part_of_show("Show (2011) S01", "Show (1999)"), None);
    }

    #[test]
    fn releases_of_one_title_are_told_from_other_shows() {
        for (a, b, same) in [
            ("[A] Moon Garden [720p]", "[B] Moon Garden (BD 1080p)", true),
            ("Moon Garden", "Moon Garden S01 1080p", true),
            ("Moon Garden", "[Group] Moon Garden - 01 [1080p]", true),
            (
                "Moon Garden (1999)",
                "Moon.Garden.1999.1080p.BluRay-GRP",
                true,
            ),
            ("Moon Garden (1999)", "Moon Garden (2011)", false),
            ("Moon Garden (1999)", "Moon Garden (2011) S01", false),
            ("Moon Garden (TV)", "Moon Garden (Movie)", false),
            ("Moon Garden (Season 1)", "Moon Garden (Season 2)", false),
            ("Moon Garden (Season 1)", "Moon Garden (S01) [BD]", true),
            ("Moon Garden (Season 1)", "Moon Garden (Season 01)", true),
            ("Moon Garden", "Moon Garden S02", false),
            ("Moon Garden", "Season 1", false),
            ("Moon Garden", "Quiet Harbor", false),
            ("Moon Garden", "[Group] Moon Garden (01-12) (1080p)", true),
            ("Dr. Moon Moon Wars", "Dr. Moon New World", false),
            ("Moon.Garden", "Moon.Harbor", false),
        ] {
            assert_eq!(is_same_title(a, b), same, "{a}, {b}");
            assert_eq!(is_same_title(b, a), same, "{b}, {a}");
        }
        for (label, apart) in [
            ("(S01) [BD]", false),
            ("(Season 01)", false),
            ("(Season 1 + OVA)", false),
            ("(Season 2)", true),
        ] {
            let other = format!("Moon Garden {label}");
            assert_eq!(
                are_told_apart("Moon Garden (Season 1)", &other),
                apart,
                "{other}"
            );
        }
        for (folder, may) in [
            ("Moon Garden The Complete Series 1080p", true),
            ("Moon Garden TV 1080p", true),
            ("Moon Garden (Netflix)", true),
            ("Moon Garden 2 - 05 [1080p]", false),
            ("Moon Garden II", false),
            ("Moon Garden Final Season", false),
            ("Moon Garden (Movie)", false),
            ("Moon Garden S01 NCOP", false),
            ("Moon Garden S01 Part 2", false),
            ("Moon Garden (2011)", false),
            ("Quiet Harbor", false),
        ] {
            assert_eq!(may_be_of_show(folder, "Moon Garden"), may, "{folder}");
        }
        assert!(names_a_film("Moon Garden Movie 1.mkv", "Moon Garden"));
        assert!(!names_a_film("Movie Garden - 01.mkv", "Movie Garden"));
    }

    #[test]
    fn a_part_of_a_show_is_told_from_a_show_named_like_one() {
        for part in [
            "Season 2",
            "2nd Season",
            "OVA",
            "Specials",
            "Extras",
            "Moon Garden S2",
        ] {
            assert!(is_part_folder(part, "[Group] Moon Garden"), "{part}");
        }
        for show in [
            "Moon Garden",
            "Quiet Harbor OVA",
            "Special A",
            "Quiet Harbor Season 2",
        ] {
            assert!(!is_part_folder(show, "Moon Garden"), "{show}");
        }
        assert_eq!(part_named("2nd Season"), Some(Part::Season(2)));
        assert_eq!(part_named("Season 0"), Some(Part::Special));
        assert_eq!(part_named("Moon Garden"), None);
    }

    #[test]
    fn a_source_gives_a_video_under_any_name_and_in_no_folder_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Renamed");
        fs::create_dir(&show).unwrap();
        fs::write(show.join("Show - 01.mkv"), b"x").unwrap();
        assert!(gives_a_video(tmp.path(), Vec::new()));
        assert!(!gives_a_video(&tmp.path().join("Gone"), Vec::new()));
        // All of it was read, so there is nothing to wait for.
        let alone = vec![show.to_string_lossy().into_owned()];
        assert!(gives_a_video(tmp.path(), alone));
    }

    /// A listing that fails partway: what it named is there, what it did not name
    /// may be, and each folder below answers for itself.
    #[test]
    fn a_folder_that_failed_partway_is_filled_in_from_the_record() {
        let text = |s: &str| s.to_string();
        let mut state = WalkState::new(Path::new("/lib"));
        state.known = [
            "Show/01.mkv",
            "Show/02.mkv",
            "Show/Two/01.mkv",
            "Other/01.mkv",
        ]
        .map(|f| format!("/lib/{f}"))
        .to_vec();
        let given = Listing {
            videos: vec!["/lib/Show/01.mkv".into(), "/lib/Show/03.mkv".into()],
            ..Listing::default()
        };
        let failed = [text("/lib/Show")];
        let mut left = state.not_given("/lib/Show", &given, &failed);
        left.sort();
        assert_eq!(left, ["/lib/Show/02.mkv", "/lib/Show/Two/01.mkv"]);
        // The folder below was listed to its end, without the file.
        assert!(
            state
                .not_given("/lib/Show/Two", &Listing::default(), &[])
                .is_empty()
        );
        assert_eq!(state.unsure, HashSet::from([text("/lib/Show/02.mkv")]));
        // A file that is named and gives nothing else is not known either.
        let failed = [text("/lib/Show/01.mkv")];
        assert_eq!(state.not_given("/lib/Show", &given, &failed), failed);
        assert_eq!(state.unsure, HashSet::from(failed));
    }

    /// A server that is down: every question about it waits, so it gets few of them.
    #[cfg(unix)]
    #[test]
    fn a_folder_that_fails_twice_is_read_from_the_record() {
        let tmp = tempfile::tempdir().unwrap();
        // A name too long to be there fails, and not as one that is not there.
        let nas = tmp.path().join("n".repeat(300));
        let mut state = WalkState::new(tmp.path());
        let text = |p: PathBuf| p.to_string_lossy().into_owned();
        for show in ["One", "Two", "Two/More", "Three"] {
            state.known.push(text(nas.join(show).join("01.mkv")));
        }
        let mut found = Vec::new();
        let mut next = vec![nas.clone()];
        while let Some(dir) = next.pop() {
            let here = state.list(&dir);
            found.extend(here.videos.iter().cloned().map(text));
            next.extend(here.dirs.iter().cloned());
        }
        found.sort();
        let mut known = state.known.clone();
        known.sort();
        assert_eq!(found, known);
        assert_eq!(state.unsure.len(), 4);
        assert_eq!(state.unread, [text(nas.clone())], "asked for once");
        assert_eq!(state.silent, [text(nas)]);
    }

    #[test]
    fn a_file_in_a_folder_left_alone_is_not_looked_at() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("Show").join("Show - 01.mkv");
        touch(&file);
        let text = |p: &Path| p.to_string_lossy().into_owned();
        let alone = vec![text(file.parent().unwrap())];
        let walked = read_source(tmp.path(), vec![text(&file)], alone).unwrap();
        let files = &walked.series[0].files;
        assert_eq!((files.len(), files[0].size), (1, 0));
    }

    /// What is there and leads nowhere is not a drive that failed.
    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_nowhere_is_not_left_unread() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Show");
        fs::create_dir(&show).unwrap();
        fs::write(show.join("Show - 01.mkv"), b"x").unwrap();
        std::os::unix::fs::symlink("loop", show.join("loop")).unwrap();
        std::os::unix::fs::symlink("nowhere", show.join("dead")).unwrap();
        let walked = read_source(tmp.path(), Vec::new(), Vec::new()).unwrap();
        assert_eq!(walked.series.len(), 1);
        assert_eq!(walked.unread, Vec::<String>::new());
        assert!(!walked.swapped);
        let names = names(&show);
        assert!(!names.contains(std::ffi::OsStr::new("dead")));
        assert_eq!(names.len(), 1);
    }

    #[test]
    fn a_planned_file_is_read_as_if_it_were_there() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Moon Garden");
        touch(&show.join("Season 1").join("Moon Garden - 01.mkv"));
        let planned = show.join("Season 2").join("Moon Garden - 01.mkv");
        let paths = |planned| -> Vec<PathBuf> {
            scan_with(tmp.path(), planned)
                .unwrap()
                .into_iter()
                .map(|s| s.path.into())
                .collect()
        };
        assert_eq!(paths(None), std::slice::from_ref(&show));
        assert_eq!(
            paths(Some(&planned)),
            [show.join("Season 1"), show.join("Season 2")]
        );
        assert!(!planned.exists());
        touch(&planned);
        assert_eq!(paths(Some(&planned)), paths(None));
    }

    fn touch(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"x").unwrap();
    }

    #[test]
    fn helpers() {
        assert_eq!(extract_season_number("Season 2"), Some(2));
        assert_eq!(extract_season_number("S01"), Some(1));
        assert_eq!(extract_season_number("86"), None);
        assert_eq!(
            clean_folder_title(
                "[Kumo-Subs] Karakai Jouzu no Takagi-san 2 - 01 ~ 12 [1080p][Multiple Subtitle]"
            ),
            "Karakai Jouzu no Takagi-san 2"
        );
        assert_eq!(clean_folder_title("Show - 01-12 END"), "Show");
        assert_eq!(
            derive_subfolder_series_name(
                "[Kumo-Subs] Karakai Jouzu no Takagi-san 2 - 01 ~ 12 [1080p]",
                "Karakai Jouzu no Takagi-san"
            ),
            ("Karakai Jouzu no Takagi-san 2".to_string(), Some(2))
        );
        assert_eq!(
            derive_subfolder_series_name("[Judas] Kaminomi - S3", "Kami Nomi zo Shiru Sekai"),
            ("Kami Nomi zo Shiru Sekai Season 3".to_string(), Some(3))
        );
        assert_eq!(
            derive_subfolder_series_name("[Judas] Kaminomi - S1", "Kami Nomi zo Shiru Sekai"),
            ("Kami Nomi zo Shiru Sekai".to_string(), Some(1))
        );
        assert_eq!(
            derive_subfolder_series_name("[Judas] Kaminomi - OVAs", "Kami Nomi zo Shiru Sekai"),
            ("Kami Nomi zo Shiru Sekai OVA".to_string(), None)
        );
        assert_eq!(
            derive_subfolder_series_name("Season 2 OVAs", "Seitokai Yakuindomo"),
            ("Seitokai Yakuindomo Season 2 OVA".to_string(), None)
        );
        assert_eq!(
            derive_subfolder_series_name("Season 1 OVAs", "Seitokai Yakuindomo"),
            ("Seitokai Yakuindomo OVA".to_string(), None)
        );
        assert_eq!(
            derive_subfolder_series_name("Specials", "Some Show"),
            ("Some Show Specials".to_string(), None)
        );
        assert_eq!(
            derive_subfolder_series_name("2nd Season", "Some Show"),
            ("Some Show Season 2".to_string(), Some(2))
        );
        assert_eq!(
            clean_movie_title("Perfect.Blue.1997.1080p.BluRay.mkv"),
            "Perfect Blue"
        );
        for (name, title) in [
            ("Some.Film.2026.1080p.NF.WEB-DL.H.264-GRP.mkv", "Some Film"),
            ("Some Film 2160p.mkv", "Some Film"),
            ("Some Film - x264-GRP.mkv", "Some Film"),
            ("The.Spider.Web.1999.1080p.BluRay.mkv", "The Spider Web"),
            ("1080p.mkv", "1080p"),
            ("Some.Film.2049.2017.PROPER.1080p.mkv", "Some Film 2049"),
            ("Some Film 2049 (2017) 1080p.mkv", "Some Film 2049"),
            ("Some.Film.2026.NF.WEB-DL.1080p.mkv", "Some Film"),
            ("Some.Film.2026.H.264-GRP.mkv", "Some Film"),
            ("Some.Film.2026.WEB.H264-GRP.mkv", "Some Film"),
            ("Some.Film.2019.JAPANESE.1080p.BluRay.mkv", "Some Film"),
            ("Some.Film.2026.German.DL.1080p.mkv", "Some Film"),
            ("Some.Film.2026.HDR.DV.2160p.mkv", "Some Film"),
            ("The.Japanese.Film.2019.1080p.mkv", "The Japanese Film"),
            ("THE.SPIDER.WEB.1999.1080p.mkv", "THE SPIDER WEB"),
            ("THE SPIDER WEB 1080p.mkv", "THE SPIDER WEB"),
            ("Some.Film.in.4K.2021.1080p.mkv", "Some Film in 4K"),
            ("Some.Film.8-Bit.2020.1080p.mkv", "Some Film 8-Bit"),
            ("Some.1999.The.Film.1080p.mkv", "Some The Film"),
            ("Some.Show.2020.E05.1080p.mkv", "Some Show E05"),
            ("Some.Show.2020.1x05.1080p.mkv", "Some Show 1x05"),
            ("Some.Film.WEB-DL-GRP.mkv", "Some Film"),
            ("The Spider Web 1080p.mkv", "The Spider Web"),
            ("Some.8-Bit.Film.2020.1080p.mkv", "Some 8-Bit Film"),
            ("Some 4K Film.mkv", "Some 4K Film"),
            ("Some Film UHD BluRay 2160p.mkv", "Some Film"),
            ("Some.Show.2020.S01E05.1080p.WEB-DL.mkv", "Some Show S01E05"),
        ] {
            assert_eq!(clean_movie_title(name), title, "{name}");
        }
        assert_eq!(
            clean_movie_title("Perfect Blue (1997) [Group].mkv"),
            "Perfect Blue"
        );
        assert_eq!(clean_movie_title("Your_Name.2016.mkv"), "Your Name 2016");
        assert!(is_movies_folder_name("MOVIES"));
        assert!(is_video("a.MKV"));
        assert!(!is_video("a.srt"));
        assert!(is_ignored_name(".stfolder"));
        assert!(is_ignored_name("ep01.mkv.part"));
        assert!(is_ignored_name("$RECYCLE.BIN"));
        assert!(is_ignored_name("#recycle"));
        assert!(!is_ignored_name("Recycler"));
        // An episode titled like a special is never a side folder.
        assert!(is_side_folder("Specials"));
        assert!(is_side_folder("Season 2"));
        assert!(!is_side_folder("Special A - 05 [GRP]"));
        assert!(!is_side_folder("Show.S02E05-GRP"));
    }

    #[test]
    fn derive_subfolder_series_name_survives_unicode_case_folding() {
        // İ (U+0130) lowercases to two chars ("i" plus a combining dot), so a
        // naive byte offset computed against the lowercased haystack lands
        // one byte short of "Show" in the original and used to panic slicing
        // mid-character.
        let (name, _) = derive_subfolder_series_name("İShowあ", "Show");
        assert!(!name.is_empty());
        // ẞ (U+1E9E) lowercases to the shorter ß, so the naive offset used to
        // run past the end of the two-byte original and panic out of range.
        let (name, _) = derive_subfolder_series_name("ß", "ẞ");
        assert!(!name.is_empty());
        // KELVIN SIGN (U+212A) lowercases to ASCII "k", three bytes shorter
        // than the original in UTF-8, so the naive offset used to land two
        // bytes early and silently keep "ow" as part of the suffix.
        assert_eq!(
            derive_subfolder_series_name("KShowあ", "Show"),
            ("Show あ".to_string(), None)
        );
    }

    #[test]
    fn takagi_wrapper_splits_into_three_series_and_a_film() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Karakai Jouzu no Takagi-san");
        let seasons = [
            "[Kumo-Subs] Karakai Jouzu no Takagi-san - 01 ~ 12 [1080p][Multiple Subtitle]",
            "[Kumo-Subs] Karakai Jouzu no Takagi-san 2 - 01 ~ 12 [1080p][Multiple Subtitle]",
            "[Kumo-Subs] Karakai Jouzu no Takagi-san 3 - 01 ~ 12 [1080p][Multiple Subtitle]",
        ];
        for s in seasons {
            let stem = s
                .trim_start_matches("[Kumo-Subs] ")
                .split(" - 01 ~ 12")
                .next()
                .unwrap();
            for ep in 1..=12 {
                let tag = if ep == 12 { " END" } else { "" };
                touch(&show.join(s).join(format!(
                    "[Kumo-Subs] {stem} - {ep:02}{tag} [1080p][Multiple Subtitle].mkv"
                )));
            }
        }
        touch(&show.join("[Kumo-Subs] Karakai Jouzu no Takagi-san - Movie [1080p][49CCAF8A].mkv"));
        touch(&show.join("screenshots").join("cap01.png"));

        let results = scan_source(tmp.path()).unwrap();
        let series: Vec<&ScannedSeries> = results
            .iter()
            .filter(|r| r.kind == SeriesKind::Show)
            .collect();
        let movies: Vec<&ScannedSeries> = results
            .iter()
            .filter(|r| r.kind == SeriesKind::Movie)
            .collect();
        assert_eq!(
            series.len(),
            3,
            "{:?}",
            series.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
        assert_eq!(movies.len(), 1);
        for s in &series {
            assert_eq!(s.files.len(), 12);
            let mut eps: Vec<f64> = s.files.iter().map(|f| f.classified.number).collect();
            eps.sort_by(|a, b| a.partial_cmp(b).unwrap());
            assert_eq!(eps, (1..=12).map(|n| n as f64).collect::<Vec<_>>());
            assert_ne!(Path::new(&s.path), show.as_path());
            assert!(Path::new(&s.path).starts_with(&show));
        }
        let by_name: std::collections::HashMap<&str, &ScannedSeries> =
            series.iter().map(|s| (s.name.as_str(), *s)).collect();
        assert_eq!(by_name["Karakai Jouzu no Takagi-san"].season_hint, None);
        assert_eq!(
            by_name["Karakai Jouzu no Takagi-san 2"].season_hint,
            Some(2)
        );
        assert_eq!(
            by_name["Karakai Jouzu no Takagi-san 3"].season_hint,
            Some(3)
        );
        assert_eq!(Path::new(&movies[0].path).parent().unwrap(), show.as_path());
        assert!(movies[0].name.contains("Karakai") && movies[0].name.contains("Movie"));
    }

    #[test]
    fn a_transparent_release_group_wrapper_stays_one_series() {
        let tmp = tempfile::tempdir().unwrap();
        for ep in 1..=3 {
            touch(
                &tmp.path()
                    .join("My Show")
                    .join("[Some-Group]")
                    .join(format!("My Show - {ep:02}.mkv")),
            );
        }
        let results = scan_source(tmp.path()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].kind, SeriesKind::Show);
        assert_eq!(results[0].files.len(), 3);
        assert_eq!(results[0].name, "My Show");
    }

    #[test]
    fn single_episode_torrent_folders_are_episodes_of_the_show() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Avatar Seven Havens");
        for ep in 10..=13 {
            let rip = format!("Avatar.Seven.Havens.S01E{ep}.1080p.x265-ELiTE");
            touch(&show.join(&rip).join(format!("{rip}.mkv")));
        }
        let results = scan_source(tmp.path()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].kind, SeriesKind::Show);
        assert_eq!(results[0].name, "Avatar Seven Havens");
        assert_eq!(results[0].path, show.to_string_lossy());
        assert_eq!(results[0].files.len(), 4);
        // One alone is still an episode of the show, not a passthrough
        let one = tempfile::tempdir().unwrap();
        let show = one.path().join("Solo Show");
        touch(
            &show
                .join("[Grp] Solo Show - 05 [1080p]")
                .join("[Grp] Solo Show - 05 [1080p].mkv"),
        );
        let results = scan_source(one.path()).unwrap();
        assert_eq!(
            (results.len(), results[0].path.as_str()),
            (1, &*show.to_string_lossy())
        );
        // A group tag after the episode is still one episode; a range or a
        // season alone is a pack.
        assert!(ONE_EPISODE.is_match("Show.S01E01-ELiTE"));
        assert!(!ONE_EPISODE.is_match("Show.S01E01-E12.1080p"));
        assert!(!ONE_EPISODE.is_match("[Grp] Show - 01-12 [1080p]"));
        assert!(!ONE_EPISODE.is_match("Show.S01.1080p"));
    }

    #[test]
    fn a_pack_saved_beside_loose_episodes_joins_the_show() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Loose Show");
        for ep in 1..=9 {
            touch(&show.join(format!("Loose.Show.S01E{ep:02}.1080p.mkv")));
        }
        for ep in 10..=13 {
            touch(
                &show
                    .join("Loose.Show.S01.1080p-GRP")
                    .join(format!("Loose.Show.S01E{ep}.mkv")),
            );
        }
        let results = scan_source(tmp.path()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(
            (results[0].kind, results[0].files.len()),
            (SeriesKind::Show, 13)
        );
    }

    #[test]
    fn films_saved_in_a_season_pack_are_films_not_episode_one() {
        let tmp = tempfile::tempdir().unwrap();
        let pack = tmp
            .path()
            .join("Show")
            .join("[Group] Show - 01 ~ 03 [1080p]");
        for ep in 1..=3 {
            touch(&pack.join(format!("[Group] Show - {ep:02} [1080p][ABCD1234].mkv")));
        }
        for film in ["Movie", "Recollections", "Some Film Title"] {
            touch(&pack.join(format!("[Group] Show - {film} [1080p][ABCD1234].mkv")));
        }
        let results = scan_source(tmp.path()).unwrap();
        let show: Vec<_> = results
            .iter()
            .filter(|s| s.kind == SeriesKind::Show)
            .collect();
        assert_eq!(show.len(), 1, "{results:?}");
        let numbers: Vec<f64> = show[0].files.iter().map(|f| f.classified.number).collect();
        assert_eq!(numbers, vec![1.0, 2.0, 3.0]);
        let mut films: Vec<&str> = results
            .iter()
            .filter(|s| s.kind == SeriesKind::Movie)
            .map(|s| s.name.as_str())
            .collect();
        films.sort();
        assert_eq!(
            films,
            vec![
                "Show - Movie",
                "Show - Recollections",
                "Show - Some Film Title"
            ]
        );
    }

    #[test]
    fn a_folder_where_nothing_names_a_number_stays_one_show() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Show");
        touch(&show.join("Show - Pilot.mkv"));
        touch(&show.join("Show - Finale.mkv"));
        let results = scan_source(tmp.path()).unwrap();
        assert_eq!(results.len(), 1, "{results:?}");
        assert_eq!(
            (results[0].kind, results[0].files.len()),
            (SeriesKind::Show, 2)
        );
    }

    #[test]
    fn season_folders_behind_a_release_folder_split_by_season() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Kami Nomi zo Shiru Sekai");
        let release = show.join("[Judas] Kami Nomi zo Shiru Sekai (The World God Only Knows) (Seasons 1-3 + OVAs) [BD 1080p][HEVC x265 10bit][Dual-Audio][Eng-Subs]");
        for s in 1..=3 {
            for ep in 1..=12 {
                touch(
                    &release
                        .join(format!("[Judas] Kaminomi - S{s}"))
                        .join(format!(
                            "[Judas] Kami nomi zo Shiru Sekai - S0{s}E{ep:02}.mkv"
                        )),
                );
            }
        }
        for f in [
            "[Judas] Kaminomi OAD - Four Plus an Idol.mkv",
            "[Judas] Kaminomi OVA - Magical Star Kanon 100%.mkv",
            "[Judas] Kaminomi OVA - Tenri Arc 01.mkv",
            "[Judas] Kaminomi OVA - Tenri Arc 02.mkv",
        ] {
            touch(&release.join("[Judas] Kaminomi - OVAs").join(f));
        }
        let results = scan_source(tmp.path()).unwrap();
        let series: Vec<&ScannedSeries> = results
            .iter()
            .filter(|r| r.kind == SeriesKind::Show)
            .collect();
        assert_eq!(
            series.len(),
            4,
            "{:?}",
            series.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
        let files: Vec<&str> = series
            .iter()
            .flat_map(|s| s.files.iter().map(|f| f.path.as_str()))
            .collect();
        assert_eq!(files.len(), 40);
        assert_eq!(
            files.iter().collect::<std::collections::HashSet<_>>().len(),
            40
        );
        let by_name: std::collections::HashMap<&str, &ScannedSeries> =
            series.iter().map(|s| (s.name.as_str(), *s)).collect();
        for (name, eps, season) in [
            ("Kami Nomi zo Shiru Sekai", 12, Some(1)),
            ("Kami Nomi zo Shiru Sekai Season 2", 12, Some(2)),
            ("Kami Nomi zo Shiru Sekai Season 3", 12, Some(3)),
            ("Kami Nomi zo Shiru Sekai OVA", 4, None),
        ] {
            let s = by_name
                .get(name)
                .unwrap_or_else(|| panic!("missing {name}"));
            assert_eq!(s.files.len(), eps);
            assert_eq!(s.season_hint, season);
            assert!(Path::new(&s.path).starts_with(&release));
        }
        for name in [
            "Kami Nomi zo Shiru Sekai",
            "Kami Nomi zo Shiru Sekai Season 2",
            "Kami Nomi zo Shiru Sekai Season 3",
        ] {
            let mut eps: Vec<f64> = by_name[name]
                .files
                .iter()
                .map(|f| f.classified.number)
                .collect();
            eps.sort_by(|a, b| a.partial_cmp(b).unwrap());
            assert_eq!(eps, (1..=12).map(|n| n as f64).collect::<Vec<_>>());
        }
    }

    #[test]
    fn plain_season_subfolders_take_the_shows_name() {
        let tmp = tempfile::tempdir().unwrap();
        for (dir, n) in [("Season 1", 3), ("Season 2", 3), ("Specials", 2)] {
            for ep in 1..=n {
                touch(
                    &tmp.path()
                        .join("Some Show")
                        .join(dir)
                        .join(format!("{dir} - {ep:02}.mkv")),
                );
            }
        }
        let mut names: Vec<String> = scan_source(tmp.path())
            .unwrap()
            .into_iter()
            .filter(|r| r.kind == SeriesKind::Show)
            .map(|s| s.name)
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec!["Some Show", "Some Show Season 2", "Some Show Specials"]
        );
    }

    #[test]
    fn a_film_reads_as_the_film_whatever_number_its_name_carries() {
        let tmp = tempfile::tempdir().unwrap();
        let name = "Some Film - 12 Angry Rooms (1997).mkv";
        touch(&tmp.path().join("Movies").join(name));
        let results = scan_source(tmp.path()).unwrap();
        let [film] = results.as_slice() else {
            panic!("one film, got {results:?}");
        };
        assert_eq!(film.kind, SeriesKind::Movie);
        let f = &film.files[0];
        assert_eq!((f.classified.extra, f.classified.number), (None, 1.0));
        assert_eq!(f.classified.season, None);
        // Its key is still its name, so its history stays put.
        assert_eq!(f.episode_key, name);
    }

    #[test]
    fn a_loose_video_outside_a_movies_folder_keeps_its_episode_number() {
        let tmp = tempfile::tempdir().unwrap();
        // An episode dropped at the source root
        let loose = "[Group] Show - 05 (1080p).mkv";
        touch(&tmp.path().join(loose));
        // A wrapper's loose video beside its season folders
        let wrapper = tmp.path().join("Other Show");
        for s in ["Other Show S1", "Other Show S2"] {
            for ep in 1..=2 {
                touch(&wrapper.join(s).join(format!("Other Show - {ep:02}.mkv")));
            }
        }
        let beside = "Other Show - 07.mkv";
        touch(&wrapper.join(beside));
        let results = scan_source(tmp.path()).unwrap();
        let number_of = |name: &str| {
            results
                .iter()
                .filter(|r| r.kind == SeriesKind::Movie)
                .flat_map(|r| &r.files)
                .find(|f| f.episode_key == name)
                .map(|f| f.classified.number)
        };
        assert_eq!(number_of(loose), Some(5.0), "{results:?}");
        assert_eq!(number_of(beside), Some(7.0), "{results:?}");
    }

    #[test]
    fn movies_folders_films_and_sidecars() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("Movies").join("Perfect Blue (1997).mkv"));
        touch(&tmp.path().join("Movies").join("Perfect Blue (1997).en.srt"));
        touch(
            &tmp.path()
                .join("Movies")
                .join("Akira")
                .join("Akira.1988.BluRay.mkv"),
        );
        touch(&tmp.path().join("Loose Film.mkv"));
        touch(&tmp.path().join("Show").join("Show - 01.mkv"));
        touch(&tmp.path().join("Show").join("Show - 01.en.forced.srt"));
        touch(&tmp.path().join("Show").join("Show - 01.ass"));
        touch(&tmp.path().join("Show").join("Show - 10.srt"));
        touch(&tmp.path().join("Show").join(".hidden.mkv"));
        touch(&tmp.path().join("Show").join("Show - 02.mkv.part"));
        let results = scan_source(tmp.path()).unwrap();
        let films: Vec<&ScannedSeries> = results
            .iter()
            .filter(|r| r.kind == SeriesKind::Movie)
            .collect();
        let names: std::collections::HashSet<&str> =
            films.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            ["Perfect Blue", "Akira", "Loose Film"]
                .into_iter()
                .collect()
        );
        let blue = films.iter().find(|f| f.name == "Perfect Blue").unwrap();
        assert_eq!(blue.files[0].episode_key, "Perfect Blue (1997).mkv");
        assert_eq!(
            blue.files[0].sidecars,
            vec![Sidecar {
                path: tmp
                    .path()
                    .join("Movies")
                    .join("Perfect Blue (1997).en.srt")
                    .to_string_lossy()
                    .into_owned(),
                language: Some("en".into()),
                title: None
            }]
        );
        let show = results.iter().find(|r| r.name == "Show").unwrap();
        assert_eq!(show.files.len(), 1);
        let mut langs: Vec<(Option<String>, Option<String>)> = show.files[0]
            .sidecars
            .iter()
            .map(|s| (s.language.clone(), s.title.clone()))
            .collect();
        langs.sort();
        assert_eq!(
            langs,
            vec![(None, None), (Some("en".into()), Some("forced".into()))]
        );
        assert_eq!(
            find_movie_folders(tmp.path(), &HashSet::new()),
            vec![tmp.path().join("Movies").to_string_lossy().into_owned()]
        );
    }

    fn shows_and_films(results: &[ScannedSeries]) -> (usize, usize) {
        let shows = results.iter().filter(|r| r.kind == SeriesKind::Show);
        let films = results.iter().filter(|r| r.kind == SeriesKind::Movie);
        (shows.count(), films.count())
    }

    #[test]
    fn an_episode_folder_beside_specials_and_season_one_joins_the_show() {
        for companion in ["Specials", "Extras"] {
            let tmp = tempfile::tempdir().unwrap();
            let show = tmp.path().join("Show");
            let extra = if companion == "Specials" {
                "Show - SP01.mkv"
            } else {
                "Show - NCOP1.mkv"
            };
            touch(&show.join(companion).join(extra));
            touch(&show.join("Season 1").join("Show - 01.mkv"));
            touch(&show.join("Show.S01E11-GRP").join("Show.S01E11-GRP.mkv"));
            touch(&show.join("Show - 02.mkv"));
            let results = scan_source(tmp.path()).unwrap();
            assert_eq!(shows_and_films(&results), (1, 0), "{companion}");
            assert_eq!(results[0].path, show.to_string_lossy());
            assert_eq!(results[0].files.len(), 4);
            let side = results[0]
                .files
                .iter()
                .find(|f| f.path.contains(companion))
                .unwrap();
            assert!(side.classified.extra.is_some(), "{companion}: {side:?}");
        }
    }

    #[test]
    fn a_file_in_extras_with_no_label_is_an_extra_not_episode_one() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Show");
        touch(&show.join("Extras").join("Behind the scenes.mkv"));
        touch(&show.join("Show.S01E11-GRP").join("Show.S01E11-GRP.mkv"));
        touch(&show.join("Show - 01.mkv"));
        let results = scan_source(tmp.path()).unwrap();
        assert_eq!(shows_and_films(&results), (1, 0));
        let extra = results[0]
            .files
            .iter()
            .find(|f| f.path.contains("Behind"))
            .unwrap();
        assert!(extra.classified.extra.is_some(), "{extra:?}");
        assert_ne!(extra.episode_key, "1");
    }

    #[test]
    fn a_later_season_or_another_release_keeps_the_wrapper() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Show");
        touch(&show.join("Season 1").join("Show - 01.mkv"));
        touch(&show.join("Season 2").join("Show - 01.mkv"));
        touch(&show.join("Show.S02E05-GRP").join("Show.S02E05-GRP.mkv"));
        assert_eq!(shows_and_films(&scan_source(tmp.path()).unwrap()), (3, 0));

        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("Show");
        touch(&show.join("Show.S01E11-GRP").join("Show.S01E11-GRP.mkv"));
        for ep in 1..=2 {
            touch(
                &show
                    .join("Other Title [1080p]")
                    .join(format!("Other Title - {ep:02}.mkv")),
            );
        }
        assert_eq!(shows_and_films(&scan_source(tmp.path()).unwrap()), (2, 0));

        // A label after some other title is that title's folder
        let tmp = tempfile::tempdir().unwrap();
        let dl = tmp.path().join("Downloads");
        touch(&dl.join("Foo.S01E03-GRP").join("Foo.S01E03-GRP.mkv"));
        touch(&dl.join("Bar Specials").join("Bar - SP01.mkv"));
        assert_eq!(shows_and_films(&scan_source(tmp.path()).unwrap()), (2, 0));
    }

    #[test]
    fn a_loose_sample_is_no_episode() {
        let tmp = tempfile::tempdir().unwrap();
        let show = tmp.path().join("X");
        for ep in 10..=12 {
            touch(&show.join(format!("X.S01E{ep}.mkv")));
        }
        touch(&show.join("X.S01E11-sample.mkv"));
        touch(&show.join("X.S01E12_Sample.mkv"));
        let results = scan_source(tmp.path()).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].files.len(), 3);
        assert!(is_sample_video("a.sample.mp4"));
        assert!(!is_sample_video("sample.mkv"));
        assert!(!is_sample_video("Show - Sample Text 01.mkv"));
    }

    #[test]
    fn a_film_folder_with_a_sample_takes_the_folders_title() {
        for sample in ["Akira.1988-sample.mkv", "Sample/Akira.1988-sample.mkv"] {
            let tmp = tempfile::tempdir().unwrap();
            let film = tmp.path().join("Movies").join("Akira (1988)");
            touch(&film.join("Akira.1988.BluRay.Remastered.mkv"));
            touch(&film.join(sample));
            let results = scan_source(tmp.path()).unwrap();
            assert_eq!(results.len(), 1, "{sample}");
            assert_eq!(results[0].kind, SeriesKind::Movie);
            assert_eq!(results[0].name, "Akira", "{sample}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_loop_does_not_overflow_the_stack() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("lib");
        touch(&lib.join("Show").join("ep01.mkv"));
        symlink("..", lib.join("Show").join("loop")).unwrap();
        let results = scan_source(&lib).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].kind, SeriesKind::Show);
        assert_eq!(results[0].files.len(), 1);
        // find_movie_folders keeps its own visited set.
        assert_eq!(
            find_movie_folders(&lib, &HashSet::new()),
            Vec::<String>::new()
        );
    }
}
