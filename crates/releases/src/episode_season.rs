//! Which season an episode is of, by the names it goes under. Replacing an episode moves
//! files to the trash, so old files, new files and releases are all read here (#2197), and
//! a name whose season is in doubt matches nothing: a second download costs less than the
//! wrong season's file.
//!
//! A file's own name comes first, then its nearest folder's, then the torrent's or the
//! show's. What a release title says is read by [`facts`]; this adds what stands around
//! it. A name is first held against what the show is called, and any word it has left
//! before its season or its episode puts it in doubt: `Example Show Harbour Arc - 03` is
//! no episode of the first season, whatever it is one of.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use anibeam_contract::CoreError;
use anibeam_foundation::names::without_video_extension;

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

/// Words that are a release's and not a show's.
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\b)(?:[0-9]{3,4}[pi]|[48]k|uhd|hdr|web|web-?dl|web-?rip|bd|bd-?rip|bd-?remux|remux|blu-?ray|dvd|dvd-?rip|hdtv|[xh][ .]?26[45]|hevc|avc|av1|(?:8|10)-?bits?|hi10p?|flac|aac|e?ac3|ddp?|opus|batch|complete|dual[ -]audio|multi|multi-?subs?|(?:eng(?:lish)?|jap(?:anese)?)|subs?|subbed|dub|dubbed|raw|repack|proper|remastered|uncensored|uncut|end|tv|ona|v[0-9])(?-u:\b)",
    )
    .expect("tag compiles")
});
/// `Complete Season` and the like: a pack's words, which name no season.
static WHOLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:complete\s+(?:series|collection|season)|all\s+seasons|season\s+pack)(?-u:\b)")
        .expect("whole compiles")
});
/// `[Lumen]`, `(2019)`.
static BRACKETS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[([^\]]*)\]|\(([^)]*)\)").expect("brackets compile"));
/// `02x03`, as the library's classifier reads it.
static SEASON_X_EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[\s-]([0-9]{1,2})x[0-9]{2,3}(?-u:\b)").expect("season x episode compiles")
});
/// An episode's number where no marker leads it in: padded, as a sequel's never is.
static PADDED_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|\s)0[0-9]{1,2}(?:v[0-9])?(?:\s|$)").expect("padded number compiles")
});
/// In a file's name, the one right after the show's (the last of them: `Example Show 2 12`),
/// or one that ends it.
static LEADING_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:\s*[0-9]{1,3})*?(\s*[0-9]{1,4}(?:v[0-9])?)(?:\s+[^0-9\s]|\s*$)")
        .expect("leading number compiles")
});
static LAST_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[\s-][0-9]{1,4}(?:v[0-9])?\s*$").expect("last number compiles")
});
/// The later part of a season, whose episodes may start again at 1.
static LATER_PART: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:(?:part|cour|pt)\s*(?:[2-9]|II|III|IV)|(?:2nd|3rd|second|third)\s+(?:part|cour))(?-u:\b)")
        .expect("later part compiles")
});
/// A name that is a season and nothing else.
static ONLY_A_SEASON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:season|s)\s*[0-9]{1,2}|[0-9]{1,2}(?:st|nd|rd|th)\s+season)\s*$")
        .expect("only a season compiles")
});
/// Where a show's name starts to say which part of the show it is, past its first word:
/// `Example Show |The Final Season`, `|II`, `|2`, `|OVA`.
static PART_FROM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:\s|-|:)(?:(?i:(?:the\s+)?(?:seasons?|s[0-9]{1,2}|[0-9]{1,2}(?:st|nd|rd|th)\s+season|part|cour|final|zoku|second|third|fourth|fifth|sequel|ovas?|oads?|specials?))(?-u:\b)|(?:II|III|IV|VI|VII|VIII|IX|XI|XII)(?-u:\b)|(?:[2-9]|1[0-9]|20)\s*$)",
    )
    .expect("part from compiles")
});
/// A folder's words that say how its files are kept, not what they are of: `Disc 1`.
static KEPT_AS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?:disc|disk|cd|dvd|bd|vol|volume|episodes?|videos?|main|series)\s*[0-9]*\s*)+$",
    )
    .expect("kept as compiles")
});

fn is_extra(word: &str) -> bool {
    matches!(
        word,
        "ova" | "ovas" | "oad" | "oads" | "sp" | "special" | "specials" | "extra" | "extras"
    )
}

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

/// A name's words as compared, each with where it ends: lower case, years left out.
fn words_at(name: &str) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut word = String::new();
    let mut push = |word: &mut String, end: usize| {
        if !word.is_empty() && !grid::YEAR_RE.is_match(word) {
            out.push((std::mem::take(word), end));
        }
        word.clear();
    };
    for (i, c) in name.char_indices() {
        match c {
            c if c.is_alphanumeric() => word.extend(c.to_lowercase()),
            // `Journey's`
            '\'' | '’' => {}
            '×' => word.push('x'),
            c => {
                push(&mut word, i);
                if c == '&' {
                    push(&mut "and".to_string(), i + 1);
                }
            }
        }
    }
    push(&mut word, name.len());
    out
}

fn words(name: &str) -> Vec<String> {
    words_at(name).into_iter().map(|(w, _)| w).collect()
}

/// A text without its brackets, and what each held.
fn unbracket(text: &str) -> (String, Vec<&str>) {
    let inside = BRACKETS
        .captures_iter(text)
        .filter_map(|c| c.get(1).or(c.get(2)))
        .map(|m| m.as_str())
        .collect();
    (BRACKETS.replace_all(text, " ").into_owned(), inside)
}

/// Whether words hint at a part of a show without a season that can be read: `Final`,
/// `Part`, a numeral, an arc, a non-Latin season mark.
fn hints(text: &str) -> bool {
    let text = WHOLE.replace_all(text, " ");
    grid::SEASON_WORD_RE.is_match(&text)
        || grid::SEASON_SCRIPT_RE.is_match(&text)
        || text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| grid::numeral(w).is_some())
        || words(&text)
            .iter()
            .any(|w| matches!(w.as_str(), "arc" | "saga"))
}

/// The one season these make, or the pack: the same number as a code and in words is that
/// season by either count, and two numbers that are no span are in doubt.
fn seasons_of(all: &BTreeSet<(u32, bool)>, span: bool) -> Said {
    let numbers: BTreeSet<u32> = all.iter().map(|(n, _)| *n).collect();
    let ways: BTreeSet<bool> = all.iter().map(|(_, w)| *w).collect();
    match (numbers.first(), numbers.len(), ways.len()) {
        (None, ..) => Said::Nothing,
        (Some(&n), 1, 2) => Said::One(Season::Number(n)),
        (Some(_), 1, _) => Said::One(
            all.first()
                .map_or(Season::Own, |(n, w)| Season::stated(*n, *w)),
        ),
        (_, _, 2) if !span => Said::Unclear,
        _ => Said::Several(all.iter().map(|(n, w)| Season::stated(*n, *w)).collect()),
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

impl OnDisk<'_> {
    /// The person gave its season. A fix that gave only the episode leaves the names to say.
    fn settles(&self) -> bool {
        self.fixed && self.stored.is_some()
    }
}

/// What a show in the library is called.
#[derive(Default)]
pub struct Titles {
    /// The names its match goes by.
    pub own: Vec<String>,
    /// Those of the season its match follows.
    pub before: Vec<String>,
}

/// What a name is of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    /// A video.
    File,
    /// A folder inside a show or a torrent.
    Folder,
    /// A release.
    Release,
    /// A torrent or its own folder, where the release it came as is known: it can be called
    /// anything, and then says nothing.
    Torrent,
}

/// Which of the show's names another one opens with.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Called {
    /// The one its folder or its match has, which is this part of the show's.
    Own,
    /// The shorter one every season goes by.
    Any,
}

/// Reads names beside one show.
pub struct Reader {
    folder: String,
    names: Vec<(Vec<String>, Called)>,
    /// One of the show's names has a sequel's mark: `Example Show'`.
    marked: bool,
    /// The folder or the match says this is a later part of a show, so a name every season
    /// goes by is not surely of this one.
    later: bool,
    /// It holds the show's extras, which are numbered apart from every season.
    extras: bool,
    /// The season of a file here whose name states none; None when that is in doubt.
    own: Option<Season>,
    /// The files are read, so `own` stands.
    settled: bool,
}

impl Reader {
    /// The reader for a show that is not in the library.
    pub fn new_show() -> Reader {
        Reader {
            folder: String::new(),
            names: Vec::new(),
            marked: false,
            later: false,
            extras: false,
            own: Some(Season::Number(1)),
            settled: true,
        }
    }

    /// The reader for the show in `folder` that is called `titles` and has `files`.
    pub fn of(folder: &str, titles: &Titles, files: &[OnDisk]) -> Reader {
        let folder = folder.trim_end_matches(['/', '\\']);
        let above = folder[..folder.len() - last_part(folder).len()].trim_end_matches(['/', '\\']);
        let body = body(last_part(folder));
        let (outside, inside) = unbracket(&body);
        let name = untagged(&outside);
        let short = PART_FROM.find(name).map(|m| &name[..m.start()]);
        let (all, _) = facts::seasons_said(&body);
        let mut said = seasons_of(&all, facts::spans_seasons(&body));
        let later_by_name =
            short.is_some() || inside.iter().any(|b| hints(b)) || !titles.before.is_empty();
        if LATER_PART.is_match(&body) || (said == Said::Nothing && later_by_name) {
            said = Said::Unclear;
        }
        let whole = words(name);
        let bare = !whole.is_empty() && whole.iter().all(|w| is_extra(w));
        let extras = bare
            || (short.is_some() && whole.last().is_some_and(|w| is_extra(w)))
            || inside.iter().any(|b| only_extras(b));
        let only_season = ONLY_A_SEASON.is_match(&body);
        // `Example Show/Season 2` and `Example Show/OVA` go by the folder above
        let parent = (bare || only_season).then(|| self::body(last_part(above)));
        let mut names: Vec<(Vec<String>, Called)> = Vec::new();
        let mut call = |name: Vec<String>, called| {
            if !name.is_empty() && !names.iter().any(|(n, _)| *n == name) {
                names.push((name, called));
            }
        };
        for t in &titles.before {
            call(words(t), Called::Any);
        }
        match (&parent, short) {
            (Some(parent), _) => {
                let (parent, _) = unbracket(parent);
                let cut = PART_FROM.find(&parent).map_or(parent.len(), |m| m.start());
                call(words(&parent[..cut]), Called::Any);
            }
            (None, short) => {
                call(short.map(words).unwrap_or_default(), Called::Any);
                // The pack the folder came as is no name of one season
                if !matches!(said, Said::Several(_)) {
                    call(whole, Called::Own);
                }
            }
        }
        let later = match &said {
            Said::One(s) => s.number() > Some(1),
            Said::Unclear => true,
            _ => extras,
        };
        for t in &titles.own {
            // A title that names a season is read by it
            if facts::seasons_said(t).0.is_empty() && !LATER_PART.is_match(t) {
                call(words(t), if later { Called::Own } else { Called::Any });
            }
        }
        let mut reader = Reader {
            folder: folder.to_string(),
            marked: std::iter::once(last_part(folder))
                .chain(titles.own.iter().map(String::as_str))
                .any(|n| grid::MARKS_RE.is_match(n)),
            names,
            later: later || extras,
            extras,
            own: None,
            settled: false,
        };
        reader.own = if extras || LATER_PART.is_match(&body) {
            Some(Season::Own)
        } else {
            reader.by_its_files(&said, short.map(|s| &name[s.len()..]), only_season, files)
        };
        reader.settled = true;
        reader
    }

    /// The season of the names that state none, by what the folder `said` and `part`, its
    /// words for that, and by the files in it.
    fn by_its_files(
        &self,
        said: &Said,
        part: Option<&str>,
        only_season: bool,
        files: &[OnDisk],
    ) -> Option<Season> {
        // The seasons the files' own names state, and those the scan gave the rest by the
        // folders above the show
        let (mut named, mut stored) = (BTreeSet::new(), BTreeSet::new());
        for f in files.iter().filter(|f| !f.settles()) {
            match self.in_folders(f.path) {
                // The scan makes every episode 0 a special
                Said::Nothing if f.stored == Some(0) => {}
                Said::Nothing => {
                    stored.insert(f.stored.unwrap_or(1));
                }
                Said::One(Season::Number(0)) => {}
                Said::One(s) => {
                    named.insert(s.number());
                }
                _ => {
                    named.insert(Some(0));
                }
            }
        }
        let only = |set: &BTreeSet<u32>| set.first().copied().filter(|_| set.len() == 1);
        let named = match (named.first().copied(), named.len()) {
            (None, _) => None,
            (Some(only), 1) => Some(only),
            _ => Some(Some(0)),
        };
        match said {
            Said::Several(_) | Said::Every => None,
            Said::One(s) if only_season => s.number().map(Season::Number),
            // The folder and every file agree on the number, so here both count alike
            Said::One(s) if named == Some(s.number()) => s.number().map(Season::Number),
            Said::One(s) => Some(*s),
            Said::Nothing if stored.is_empty() => Some(Season::Number(1)),
            Said::Nothing => only(&stored).map(Season::Number),
            Said::Unclear => {
                let numeral = part.and_then(words_numeral);
                let number = part.and_then(|p| p.trim().parse::<u32>().ok());
                let agrees = |n: u32| numeral.or(number).is_none_or(|m| m == n);
                match named {
                    Some(Some(n)) if n > 1 && agrees(n) => Some(Season::Number(n)),
                    // Its files count from 1 by the show's own name: `Example Show II S01E03`
                    Some(None) => Some(Season::Own),
                    Some(Some(n)) if n > 1 => Some(Season::Own),
                    Some(_) => None,
                    None => match only(&stored) {
                        Some(n) if n > 1 => Some(Season::Number(n)),
                        None if stored.len() > 1 => None,
                        _ => Some(numeral.map_or(Season::Own, Season::Words)),
                    },
                }
            }
        }
    }

    /// The longest of the show's names, or of `also`, that `body` opens with, and where it
    /// ends there. `Re:Zero` and `ReZero` are one name.
    fn called(&self, body: &str, also: &[Vec<String>]) -> Option<(Called, usize)> {
        let words = words_at(body);
        let known = self.names.iter().map(|(n, c)| (n, *c));
        known
            .chain(also.iter().map(|n| (n, Called::Any)))
            .filter_map(|(name, called)| {
                let name = name.concat();
                let mut so_far = String::new();
                let end = words.iter().find_map(|(w, end)| {
                    so_far.push_str(w);
                    (so_far == name).then_some(*end)
                })?;
                Some((end, called))
            })
            .max()
            .map(|(end, called)| (called, end))
    }

    /// What one name says. `also` is what the release it came in calls the show.
    fn says(&self, name: &str, of: Of, also: &[Vec<String>]) -> Said {
        let body = body(name);
        // `Example Show / Rei no Bangumi - 03`: the part that opens with a name of the show
        let mut from = 0;
        let mut called = self.called(&body, also);
        if of == Of::Release || of == Of::Torrent {
            for (at, _) in body.match_indices(['/', '|']) {
                if called.is_none() {
                    called = self.called(&body[at + 1..], also);
                    from = at + 1;
                }
            }
            if called.is_none() {
                from = 0;
            }
        }
        let aside = body[..from].trim_end_matches(['/', '|']);
        let body = &body[from..];
        let (known, rest) = match called {
            Some((c, end)) => (Some(c), &body[end..]),
            None => (None, body),
        };
        if !self.marked
            && !self.folder.is_empty()
            && known.is_some()
            && grid::MARKS_RE.is_match(body[..body.len() - rest.len()].trim_end_matches('.'))
            || (!self.marked && known.is_some() && opens_with_a_mark(rest))
        {
            return Said::Unclear;
        }

        // All before the episode's number, however it is written: past it is the episode's
        // title, which can hold any word
        let coded: BTreeSet<u32> = facts::SEASON_EPISODE
            .captures_iter(rest)
            .chain(SEASON_X_EPISODE.captures_iter(rest))
            .filter_map(|c| c[1].parse().ok())
            .collect();
        let episode = episode_at(rest, of == Of::File);
        let (text, after) = rest.split_at(episode.unwrap_or(rest.len()));
        // The show's other name after a slash is no more of its season
        let (text, other) = text
            .split_once(['/', '|'])
            .map_or((text, ""), |(a, b)| (a, b));
        let (mut stated, season_at) = facts::seasons_said(text);
        let mut span = facts::spans_seasons(text);
        if stated.is_empty() {
            for held in BRACKETS
                .captures_iter(after)
                .filter_map(|c| c.get(1).or(c.get(2)))
            {
                if ONLY_A_SEASON.is_match(held.as_str()) {
                    stated.extend(facts::seasons_said(held.as_str()).0);
                }
            }
        }
        if let (Some(&first), Some(&last)) = (coded.first(), coded.last()) {
            // `S01E01-S03E12`
            span |= first != last;
            stated.extend((first..=last).map(|n| (n, false)));
        }
        let said = seasons_of(&stated, span);

        // What the name has left between the show and its season or episode
        let named = &text[..season_at.unwrap_or(text.len())];
        let whole = facts::COMPLETE_PACK_WORD.is_match(text);
        let named = WHOLE.replace_all(named, " complete ");
        let (outside, inside) = unbracket(&named);
        // A pack's tags follow its name, and end it
        let (outside, tags) = match (episode, season_at) {
            (None, None) => {
                let end = TAG
                    .find(&outside)
                    .map(|m| m.start())
                    .into_iter()
                    .chain(outside.find(" +"))
                    .min()
                    .unwrap_or(outside.len());
                outside.split_at(end)
            }
            _ => (outside.as_str(), ""),
        };
        let left = words(&TAG.replace_all(outside, " "));
        let past = &text[season_at.unwrap_or(text.len())..];
        let past_extra = !past.contains(['+', '&', '[', '('])
            && words(&TAG.replace_all(past, " "))
                .iter()
                .any(|w| is_extra(w));
        let bracketed = inside.iter().any(|b| {
            hints(b)
                || only_extras(b)
                // Before an episode's number even an unknown word there may be an arc's
                || (episode.is_some()
                    && self.called(b, also).is_none()
                    && !words(&TAG.replace_all(b, " ")).is_empty())
        });
        if said == Said::Unclear
            || LATER_PART.is_match(text)
            || past_extra
            || (season_at.is_none() && (bracketed || hints(tags)))
            || hints(other)
            || hints(aside)
        {
            return Said::Unclear;
        }

        if known == Some(Called::Own) && left.is_empty() {
            // Its extras, or a sequel whose own episodes are coded from the first season
            let first = self.later && said == Said::One(Season::Number(1));
            if first || self.extras && said != Said::One(Season::Number(0)) {
                return Said::One(self.own_first());
            }
        }
        if let (Some(Called::Own), true, Some(Season::Words(n)), Said::One(Season::Code(m))) =
            (known, left.is_empty(), self.own, &said)
            && n == *m
        {
            // `Example Show II S02E03`, where the numeral is in the show's own name
            return Said::One(Season::Number(n));
        }
        let sequel = match left.as_slice() {
            [one] => words_numeral(outside).or_else(|| one.parse().ok()),
            _ => None,
        };
        match said {
            Said::Nothing if known.is_none() => {
                let nothing = words(&TAG.replace_all(outside, " ")).is_empty();
                let kept = of == Of::Folder && KEPT_AS.is_match(outside.trim());
                match (nothing || kept, of) {
                    (true, _) if whole => Said::Every,
                    (true, _) => Said::Nothing,
                    // A folder or file that is only a numeral, `II`
                    (_, Of::Folder) if sequel.is_some() && words_numeral(outside).is_some() => {
                        Said::One(Season::stated(sequel.unwrap_or(1), true))
                    }
                    (_, Of::Torrent) => Said::Nothing,
                    _ => Said::Unclear,
                }
            }
            Said::Nothing => match (left.is_empty(), words_numeral(outside)) {
                (true, _) if whole => Said::Every,
                (true, _) if known == Some(Called::Own) && self.later && self.settled => {
                    self.own.map_or(Said::Unclear, Said::One)
                }
                (true, _) => Said::Nothing,
                (false, Some(n)) if left.len() == 1 => Said::One(Season::stated(n, true)),
                _ => Said::Unclear,
            },
            // `Example Show II S02E03` says it twice; any other word before the season may
            // make it another show's
            said if known.is_some() && !left.is_empty() => match (&said, sequel) {
                (Said::One(s), Some(n)) if s.number() == Some(n) => Said::One(Season::Number(n)),
                _ => Said::Unclear,
            },
            _ if known.is_none() && hints(outside) => Said::Unclear,
            said => said,
        }
    }

    /// The season of the show's own name with a first season's code.
    fn own_first(&self) -> Season {
        match self.own {
            Some(own @ (Season::Words(_) | Season::Number(_))) if self.extras => own,
            _ => Season::Own,
        }
    }

    /// What a folder inside a show or a torrent says.
    fn folder_says(&self, name: &str, also: &[Vec<String>]) -> Said {
        let body = body(name);
        if ONLY_A_SEASON.is_match(unbracket(&body).0.trim()) {
            // The library's own layout, which goes by either count
            let (all, _) = facts::seasons_said(&body);
            return match all.first() {
                Some((n, _)) => Said::One(Season::Number(*n)),
                None => Said::Unclear,
            };
        }
        let all = words(&unbracket(&body).0);
        if !all.is_empty() && all.iter().all(|w| is_extra(w)) {
            // Specials are season 0; an OVA's episodes are numbered apart from everything
            return if all.iter().all(|w| w.starts_with("sp")) {
                Said::One(Season::Number(0))
            } else {
                Said::Unclear
            };
        }
        self.says(name, Of::Folder, also)
    }

    /// What a file on disk says, by its name and the folders up to the show's.
    fn in_folders(&self, path: &str) -> Said {
        // Listed under another path than its show, only its own name is sure
        let inside = path.strip_prefix(&self.folder).unwrap_or(last_part(path));
        let mut parts = inside.trim_start_matches(['/', '\\']).rsplit(['/', '\\']);
        let file = self.says(parts.next().unwrap_or(inside), Of::File, &[]);
        std::iter::once(file)
            .chain(parts.map(|folder| self.folder_says(folder, &[])))
            .find(|said| *said != Said::Nothing)
            .unwrap_or(Said::Nothing)
    }

    /// The season of a file the library has; None when it is in doubt.
    pub fn on_disk(&self, file: &OnDisk) -> Option<Season> {
        if file.settles() {
            return file.stored.map(Season::Number);
        }
        match self.in_folders(file.path) {
            said if self.extras => said.one().filter(|s| *s == Season::Number(0)).or(self.own),
            Said::Nothing => self.own,
            said => said.one(),
        }
    }

    /// The season of the file at `path` in the torrent `name`, which came as the release
    /// `title` where that is known; None when it is in doubt.
    pub fn in_torrent(&self, path: &str, name: &str, title: Option<&str>) -> Option<Season> {
        // What a release that is surely this show's calls it, its files can call it too
        let also: Vec<Vec<String>> = [Some(name), title]
            .into_iter()
            .flatten()
            .filter(|n| self.release(n) != Said::Unclear)
            .flat_map(|n| {
                let body = body(n);
                let end = episode_at(&body, false).unwrap_or(body.len());
                let (outside, _) = unbracket(&body[..end]);
                let name = untagged(&outside);
                PART_FROM
                    .find(name)
                    .map_or(name, |m| &name[..m.start()])
                    .split(['/', '|'])
                    .map(words)
                    .collect::<Vec<_>>()
            })
            .filter(|w| !w.is_empty())
            .collect();
        let loose = if title.is_some() {
            Of::Torrent
        } else {
            Of::Release
        };
        let folders: Vec<&str> = path.split(['/', '\\']).collect();
        let (file, folders) = folders.split_last().unwrap_or((&path, &[]));
        let mut said = vec![self.says(file, Of::File, &also)];
        for (depth, folder) in folders.iter().enumerate().rev() {
            // The first is the torrent's own, and as free as its name
            said.push(match depth {
                0 if !ONLY_A_SEASON.is_match(&body(folder)) => {
                    self.says(folder, Of::Torrent, &also)
                }
                _ => self.folder_says(folder, &also),
            });
        }
        said.push(self.says(name, loose, &also));
        said.extend(title.map(|t| self.says(t, Of::Release, &also)));
        match said.into_iter().find(|said| *said != Said::Nothing) {
            None if self.later => None,
            None => self.own,
            Some(said) => said.one(),
        }
    }

    /// The seasons a release brings.
    pub fn release(&self, title: &str) -> Said {
        match self.says(title, Of::Release, &[]) {
            // Season 1 goes by the short name too
            Said::Nothing if self.later => Said::Unclear,
            Said::Nothing => self.own.map_or(Said::Unclear, Said::One),
            said => said,
        }
    }
}

/// Where the episode's number starts in what follows a show's name.
fn episode_at(rest: &str, file: bool) -> Option<usize> {
    let marked = [
        &*facts::SEASON_EPISODE,
        &*facts::DASH_EPISODE,
        &*facts::WORD_EPISODE,
        &*SEASON_X_EPISODE,
    ]
    .iter()
    .filter_map(|re| re.find(rest))
    .map(|m| m.start())
    .chain(facts::range(rest).and_then(|(at, ..)| {
        // `Example Show 2 - 03` is its episode 3, where `01 - 12` is a range
        let padded = rest[at..]
            .trim_start_matches([' ', '(', '['])
            .starts_with('0');
        (padded || !facts::DASH_EPISODE.is_match(rest)).then_some(at)
    }))
    .min();
    let loose = || {
        let leading = LEADING_NUMBER.captures(rest).and_then(|c| c.get(1));
        leading
            .or_else(|| LAST_NUMBER.find(rest))
            .map(|m| m.start())
    };
    marked
        .or_else(|| PADDED_NUMBER.find(rest).map(|m| m.start()))
        .or_else(|| file.then(loose).flatten())
}

/// A release's or folder's name up to its tags. A word that can be a show's too (`The Web
/// Detective`) is a tag only where nothing but tags follows it.
fn untagged(name: &str) -> &str {
    const EITHER: [&str; 14] = [
        "web", "end", "raw", "multi", "complete", "batch", "tv", "opus", "english", "japanese",
        "proper", "sub", "dub", "dubbed",
    ];
    TAG.find_iter(name)
        .filter(|m| m.start() > 0)
        .find(|m| {
            !EITHER.contains(&m.as_str().to_ascii_lowercase().as_str())
                || words(&TAG.replace_all(&name[m.start()..], " ")).is_empty()
        })
        .map_or(name, |m| &name[..m.start()])
        .trim()
}

/// `OVA` and nothing else but tags.
fn only_extras(text: &str) -> bool {
    let words = words(text);
    !words.is_empty() && words.iter().all(|w| is_extra(w))
}

/// A sequel's mark right after the show's name: `Example Show' - 03`, `Example Show!!`.
fn opens_with_a_mark(rest: &str) -> bool {
    rest.starts_with(['\'', '’', '′', '″', '°']) || rest.starts_with("!!") || rest.starts_with("??")
}

/// The season a lone numeral among these words states.
fn words_numeral(text: &str) -> Option<u32> {
    let mut found = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(grid::numeral);
    found.next().filter(|_| found.next().is_none())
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
        Reader::of(folder, &Titles::default(), &files)
    }

    fn disk(path: &str, stored: Option<u32>) -> OnDisk<'_> {
        OnDisk {
            path,
            stored,
            fixed: false,
        }
    }

    fn own(list: &[&str]) -> Titles {
        Titles {
            own: list.iter().map(|t| t.to_string()).collect(),
            before: Vec::new(),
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
            Reader::of(folder, &Titles::default(), &[]).on_disk(&disk(&path, stored))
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
        assert_eq!(
            Reader::of(show, &Titles::default(), &[]).on_disk(&fixed),
            Some(Number(2))
        );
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
        let whole = Reader::of("/lib/Example Show", &Titles::default(), &files);
        assert_eq!(whole.own, Some(Number(1)));
        let second = show("/lib/Example Show 2", &["Example Show 2 - 03.mkv"]);
        assert_eq!(second.own, Some(Own));
        let title = "[Lumen] Example Show 2 - 03";
        assert_eq!(second.release(title), Said::One(Own));
        // `Show/Show 2`: the scan numbered it after the folder it sits in
        let path = "/lib/Example Show/Example Show 2/Example Show 2 - 03.mkv";
        let numbered = Reader::of(
            "/lib/Example Show/Example Show 2",
            &Titles::default(),
            &[disk(path, Some(2))],
        );
        assert_eq!(numbered.on_disk(&disk(path, Some(2))), Some(Number(2)));
    }

    #[test]
    fn another_title_of_the_show_is_the_show() {
        let titles = own(&["Example Show: The Long Way Home", "Rei no Bangumi"]);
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

    #[test]
    fn a_sequels_page_leaves_the_shorter_name_in_doubt() {
        for folder in [
            "/lib/Example Show II",
            "/lib/Example Show Season 2",
            "/lib/Example Show/Season 2",
            "/lib/Example Show Final Season",
        ] {
            let r = show(folder, &[]);
            for title in ["[New] Example Show - 03", "Example.Show.03.1080p.WEB"] {
                assert_eq!(r.release(title), Said::Unclear, "{folder} {title}");
            }
            let torrent = "[New] Example Show - 03.mkv";
            assert_eq!(r.in_torrent(torrent, torrent, None), None, "{folder}");
            // In the folder already, it is that season's
            let here = format!("{folder}/Example Show - 03.mkv");
            assert_eq!(r.on_disk(&disk(&here, None)), r.own, "{folder}");
            assert!(r.own.is_some_and(|s| s != Number(1)), "{folder}");
        }
        let two = show("/lib/Example Show II", &[]);
        assert_eq!(
            two.release("[New] Example Show II - 03"),
            Said::One(Words(2))
        );
        assert_eq!(
            two.release("[New] Example Show II S02E03"),
            Said::One(Number(2))
        );
    }

    #[test]
    fn a_season_mark_counts_wherever_it_stands_before_the_episode() {
        let r = show("/lib/Example Show", &[]);
        for title in [
            "Example Show (2019) Final Season - 03",
            "Example Show (Final Season) - 03",
            "Example Show [1080p] Final Season - 03",
            "Example Show (Harbour Arc) - 03",
            "Example Show Harbour Arc S01E03",
            "Another Example Show - 03",
        ] {
            assert_eq!(r.release(title), Said::Unclear, "{title}");
        }
        for (title, said) in [
            ("Example Show (2019) II - 03", Said::One(Words(2))),
            ("Example Show (2019) - 03", Said::One(Number(1))),
            ("Example Show (TV) - 03 (Uncensored)", Said::One(Number(1))),
            ("Example Show - 03 [Season 2]", Said::One(Words(2))),
            ("Example Show S02 (Season 2) - 03", Said::One(Number(2))),
            ("Example Show 2nd Season (S2) - 03", Said::One(Number(2))),
        ] {
            assert_eq!(r.release(title), said, "{title}");
        }
        let web = show("/lib/The Web Detective", &[]);
        assert_eq!(
            web.release("The Web Detective II - 03"),
            Said::One(Words(2))
        );
        assert_eq!(web.release("The Web Detective - 03"), Said::One(Number(1)));
        let tagged = show("/lib/Example Show WEB 1080p", &[]);
        assert_eq!(tagged.release("Example Show - 03"), Said::One(Number(1)));
    }

    #[test]
    fn a_pack_of_several_by_name_is_not_its_first() {
        let r = show("/lib/Example Show", &[]);
        for title in [
            "Example Show I-III (Batch)",
            "Example Show I & II",
            "Example Show & Example Show II",
            "Example Show + Example Show II [BD]",
        ] {
            assert_eq!(r.release(title), Said::Unclear, "{title}");
        }
    }

    #[test]
    fn a_folder_of_extras_or_an_arc_is_no_first_season() {
        for folder in [
            "/lib/Example Show/OVA",
            "/lib/Example Show/Specials",
            "/lib/Example Show OVA",
        ] {
            let r = show(folder, &[]);
            let title = "[New] Example Show - 03";
            assert_eq!(r.release(title), Said::Unclear, "{folder}");
            assert_eq!(r.release("Example Show S01E03"), Said::One(Number(1)));
            let here = format!("{folder}/Example Show - 03.mkv");
            assert_eq!(r.on_disk(&disk(&here, None)), Some(Own), "{folder}");
            let coded = format!("{folder}/Example Show S01E03.mkv");
            assert_eq!(r.on_disk(&disk(&coded, Some(1))), Some(Own), "{folder}");
        }
        // Its match says it follows another season
        let titles = Titles {
            own: vec!["Example Show: Harbour Arc".into()],
            before: vec!["Example Show".into()],
        };
        let arc = Reader::of("/lib/Example Show Harbour Arc", &titles, &[]);
        let says = |title: &str| arc.release(title);
        assert_eq!(says("Example Show Harbour Arc - 03"), Said::One(Own));
        assert_eq!(says("Example Show - 03"), Said::Unclear);
        assert_eq!(says("Example Show S01E03"), Said::One(Number(1)));
    }

    #[test]
    fn a_show_named_for_what_others_hold_is_a_show() {
        for (folder, title) in [
            ("/lib/Special A", "[Lumen] Special A - 03"),
            ("/lib/Example Show (ONA)", "Example Show (ONA) - 03"),
            ("/lib/Example Show (TV)", "Example Show - 03"),
        ] {
            let r = show(folder, &[]);
            assert_eq!(r.release(title), Said::One(Number(1)), "{folder}");
            let here = format!("{folder}/{}.mkv", title);
            assert_eq!(r.on_disk(&disk(&here, None)), Some(Number(1)), "{folder}");
        }
        let r = show("/lib/Example Show", &[]);
        let pack = "Example Show (TV, OVA, Specials) [BD]";
        let at = |path: &str| r.in_torrent(&format!("{pack}/{path}"), pack, None);
        assert_eq!(at("Example Show - 03.mkv"), Some(Number(1)));
        assert_eq!(at("OVA/Example Show - 03.mkv"), None);
        assert_eq!(at("Specials/Example Show - 03.mkv"), Some(Number(0)));
    }

    #[test]
    fn a_folder_named_for_an_arc_is_not_the_first_season() {
        let r = show("/lib/Example Show", &[]);
        let at = |path: &str| {
            let path = format!("/lib/Example Show/{path}");
            r.on_disk(&disk(&path, None))
        };
        assert_eq!(at("Harbour Arc/03.mkv"), None);
        assert_eq!(at("Harbour Arc/Example Show - 03.mkv"), None);
        assert_eq!(at("II/03.mkv"), Some(Words(2)));
        assert_eq!(at("Disc 1/03.mkv"), Some(Number(1)));
        // The pack's own season is not part of the show's name
        let old = show("/lib/[Old] Example Show S01 [BD]", &[]);
        assert_eq!(
            old.release("Example Show: The Harbour Arc - 03"),
            Said::Unclear
        );
        assert_eq!(old.release("Example Show - 03"), Said::One(Number(1)));
    }

    #[test]
    fn a_files_season_is_never_read_from_its_episodes_title() {
        let r = show("/lib/Example Show", &[]);
        for file in [
            "Example Show - 12 - Season 2 Begins.mkv",
            "03 - Homecoming Part 2.mkv",
            "Example Show 03 The Final Season.mkv",
            "Example Show E03 II.mkv",
            "example-show-03.mkv",
            "ExampleShow_03.mkv",
        ] {
            let path = format!("/lib/Example Show/{file}");
            assert_eq!(r.on_disk(&disk(&path, None)), Some(Number(1)), "{file}");
        }
        // A quick fix that names no season leaves the file's own name to say it
        let fixed = OnDisk {
            path: "/lib/Example Show/Example Show S02E03.mkv",
            stored: None,
            fixed: true,
        };
        assert_eq!(r.on_disk(&fixed), Some(Code(2)));
    }
}
