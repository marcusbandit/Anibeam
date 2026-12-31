//! Which file of a torrent is an episode's new one (#2199). The old file goes to the trash
//! once that one is in the library here, so a file is taken only when its path and the old
//! one's give the same name of a show and the same part of it. Two rules keep that sure:
//!
//! - a word goes out of a name only when it was read, as a season, an OVA or a release's
//!   tag, so one nobody thought of stays there and makes the name another, and one in
//!   brackets after the episode leaves the path in doubt;
//! - every folder down to the file is the show's, a part of it or a volume.
//!
//! Else a path is in doubt, and then no file is taken: a second download costs less than
//! another season's file.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::replace::{Replacement, episode_of};
use anibeam_contract::{ExtraKind, TorrentFile};
use anibeam_foundation::names::is_video;
use anibeam_library::classifier::classify;
use anibeam_library::walk::{
    clean_movie_title, is_part_folder, is_sample_dir, is_sample_video, part_named,
};
use anibeam_releases::{facts, grid};

/// How a season is said. A code (`S02`) counts as the TV listings do and words (`Season 2`)
/// as AniList's names do, and past the first season the two can differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum How {
    Code,
    Words,
    /// Both, or a folder that is only `Season 2`.
    Either,
}

/// A part of a show beside its seasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    Ova,
    Ona,
    Special,
    /// A folder for more than one of them: `OVA & Specials`.
    Mixed,
}

/// What one name in a path says, a file's or a folder's.
#[derive(Clone, Debug, Default)]
struct Level {
    /// The show's name as `key` has it, empty for a folder that is only a part.
    show: String,
    year: Option<u32>,
    /// The year stands without brackets, where a title's own number does too: `Show 2000`.
    loose: bool,
    seasons: Vec<(u32, How)>,
    side: Option<Side>,
    /// It says it is a later part in a way that is no season's number.
    sequel: bool,
    /// A word that names a part was lost with the tags around it.
    unclear: bool,
}

/// What a whole path says it is.
#[derive(Clone, Debug, PartialEq)]
struct Label {
    show: String,
    year: Option<u32>,
    /// Only names without brackets around it say the year.
    loose: bool,
    season: Option<(u32, How)>,
    side: Option<Side>,
}

/// A pattern read once. Its `\d` is an ASCII digit, which is all that parses as a number.
macro_rules! pattern {
    ($name:ident, $re:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(&$re.replace(r"\d", "[0-9]")).unwrap());
    };
}

pattern!(GROUP, r"^\s*\[([^\]]*)\]");
pattern!(BRACKETS, r"\[([^\]]*)\]|\(([^()]*)\)");
pattern!(PLURAL, r"(?i)\bseasons\b");
// What a first bracket says of the file, where a release group stands otherwise
pattern!(
    KIND,
    r"(?i)\b(?:movies?|films?|extras?|bonus|recaps?|previews?|spin[ -]?offs?|shorts?|mini)\b"
);
pattern!(IDS, r"\{[^}]*\}");
// A kind that stands beside a show's own name
pattern!(SHOWN_AS, r"\((?i:ONA|TV)\)");
pattern!(ONA, r"(?i)\bONAs?\b");
// A word with a full stop after it, and those that are only short for something
pattern!(STOPPED, r"(\w+)\.+(\s|$)");
pattern!(
    SHORT,
    r"(?i)^(?:\d+|vol|ep|eps|episodes?|no|pt|part|disc|cd|season|s|vs)$"
);
pattern!(YEAR, r"[(\[]((?:19|20)\d\d)[)\]]");
pattern!(LAST_YEAR, r"\S\s+((?:19|20)\d\d)$");
// A batch's episodes at the end of a name: `01-12`, `01 ~ 12v2`, `Episodes 1-12`
pattern!(
    RANGE,
    r"(?i)(?:\b(?:episodes?|eps?)\s*)?\bE?(\d{1,4})(\s*)[-~\x{2013}]\s*E?(\d{1,4})(?:\s?v\d)?$"
);
// The season a name says: `Season 2`, `2nd Season`, `S2`
pattern!(
    SEASON,
    r"(?i)\bseason\s*(\d{1,2})\b|\b(\d{1,2})(?:st|nd|rd|th)\s+season\b|\bs(\d{1,2})\b"
);
pattern!(
    SEASONS,
    r"(?i)\b(?:season\s*|s)\d{1,2}(?:\s*(?:[-~+&]|and\b)\s*(?:season\s*|s)?\d{1,2})+\b"
);
pattern!(
    SIDE,
    r"(?i)\b(?:(OVA|OAD|OAV)s?|(ONA)s?|SPs?|Specials?)\d*\b"
);
pattern!(
    SIDE_LAST,
    r"(?i)(?:\b(?:OVA|OAD|OAV|ONA|SP|Special)s?\d*\b[\s&+,\-]*(?:and\s+)?)+$"
);
// What comes with the episodes of a batch: `01-12+OVA`, `Show + Specials`
pattern!(
    BESIDE,
    r"(?i)(?:[+&,]|\b(?:and|with|plus)\b)\s*(?:\d+\s*)?(?:OVA|OAD|OAV|ONA|SP|Special|Movie|Film|Extra)s?\b"
);
// Words that name a part of a show without its number
pattern!(
    PART_WORD,
    r"\b(?:II|III|IV|VI|VII|VIII|IX|(?i:part|cour|final|zoku|second|third|fourth|fifth|sequel|(?:OVA|OAD|OAV|ONA|SP|Special)s?\d*))\b"
);
pattern!(
    BATCH,
    r"(?i)\b(?:dual|multi)[ -]?(?:audio|subs?|subtitles?)\b|\b(?:eng(?:lish)?|jap(?:anese)?)[ -](?:dub|sub)(?:bed|s)?\b|\bcomplete\s+(?:tv\s+)?(?:series|collection|season|batch)\b|\bseason\s+pack\b|\bbd[ -]?box\b|\b(?:batch|complete|uncensored)\b|(?-i:\bEND)\s*$"
);
// A release's tag in brackets, where a word of a show's name hardly stands
pattern!(
    TAG,
    r"(?i)^(?:tv|bd|bdremux|remux|dvd|web|cr|nf|amzn|dual|multi|audio|(?:dub|sub)(?:bed|s)?|eng(?:lish)?|jpn?|jap(?:anese)?|e?ac3|aac|flac|opus|avc|raw|hi10p?|\d+-?bits?|hdr(?:10)?|weekly|[0-9a-f]{8}|(?:tvdb|tmdb|imdb|anidb|anilist|mal)(?:id)?-\w+)$"
);
// One at the end of a name, before the resolution or the source
pattern!(
    BEFORE_TAIL,
    r"(?i)^(?:tv|bd|bdremux|remux|dvd|web|cr|nf|amzn|dual|multi|proper|repack|remastered|eng(?:lish)?|jpn?|jap(?:anese)?|(?:dub|sub)bed|e?ac3|aac|flac|avc|hi10p?|\d+-?bits?|hdr(?:10)?)$"
);
// One at the end of a batch's name with nothing after it
pattern!(LAST_TAG, r"(?i)^(?:tv|bd|bdremux|dvd|aac|flac|avc)$");
pattern!(VOLUME, r"(?i)^(?:vol(?:ume)?|dis[ck]|cd|dvd|bd)\s*\d*$");
// A folder that people sort their shows into
pattern!(
    SHELF,
    r"(?i)^(?:(?:anime|tv|media|videos|hdd|nas)(?:\s*\d+)?|top\s*\d{2,3})$"
);
pattern!(VERSION, r"(?i)^v\d$");
pattern!(CODE, r"(?i)\bS(\d{1,2})\s?E\d");
pattern!(DASHED, r"\s-\s(\d{1,4})(?:v\d)?\b");
pattern!(WORDED, r"(?i)\b(?:episode|ep|e)\s?(\d{1,4})(?:v\d)?\b");
pattern!(NUMBER, r"\b(\d{1,4})(?:v\d)?\b");
// The episode a folder of its own is named for: `Show - 12`
pattern!(OWN_EPISODE, r"\s-\s\d{2,4}(?:\s?v\d)?$");
pattern!(OWN_TAGGED, r"\s-\s\d{2,4}(?:v\d)?\s*[(\[]");

/// Stands for a full stop at the end of a word, once those between words are spaces.
const STOP: char = '\u{2024}';

/// A name's characters that tell one show from another: letters and digits, and marks such
/// as `Show!!`, `Show+`, `Show.` and `Show'` have for a sequel.
fn key(name: &str) -> String {
    let chars: Vec<char> = name.to_lowercase().chars().collect();
    let within = |i: usize| chars.get(i + 1).is_some_and(|c| c.is_alphanumeric());
    let says = |i: usize, c: char| match c {
        '\'' | '\u{2019}' => !within(i),
        STOP => i + 1 == chars.len(),
        // `Show ~Return~` has a pair of them around its second title
        '~' => {
            let one = chars.iter().filter(|c| **c == '~').count() == 1;
            one && i > 0 && !chars[i - 1].is_whitespace() && !within(i)
        }
        c => !c.is_whitespace() && !"-_.,:;~\"()&/\\\u{2013}".contains(c),
    };
    let kept = chars.iter().enumerate().filter(|(i, c)| says(*i, **c));
    kept.map(|(_, c)| *c).collect()
}

fn spaced(name: &str) -> String {
    let words = name.replace(['_', '.', '(', ')', '[', ']'], " ");
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `name` up to its episode: the file's `episode`, or the one a folder's code gives.
fn before_episode(name: &str, episode: Option<u32>) -> &str {
    let last = |re: &Regex| {
        let of = |c: &Captures| c[1].parse().ok() == episode;
        let found = re.captures_iter(name).filter(of).last()?;
        Some(found.get(0)?.start())
    };
    let numbered = || {
        episode?;
        last(&DASHED)
            .or_else(|| last(&WORDED))
            .or_else(|| last(&NUMBER))
    };
    let at = CODE.find(name).map(|m| m.start()).or_else(numbered);
    name[..at.unwrap_or(name.len())].trim()
}

/// The seasons a name says, and the name without what said them. A span of them
/// (`S01-S03`) goes too, and says none.
fn seasons_in(name: &str) -> (Vec<(u32, How)>, String) {
    let mut left = name.to_string();
    let mut said = Vec::new();
    loop {
        let found = if let Some(n) = facts::season_word(&left) {
            let of = |c: &Captures| {
                let number = c.iter().skip(1).flatten().next();
                number.and_then(|m| m.as_str().parse().ok()) == Some(n)
            };
            let found = SEASON.captures_iter(&left).find(of);
            let code = found.as_ref().is_some_and(|c| c.get(3).is_some());
            said.push((n, if code { How::Code } else { How::Words }));
            found.and_then(|c| Some(c.get(0)?.range()))
        } else if facts::spans_seasons(&left) {
            SEASONS.find(&left).map(|m| m.range())
        } else {
            None
        };
        let Some(range) = found else {
            return (said, left);
        };
        left.replace_range(range, " ");
    }
}

/// The name without what comes beside the episodes of a batch. `OVA & Specials` is no such
/// name, since nothing but the two is in it.
fn without_beside(name: &str) -> String {
    let mut left = name.to_string();
    // `Show+ OVA` is the OVA of `Show+`
    let own = |name: &str, at: usize| {
        name[at..].starts_with("+ ") && name[..at].ends_with(char::is_alphabetic)
    };
    while let Some(m) = BESIDE.find_iter(&left).find(|m| !own(&left, m.start())) {
        let before = left[..m.start()].trim();
        if before.is_empty() || SIDE.is_match(before) {
            break;
        }
        left.replace_range(m.range(), " ");
    }
    left
}

/// Whether a word opens the technical end of a release's name: `1080p`, `BluRay`, `x265`.
fn opens_tail(word: &str) -> bool {
    word.contains(char::is_alphanumeric) && clean_movie_title(&format!("x {word}.x")) == "x"
}

fn has_tail(text: &str) -> bool {
    spaced(text).split(' ').any(opens_tail)
}

/// `text` without the range of a batch at its end.
fn without_range(text: &str) -> &str {
    let is = |c: &Captures| {
        let (from, to) = (&c[1], &c[3]);
        // `Show 2 - 12` is an episode of `Show 2`
        let apart = c[2].is_empty() || (from.len() > 1 && to.len() > 1);
        apart && from.parse::<u32>().ok() < to.parse::<u32>().ok()
    };
    let range = RANGE.captures(text).filter(is);
    range.map_or(text, |c| &text[..c.get(0).map_or(0, |m| m.start())])
}

/// What brackets say beside a season, a range and the tags of a release. `tagged` is whether
/// they stand after the technical tags, where only a word for a part of a show counts.
fn unread(inside: &str, tagged: bool) -> String {
    let (_, text) = seasons_in(&spaced(inside));
    let text = BATCH.replace_all(&text, " ");
    let words: Vec<&str> = text.split_whitespace().collect();
    let tail = words.iter().position(|w| opens_tail(w));
    let (said, rest) = words.split_at(if tagged {
        0
    } else {
        tail.unwrap_or(words.len())
    });
    let mut said: Vec<&str> = said.iter().filter(|w| !TAG.is_match(w)).copied().collect();
    let joins = |w: &&str| w.chars().all(|c| "-~+&,".contains(c));
    while said.last().is_some_and(joins) {
        said.pop();
    }
    let said = said.join(" ");
    let mut left =
        vec![without_range(said.trim_start_matches([' ', '-', '~', '+', '&', ','])).trim()];
    let rest = rest.join(" ");
    left.extend(PART_WORD.find_iter(&rest).map(|m| m.as_str()));
    left.join(" ").trim().to_string()
}

/// The name with only what is unread of its brackets, and those of them in square ones.
fn without_tags(name: &str) -> (String, Vec<(String, bool)>) {
    let (mut out, mut all) = (String::new(), Vec::new());
    let (mut at, mut tagged, mut ranged) = (0, false, false);
    for c in BRACKETS.captures_iter(name) {
        let Some(whole) = c.get(0) else { continue };
        let between = &name[at..whole.start()];
        if between.contains(char::is_alphanumeric) {
            tagged = has_tail(between);
        }
        let inside = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        let left = if YEAR.is_match(whole.as_str()) {
            String::new()
        } else {
            unread(inside, tagged)
        };
        // `Show (01-12) [v2]`
        let left = if ranged && VERSION.is_match(&left) {
            String::new()
        } else {
            left
        };
        let inside = inside.trim();
        ranged |= without_range(inside) != inside;
        tagged |= has_tail(inside);
        out.push_str(&format!("{between} {left} "));
        if !left.is_empty() {
            all.push((left, c.get(1).is_some()));
        }
        at = whole.end();
    }
    out.push_str(&name[at..]);
    (spaced(&out), all)
}

/// The side a text of side words says.
fn side_in(words: &str) -> Option<Side> {
    let of = |c: Captures| match (c.get(1), c.get(2)) {
        (Some(_), _) => Side::Ova,
        (_, Some(_)) => Side::Ona,
        _ => Side::Special,
    };
    let all: BTreeSet<Side> = SIDE.captures_iter(words).map(of).collect();
    match all.len() {
        0 | 1 => all.first().copied(),
        _ => Some(Side::Mixed),
    }
}

/// Whether a name's first bracket is its release group, which says nothing of the show. It
/// is not when it names a part, or when nothing else names the show: `[Show II][02][1080p]`.
fn is_group(inside: &str, rest: &str, episode: Option<u32>) -> bool {
    let words = spaced(inside);
    let says = |re: &Regex| re.is_match(&words);
    let named = || before_episode(&without_tags(rest).0, episode).contains(char::is_alphanumeric);
    let part = facts::season_word(&words).is_some() || says(&PART_WORD) || says(&KIND);
    !part && words.contains(char::is_alphabetic) && named()
}

/// `text` without the separators at its end. A mark right after a word is the word's.
fn ended(text: &str) -> &str {
    let text = text.trim_end_matches([' ', '-']);
    text.strip_suffix(" ~").map_or(text, ended)
}

/// Whether a number can be the year a show came out in.
fn is_year(number: u32) -> bool {
    let next = time::OffsetDateTime::now_utc().year() + 1;
    i64::from(number) <= i64::from(next)
}

/// Reads one name. `file` has a file's episode and the side the library reads it as.
fn read(name: &str, file: Option<(Option<u32>, Option<Side>)>) -> Level {
    let name = match name.rsplit_once('.') {
        Some((stem, _)) if file.is_some() => stem,
        _ => name,
    };
    let episode = file.and_then(|(episode, _)| episode);
    let name = IDS.replace_all(name, " ");
    let mut year = YEAR.captures(&name).and_then(|c| c[1].parse().ok());
    let name = match GROUP.captures(&name) {
        Some(c) => {
            let rest = &name[c.get(0).map_or(0, |m| m.end())..];
            if is_group(&c[1], rest, episode) {
                rest.to_string()
            } else {
                format!("{} {rest}", &c[1])
            }
        }
        None => name.into_owned(),
    };
    let name = PLURAL.replace_all(&name, "Season").replace('_', " ");
    let name = STOPPED.replace_all(&name, |c: &Captures| {
        if SHORT.is_match(&c[1]) {
            c[0].to_string()
        } else {
            format!("{}{STOP}{}", &c[1], &c[2])
        }
    });
    let name = name.replace('.', " ");
    let name = name.trim();
    let own = match file {
        Some(_) => before_episode(name, episode).len(),
        None => OWN_TAGGED.find(name).map_or(name.len(), |m| m.start()),
    };
    let (own, after) = name.split_at(own);
    let name = format!("{}{after}", SHOWN_AS.replace_all(own, " "));
    let name = name.trim();
    let beside = |s: &str| match file {
        Some(_) => s.to_string(),
        None => without_beside(s),
    };
    // All it says, and that without the tags
    let whole = spaced(name);
    let all = beside(before_episode(&whole, episode));
    let (plain, _) = without_tags(&beside(name));
    let plain = beside(before_episode(&plain, episode));
    let tail = has_tail(&plain);
    let plain = match plain.trim() {
        "" => String::new(),
        text => clean_movie_title(&format!("{text}.x")),
    };
    let words = |s: &str| PART_WORD.find_iter(s).count();
    let mut unclear = words(&all) != words(&plain);
    let mut side = file.and_then(|(_, side)| side);
    if file.is_some() {
        // `Show - 02 [OVA]`. In parentheses there it may be of the episode's own title
        let after = &name[before_episode(name, episode).len()..];
        if ONA.is_match(&BRACKETS.replace_all(after, " ")) {
            side = side.or(Some(Side::Ona));
        }
        for (left, square) in without_tags(after).1 {
            if VERSION.is_match(&left) {
                continue;
            }
            if SIDE.find(&left).is_some_and(|m| m.as_str() == left) {
                side = side.or(side_in(&left));
            } else {
                unclear |= square || PART_WORD.is_match(&left);
            }
        }
    }

    let (mut seasons, _) = seasons_in(&all);
    // `Show - 02 (Season 2)`
    seasons.extend(seasons_in(&whole).0);
    if let Some(c) = CODE.captures(&whole) {
        seasons.extend(c[1].parse().ok().map(|n| (n, How::Code)));
    }
    let (_, text) = seasons_in(&plain);
    let text = if file.is_none() {
        BATCH.replace_all(&text, " ").into_owned()
    } else {
        text
    };
    let mut text = ended(&text);
    loop {
        let tag =
            |w: &str| (tail && BEFORE_TAIL.is_match(w)) || (file.is_none() && LAST_TAG.is_match(w));
        let mut left = match text.rsplit_once(' ') {
            Some((rest, last)) if tag(last) => rest,
            _ => text,
        };
        if file.is_none() || episode.is_none() {
            left = without_range(left);
        }
        left = ended(left);
        if left == text {
            break;
        }
        text = left;
    }
    if file.is_none() {
        text = OWN_EPISODE.find(text).map_or(text, |m| &text[..m.start()]);
    }
    let text = if side.is_some() {
        SIDE.replace_all(text, " ").into_owned()
    } else if let Some(m) = SIDE_LAST.find(text) {
        side = side_in(m.as_str());
        text[..m.start()].to_string()
    } else {
        text.to_string()
    };
    let mut text = text.trim();
    // `Show.2019.S01E02`. Beside a year in brackets it is the title's: `Show 2000 (2019)`
    let mut loose = false;
    if let (None, Some(of)) = (year, LAST_YEAR.captures(text).and_then(|c| c.get(1))) {
        year = of.as_str().parse().ok().filter(|n| is_year(*n));
        loose = year.is_some();
        if loose {
            text = ended(&text[..of.start()]);
        }
    }
    let beside = |text: &str| VOLUME.is_match(text) || SHELF.is_match(text);
    let show = if file.is_none() && beside(text.trim()) {
        String::new()
    } else {
        key(text)
    };
    if show.is_empty() && file.is_none() {
        seasons.iter_mut().for_each(|s| s.1 = How::Either);
    }
    Level {
        sequel: grid::season_hint(text),
        show,
        year,
        loose,
        seasons,
        side,
        unclear,
    }
}

/// The one value all of `said` agree on, `Err` when they do not.
fn agreed<T: Ord>(said: impl Iterator<Item = T>) -> Result<Option<T>, ()> {
    let mut all: BTreeSet<T> = said.collect();
    if all.len() > 1 {
        return Err(());
    }
    Ok(all.pop_first())
}

/// The label of a path from the torrent's name or a library source on, None in doubt.
/// `side` is what the library reads the file as.
fn label(path: &str, episode: Option<u32>, side: Option<Side>) -> Option<Label> {
    let mut levels = path.rsplit(['/', '\\']).filter(|l| !l.is_empty());
    let file = read(levels.next()?, Some((episode, side)));
    let folders: Vec<Level> = levels.map(|f| read(f, None)).collect();
    let mut named = folders.iter().filter(|f| !f.show.is_empty());
    let nearest = named.next();
    let show = match nearest {
        Some(f) if file.show.is_empty() => {
            // `Show/Part 2/02.mkv`
            if f.sequel && named.clone().any(|above| !f.show.contains(&above.show)) {
                return None;
            }
            &f.show
        }
        // `Show/Show II - 02.mkv` says all of it itself
        Some(f) if !file.show.contains(&f.show) => return None,
        _ => &file.show,
    };
    let other = |f: &Level| f.show != *show && (f.sequel || f.show.contains(show.as_str()));
    let all = || std::iter::once(&file).chain(&folders);
    if show.is_empty() || named.any(other) || all().any(|l| l.unclear) {
        return None;
    }

    let said = || all().flat_map(|l| &l.seasons).filter(|(n, _)| *n > 0);
    let number = agreed(said().map(|(n, _)| *n)).ok()?;
    // `Season 2` and `S02` of one file bear each other out, and a bare folder both
    let how: BTreeSet<How> = said().map(|(_, how)| *how).collect();
    let how = match (how.contains(&How::Code), how.contains(&How::Words)) {
        (true, false) => How::Code,
        (false, true) => How::Words,
        _ => How::Either,
    };
    let special = all().any(|l| l.seasons.iter().any(|(n, _)| *n == 0));
    let side = match file.side {
        Some(side) => Some(side),
        None => agreed(folders.iter().filter_map(|f| f.side)).ok()?,
    };
    if side == Some(Side::Mixed) {
        return None;
    }
    Some(Label {
        show: show.clone(),
        year: agreed(all().filter_map(|l| l.year)).ok()?,
        loose: !all().any(|l| l.year.is_some() && !l.loose),
        season: number.map(|n| (n, how)),
        side: side.or(special.then_some(Side::Special)),
    })
}

/// What the library reads a video as beside its seasons, None for one that it takes for no
/// episode at all: a sample, an opening, one in an `Extras` folder.
fn side_of(path: &str) -> Option<Option<Side>> {
    let mut levels = path.rsplit(['/', '\\']);
    let name = levels.next()?;
    let extras = |f: &str| is_sample_dir(f) || (is_part_folder(f, "") && part_named(f).is_none());
    if is_sample_video(name) || levels.any(extras) {
        return None;
    }
    let read = classify(name);
    match read.extra {
        None => Some(None),
        Some(ExtraKind::Sp) => {
            let said = read.raw_label.unwrap_or_default().to_lowercase();
            let ova = ["ova", "oad", "oav"].iter().any(|o| said.starts_with(o));
            Some(Some(if ova { Side::Ova } else { Side::Special }))
        }
        Some(_) => None,
    }
}

/// Whether the two are surely the same part of the same show. `seasons` is whether the
/// torrent has more than one of them: a name that says none is of the first otherwise.
fn same(old: &Label, new: &Label, seasons: bool) -> bool {
    let shows = old.show == new.show && old.side == new.side;
    let years = match (old.year, new.year) {
        (Some(a), Some(b)) => a == b,
        (Some(_), None) => !old.loose,
        (None, Some(_)) => !new.loose,
        (None, None) => true,
    };
    let first = (1, How::Either);
    let seasons = match (old.season, new.season) {
        (None, None) => !seasons,
        (Some((a, by_a)), Some((b, by_b))) => {
            let alike = by_a == by_b || by_a == How::Either || by_b == How::Either;
            a == b && (alike || a == 1 || !seasons)
        }
        (a, b) => !seasons && a.unwrap_or(first).0 == b.unwrap_or(first).0,
    };
    shows && years && seasons
}

/// An old file's path below its library source, whose own name says nothing of a show.
fn in_source(path: &str, sources: &[String]) -> Option<String> {
    let inner = |s: &String| Some(Path::new(path).strip_prefix(s).ok()?.to_path_buf());
    let nearest = sources.iter().filter_map(inner);
    let nearest = nearest.min_by_key(|p| p.components().count())?;
    Some(nearest.to_string_lossy().into_owned())
}

/// The one video of a torrent that lists its files, whatever is beside it.
pub(crate) fn only_video<'a>(torrent: &str, files: &'a [TorrentFile]) -> Option<&'a TorrentFile> {
    let is =
        |f: &&TorrentFile| is_video(&f.name) && side_of(&format!("{torrent}/{}", f.name)).is_some();
    let mut videos = files.iter().filter(is);
    let one = videos.next()?;
    videos.next().is_none().then_some(one)
}

struct Video<'a> {
    file: &'a TorrentFile,
    episode: Option<u32>,
    label: Option<Label>,
}

/// A torrent's files, read once for all the episodes it replaces.
pub(crate) struct Picker<'a> {
    files: &'a [TorrentFile],
    videos: Vec<Video<'a>>,
}

impl<'a> Picker<'a> {
    pub(crate) fn new(torrent: &str, files: &'a [TorrentFile]) -> Self {
        let video = |file: &'a TorrentFile| {
            let path = format!("{torrent}/{}", file.name);
            let (side, episode) = (side_of(&path)?, episode_of(&file.name));
            let label = label(&path, episode, side);
            Some(Video {
                file,
                episode,
                label,
            })
        };
        let videos = files.iter().filter(|f| is_video(&f.name));
        Picker {
            files,
            videos: videos.filter_map(video).collect(),
        }
    }

    /// The one file that is the entry's episode, done or not. None when that is in doubt.
    /// `sources` are the library's.
    pub(crate) fn file_of(
        &self,
        entry: &Replacement,
        sources: &[String],
    ) -> Option<&'a TorrentFile> {
        if let [one] = self.files {
            return Some(one);
        }
        // One episode, with its subtitles or a sample beside it
        if let [one] = self.videos.as_slice() {
            let its = one.episode.is_none_or(|n| n == entry.episode);
            return its.then_some(one.file);
        }
        let old = entry.old.iter().map(|p| {
            let path = in_source(p, sources)?;
            // The library reads a number where a release's name has none: `02.mkv`
            let episode = episode_of(&path).unwrap_or(entry.episode);
            label(&path, Some(episode), side_of(&path)?)
        });
        let old: Vec<Label> = old.collect::<Option<_>>()?;
        let side = old.first()?.side;
        // A film or an opening beside the episodes is no season of its own
        let numbered = self.videos.iter().filter(|v| v.episode.is_some());
        let labels = numbered.filter_map(|v| v.label.as_ref());
        let alike = labels.filter(|l| l.side == side);
        let seasons: BTreeSet<Option<u32>> = alike.map(|l| l.season.map(|s| s.0)).collect();
        let several = seasons.len() > 1;
        let mine = self.videos.iter().filter(|v| {
            let is = |l: &Label| old.iter().all(|o| same(o, l, several));
            v.episode == Some(entry.episode) && v.label.as_ref().is_some_and(is)
        });
        let mut mine: Vec<&TorrentFile> = mine.map(|v| v.file).collect();
        // One that is skipped is still the episode's, unless another is not
        if mine.iter().any(|f| f.priority > 0) {
            mine.retain(|f| f.priority > 0);
        }
        match mine.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> TorrentFile {
        TorrentFile {
            name: name.to_string(),
            size: 100,
            progress: 1.0,
            priority: 1,
            episode: None,
        }
    }

    fn of_named(torrent: &str, old: &[&str], names: &[&str]) -> Option<String> {
        let files: Vec<TorrentFile> = names.iter().map(|n| file(n)).collect();
        let entry = Replacement {
            episode: 2,
            old: old.iter().map(|p| format!("/lib/{p}")).collect(),
            ..Default::default()
        };
        let sources = ["/lib".to_string(), "/lib/Disk 2".to_string()];
        let picker = Picker::new(torrent, &files);
        picker.file_of(&entry, &sources).map(|f| f.name.clone())
    }

    fn of(old: &[&str], names: &[&str]) -> Option<String> {
        of_named("Show", old, names)
    }

    #[track_caller]
    fn takes(old: &str, names: &[&str], want: &str) {
        assert_eq!(of(&[old], names).as_deref(), Some(want), "{old}");
    }

    #[track_caller]
    fn doubts(old: &str, names: &[&str]) {
        assert_eq!(of(&[old], names), None, "{old}");
    }

    const PLAIN: &str = "Show/Show - 02.mkv";
    const NEXT: &str = "Show/Show - 03.mkv";
    const FIRST: &str = "Show/Season 1/Show S01E02.mkv";
    const SECOND: &str = "Show/Season 2/Show - 02.mkv";
    const OVA: &str = "Show/OVA/Show - 02.mkv";

    #[test]
    fn samples_extras_and_subtitles_are_no_episode() {
        let beside = [
            "Show/Sample/show.s01e02.sample.mkv",
            "Show/show.s01e02-sample.mkv",
            "Show/Show NCOP2.mkv",
            "Show/Extras/Show - 02.mkv",
            "Show/Show - 02.ass",
            NEXT,
            PLAIN,
        ];
        takes(PLAIN, &beside, PLAIN);
        takes("Show/Show S01E02.mkv", &beside, PLAIN);
        let alone = ["Any/Any 02.mkv", "Any/Any 02.ass"];
        takes(PLAIN, &alone, alone[0]);
        doubts(PLAIN, &["Show/show.s01e02-sample.mkv", NEXT]);
    }

    #[test]
    fn an_ova_is_replaced_by_an_ova() {
        let named = "Show/Show OVA - 02.mkv";
        takes(PLAIN, &[OVA, PLAIN], PLAIN);
        takes(PLAIN, &[named, PLAIN], PLAIN);
        takes("Show OVA/Show - 02.mkv", &[OVA, PLAIN], OVA);
        takes("Show OVA/Show OVA - 02.mkv", &[named, PLAIN], named);
        takes(
            "Show OVA/Show OVA - 02.mkv",
            &[named, "Show/Show OVA - 01.mkv"],
            named,
        );
        doubts(PLAIN, &[OVA, NEXT]);
        doubts("Show OVA/Show OVA - 02.mkv", &[PLAIN, NEXT]);
    }

    #[test]
    fn the_season_has_to_be_the_old_files() {
        takes(FIRST, &[FIRST, SECOND, OVA], FIRST);
        takes("Show/Season 2/02.mkv", &[FIRST, SECOND], SECOND);
        doubts("Show/Season 3/02.mkv", &[FIRST, SECOND]);
        doubts(PLAIN, &[FIRST, SECOND]);
        assert_eq!(of(&[FIRST, SECOND], &[FIRST, SECOND]), None);
        // The second season is numbered on from the first
        let on = ["Show/Show S01E02.mkv", "Show/Show S02E13.mkv"];
        doubts("Show/Season 2/02.mkv", &on);
        doubts("Show/Season 2/02.mkv", &[PLAIN, NEXT]);
    }

    #[test]
    fn a_season_in_words_is_no_code_among_several() {
        let words = "Show Season 2/Show Season 2 - 02.mkv";
        let coded = ["Show/Show S02E02.mkv", "Show/Show S03E02.mkv"];
        doubts(words, &coded);
        takes("Show/Show S02E02.mkv", &coded, coded[0]);
        takes("Show/Season 2/02.mkv", &coded, coded[0]);
        let one = ["Show/Show S02E02.mkv", "Show/Show S02E03.mkv"];
        takes(words, &one, one[0]);
    }

    #[test]
    fn a_sequel_that_names_no_season_goes_with_its_own_name_only() {
        let coded = ["Show/Show S01E02.mkv", "Show/Show S02E02.mkv"];
        for old in [
            "Show II/Show II - 02.mkv",
            "Show II/Show II S01E02.mkv",
            "Show II/Show S01E02.mkv",
            "Show 2/Show 2 S01E02.mkv",
            "Show 2/S01E02.mkv",
            "Show.2.S01E02.1080p.mkv",
            "Show Final Season/Show - 02.mkv",
            "Show/Show Season 2 Part 2 - 02.mkv",
            "Show 2 (2023)/Season 01/Show 2 (2023) - S01E02.mkv",
            "Show 2 - Return/Show 2 - Return - S01E02.mkv",
            "Show Second Season/Show Second Season - S01E02.mkv",
            "Show Second Season/Show Second Season - 02.mkv",
            "Show (Second Season)/Show (Second Season) - 02.mkv",
            "Show Season 2/Show S01E02.mkv",
            "Show Zoku/Show Zoku - 02.mkv",
            "Show S/Show S - 02.mkv",
            "Show!!/Show!! - 02.mkv",
            "Show'/Show' - 02.mkv",
            "Other/Other - 02.mkv",
            "Show 2nd Season/Season 01/Show 2nd Season - S01E02.mkv",
            "Show/Show Season 2 - S01E02.mkv",
            "Show 2nd Season/Season 01/Show - S01E02.mkv",
            "Show/Final Season/Show - 02.mkv",
            "Show/Part 2/Show - 02.mkv",
            "Show/Part 2/02.mkv",
            "Show [Part 2]/Show - 02.mkv",
            "Show 1080p Part 2/Show - 02.mkv",
            "Title of Show Final Season/Show - 02.mkv",
            "Another Name/Show - 02.mkv",
            "Show II/[Kumo] Show (01-12)/Show - 02.mkv",
            "Another Final Season/Show/Show - 02.mkv",
        ] {
            doubts(old, &coded);
            doubts(old, &[FIRST, SECOND]);
            doubts(old, &[PLAIN, NEXT]);
        }
        let sequel = ["Show/Show II - 02.mkv", "Show/Show II - 03.mkv", PLAIN];
        takes(
            "Show II/[Kumo] Show II - 02 [1080p].mkv",
            &sequel,
            sequel[0],
        );
        takes(PLAIN, &sequel, PLAIN);
        takes(PLAIN, &[PLAIN, NEXT, "Show/Show - 04 - Part 2.mkv"], PLAIN);
        takes("Show (2019) [1080p]/Show - 02.mkv", &[PLAIN, NEXT], PLAIN);
    }

    #[test]
    fn a_year_counts_only_when_both_say_one() {
        let sequel = ["Show II - 02.mkv", "Show II - 03.mkv"];
        for old in [
            "Show II (2023)/Show II (2023) - S01E02.mkv",
            "Show II (2023)/Show.II.2023.S01E02.1080p.WEB-DL.mkv",
        ] {
            let got = of_named("Show II", &[old], &sequel);
            assert_eq!(got.as_deref(), Some(sequel[0]), "{old}");
        }
        let old = "Show II/Show.II.2023.S01E02.1080p.WEB-DL.mkv";
        let got = |torrent: &str| of_named(torrent, &[old], &sequel);
        assert!(got("[Kumo] Show II (2023)").is_some());
        assert!(got("Show.II.2023.1080p.WEB-DL").is_some());
        assert_eq!(got("Show II"), None);
        let old = ["Show (2003)/Show - 02.mkv"];
        let names = ["Show - 02.mkv", "Show - 03.mkv"];
        assert_eq!(of_named("[Kumo] Show (2019)", &old, &names), None);
        assert!(of_named("[Kumo] Show (2003)", &old, &names).is_some());
    }

    #[test]
    fn a_titles_number_is_no_year() {
        for show in [
            "Show SAC_2045",
            "Show 2045",
            "Show 2000",
            "Show 2000 (2019)",
        ] {
            let own = [format!("{show} - 02.mkv"), format!("{show} - 03.mkv")];
            let own = own.each_ref().map(String::as_str);
            for old in [
                format!("{show}/{show} S01E02.mkv"),
                format!("Show/{show} - 02.mkv"),
            ] {
                doubts(&old, &[PLAIN, NEXT]);
                doubts(&old, &["Show SAC S01E02.mkv", "Show SAC S01E03.mkv"]);
                assert_eq!(of_named("Show", &[PLAIN], &own), None, "{show}");
            }
            let old = format!("{show}/{show} S01E02.mkv");
            let got = of_named(show, &[&old], &own);
            assert_eq!(got.as_deref(), Some(own[0]), "{show}");
        }
    }

    #[test]
    fn a_mark_after_the_last_word_is_the_names() {
        let coded = ["Show S01E02.mkv", "Show S02E02.mkv"];
        for show in ["Show+", "Show.", "Show~", "Show..."] {
            let own = [format!("{show} - 02.mkv"), format!("{show} - 03.mkv")];
            let own = own.each_ref().map(String::as_str);
            for old in [
                format!("{show}/{show} S01E02.mkv"),
                format!("Show/{show} - 02.mkv"),
                format!("Show/[{show}][02][1080p].mkv"),
                format!("Show/[Kumo] {show} - 02 [1080p].mkv"),
                format!("{show}/02.mkv"),
            ] {
                doubts(&old, &coded);
                doubts(&old, &[PLAIN, NEXT]);
            }
            assert_eq!(of_named(show, &[PLAIN], &own), None, "{show}");
            let old = format!("{show}/{show} S01E02.mkv");
            let batch = format!("[Kumo] {show} (01-12) [1080p]");
            let got = of_named(&batch, &[&old], &own);
            assert_eq!(got.as_deref(), Some(own[0]), "{show}");
            let ova = format!("{show} OVA");
            assert_eq!(of_named(&ova, &[PLAIN], &own), None, "{show}");
        }
        let names = ["Dr. Show ~Return~ - 02.mkv", "Dr. Show ~Return~ - 03.mkv"];
        let old = ["Dr Show Return/Dr.Show.Return.S01E02.mkv"];
        assert!(of_named("Dr. Show Return", &old, &names).is_some());
    }

    #[test]
    fn a_first_bracket_can_be_more_than_a_group() {
        for old in [
            "Show/[OVA] Show - 02.mkv",
            "Show/[Special] Show - 02.mkv",
            "Show/[ONA] Show - 02.mkv",
            "Show/[1080p OVA] Show - 02.mkv",
            "Show/[Movie] Show - 02.mkv",
            "[Part 2] Show/Show - 02.mkv",
            "Show/[Show II][02][1080p].mkv",
            "Show/[Show Returns][02][1080p].mkv",
            "Show/[Show Returns] - 02.mkv",
            "[Show Returns]/Show - 02.mkv",
            "Show/[Kumo][Show Returns][02][1080p].mkv",
        ] {
            doubts(old, &[PLAIN, NEXT]);
            doubts(PLAIN, &[old, NEXT]);
        }
        for old in [
            "Show/[Show][02][1080p].mkv",
            "Show/[Kumo][Show][02][1080p].mkv",
            "Show/[Kumo] Show - 02.mkv",
            "[Kumo] Show/[Kumo] Show [02].mkv",
        ] {
            takes(old, &[PLAIN, NEXT], PLAIN);
        }
        let grouped = "Show/[Kumo] Show - 02.mkv";
        takes(PLAIN, &[grouped, NEXT], grouped);
    }

    #[test]
    fn an_ona_can_say_so_after_its_number() {
        for name in [
            "Show - 02 (ONA)",
            "Show - 02 ONA [1080p]",
            "Show - 02 [ONA]",
            "Show.S01E02.ONA.1080p.WEB-DL",
        ] {
            let ona = format!("Show/{name}.mkv");
            doubts(&ona, &[PLAIN, NEXT]);
            doubts(PLAIN, &[&ona, NEXT]);
            takes(
                &ona,
                &["Show/ONA/Show - 02.mkv", PLAIN],
                "Show/ONA/Show - 02.mkv",
            );
        }
        doubts("Show/Show - 02 (ONA)/Show - 02.mkv", &[PLAIN, NEXT]);
        takes("Show/Show (ONA) - 02.mkv", &[PLAIN, NEXT], PLAIN);
    }

    #[test]
    fn a_folder_shows_are_sorted_into_is_no_show() {
        for shelf in ["Anime", "Anime 2", "Top 100", "TV"] {
            takes(
                &format!("{shelf}/Show/Show - 02.mkv"),
                &[PLAIN, NEXT],
                PLAIN,
            );
            doubts(&format!("{shelf}/Show II/Show - 02.mkv"), &[PLAIN, NEXT]);
            doubts(&format!("{shelf}/02.mkv"), &[PLAIN, NEXT]);
        }
        doubts("Another 2/Show/Show - 02.mkv", &[PLAIN, NEXT]);
    }

    #[test]
    fn a_batchs_own_name_leaves_its_episodes_plain() {
        let names = ["Show - 02.mkv", "Show - 03.mkv"];
        for torrent in [
            "[Kumo-Subs] Show - 01 ~ 12 [1080p]",
            "[Kumo] Show (01-12) (1080p) [Batch]",
            "[Kumo] Show (01-12+OVA)",
            "Show + Specials",
            "Show Season 1 + OVA",
            "Show.S01.1080p.BluRay.x265-KUMO",
            "Show (ONA)",
            "Show Vol. 2",
        ] {
            let got = of_named(torrent, &[PLAIN], &names);
            let volume = torrent == "Show Vol. 2";
            assert_eq!(got.is_some(), !volume, "{torrent}");
            let ova = ["Show OVA/Show OVA - 02.mkv"];
            assert_eq!(of_named(torrent, &ova, &names), None, "{torrent}");
        }
        for torrent in ["Show S02 1080p", "Show 2 - 01 ~ 12", "Show OVA", "Show II"] {
            assert_eq!(of_named(torrent, &[PLAIN], &names), None, "{torrent}");
        }
        let volumes = ["Show/Vol. 2/Show - 02.mkv", "Show/Vol. 2/Show - 03.mkv"];
        takes(PLAIN, &volumes, volumes[0]);
        for old in [
            "Show - 02/Show - 02.mkv",
            "Show (ONA)/02 - Start.mkv",
            "Show/Show 02.mkv",
        ] {
            takes(old, &names, names[0]);
        }
    }

    #[test]
    fn the_librarys_own_folder_says_nothing_of_a_show() {
        takes("Disk 2/Show/Show - 02.mkv", &[PLAIN, NEXT], PLAIN);
        doubts("Disk 2/Show - 2nd Season/02.mkv", &[PLAIN, NEXT]);
        doubts("Disk 2/02.mkv", &[PLAIN, NEXT]);
    }

    #[test]
    fn an_ova_is_of_its_season() {
        let old = "Show/Season 1 OVA/Show OVA - 02.mkv";
        let second = "Show/Season 2 OVA/Show OVA - 02.mkv";
        doubts(old, &[second, FIRST]);
        takes(second, &[second, old], second);
        takes(old, &[second, old], old);
        doubts("Show/OVA/Show OVA - 02.mkv", &[second, old]);
    }

    #[test]
    fn a_film_beside_the_episodes_is_no_season() {
        let names = ["Show S01E02.mkv", "Show S01E03.mkv", "Show The Movie.mkv"];
        takes(PLAIN, &names, names[0]);
    }

    #[test]
    fn a_season_is_read_whatever_stands_for_the_spaces() {
        let first = ["Show/Show S01E02.mkv", "Show/Show S01E03.mkv"];
        let second = ["Show/Show S02E02.mkv", "Show/Show S02E03.mkv"];
        for old in [
            "Show/[Kumo]_Show_S2_-_02_[1080p].mkv",
            "Show/Show_S02E02.mkv",
            "Show/Show.S02E02.1080p.WEB-DL.mkv",
            "Show.Season.2.1080p.BluRay/Show - 02.mkv",
            "Show/Season_2/Show_-_02.mkv",
            "Show [Season 2]/Show - 02.mkv",
            "Show (1080p Season 2)/Show - 02.mkv",
            "Show/[Kumo] Show - 02 (Season 2) [1080p].mkv",
            "Show/Show.S02E02.1080p.WEB.H264-KUMO/02.mkv",
        ] {
            doubts(old, &[PLAIN, NEXT]);
            doubts(old, &first);
            takes(old, &second, second[0]);
        }
    }

    #[test]
    fn a_folder_for_a_side_of_the_show_is_no_season() {
        for folder in ["ONA", "OVA & Specials", "Specials + OVA", "Specials", "SP"] {
            let side = format!("Show/{folder}/Show - 02.mkv");
            doubts(&side, &[PLAIN, NEXT]);
            doubts(PLAIN, &[&side, NEXT]);
        }
        let ona = "Show/ONA/Show - 02.mkv";
        takes(ona, &[ona, PLAIN, OVA], ona);
        takes("Show ONA/Show ONA - 02.mkv", &[ona, PLAIN], ona);
        // The file's own word goes before that of a folder for more
        let named = "Show/OVA & Specials/Show OVA - 02.mkv";
        takes("Show/OVA/Show OVA - 02.mkv", &[named, PLAIN], named);
    }

    #[test]
    fn the_tags_of_a_release_are_no_name() {
        let names = ["Show - 02.mkv", "Show - 03.mkv"];
        for torrent in [
            "[Kumo] Show (BD 1080p)",
            "[Kumo] Show (WEB 1080p HEVC x265 10bit) [Dual Audio]",
            "[Kumo] Show (Dual Audio 1080p)",
            "[Kumo] Show (2019) (Season 1) [BD 1080p]",
            "Show S01 Dual Audio 1080p",
            "Show Complete Series",
            "Show Complete Season 1 1080p",
            "Show + Movie",
            "Show S01 + OVA + Movie [1080p]",
            "Show BD",
            "Show TV",
            "Show S01 Season Pack",
            "Show BD-BOX",
            "Show (English Dub)",
            "Show (Weekly)",
            "Show CR WEB-DL 1080p",
            "Show.S01.MULTi.1080p.BluRay.x265-KUMO",
            "Show.S01.DUAL.1080p.WEB.H264-KUMO",
            "Show.S01.PROPER.JAPANESE.1080p.WEB.H264-KUMO",
            "Show Remastered 1080p",
            "[Kumo] Show (01-12) [v2] [1080p]",
            "[Kumo] Show - 01-12 [v2] [1080p]",
        ] {
            let got = of_named(torrent, &[PLAIN], &names);
            assert_eq!(got.as_deref(), Some(names[0]), "{torrent}");
        }
        for old in [
            "Show {tvdb-1234}/Season 01/Show - S01E02 - Start [Bluray-1080p].mkv",
            "Show (2019) {tmdb-1234}/Show - 02.mkv",
            "Show [tvdbid-1234]/Show - 02.mkv",
            "Show/[Kumo] Show - 02 [1080p]/[Kumo] Show - 02 [1080p].mkv",
            "Show/Show.S01E02.1080p.WEB.H264-KUMO/show.s01e02.1080p.web.h264-kumo.mkv",
        ] {
            takes(old, &names, names[0]);
        }
    }

    #[test]
    fn digits_of_another_script_are_read_without_a_fall() {
        doubts("Show 20\u{661}\u{669}/Show - 02.mkv", &[PLAIN, NEXT]);
        doubts(
            "Show/Show 20\u{661}\u{669} - 02.mkv",
            &["シーズン２/02.mkv", NEXT],
        );
    }

    #[test]
    fn a_word_in_brackets_is_a_tag_or_a_doubt() {
        let other = ["Show [R2] - 02.mkv", "Show [R2] - 03.mkv"];
        assert_eq!(of_named("[Kumo] Show [R2] [1080p]", &[PLAIN], &other), None);
        doubts("Show/[Kumo][1080p] Show [R2] - 02.mkv", &[PLAIN, NEXT]);
        doubts("Show/Show - 02 [R2].mkv", &[PLAIN, NEXT]);
        doubts("Show/Show - 02 (Part 2) [1080p].mkv", &[PLAIN, NEXT]);
        doubts("Show/Show - 02 [1080p][Part 2].mkv", &[PLAIN, NEXT]);
        doubts("Show [1080p Part 2]/Show - 02.mkv", &[PLAIN, NEXT]);
        doubts("Show/Show Web - 02.mkv", &[PLAIN, NEXT]);
        for old in [
            "Show/Show - 02 (The Start) [1080p][Kumo].mkv",
            "Show/[Kumo] Show - 02 [Dual Audio][1080p CR WEB-DL AVC AAC][MultiSub].mkv",
            "Show/[Kumo]_Show_-_02_[BD][0A1B2C3D].mkv",
            "Show/Show - S01E02 - The Start [Bluray-1080p][AAC 2.0]-Kumo.mkv",
            "Show/Show - 02 1080p [Kumo].mkv",
            "Show/[Kumo] Show - 02 [v0][1080p].mkv",
        ] {
            takes(old, &[PLAIN, NEXT], PLAIN);
        }
    }

    #[test]
    fn a_number_at_the_end_of_a_title_is_no_version() {
        let third = ["Show V3 - 01.mkv", "Show V3 - 02.mkv"];
        assert_eq!(of_named("[Kumo] Show V3", &[PLAIN], &third), None);
        doubts("Show/Show [V3] - 02 [v2].mkv", &[PLAIN, NEXT]);
        doubts("Show [V3]/Show - 02.mkv", &[PLAIN, NEXT]);
        let old = ["Show V3/Show V3 - 02v2.mkv"];
        let got = of_named("[Kumo] Show V3 - 01-12v2 [1080p]", &old, &third);
        assert_eq!(got.as_deref(), Some(third[1]));
    }

    #[test]
    fn an_ova_can_say_so_after_its_number() {
        for tag in [
            "[OVA]",
            "(OVA)",
            "[OVA] [1080p]",
            "[1080p] [OVA]",
            "[1080p OVA]",
        ] {
            let ova = format!("Show/[Kumo] Show - 02 {tag}.mkv");
            doubts(PLAIN, &[&ova, NEXT]);
            doubts(&ova, &[PLAIN, NEXT]);
        }
        let ova = "Show/[Kumo] Show - 02 [OVA].mkv";
        takes("Show/OVA/Show - 02.mkv", &[ova, PLAIN], ova);
    }

    #[test]
    fn a_batch_says_its_range_after_any_name() {
        for show in ["Show 100", "Show 2202", "Show Part 2", "Show 2", "Show"] {
            for range in [
                "- 01 ~ 24 [1080p]",
                "- 01-24",
                "(01-24)",
                "(01 ~ 24 BD 1080p)",
                "Episodes 01-24 [1080p]",
                "Ep 1-24",
                "- 01 ~ 24 END",
                "(1-24) [Batch]",
            ] {
                let torrent = format!("[Kumo] {show} {range}");
                let names = [
                    format!("[Kumo] {show} - 02 [1080p].mkv"),
                    format!("[Kumo] {show} - 03 [1080p].mkv"),
                ];
                let names = [names[0].as_str(), names[1].as_str()];
                let old = format!("{show}/{show} - 02.mkv");
                let got = of_named(&torrent, &[&old], &names);
                assert_eq!(got.as_deref(), Some(names[0]), "{torrent}");
            }
        }
    }

    #[test]
    fn a_batch_of_seasons_is_named_in_many_ways() {
        let names = [FIRST, "Show/Season 2/Show S02E02.mkv"];
        for torrent in [
            "[Kumo] Show (Season 1-3) [1080p]",
            "[Kumo] Show (Seasons 1-3)",
            "[Kumo] Show (Season 01-03 + OVA) [1080p]",
            "[Kumo] Show (S01-S03)",
            "Show Seasons 1-3 1080p",
            "Show S01-S03 Complete Series",
        ] {
            let got = of_named(torrent, &[names[1]], &names);
            assert_eq!(got.as_deref(), Some(names[1]), "{torrent}");
        }
    }

    #[test]
    fn a_skipped_file_is_still_the_episodes() {
        let mut files = [file(PLAIN), file(NEXT), file("Show/Show - 02v2.mkv")];
        files[0].priority = 0;
        let entry = Replacement {
            episode: 2,
            old: vec![format!("/lib/{PLAIN}")],
            ..Default::default()
        };
        let sources = ["/lib".to_string()];
        let got = |files: &[TorrentFile]| {
            let one = Picker::new("Show", files)
                .file_of(&entry, &sources)?
                .clone();
            Some(one.name)
        };
        assert_eq!(got(&files[..2]).as_deref(), Some(PLAIN));
        assert_eq!(got(&files).as_deref(), Some("Show/Show - 02v2.mkv"));
    }

    #[test]
    fn a_long_batch_has_every_episode_of_its_own() {
        let name = |n: u32| format!("Show/[Kumo] Show - {n:03} (1080p) [0A1B2C3D].mkv");
        let files: Vec<TorrentFile> = (1..=500).map(|n| file(&name(n))).collect();
        let sources = ["/lib".to_string()];
        let picker = Picker::new("[Kumo] Show (001-500) [1080p]", &files);
        for n in 1..=500 {
            let entry = Replacement {
                episode: n,
                old: vec![format!("/lib/Show/Show - {n:03}.mkv")],
                ..Default::default()
            };
            let new = picker.file_of(&entry, &sources).map(|f| f.name.clone());
            assert_eq!(new, Some(name(n)));
        }
    }
}
