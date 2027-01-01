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

    /// What two parts of one name say together.
    fn with(self, other: Said) -> Said {
        match (self, other) {
            (Said::Nothing | Said::Every, said) | (said, Said::Nothing | Said::Every)
                if said != Said::Nothing =>
            {
                said
            }
            (a, b) if a == b => a,
            // The same number as a code and in words is that season by either count
            (Said::One(a), Said::One(b)) if a.number().is_some() && a.number() == b.number() => {
                Said::One(Season::Number(a.number().unwrap_or(1)))
            }
            // `S01 + S02` spelled out inside a span
            (Said::Several(all), Said::One(s)) | (Said::One(s), Said::Several(all))
                if all.iter().any(|a| a.same(s)) =>
            {
                Said::Several(all)
            }
            _ => Said::Unclear,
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
        r"(?i)(?-u:\b)(?:[0-9]{3,4}[pi]|[48]k|uhd|hdr|web|web-?dl|web-?rip|bd|bd-?rip|bd-?remux|remux|blu-?ray|dvd|dvd-?rip|hdtv|[xh][ .]?26[45]|hevc|avc|av1|(?:8|10)[ -]?bits?|hi10p?|flac|aac|e?-?ac-?3|ddp?|opus|batch|complete|dual[ -]audio|multi|multi-?subs?|(?:eng(?:lish)?|jap(?:anese)?|jpn|vostfr)|subs?|subbed|multiple|subtitles?|dub|dubbed|raw|repack|proper|remastered|uncensored|uncut|end|tv)(?-u:\b)",
    )
    .expect("tag compiles")
});
/// `Complete Season` and the like: a pack's words, which name no season.
static WHOLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:(?:the\s+)?complete\s+(?:series|collection|season)|all\s+seasons|season\s+pack)(?-u:\b)")
        .expect("whole compiles")
});
/// A database's id, or the edition a media server keeps: `{tvdb-12345}`, `[tmdbid=12345]`.
static ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)[\[{(]\s*(?:(?:tvdb|tmdb|imdb|tvmaze|anidb|anilist|mal)[ -]?(?:id)?|edition)\s*[-=:][^\]})]*[\]})]",
    )
    .expect("id compiles")
});
/// `[Lumen]`, `(2019)`.
static BRACKETS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[([^\]]*)\]|\(([^)]*)\)").expect("brackets compile"));
/// `02x03`, as the library's classifier reads it.
static SEASON_X_EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[\s-])([0-9]{1,2})x[0-9]{2,3}(?-u:\b)")
        .expect("season x episode compiles")
});
/// An episode's number where no marker leads it in: padded, as a sequel's never is.
static PADDED_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|\s)0[0-9]{1,2}(?:v[0-9])?(?:\s|$)").expect("padded number compiles")
});
/// The episode's number itself, where a name's text from it on starts.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^[\s\-\[(]*(?:S[0-9]{1,2}\s?)?(?:episode|ep|e)?\s?\.?\s?[0-9]{1,4}(?:x[0-9]{2,3})?(?:\.[0-9])?(?:v[0-9])?[\])]?",
    )
    .expect("number compiles")
});
/// `2.0`, `5.1`: how many channels its sound has.
static CHANNELS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[0-9][. ][01](?-u:\b)").expect("channels compile"));
/// A second number after the episode's: `100 Years Quest - 03`.
static ANOTHER_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\s-\s[0-9]{1,4}(?:v[0-9])?(?:\s|$)").expect("another number compiles")
});
/// A sequel's number before the episode's, which is no range: `- 2 - 03`.
static A_SEQUELS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*-\s+[2-9]\s+-\s+[0-9]{1,4}(?-u:\b)").expect("a sequel's compiles")
});
/// A first season's code, or an episode's number, that stands on its own.
static FROM_THE_FIRST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?:season\s*|s)0?1(?:\s?e[0-9]+)?(?-u:\b)|(?:episode|ep|e)?\s?\.?\s?[0-9])",
    )
    .expect("from the first compiles")
});
/// The year a show's name ends in: `Example Show (2019)`.
static YEAR_NEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\s\[(]*((?:19|20)[0-9]{2})(?-u:\b)").expect("year next compiles")
});
/// `Episodes` before a folder's range of them.
static EPISODES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[\s-]+(?:episodes?|eps?)\s*$").expect("episodes compiles"));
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
static FINAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)final\s+season(?-u:\b)").expect("final compiles"));
/// A name that is a season and nothing else.
static ONLY_A_SEASON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:season|s)\s*[0-9]{1,2}|[0-9]{1,2}(?:st|nd|rd|th)\s+season)\s*$")
        .expect("only a season compiles")
});
/// Where a show's name starts to say which part of the show it is, past its first word:
/// `Example Show |The Final Season`, `|II`, `|2`, `|OVA`.
static PART_FROM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:\s|-|:)(?:(?i:(?:the\s+)?(?:seasons?|s[0-9]{1,2}|[0-9]{1,2}(?:st|nd|rd|th)\s+season|part|cour|final|zoku|second|third|fourth|fifth|sequel|ovas?|oads?|specials?)(?-u:\b)|(?:the\s+)?(?:onas?|movies?|films?)(?:\s+[0-9]+)?\s*$)|(?:II|III|IV|VI|VII|VIII|IX|XI|XII)(?-u:\b)|(?:[2-9]|1[0-9]|20)\s*$)",
    )
    .expect("part from compiles")
});
/// A folder's words that say how its files are kept, not what they are of: `Disc 1`.
static KEPT_AS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?:disc|disk|cd|dvd|bd|vol|volume|episodes?|videos?|main|series)\.?\s*[0-9]*\s*)+$",
    )
    .expect("kept as compiles")
});

/// What is numbered apart from every season: what the library takes for an extra, and more a
/// release or a folder can be called.
fn is_extra(word: &str) -> bool {
    anibeam_library::classifier::is_extra_word(word)
        || matches!(
            word.trim_end_matches(|c: char| c.is_ascii_digit()),
            "ova"
                | "ovas"
                | "oad"
                | "oads"
                | "oav"
                | "oavs"
                | "ncop"
                | "nced"
                | "creditless"
                | "recap"
                | "recaps"
                | "commentary"
                | "commentaries"
                | "interview"
                | "preview"
                | "previews"
                | "reaction"
                | "reactions"
                | "sample"
                | "interviews"
                | "ona"
                | "onas"
                | "sp"
                | "special"
                | "specials"
                | "extra"
                | "extras"
                | "movie"
                | "movies"
                | "film"
                | "films"
        )
}

/// A name without its leading `[group]` and video extension, `_` and the dots between words
/// as spaces. A decimal keeps its dot, `6.5`, and so does a name that ends in one:
/// `Example Show. - 03`.
fn body(name: &str) -> String {
    let name = ID.replace_all(without_video_extension(name), " ");
    let name = name.replace('{', "(").replace('}', ")");
    let name = after_leading(&name);
    let chars: Vec<char> = name.chars().collect();
    let digit = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(char::is_ascii_digit)
    };
    let ends = |i: usize| {
        let mut rest = chars[i + 1..].iter();
        let spaced = rest.next().is_none_or(|c| c.is_whitespace());
        let next = rest.find(|c| !c.is_whitespace());
        // `Example P.I.` is as often written without its last dot
        i > 1
            && chars[i - 1].is_alphabetic()
            && chars[i - 2].is_alphanumeric()
            && spaced
            && next.is_none_or(|c| matches!(c, '-' | '[' | '('))
    };
    chars
        .iter()
        .enumerate()
        .map(|(i, c)| match c {
            '_' => ' ',
            '.' if ends(i) => '.',
            '.' if !(digit(i.checked_sub(1)) && digit(Some(i + 1)) && !digit(Some(i + 2))) => ' ',
            c => *c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// A name past the brackets it opens with: its `[group]`, and any that hold only tags, as
/// `(Hi10)` does.
fn after_leading(name: &str) -> &str {
    let space = [' ', '_', '.'];
    let mut name = name;
    let mut group = false;
    loop {
        let rest = name.trim_start_matches(space);
        let round = rest.starts_with('(');
        let end = rest.find(if round { ')' } else { ']' });
        let (true, Some(end)) = (round || rest.starts_with('['), end) else {
            return name;
        };
        let (held, after) = (&rest[1..end], &rest[end + 1..]);
        let left = words(&TAG.replace_all(held, " ")).len();
        let tags = left == 0 && years(held).is_empty();
        let grouped = !group && (!round || (left == 1 && !tells_apart(held, true)));
        if words(after).is_empty() || !(tags || grouped) || only_extras(held) {
            return name;
        }
        group |= !tags;
        name = after;
    }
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

/// A run of the marks that alone tell some sequels apart: `Example Show'`, `Example Show!!`.
/// A single `!` or `?` is as often left out as not, so it is none.
fn marks_of(run: &str) -> String {
    let run: String = run
        .chars()
        .map(|c| match c {
            '’' => '\'',
            '！' => '!',
            '？' => '?',
            '：' => ':',
            '〜' | '～' => '~',
            c => c,
        })
        .filter(|c| !c.is_whitespace())
        .collect();
    if matches!(run.as_str(), "!" | "?") {
        String::new()
    } else {
        run
    }
}

/// Any symbol but those that stand between words: `Example Show♪♪`, `Example Show.`.
fn is_mark(c: char) -> bool {
    const BETWEEN: &str = "\u{2010}\u{2011}\u{2012}\u{2013}\u{2014}\u{2015}\u{2212}…·・：；，、。‘“”「」『』【】（）［］〈〉《》〜～";
    matches!(c, '!' | '?' | '\'' | '*' | '.')
        || !(c.is_ascii() || c.is_alphanumeric() || c.is_whitespace() || BETWEEN.contains(c))
}

/// A symbol that is a mark only where it closes the name: `Example Show:`, `Example Show+`,
/// and not `Example Show: Harbour Arc`.
fn closes(c: char) -> bool {
    ":+~#=%$@^<>`：〜～…·・".contains(c)
}

/// The marks on a name whose last word ends at `end`, and where they do.
fn marks_at(text: &str, end: usize) -> (String, usize) {
    let run =
        |text: &str, held: &dyn Fn(char) -> bool| text.len() - text.trim_start_matches(held).len();
    let start = text[..end].trim_end_matches(is_mark).len();
    let after = &text[end..];
    let ends_name = |len: usize| {
        let next = after[len..].trim_start();
        !next.starts_with(char::is_alphabetic) || FROM_THE_FIRST.is_match(next)
    };
    let close = run(after, &is_mark);
    let wide = run(after, &|c| is_mark(c) || closes(c));
    // `Example Show ☆ - 03` has a space before its mark
    let gap = run(after, &char::is_whitespace);
    let apart = run(&after[gap..], &|c| {
        matches!(c, '+' | '=') || (is_mark(c) && !matches!(c, '.' | '\'' | '’'))
    });
    let len = if wide > close && ends_name(wide) {
        wide
    } else if gap > 0 && apart > 0 && ends_name(gap + apart) {
        gap + apart
    } else {
        close
    };
    // `Example P.I.` is as often written without its last dot
    let initial = &after[..len] == "."
        && text[..end]
            .chars()
            .rev()
            .nth(1)
            .is_none_or(|c| !c.is_alphanumeric());
    let end = end + len;
    let marks = if initial { "" } else { &text[start..end] };
    (marks_of(marks), end)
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

/// Whether what a bracket holds is of something else, though it may stand among tags: a part
/// by its number, `[TV-2]`, or a show of another kind, `(Live Action)`. `named` leaves the
/// number out, as past a coded episode a bracket may hold its title.
fn tells_apart(held: &str, named: bool) -> bool {
    let all = words(held);
    let kind = |w: &String| {
        matches!(
            w.as_str(),
            "liveaction" | "remake" | "reboot" | "abridged" | "parody" | "drama" | "mini"
        )
    };
    if all.iter().any(kind) || all.windows(2).any(|w| w[0] == "live" && w[1] == "action") {
        return true;
    }
    if named || all.len() < 2 || facts::range(held).is_some() || KEPT_AS.is_match(held.trim()) {
        return false;
    }
    let held = CHANNELS.replace_all(held, " ");
    words(&TAG.replace_all(&held, " "))
        .iter()
        .any(|w| w.parse().is_ok_and(|n: u32| (2..=20).contains(&n)) && !w.starts_with('0'))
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
#[derive(Clone, Copy)]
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
    /// Those of a match that is the whole show, every season of it.
    pub whole: Vec<String>,
    /// The years its match and what that follows came out.
    pub years: Vec<u32>,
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

/// Which of the show's names another one opens with. They differ only where the show is a
/// later part of one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Called {
    /// One another part of the show has: the prequel's, or the whole show's beside an arc.
    Any,
    /// This part's without its season: `Example Show` of `Example Show II`.
    Base,
    /// This part's own.
    Own,
}

/// A name of the show, as others are held against it.
struct Name {
    words: String,
    marks: String,
    called: Called,
}

impl Name {
    fn of(text: &str, called: Called) -> Option<Name> {
        let words = words_at(text);
        let (_, end) = words.last()?;
        Some(Name {
            marks: marks_at(text, *end).0,
            words: words.iter().map(|(w, _)| w.as_str()).collect(),
            called,
        })
    }
}

/// What one side of a name says: `Example Show S2` of `Example Show S2 / Rei no Bangumi`.
enum Side {
    /// The show's, or of no show at all: `S2`, `1080p`.
    Its(Option<Called>, Said),
    /// Another name, or words that are neither the show's nor a release's.
    Strange,
    /// The show's with something left over, or a season that cannot be read.
    Doubt,
}

/// Reads names beside one show.
pub struct Reader {
    folder: String,
    /// None for a show not in the library, whose names are not known here.
    names: Vec<Name>,
    /// The years its folder and its match say.
    years: BTreeSet<u32>,
    /// The folder or the match says this is a later part of a show, so a name every season
    /// goes by is not surely of this one.
    later: bool,
    /// Only the match does: the folder has the name of them all, and may hold them all.
    plain: bool,
    /// It holds the show's extras, which are numbered apart from every season.
    extras: bool,
    /// The season of a file here whose name states none; None when that is in doubt.
    own: Option<Season>,
    /// The same for a file on disk, which a folder of several seasons can leave in doubt.
    unsaid: Option<Season>,
    /// The season both its words and its files' codes say, so here either way counts alike.
    agreed: Option<u32>,
    /// The files are read, so `own` stands.
    settled: bool,
}

impl Reader {
    /// The reader for a show that is not in the library.
    pub fn new_show() -> Reader {
        Reader {
            folder: String::new(),
            names: Vec::new(),
            years: BTreeSet::new(),
            later: false,
            plain: false,
            extras: false,
            own: Some(Season::Number(1)),
            unsaid: Some(Season::Number(1)),
            agreed: None,
            settled: true,
        }
    }

    /// The reader for the show in `folder` that is called `titles` and has `files`.
    pub fn of(folder: &str, titles: &Titles, files: &[OnDisk]) -> Reader {
        let folder = folder.trim_end_matches(['/', '\\']);
        let above = folder[..folder.len() - last_part(folder).len()].trim_end_matches(['/', '\\']);
        let body = body(last_part(folder));
        let (outside, inside) = unbracket(&body);
        let name = folder_name(&outside);
        let name = name.as_str();
        let whole = words(name);
        let titled = titles
            .own
            .iter()
            .any(|t| words(t).concat() == whole.concat());
        let (all, _) = facts::seasons_said(&body);
        let mut said = seasons_of(&all, facts::spans_seasons(&body));
        let bare = !whole.is_empty() && whole.iter().all(|w| is_extra(w));
        let short = PART_FROM
            .find(name)
            .map(|_| before_part(name))
            .filter(|short| {
                // `The Devil is a Part-Timer!`: the match has the word in its name too
                let part = &name[short.len()..];
                !(titled
                    && titles.before.is_empty()
                    && base(name).is_none()
                    && !words(part).last().is_some_and(|w| is_extra(w)))
            });
        let extras = bare
            || (short.is_some() && whole.last().is_some_and(|w| is_extra(w)))
            || inside.iter().any(|b| only_extras(b));
        let only_season = ONLY_A_SEASON.is_match(&body);
        // `Example Show/Season 2` and `Example Show/OVA` go by the folder above
        let parent = (bare || only_season).then(|| {
            let above = self::body(last_part(above));
            let above = unbracket(&above).0;
            before_part(&above).to_string()
        });

        // What the match adds where the folder says nothing: its season, or that this is an
        // arc of a show with a shorter name
        let mut bases: Vec<&str> = titles.own.iter().filter_map(|t| base(t)).collect();
        bases.extend(short);
        bases.extend(parent.as_deref());
        let says_part = said != Said::Nothing
            || short.is_some()
            || parent.is_some()
            || inside.iter().any(|b| hints(b));
        let longer = |title: &String| {
            let title = words(title);
            !titled && !says_part && whole.len() > title.len() && whole.starts_with(&title)
        };
        let arc = titles.whole.iter().chain(&titles.own).any(longer);
        let is_whole = |name: &str| words(name).concat() == whole.concat();
        let matched = match_says(&titles.own, &whole);
        let plain = !says_part
            && (matched != Said::Nothing || !titles.before.is_empty())
            && (bases.iter().any(|n| is_whole(n)) || titles.before.iter().any(|n| is_whole(n)));
        if LATER_PART.is_match(&body) {
            said = Said::Unclear;
        } else if said == Said::Nothing {
            said = match matched {
                _ if short.is_some() || inside.iter().any(|b| hints(b)) => Said::Unclear,
                Said::Nothing if arc || !titles.before.is_empty() => Said::Unclear,
                matched => matched,
            };
        }
        let later = extras
            || !titles.before.is_empty()
            || match &said {
                Said::One(s) => s.number() > Some(1),
                said => *said == Said::Unclear,
            };

        // The names, the ones that say least of the part first: a name keeps its first reading
        let mut names: Vec<Name> = Vec::new();
        let mut call = |name: &str, called| {
            if let Some(new) = Name::of(name, called)
                && !names
                    .iter()
                    .any(|n: &Name| n.words == new.words && n.marks == new.marks)
            {
                names.push(new);
            }
        };
        let first = said == Said::One(Season::Number(1));
        for name in bases.iter().filter(|b| !first || Some(**b) != short) {
            call(name, Called::Base);
        }
        for t in &titles.before {
            call(t, Called::Any);
        }
        for t in titles.whole.iter().chain(&titles.own).filter(|t| longer(t)) {
            call(t, Called::Any);
        }
        for t in &titles.whole {
            call(t, Called::Base);
        }
        if parent.is_none() {
            // The first season of an arc goes by the arc's name
            call(short.unwrap_or_default(), Called::Own);
            // `Example Show (Final Season)`: outside the brackets it is every season's name
            let part = inside
                .iter()
                .find(|b| hints(b) || only_extras(b) || !facts::seasons_said(b).0.is_empty());
            if let Some(part) = part {
                call(name, if first { Called::Own } else { Called::Base });
                call(&format!("{name} {part}"), Called::Own);
            } else if !matches!(said, Said::Several(_)) {
                // The pack the folder came as is no name of one season
                call(name, Called::Own);
            }
        }
        for t in &titles.own {
            // A title that names a season is read by it
            if facts::seasons_said(t).0.is_empty() && !LATER_PART.is_match(t) {
                call(t, Called::Own);
            }
        }
        let mut known: BTreeSet<u32> = years(&body);
        known.extend(
            titles
                .own
                .iter()
                .chain(&titles.whole)
                .flat_map(|t| years(t)),
        );
        known.extend(&titles.years);
        if known.is_empty() {
            let named = files.iter().flat_map(|f| {
                let inside = f.path.strip_prefix(folder).unwrap_or(last_part(f.path));
                years(inside)
            });
            known.extend(named);
        }
        let mut reader = Reader {
            folder: folder.to_string(),
            names,
            years: known,
            later,
            plain,
            extras,
            own: None,
            unsaid: None,
            agreed: None,
            settled: false,
        };
        (reader.own, reader.unsaid) = if extras || LATER_PART.is_match(&body) {
            (Some(Season::Own), Some(Season::Own))
        } else {
            reader.by_its_files(&said, short.map(|s| &name[s.len()..]), only_season, files)
        };
        reader.agreed = match (&said, reader.own) {
            (Said::One(s), Some(Season::Number(n))) if n > 1 && !only_season => {
                s.number().filter(|m| *m == n)
            }
            _ => None,
        };
        reader.settled = true;
        reader
    }

    /// The season of the names that state none, by what the folder `said` and `part`, its
    /// words for that, and by the files in it. The second is that of a file here.
    fn by_its_files(
        &self,
        said: &Said,
        part: Option<&str>,
        only_season: bool,
        files: &[OnDisk],
    ) -> (Option<Season>, Option<Season>) {
        // The seasons the files' own names state, and those the scan gave the rest by the
        // folders above the show
        let (mut named, mut stored) = (BTreeSet::new(), BTreeSet::new());
        // An OVA's numbers say nothing of the season it came beside
        let speaks = |f: &&OnDisk| !f.settles() && !self.among_extras(f.path);
        for f in files.iter().filter(speaks) {
            match self.in_folders(f.path).0 {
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
        let own = match said {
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
        };
        if !self.plain {
            return (own, own);
        }
        // Its files need not all be of the season the match is
        let matched = match said {
            Said::One(s) if named != Some(s.number()) => Some(*s),
            Said::One(_) => own,
            _ => Some(Season::Own),
        };
        // Where some say theirs, one that says none can be left from another
        (matched, matched.filter(|_| named.is_none()))
    }

    /// The longest of the show's names, or of `also`, that `body` opens with, and where it
    /// ends there; None in its place where only its marks are another's. `Re:Zero` and
    /// `ReZero` are one name.
    fn called(&self, body: &str, also: &[Name]) -> Option<(Option<Called>, usize)> {
        let words = words_at(body);
        self.names
            .iter()
            .chain(also)
            .filter_map(|name| {
                let mut so_far = String::new();
                let at = words.iter().find_map(|(w, end)| {
                    so_far.push_str(w);
                    (so_far == name.words).then_some(*end)
                })?;
                let (marks, end) = marks_at(body, at);
                Some((end, (marks == name.marks).then_some(name.called)))
            })
            .max()
            .map(|(end, called)| (called, end))
    }

    /// Whether `text` opens with the show's name and has more words before its episode.
    fn goes_on(&self, text: &str, also: &[Name]) -> bool {
        self.called(text, also).is_some_and(|(called, end)| {
            let rest = &text[end..];
            let rest = &rest[..episode_at(rest, false).unwrap_or(rest.len())];
            called.is_none() || !words(&TAG.replace_all(rest, " ")).is_empty()
        })
    }

    /// Whether `text` is one of the show's names and no more.
    fn is_name(&self, text: &str, also: &[Name]) -> bool {
        self.called(text, also)
            .is_some_and(|(called, end)| called.is_some() && words(&text[end..]).is_empty())
    }

    /// Whether what a bracket holds may tell the season or the show apart. Among a release's
    /// tags any word may stand (`loose`): its group's, where it came from.
    fn sets_apart(&self, held: &str, loose: bool, also: &[Name]) -> bool {
        let left = words(&TAG.replace_all(held, " "));
        if left.is_empty() || (!hints(held) && self.is_name(held, also)) {
            return false;
        }
        // `(TV, OVA, Specials)` is a pack, `(OVA)` the OVA
        let pack = held.contains(['+', '&']) || words(held).iter().any(|w| w == "tv");
        hints(held)
            || tells_apart(held, false)
            || (left.iter().all(|w| is_extra(w)) && !pack)
            || !(loose
                || left
                    .iter()
                    .all(|w| is_extra(w) || (w.len() > 1 && w.bytes().all(|b| b.is_ascii_digit()))))
    }

    /// What a side says by its text up to the episode's number. `called` is what `called`
    /// found, `pack` that no episode follows.
    fn side(
        &self,
        text: &str,
        called: Option<(Option<Called>, usize)>,
        pack: bool,
        of: Of,
        also: &[Name],
    ) -> Side {
        let (known, end) = match called {
            Some((None, _)) => return Side::Doubt,
            Some((known, end)) => (known, end),
            None => (None, 0),
        };
        let rest = &text[end..];
        if LATER_PART.is_match(rest) {
            return Side::Doubt;
        }
        let (stated, at) = facts::seasons_said(rest);
        let mut said = seasons_of(&stated, facts::spans_seasons(rest));
        let (named, past) = rest.split_at(at.unwrap_or(rest.len()));
        if said == Said::Nothing && facts::COMPLETE_PACK_WORD.is_match(rest) {
            said = Said::Every;
        }

        // The brackets: strict up to the first that holds a release's tags
        let named = WHOLE.replace_all(named, " complete ");
        let mut loose = false;
        for c in BRACKETS.captures_iter(&named) {
            let held = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
            loose |= TAG
                .find_iter(held)
                .any(|m| !either(m.as_str()) || words(&TAG.replace_all(held, " ")).is_empty())
                && !words(held).iter().all(|w| w == "tv");
            if self.sets_apart(held, loose, also) {
                return Side::Doubt;
            }
        }
        // `S01 (OVA)`, `S01 OVA`; `S01 + OVA` is the season with more
        let (past, held) = unbracket(past);
        let more = past.find(['+', '&']).unwrap_or(past.len());
        if held.iter().any(|b| only_extras(b)) || words(&past[..more]).iter().any(|w| is_extra(w)) {
            return Side::Doubt;
        }

        // And the words: a pack's tags follow its name, and end it
        let (outside, _) = unbracket(&named);
        let (outside, more) = match outside.find(['+', '&']) {
            Some(plus) if pack && at.is_none() => outside.split_at(plus),
            _ => (outside.as_str(), ""),
        };
        let (outside, tags) = if pack && at.is_none() {
            outside.split_at(untagged_len(outside))
        } else {
            (outside, "")
        };
        let more = words(&TAG.replace_all(more, " "));
        if hints(tags)
            || words(tags).iter().any(|w| is_extra(w))
            || !more.iter().all(|w| is_extra(w) || w == "and")
        {
            return Side::Doubt;
        }
        let left = words(&TAG.replace_all(outside, " "));
        if left.is_empty()
            || (of == Of::Folder && known.is_none() && KEPT_AS.is_match(outside.trim()))
        {
            return Side::Its(known, said);
        }
        let numeral = words_numeral(outside);
        let sequel = match left.as_slice() {
            [one] => numeral.or_else(|| one.parse().ok()),
            // Not the show's name but one that ends in a numeral
            [.., _] if self.names.is_empty() => numeral.filter(|_| {
                outside
                    .split_whitespace()
                    .last()
                    .is_some_and(|w| grid::numeral(w).is_some())
            }),
            _ => None,
        };
        match (&said, sequel) {
            // `Example Show II S02E03` says it twice
            (Said::One(s), Some(n)) if s.number() == Some(n) => {
                Side::Its(known, Said::One(Season::Number(n)))
            }
            (Said::Nothing, Some(n))
                if numeral.is_some()
                    && (known.is_some() || of == Of::Folder || self.names.is_empty()) =>
            {
                Side::Its(known, Said::One(Season::stated(n, true)))
            }
            _ if known.is_some() || hints(outside) => Side::Doubt,
            _ if self.names.is_empty() => Side::Its(None, said),
            _ => Side::Strange,
        }
    }

    /// What one name says, all of it accounted for: every word is the show's, a season's, an
    /// episode's or a release's, or the name is in doubt. `also` is what the release it came
    /// in calls the show.
    ///
    /// With it comes which of the show's names it opens with.
    fn says(&self, name: &str, of: Of, also: &[Name]) -> (Said, Option<Called>) {
        const DOUBT: (Said, Option<Called>) = (Said::Unclear, None);
        let body = body(name);
        let release = matches!(of, Of::Release | Of::Torrent);
        // `Example Show / Rei no Bangumi - 03`: each side up to the one with the episode
        let mut sides = Vec::new();
        let mut from = 0;
        let (after, coded, counted) = loop {
            let text = &body[from..];
            let called = self.called(text, also);
            let end = called.map_or(0, |(_, end)| end);
            let rest = &text[end..];
            let episode = episode_at(rest, of == Of::File);
            let next = separator(rest).filter(|_| release);
            if let Some(next) = next.filter(|n| episode.is_none_or(|e| *n < e)) {
                sides.push(self.side(&text[..end + next], called, true, of, also));
                from += end + next + 1;
                continue;
            }
            let up_to = end + episode.unwrap_or(rest.len());
            sides.push(self.side(&text[..up_to], called, episode.is_none(), of, also));
            // `Season 1 - 3`, `01-24 (S1+S2)`: a span is one wherever it stands
            if release && facts::spans_seasons(rest) {
                sides.push(Side::Its(
                    None,
                    seasons_of(&facts::seasons_said(rest).0, true),
                ));
            }
            let coded: BTreeSet<(u32, bool)> = facts::SEASON_EPISODE
                .captures_iter(rest)
                .chain(SEASON_X_EPISODE.captures_iter(rest))
                .filter_map(|c| Some((c[1].parse().ok()?, false)))
                .collect();
            break (
                &text[up_to..],
                coded,
                episode.is_some() && facts::range(rest).is_some(),
            );
        };

        let mut said = match (coded.first(), coded.last()) {
            // `S01E01-S03E12`
            (Some((first, _)), Some((last, _))) => seasons_of(
                &(*first..=*last).map(|n| (n, false)).collect(),
                first != last,
            ),
            _ => Said::Nothing,
        };
        let (mut known, mut strange) = (None, false);
        for side in sides {
            match side {
                Side::Its(called, says) => {
                    known = known.max(called);
                    said = said.with(says);
                }
                Side::Strange => strange = true,
                Side::Doubt => return DOUBT,
            }
        }
        // Past its number a name holds the episode's title, which can have any word, but a
        // bracket there may still say what the episode is of
        let coded = !coded.is_empty();
        for c in BRACKETS.captures_iter(after) {
            let held = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
            let (stated, _) = facts::seasons_said(held);
            if !stated.is_empty() {
                said = said.with(seasons_of(&stated, facts::spans_seasons(held)));
            } else {
                // `(Live Action)`, and any other words in round brackets with no tag by them
                let letters = |w: &&String| w.contains(char::is_alphabetic);
                let odd = c.get(2).is_some()
                    && words(held).iter().filter(letters).count() > 1
                    && !TAG.is_match(held)
                    && !KEPT_AS.is_match(held.trim());
                if only_extras(held) || tells_apart(held, coded) || (!coded && (hints(held) || odd))
                {
                    return DOUBT;
                }
            }
        }
        let next = follows(after);
        let next = &next[..separator(next).unwrap_or(next.len())];
        if only_extras(next) || (!coded && !counted && ANOTHER_NUMBER.is_match(next)) {
            return DOUBT;
        }
        // `Example Show 03 S2`, `Example Show - 03 Part 2`
        if !coded {
            // and nothing more, or it is the episode's title: `- 03 - Season 2 Begins`
            let titled = next.trim_start().starts_with('-');
            let next = next.trim_matches([' ', '-']);
            if ONLY_A_SEASON.is_match(next) {
                let (stated, _) = facts::seasons_said(next);
                said = said.with(seasons_of(&stated, false));
            }
            let few = words(next).len();
            let alone = few == 1 && release && words_numeral(next).is_some();
            let part = few == 2 && !titled && LATER_PART.is_match(next);
            if alone || part || A_SEQUELS.is_match(after) {
                return DOUBT;
            }
        }
        if release && !coded {
            let (after, _) = unbracket(after);
            let after = &after[..after.find(['+', '&']).unwrap_or(after.len())];
            let other = separator(after).map(|at| after[at + 1..].trim());
            if words(after).iter().any(|w| is_extra(w))
                || (counted && hints(after))
                || other.is_some_and(|o| hints(o) || self.goes_on(o, also))
            {
                return DOUBT;
            }
        }
        if strange {
            // A torrent of a release that is known can be called anything
            return match of {
                Of::Torrent if known.is_none() => (said, None),
                _ => DOUBT,
            };
        }
        // A release always names its show: `[Example Show 2] - 03` does so in its group's place
        let unnamed = of == Of::Release && known.is_none() && !self.names.is_empty();
        if unnamed || self.remade(&body, &said, also) {
            return DOUBT;
        }
        let said = match (said, self.agreed) {
            (Said::One(s), Some(n)) if known.is_some() && s.number() == Some(n) => {
                Said::One(Season::Number(n))
            }
            (said, _) => said,
        };
        if known != Some(Called::Own) {
            return (said, known);
        }
        // Its extras, or a sequel whose own episodes are coded from the first season
        let first = self.later && said == Said::One(Season::Number(1));
        if first || self.extras && said != Said::One(Season::Number(0)) {
            return (Said::One(self.own_first()), known);
        }
        let said = match (&said, self.own) {
            // `Example Show II S02E03`, where the numeral is in the show's own name
            (Said::One(Season::Code(m)), Some(Season::Words(n))) if n == *m => {
                Said::One(Season::Number(n))
            }
            (Said::Nothing, own) if self.later && self.settled => {
                own.map_or(Said::Unclear, Said::One)
            }
            _ => said,
        };
        (said, known)
    }

    /// What a name outside the show's folder says for sure, now that it may be another
    /// part's: by the prequel's name nothing, and by this part's without its season not that
    /// it is the first.
    fn surely(&self, (said, known): (Said, Option<Called>)) -> Said {
        let first = said == Said::One(Season::Number(1));
        match known {
            _ if !self.later || said == Said::Nothing => said,
            Some(Called::Any) => Said::Unclear,
            Some(Called::Base) if first && !self.plain => Said::Unclear,
            _ => said,
        }
    }

    /// Whether a name says a year that is not the show's: a remake's. Right after the show's
    /// name it is the show's in every season, and in doubt where the show's is not known.
    /// Elsewhere it is a season's own, so only the first's is the show's. It can be off by
    /// one, for a show that began in the last days of a year.
    fn remade(&self, name: &str, said: &Said, also: &[Name]) -> bool {
        let off = |y: &u32| !self.years.iter().any(|own| own.abs_diff(*y) <= 1);
        let of_the_show = |side: &str| {
            let side = side.trim_start();
            let (_, end) = self.called(side, also)?;
            let year = YEAR_NEXT.captures(&side[end..])?;
            year[1].parse().ok()
        };
        if name
            .split(['/', '|'])
            .filter_map(of_the_show)
            .any(|y| off(&y))
        {
            return true;
        }
        let first = matches!(said, Said::Nothing | Said::One(Season::Number(1)));
        let said = years(name);
        first && !said.is_empty() && !self.years.is_empty() && said.iter().all(off)
    }

    /// Whether a folder or a torrent holds the show's extras and nothing else: `OVA`,
    /// `Example Show OVA`, `Example Show (Specials) [BD]`.
    fn holds_extras(&self, name: &str, also: &[Name]) -> bool {
        let body = body(name);
        let end = self.called(&body, also).map_or(0, |(_, end)| end);
        let (outside, inside) = unbracket(&body[end..]);
        !body.contains(['+', '&'])
            && if words(&TAG.replace_all(&outside, " ")).is_empty() {
                inside.iter().any(|b| only_extras(b))
            } else {
                only_extras(&TAG.replace_all(&outside, " "))
            }
    }

    /// The season of the show's own name with a first season's code.
    fn own_first(&self) -> Season {
        match self.own {
            Some(Season::Number(1)) => Season::Number(1),
            _ => Season::Own,
        }
    }

    /// What a folder inside a show or a torrent says.
    fn folder_says(&self, name: &str, also: &[Name]) -> (Said, Option<Called>) {
        let body = body(name);
        let (outside, _) = unbracket(&body);
        if ONLY_A_SEASON.is_match(outside.trim()) {
            // The library's own layout, which goes by either count
            let (all, _) = facts::seasons_said(&body);
            let said = match all.first() {
                Some((n, _)) => Said::One(Season::Number(*n)),
                None => Said::Unclear,
            };
            return (said, None);
        }
        if only_extras(&outside) {
            // Specials are season 0; an OVA's episodes are numbered apart from everything
            let specials = words(&outside).iter().all(|w| w.starts_with("sp"));
            return if specials {
                (Said::One(Season::Number(0)), None)
            } else {
                (Said::Unclear, None)
            };
        }
        self.says(name, Of::Folder, also)
    }

    /// Whether a folder inside a show or a torrent holds something else, whatever season its
    /// files say: `Commentary`, an arc. A season's later part, `Season 2 Part 2`, and the
    /// end of the show's own name do not.
    fn is_apart(&self, folder: &str, also: &[Name]) -> bool {
        let name = words(folder).concat();
        let own = |n: &Name| n.called == Called::Own && n.words.ends_with(&name);
        self.folder_says(folder, also).0 == Said::Unclear
            && !LATER_PART.is_match(&body(folder))
            && !self.names.iter().any(own)
    }

    /// The names of a file on disk and of its folders up to the show's, its own first.
    fn parts<'a>(&self, path: &'a str) -> impl Iterator<Item = &'a str> {
        // Listed under another path than its show, only its own name is sure
        let inside = path.strip_prefix(&self.folder).unwrap_or(last_part(path));
        inside.trim_start_matches(['/', '\\']).rsplit(['/', '\\'])
    }

    /// Whether a file on disk is in a folder of the show's extras.
    fn among_extras(&self, path: &str) -> bool {
        self.parts(path)
            .skip(1)
            .any(|folder| self.holds_extras(folder, &[]))
    }

    /// What a file on disk says, by its name and the folders up to the show's, and which of
    /// the show's names says it.
    fn in_folders(&self, path: &str) -> (Said, Option<Called>) {
        let all: Vec<(Said, Option<Called>)> = self
            .parts(path)
            .enumerate()
            .map(|(i, part)| match i {
                0 => self.says(part, Of::File, &[]),
                _ => self.folder_says(part, &[]),
            })
            .collect();
        if self.parts(path).skip(1).any(|f| self.is_apart(f, &[])) && !self.extras {
            return (Said::Unclear, None);
        }
        let says = all.iter().position(|(said, _)| *said != Said::Nothing);
        let known = says.and_then(|at| all[..=at].iter().filter_map(|(_, c)| *c).max());
        let said = nearest(
            all.into_iter().map(|(said, _)| said),
            self.among_extras(path),
        );
        // In a sequel's folder a first season is the sequel's, unless the name is another's
        let first = said == Said::One(Season::Number(1)) && known != Some(Called::Any);
        if first && self.later && !self.plain {
            return (Said::One(self.own_first()), known);
        }
        (said, known)
    }

    /// The season of a file the library has; None when it is in doubt.
    pub fn on_disk(&self, file: &OnDisk) -> Option<Season> {
        if file.settles() {
            return file.stored.map(Season::Number);
        }
        let (said, known) = self.in_folders(file.path);
        if self.extras {
            return said.one().filter(|s| *s == Season::Number(0)).or(self.own);
        }
        if said == Said::Nothing {
            return self.unsaid;
        }
        // By the prequel's name only a season the whole folder is of
        let ours = |s: &Season| {
            !self.later
                || known != Some(Called::Any)
                || *s == Season::Number(0)
                || self
                    .own
                    .is_some_and(|own| own.same(*s) && *s != Season::Number(1))
        };
        said.one().filter(ours)
    }

    /// What a release that is surely this show's calls it, beside the names it has.
    fn names_in(&self, release: &str) -> Vec<Name> {
        if self.release(release) == Said::Unclear {
            return Vec::new();
        }
        let body = body(release);
        let body = WHOLE.replace_all(&body, " complete ");
        let (outside, _) = unbracket(&body[..episode_at(&body, false).unwrap_or(body.len())]);
        outside
            .split(['/', '|'])
            .map(untagged)
            .filter_map(|n| Name::of(before_part(n), Called::Base))
            .filter(|new| !self.names.iter().any(|n| n.words == new.words))
            .collect()
    }

    /// The season of the file at `path` in the torrent `name`, which came as the release
    /// `title` where that is known; None when it is in doubt.
    pub fn in_torrent(&self, path: &str, name: &str, title: Option<&str>) -> Option<Season> {
        let title = title.filter(|t| !t.trim().is_empty());
        let also: Vec<Name> = std::iter::once(name)
            .chain(title)
            .flat_map(|n| self.names_in(n))
            .collect();
        let folders: Vec<&str> = path.split(['/', '\\']).collect();
        let (file, folders) = folders.split_last().unwrap_or((&path, &[]));
        let extras = folders
            .iter()
            .chain([&name])
            .chain(title.iter())
            .any(|f| self.holds_extras(f, &also));
        let own_folder = |f: &str| !ONLY_A_SEASON.is_match(&body(f));
        let inner = folders
            .iter()
            .enumerate()
            .filter(|(depth, f)| *depth > 0 || !own_folder(f));
        if !self.extras && inner.into_iter().any(|(_, f)| self.is_apart(f, &also)) {
            return None;
        }
        // What it came as names this very part, so a number in it is this part's
        let ours = match self.says(title.unwrap_or(name), Of::Release, &[]) {
            (Said::One(s), Some(Called::Own)) if self.later => Some(s),
            _ => None,
        };
        let inside = |says: (Said, Option<Called>)| match says {
            (said, Some(Called::Base) | None) if ours.is_some() => said,
            says => self.surely(says),
        };
        let mut said = vec![inside(self.says(file, Of::File, &also))];
        for (depth, folder) in folders.iter().enumerate().rev() {
            // The first is the torrent's own, and as free as its name
            said.push(inside(match depth {
                0 if own_folder(folder) => self.says(folder, Of::Torrent, &also),
                _ => self.folder_says(folder, &also),
            }));
        }
        said.push(self.surely(self.says(name, Of::Torrent, &also)));
        said.extend(title.map(|t| self.surely(self.says(t, Of::Release, &also))));
        let first = said.iter().find(|s| **s != Said::Nothing);
        if let (Some(ours), Some(Said::One(s)), false) = (ours, first, extras && !self.extras)
            && !said.contains(&Said::Unclear)
            && (*s == Season::Number(1)
                || *s == self.own_first()
                || (ours == Season::Own && *s != Season::Number(0)))
        {
            return Some(ours);
        }
        match nearest(said, extras && !self.extras) {
            Said::Nothing if self.later => None,
            // A torrent that can be called anything still has to be of this show
            Said::Nothing if title.is_none() && self.release(name) == Said::Unclear => None,
            Said::Nothing => self.own,
            said => said.one(),
        }
    }

    /// The seasons a release brings.
    pub fn release(&self, title: &str) -> Said {
        match self.surely(self.says(title, Of::Release, &[])) {
            // Season 1 goes by the short name too
            Said::Nothing if self.later => Said::Unclear,
            Said::Nothing => self.own.map_or(Said::Unclear, Said::One),
            said => said,
        }
    }
}

/// What the first of these names to say anything says, from a file's own out to the
/// release's. One that gives the same number in the other way settles that both ways count
/// it alike. Among `extras` a code says nothing of a season, an OVA is `S01E03` too, and in
/// an arc's or a sequel's folder a first season is not the show's.
fn nearest(said: impl IntoIterator<Item = Said>, extras: bool) -> Said {
    let mut said = said.into_iter().filter(|s| *s != Said::Nothing);
    let Some(first) = said.next() else {
        return Said::Nothing;
    };
    if extras && first != Said::One(Season::Number(0)) {
        return Said::Unclear;
    }
    let Said::One(season) = first else {
        return first;
    };
    // A plain `Season 2` folder counts by neither, so the code or the words stand
    let said: Vec<Said> = said.collect();
    let other = |s: &Said| match s {
        Said::One(s) => *s != season,
        s => *s == Said::Unclear,
    };
    if season == Season::Number(1) && said.iter().any(other) {
        return Said::Unclear;
    }
    let both = said.into_iter().any(|s| match (season, s) {
        (Season::Code(a), Said::One(Season::Words(b)))
        | (Season::Words(a), Said::One(Season::Code(b))) => a == b,
        _ => false,
    });
    match season.number() {
        Some(n) if both => Said::One(Season::Number(n)),
        _ => first,
    }
}

/// Where the next side of a title starts: a `/` or `|` outside every bracket.
fn separator(text: &str) -> Option<usize> {
    let mut open = 0_u32;
    text.char_indices().find_map(|(i, c)| {
        match c {
            '[' | '(' => open += 1,
            ']' | ')' => open = open.saturating_sub(1),
            '/' | '|' if open == 0 => return Some(i),
            _ => {}
        }
        None
    })
}

/// The years a name says.
fn years(name: &str) -> BTreeSet<u32> {
    grid::YEAR_RE
        .find_iter(name)
        .filter_map(|m| m.as_str().parse().ok())
        .collect()
}

/// What a name says right after its episode's number and before its tags: `OVA` of
/// `S01E03 OVA 1080p`.
fn follows(after: &str) -> &str {
    let after = NUMBER.find(after).map_or(after, |m| &after[m.end()..]);
    let end = after.find(['[', '(']).unwrap_or(after.len());
    let after = &after[..end];
    &after[..TAG.find(after).map_or(after.len(), |m| m.start())]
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

/// A tag that can be a word of a show's name too: `The Web Detective`.
fn either(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
        "web"
            | "end"
            | "raw"
            | "multi"
            | "complete"
            | "batch"
            | "tv"
            | "opus"
            | "english"
            | "japanese"
            | "proper"
            | "sub"
            | "dub"
            | "dubbed"
            | "multiple"
            | "subtitle"
            | "subtitles"
    )
}

/// A release's or folder's name up to its tags, where one that can be a word of the name is
/// a tag only with nothing but tags after it.
fn untagged(name: &str) -> &str {
    name[..untagged_len(name)].trim()
}

fn untagged_len(name: &str) -> usize {
    TAG.find_iter(name)
        .filter(|m| m.start() > 0)
        .find(|m| {
            !either(m.as_str()) || words(&TAG.replace_all(&name[m.start()..], " ")).is_empty()
        })
        .map_or(name.len(), |m| m.start())
}

/// What a show's folder calls it, by its name outside the brackets: without the pack's words,
/// its range of episodes, its tags and the extras it came with.
fn folder_name(outside: &str) -> String {
    let name = WHOLE.replace_all(outside, " complete ");
    let plus = name
        .match_indices(['+', '&'])
        .find(|(at, _)| only_extras(&TAG.replace_all(&name[at + 1..], " ")))
        .map_or(name.len(), |(at, _)| at);
    let name = &name[..plus];
    let name = match facts::range(name) {
        Some((at, ..)) if at > 0 => EPISODES.replace(&name[..at], ""),
        _ => name.into(),
    };
    untagged(&name).to_string()
}

/// A title without the season or the part it ends in; None where it names none.
fn base(title: &str) -> Option<&str> {
    let (all, at) = facts::seasons_said(title);
    let at = match at {
        Some(at) if !all.is_empty() => at.min(PART_FROM.find(title).map_or(at, |m| m.start())),
        _ => {
            let at = PART_FROM.find(title)?.start();
            let part = &title[at..];
            let said = LATER_PART.is_match(part)
                || FINAL.is_match(part)
                || words_numeral(part).is_some()
                || part.trim().bytes().all(|b| b.is_ascii_digit());
            said.then_some(at)?
        }
    };
    Some(title[..at].trim_matches([' ', ':', '-'])).filter(|t| !t.is_empty())
}

/// A name up to where it starts to say which part of the show it is.
fn before_part(name: &str) -> &str {
    PART_FROM.find(name).map_or(name, |m| {
        name[..m.start()].trim_end_matches([' ', ':', '-'])
    })
}

/// The later season a match's own titles say it is. A bare number, `Example Show 2`, is one
/// where the `folder` has the name without it.
fn match_says(titles: &[String], folder: &[String]) -> Said {
    let mut numbers = BTreeSet::new();
    let mut part = false;
    for t in titles {
        let (all, _) = facts::seasons_said(t);
        let numeral = PART_FROM
            .find(t)
            .and_then(|m| words_numeral(&t[m.start()..]));
        let bare = base(t).filter(|b| words(b).concat() == folder.concat());
        let bare = bare.and_then(|b| t[b.len()..].trim().parse::<u32>().ok());
        numbers.extend(
            all.iter()
                .map(|(n, _)| *n)
                .chain(numeral)
                .chain(bare)
                .filter(|n| *n > 1),
        );
        part |= LATER_PART.is_match(t) || FINAL.is_match(t);
    }
    match (numbers.first(), numbers.len()) {
        (Some(n), 1) if !part => Said::One(Season::Words(*n)),
        (None, _) if !part => Said::Nothing,
        _ => Said::Unclear,
    }
}

/// `OVA` and nothing else but tags.
fn only_extras(text: &str) -> bool {
    let words = words(text);
    // `Creditless Ending`, `Bonus Clip`
    let of_one = |w: &String| {
        matches!(
            w.as_str(),
            "clip" | "clips" | "opening" | "openings" | "ending" | "endings"
        )
    };
    words.iter().any(|w| is_extra(w)) && words.iter().all(|w| is_extra(w) || of_one(w))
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
            ..Titles::default()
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
            ("Example Show (TV) - 03 (Uncensored)", Said::One(Number(1))),
            ("Example Show - 03 [Season 2]", Said::One(Words(2))),
            ("Example Show S02 (Season 2) - 03", Said::One(Number(2))),
            ("Example Show 2nd Season (S2) - 03", Said::One(Number(2))),
        ] {
            assert_eq!(r.release(title), said, "{title}");
        }
        let dated = show("/lib/Example Show (2019)", &[]);
        let says = |title: &str| dated.release(title);
        assert_eq!(says("Example Show (2019) II - 03"), Said::One(Words(2)));
        assert_eq!(says("Example Show (2019) - 03"), Said::One(Number(1)));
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
            assert_eq!(r.release("Example Show S01E03"), Said::Unclear);
            let here = format!("{folder}/Example Show - 03.mkv");
            assert_eq!(r.on_disk(&disk(&here, None)), Some(Own), "{folder}");
            let coded = format!("{folder}/Example Show S01E03.mkv");
            assert_eq!(r.on_disk(&disk(&coded, Some(1))), Some(Own), "{folder}");
        }
        // Its match says it follows another season
        let titles = Titles {
            own: vec!["Example Show: Harbour Arc".into()],
            before: vec!["Example Show".into()],
            ..Titles::default()
        };
        let arc = Reader::of("/lib/Example Show Harbour Arc", &titles, &[]);
        let says = |title: &str| arc.release(title);
        assert_eq!(says("Example Show Harbour Arc - 03"), Said::One(Own));
        assert_eq!(says("Example Show - 03"), Said::Unclear);
        assert_eq!(says("Example Show S01E03"), Said::Unclear);
    }

    #[test]
    fn a_show_named_for_what_others_hold_is_a_show() {
        for (folder, title) in [
            ("/lib/Special A", "[Lumen] Special A - 03"),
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

    #[test]
    fn every_word_of_a_name_is_accounted_for() {
        let r = Reader::of("/lib/Example Show", &own(&["Rei no Bangumi"]), &[]);
        for title in [
            // Past the number
            "Example Show - 03 (OVA) [BD 1080p]",
            "Example Show - 03 OVA [BD 1080p]",
            "Example Show (01-12) (Final Season) [BD]",
            "Example Show 01-12 Final Season [BD]",
            "Example Show S01E03 (Season 2)",
            // On the other side, or in a pack's bracket
            "Example Show / Rei no Bangumi Harbour-hen - 03",
            "Rei no Bangumi Harbour-hen | Example Show - 03",
            "Example Show / Harbour Tale - 03",
            "Example Show - 03 / Rei no Bangumi Harbour-hen - 03",
            "Example Show (Harbour Tale) [BD 1080p]",
            "Example Show (Rei no Bangumi Harbour-hen) [BD]",
            "Example Show (Harbour Tale) S01 [BD]",
            "Example Show + Harbour Tale [BD]",
            "Example Show Web Stories [BD]",
            "Example Show S01 OVA [BD]",
            "Harbour Tale S01E03",
        ] {
            assert_eq!(r.release(title), Said::Unclear, "{title}");
        }
        for (title, said) in [
            ("Example Show - 03 (CR 1080p) [Kumo]", Number(1)),
            ("Example Show - 03 [ABCD1234]", Number(1)),
            ("Example Show (Rei no Bangumi) - 03", Number(1)),
            ("Example Show [BD 1080p][Kumo]", Number(1)),
            ("Example Show 1080p WEB x264-GRP", Number(1)),
            ("Example Show + OVA + Movie [BD]", Number(1)),
            ("Example Show S01E03 The Final Part 1080p", Number(1)),
            ("Rei no Bangumi Season 2 | Example Show Season 2", Words(2)),
            ("Example Show S2 / Rei no Bangumi - 03", Code(2)),
            ("Example Show - 03 | Rei no Bangumi - 03 [BD]", Number(1)),
            ("Example Show Season 2 / Rei no Bangumi S2", Number(2)),
        ] {
            assert_eq!(r.release(title), Said::One(said), "{title}");
        }
        assert_eq!(
            r.release("Example Show - The Complete Series [BD]"),
            Said::Every
        );
        let three = several(&[Number(1), Words(2), Words(3)]);
        assert_eq!(r.release("Example Show Season 1 - 3 [BD]"), three);
        let two = several(&[Number(1), Code(2)]);
        assert_eq!(r.release("Example Show 01-24 (S1+S2) [BD]"), two);
    }

    #[test]
    fn a_sequel_with_a_name_of_its_own_is_replaced_by_it() {
        let titles = Titles {
            own: vec!["Example Show Harbour Arc".into()],
            before: vec!["Example Show".into()],
            ..Titles::default()
        };
        let arc = Reader::of("/lib/Example Show Harbour Arc", &titles, &[]);
        let title = "[New] Example Show Harbour Arc - 03";
        let file = format!("{title}.mkv");
        assert_eq!(arc.in_torrent(&file, &file, Some(title)), Some(Own));
        let shorter = "[New] Example Show - 03";
        assert_eq!(arc.in_torrent("03.mkv", shorter, Some(shorter)), None);
        // A folder that says its season in brackets has every season's name outside them
        for (folder, season) in [
            ("/lib/[Old] Example Show (Season 2) [BD]", Words(2)),
            ("/lib/Example Show (Final Season)", Own),
            ("/lib/Example Show (OVA)", Own),
        ] {
            let whole = Titles {
                whole: vec!["Rei no Bangumi".into()],
                ..Titles::default()
            };
            let r = Reader::of(folder, &whole, &[]);
            assert_eq!(r.release(shorter), Said::Unclear, "{folder}");
            assert_eq!(r.release("Rei no Bangumi - 03"), Said::Unclear, "{folder}");
            assert_eq!(r.in_torrent("03.mkv", shorter, Some(shorter)), None);
            let here = format!("{folder}/Example Show - 03.mkv");
            assert_eq!(r.on_disk(&disk(&here, None)), Some(season), "{folder}");
            let own = format!("[New] {} - 03", &folder[folder.find("Ex").unwrap()..]);
            assert_eq!(r.release(&own), Said::One(season), "{own}");
        }
    }

    #[test]
    fn marks_alone_can_tell_a_sequel() {
        let r = show("/lib/Example Show!!", &[]);
        let says = |title: &str| r.release(title);
        assert_eq!(says("Example Show!! - 03"), Said::One(Number(1)));
        for title in [
            "Example Show!!! - 03",
            "Example Show'!! - 03",
            "Example Show - 03",
            "Example Show!!! S01E03",
        ] {
            assert_eq!(says(title), Said::Unclear, "{title}");
        }
        let one = show("/lib/Example Show!", &[]);
        assert_eq!(one.release("Example Show - 03"), Said::One(Number(1)));
        assert_eq!(one.release("Example Show!! - 03"), Said::Unclear);
    }

    #[test]
    fn a_code_among_extras_is_no_season() {
        let r = show("/lib/Example Show", &[]);
        let disk_at = |path: &str| {
            let path = format!("/lib/Example Show/{path}");
            r.on_disk(&disk(&path, Some(1)))
        };
        assert_eq!(disk_at("OVA/Example Show S01E03.mkv"), None);
        assert_eq!(disk_at("Specials/Example Show S01E03.mkv"), None);
        assert_eq!(disk_at("Specials/Example Show S00E03.mkv"), Some(Number(0)));
        assert_eq!(disk_at("Example Show OVA/S01E03.mkv"), None);
        let pack = "Example Show S01 + OVA [BD]";
        let at = |path: &str| r.in_torrent(&format!("{pack}/{path}"), pack, Some(pack));
        assert_eq!(at("OVA/Example Show S01E03.mkv"), None);
        assert_eq!(at("Example Show S01E03.mkv"), Some(Number(1)));
    }

    #[test]
    fn a_pack_and_its_files_can_say_one_season_in_two_ways() {
        let r = show("/lib/Example Show", &[]);
        for (pack, file) in [
            (
                "Example Show (Season 2) [BD 1080p]",
                "Example Show - S02E01.mkv",
            ),
            ("Example Show S02 [BD]", "Example Show 2nd Season - 01.mkv"),
            ("Example Show II [BD]", "Example Show S02E01.mkv"),
        ] {
            let path = format!("{pack}/{file}");
            assert_eq!(r.in_torrent(&path, pack, Some(pack)), Some(Number(2)));
        }
        // A plain folder leaves the code to say which count it is
        let path = "/lib/Example Show/Season 02/Example Show S02E03.mkv";
        assert_eq!(r.on_disk(&disk(path, Some(2))), Some(Code(2)));
        let path = "/lib/Example Show/1x03 The Harbour.mkv";
        assert_eq!(r.on_disk(&disk(path, Some(1))), Some(Number(1)));
        let pack = "Example Show Complete Series [BD]";
        let path = format!("{pack}/Disc 3/Example Show - 03.mkv");
        assert_eq!(r.in_torrent(&path, pack, Some(pack)), None);
    }

    #[test]
    fn a_show_not_in_the_library_has_its_first_season() {
        let r = Reader::new_show();
        let at = |name: &str| r.in_torrent(name, name, None);
        assert_eq!(r.release("[New] Example Show - 03"), Said::One(Number(1)));
        assert_eq!(at("[New] Example Show - 03.mkv"), Some(Number(1)));
        assert_eq!(at("Example Show S02E03.mkv"), Some(Code(2)));
        assert_eq!(at("[New] Example Show II - 03.mkv"), Some(Words(2)));
        assert_eq!(at("[New] Example Show Final Season - 03.mkv"), None);
    }

    #[test]
    fn a_remake_is_not_the_show() {
        let r = show("/lib/Example Show (2001)", &[]);
        assert_eq!(r.release("Example Show (2019) - 03"), Said::Unclear);
        assert_eq!(r.release("Example Show (2019) S01E03"), Said::Unclear);
        assert_eq!(r.release("Example Show (2002) - 03"), Said::One(Number(1)));
        assert_eq!(r.release("Example Show S02E03 (2004)"), Said::One(Code(2)));
        let titles = Titles {
            years: vec![2001],
            ..Titles::default()
        };
        let r = Reader::of("/lib/Example Show", &titles, &[]);
        assert_eq!(r.release("Example Show (2019) - 03"), Said::Unclear);
    }

    /// A show with these titles, prequel's titles and whole show's titles.
    fn titled(folder: &str, own: &[&str], before: &[&str], whole: &[&str]) -> Reader {
        with_files(folder, own, before, whole, &[])
    }

    fn with_files(
        folder: &str,
        own: &[&str],
        before: &[&str],
        whole: &[&str],
        files: &[&str],
    ) -> Reader {
        let list = |l: &[&str]| l.iter().map(|t| t.to_string()).collect();
        let titles = Titles {
            own: list(own),
            before: list(before),
            whole: list(whole),
            years: Vec::new(),
        };
        let folder = format!("/lib/{folder}");
        let paths: Vec<String> = files.iter().map(|f| format!("{folder}/{f}")).collect();
        let files: Vec<OnDisk> = paths.iter().map(|p| disk(p, None)).collect();
        Reader::of(&folder, &titles, &files)
    }

    /// Whether this release replaces this file of the show's.
    fn replaces(r: &Reader, title: &str, file: &str) -> bool {
        let path = format!("{}/{file}", r.folder);
        let old = r.on_disk(&disk(&path, None));
        let new = r.in_torrent(&format!("{title}.mkv"), title, Some(title));
        old.is_some_and(|old| r.release(title).brings(old) && new.is_some_and(|n| n.same(old)))
    }

    #[test]
    fn the_match_can_say_a_plain_folder_is_a_later_season() {
        let files = ["Example Show S03E03.mkv"];
        let r = with_files(
            "Example Show",
            &["Example Show 3rd Season"],
            &["Example Show 2nd Season"],
            &[],
            &files,
        );
        assert!(!replaces(&r, "[New] Example Show - 03", files[0]));
        assert!(!replaces(&r, "Example Show S01E03", files[0]));
        assert!(replaces(&r, "Example Show S03E03", files[0]));
        assert!(replaces(&r, "[New] Example Show 3rd Season - 03", files[0]));
        // The folder can hold the others too, and then a bare name is in doubt
        let both = ["Example Show S01E03.mkv", "Example Show S03E03.mkv"];
        let own = ["Example Show 3rd Season"];
        let r = with_files("Example Show", &own, &[], &[], &both);
        let bare = "Example Show - 03.mkv";
        assert!(!replaces(&r, "[New] Example Show 3rd Season - 03", bare));
        assert!(replaces(&r, "Example Show S01E03", both[0]));
        assert!(!replaces(&r, "Example Show S01E03", both[1]));
        let r = with_files("Example Show", &own, &[], &[], &[bare]);
        assert!(replaces(&r, "[New] Example Show 3rd Season - 03", bare));
        assert!(!replaces(&r, "[New] Example Show - 03", bare));
        assert!(!replaces(&r, "Example Show S01E03", bare));
    }

    #[test]
    fn words_and_code_are_one_season_where_folder_and_files_say_both() {
        let file = "Example Show S02E03.mkv";
        for (files, both) in [(&[file][..], true), (&[], false)] {
            let r = with_files("Example Show Season 2", &[], &[], &[], files);
            let title = "[New] Example Show 2nd Season - 03";
            assert_eq!(replaces(&r, title, file), both, "{files:?}");
        }
    }

    #[test]
    fn a_first_shows_release_never_replaces_the_one_that_follows_it() {
        for (folder, before, whole) in [
            (
                "[Old] Example Show Harbour Arc S01 [BD]",
                &["Example Show"][..],
                &[][..],
            ),
            ("Example Show Harbour Arc", &["Example Show"], &[]),
            ("Example Show Harbour Arc", &[], &["Example Show"]),
        ] {
            let r = titled(folder, &[], before, whole);
            for file in [
                "Example Show Harbour Arc S01E03.mkv",
                "Example Show Harbour Arc S02E03.mkv",
                "Example Show Harbour Arc - 03.mkv",
                "Season 1/S01E03.mkv",
                "Season 1/03.mkv",
                "S01E03.mkv",
                "03.mkv",
            ] {
                for title in [
                    "[New] Example Show - 03",
                    "Example Show S01E03",
                    "Example Show S02E03",
                    "Example Show Complete Series",
                ] {
                    assert!(!replaces(&r, title, file), "{folder}: {title} over {file}");
                }
                let title = if file.contains("S02") {
                    "Example Show Harbour Arc S02E03"
                } else {
                    "Example Show Harbour Arc S01E03"
                };
                assert!(replaces(&r, title, file), "{folder}: {title} over {file}");
            }
        }
    }

    #[test]
    fn a_first_season_in_a_later_parts_folder_is_not_the_shows() {
        let r = show("/lib/Example Show", &[]);
        for folder in [
            "Harbour Arc",
            "Movies",
            "Final Season",
            "Example Show II",
            "ONA",
        ] {
            for file in ["Example Show S01E03.mkv", "S01E03.mkv"] {
                let path = format!("{folder}/{file}");
                let old = r.on_disk(&disk(&format!("/lib/Example Show/{path}"), None));
                assert_eq!(old, None, "{path}");
                let pack = "Example Show (Batch)";
                let new = r.in_torrent(&format!("{pack}/{path}"), pack, Some(pack));
                assert_eq!(new, None, "{path}");
            }
        }
        let path = "/lib/Example Show/Season 1/Example Show S01E03.mkv";
        assert_eq!(r.on_disk(&disk(path, None)), Some(Number(1)));
    }

    #[test]
    fn a_folder_goes_by_its_shows_name_whatever_pack_it_came_as() {
        for folder in [
            "/lib/[Old] Example Show S01 + OVA [BD]",
            "/lib/[Old] Example Show 01-12 + OVA [BD]",
            "/lib/[Old] Example Show 01-12 [Batch]",
            "/lib/Example Show Episodes 1-12",
            "/lib/Example Show Complete Series",
        ] {
            let r = show(folder, &[]);
            assert!(
                replaces(&r, "[New] Example Show - 03", "Example Show - 03.mkv"),
                "{folder}"
            );
            assert!(
                replaces(&r, "Example Show S01E03", "Example Show S01E03.mkv"),
                "{folder}"
            );
            let extra = "OVA/Example Show - 03.mkv";
            assert!(!replaces(&r, "[New] Example Show - 03", extra), "{folder}");
        }
        // A word in the show's own name is no season's
        let name = "The Example is a Part-Timer!";
        let r = titled(name, &[name], &[], &[]);
        assert!(replaces(
            &r,
            &format!("{name} S01E03"),
            "Season 1/S01E03.mkv"
        ));
        assert!(replaces(
            &r,
            &format!("[New] {name} - 03"),
            "Season 1/S01E03.mkv"
        ));
        assert!(!replaces(
            &r,
            &format!("[New] {name}! - 03"),
            "Season 1/S01E03.mkv"
        ));
    }

    #[test]
    fn what_tells_a_release_apart_is_never_dropped() {
        let r = show("/lib/Example Show", &[]);
        for title in [
            "Example Show♪♪ - 03",
            "Example Show＊ - 03",
            "Example Show☆ S01E03",
            "[New] Example Show. - 03",
            "Example Show (Movie) - 03 [BD]",
            "Example Show (Movies) 01-03 [BD]",
            "Example Show - 03 (Movie) [BD]",
            "Example Show (ONA) - 03",
            "Example.Show.S01E03.OVA.1080p.BluRay.x264-GRP",
            "Example Show S01E03 Special [BD]",
            "Example Show V3 S01E03",
            "Example Show V2 - 03",
        ] {
            assert_eq!(r.release(title), Said::Unclear, "{title}");
        }
        for title in [
            "Example Show - 03v2 [BD]",
            "Example.Show.S01E03.The.Special.One.1080p.WEB.x264-GRP",
        ] {
            assert_eq!(r.release(title), Said::One(Number(1)), "{title}");
        }
        for name in ["Example Show♪♪", "Example Show."] {
            let r = show(&format!("/lib/{name}"), &[]);
            let title = format!("[New] {name} - 03");
            assert_eq!(r.release(&title), Said::One(Number(1)), "{title}");
            assert_eq!(r.release("[New] Example Show - 03"), Said::Unclear);
        }
    }

    #[test]
    fn a_packs_own_name_says_what_its_numbers_count() {
        let r = show(
            "/lib/Example Show Final Season",
            &["Example Show Final Season - 03.mkv"],
        );
        let pack = "Example Show Final Season (Batch)";
        let at = |file: &str| r.in_torrent(&format!("{pack}/{file}"), pack, Some(pack));
        assert_eq!(r.release(pack), Said::One(Own));
        assert_eq!(at("Example Show S04E03.mkv"), Some(Own));
        assert_eq!(at("S01E03.mkv"), Some(Own));
        assert_eq!(at("Specials/Example Show - 03.mkv"), Some(Number(0)));
        assert_eq!(at("OVA/Example Show S04E03.mkv"), None);
    }

    /// Whether a release replaces the one episode of a plain folder.
    fn first_only(title: &str) -> bool {
        let file = "Example Show - 03.mkv";
        replaces(&show("/lib/Example Show", &[file]), title, file)
    }

    #[test]
    fn a_remakes_year_puts_every_season_in_doubt() {
        let file = "Season 02/Example Show S02E03.mkv";
        let from = |folder: &str, years: &[u32]| {
            let titles = Titles {
                years: years.to_vec(),
                ..Titles::default()
            };
            let folder = format!("/lib/{folder}");
            let path = format!("{folder}/{file}");
            Reader::of(&folder, &titles, &[disk(&path, None)])
        };
        for r in [
            from("Example Show (2001)", &[]),
            from("Example Show", &[2001]),
        ] {
            for title in [
                "Example.Show.2019.S02E03.1080p.WEB.x264-GRP",
                "Example Show (2019) S02 [BD]",
                "Example Show (2019) S01-S03 [BD]",
                "Example Show (2019) Complete Series",
            ] {
                assert_eq!(r.release(title), Said::Unclear, "{title}");
            }
            assert!(replaces(&r, "Example Show (2001) S02E03", file));
            assert!(replaces(&r, "Example Show S02E03 (2004)", file));
        }
        // With no year known it is in doubt, unless the files have it
        let r = from("Example Show", &[]);
        assert!(!replaces(&r, "Example Show (2019) S02E03", file));
        let named = "Example Show (2019) - S02E03.mkv";
        let r = show("/lib/Example Show", &[named]);
        assert!(replaces(&r, "Example Show (2019) S02E03", named));
        // A sequel goes by the year the first came out too
        let r = from("Example Show", &[2019, 2023]);
        assert!(replaces(&r, "Example Show (2019) S02E03", file));
    }

    #[test]
    fn a_symbol_that_closes_a_name_is_part_of_it() {
        for title in [
            "[New] Example Show: - 03",
            "[New] Example Show: S01E03",
            "[New] Example Show+ - 03",
            "[New] Example Show~ - 03",
            "[New] Example Show# - 03",
            "[New] Example Show + - 03",
            "[New] Example Show ♪ - 03",
            "[New] Example Show： - 03",
        ] {
            assert!(!first_only(title), "{title}");
        }
        for title in ["[New] Example Show! - 03", "Example Show ~ 03"] {
            assert!(first_only(title), "{title}");
        }
        let two = show("/lib/Example Show", &["Example Show S02E03.mkv"]);
        assert_eq!(two.release("Example Show: S02E03"), Said::One(Code(2)));
        let file = "Example Show - 03.mkv";
        let r = with_files(
            "Example Show",
            &["Example Show:"],
            &["Example Show"],
            &[],
            &[file],
        );
        assert!(replaces(&r, "[New] Example Show: - 03", file));
        assert!(!replaces(&r, "[New] Example Show - 03", file));
    }

    #[test]
    fn a_bracket_of_something_else_is_in_doubt_wherever_it_stands() {
        for title in [
            "Example Show [1080p][TV-2] - 03",
            "Example Show [1080p][Saison 2] - 03",
            "Example Show - 03 [1080p][TV-2]",
            "Example Show - 03 (Live Action) [1080p]",
            "Example Show - 03 [Live-Action]",
            "Example Show S01E03 (Live Action)",
            "Example Show - 03 (Harbour Town) [1080p]",
            "Example Show - 03 (OAV) [BD]",
            "Example Show - 03 (NCOP) [BD]",
            "Example Show - 03 (NCED1) [BD]",
            "Example.Show.S01E03.OAV.1080p.WEB",
            "Example Show S01E03 Recap 1080p",
            "Example Show S01E03 Creditless Ending 1080p",
            "Example Show S01E03 Sample",
            "Example Show - 03 [Mini]",
            "[New] Example Show - 100 Years Quest - 03 (1080p)",
            "Example Show - 2 - 03",
            "Example Show 03 S2",
            "Example Show - 03 2nd Season",
            "Example Show - 03 - Season 2",
            "Example Show - 03 Part 2",
            "Example Show - 03 II",
            "[Example Show 2] - 03",
        ] {
            assert!(!first_only(title), "{title}");
        }
        for title in [
            "Example Show [1080p][New] - 03",
            "Example Show - 03 (BD 1080p 10 bit AAC 2.0)",
            "Example Show - 03 [E-AC-3 5.1][Multiple Subtitle]",
            "Example Show - 03 (New) [1080p]",
            "Example Show S01E03 (Part 2) 1080p",
            "(Hi10)_Example_Show_-_03_(BD_720p)_(New)",
            "(Hi10)[New][BD] Example Show - 03",
        ] {
            assert!(first_only(title), "{title}");
        }
    }

    #[test]
    fn a_folder_of_something_else_holds_no_season() {
        let r = show("/lib/Example Show", &["Example Show S02E03.mkv"]);
        let pack = "Example Show S02 [BD]";
        let at = |path: &str| r.in_torrent(&format!("{pack}/{path}"), pack, Some(pack));
        assert_eq!(at("Commentary/Example Show S02E03.mkv"), None);
        assert_eq!(at("Harbour Arc/Example Show S02E03.mkv"), None);
        assert_eq!(at("Disc 1/Example Show S02E03.mkv"), Some(Code(2)));
        assert_eq!(at("Season 2 Part 2/Example Show S02E03.mkv"), Some(Code(2)));
        assert_eq!(at("Example Show S02E03.mkv"), Some(Code(2)));
        let clip = "/lib/Example Show/Commentary/Example Show S02E03.mkv";
        assert_eq!(r.on_disk(&disk(clip, None)), None);
    }

    #[test]
    fn files_left_loose_beside_the_matchs_own_season_are_in_doubt() {
        let files = ["Example Show - 03.mkv", "Season 2/Example Show - 03.mkv"];
        let own = ["Example Show Season 2"];
        let r = with_files("Example Show", &own, &[], &[], &files);
        assert!(!replaces(&r, "Example Show S02E03", files[0]));
        assert!(replaces(&r, "Example Show S02E03", files[1]));
        // The match's name can say its season with a number alone
        let r = with_files("Example Show", &["Example Show 2"], &[], &[], &files[..1]);
        assert!(!replaces(&r, "[New] Example Show - 03 (1080p)", files[0]));
        assert!(replaces(&r, "[New] Example Show 2 - 03 (1080p)", files[0]));
    }

    #[test]
    fn names_as_media_servers_and_scenes_write_them_are_the_shows() {
        for id in ["{tvdb-12345}", "[tvdbid-12345]", "[tmdbid=12345]"] {
            let folder = format!("/lib/Example Show (2019) {id}");
            let file = "Season 01/Example Show (2019) - S01E03 - Title.mkv";
            let r = show(&folder, &[file]);
            assert!(
                replaces(&r, "Example.Show.S01E03.1080p.WEB.x264-GRP", file),
                "{id}"
            );
        }
        let file = "Season 01/Example P.I. - S01E03.mkv";
        for own in [&[][..], &["Example P.I."]] {
            let r = with_files("Example P.I.", own, &[], &[], &[file]);
            for title in [
                "Example.P.I.S01E03.1080p.WEB.x264-GRP",
                "Example P.I. S01E03",
                "Example PI S01E03",
                "[New] Example P.I. - 03",
            ] {
                assert!(replaces(&r, title, file), "{title}");
            }
        }
        let hi = "(Hi10)_Example_Show_-_03_(BD_720p)_(Group).mkv";
        let r = show("/lib/Example Show", &[hi]);
        assert!(replaces(&r, "[New] Example Show - 03 (1080p)", hi));
    }

    #[test]
    fn a_sequels_pack_can_count_its_files_from_the_first_season() {
        let r = show("/lib/Example Show II", &["Example Show II - 03.mkv"]);
        let pack = "[New] Example Show II [BD]";
        let path = format!("{pack}/Example Show II S01E03.mkv");
        assert_eq!(r.in_torrent(&path, pack, Some(pack)), Some(Words(2)));
    }
}
