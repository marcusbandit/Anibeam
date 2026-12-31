//! The desktop's show view (`apps/desktop/qml/series/GetShow.qml`) without its drawing: a provider's
//! releases for one show as rows of episode cubes, one row per release group and quality
//! and one per batch, under the library's own row; the picks, the group that fills the
//! most gaps picked first; and the plan Get and Follow carry out. Moved into the core so
//! every shell draws the same grid from the same rules.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use anibeam_contract::*;

use super::facts;

/// The longest grid drawn, as the desktop's.
const MAX_EPISODES: u32 = 2000;

/// What the grid needs to know about the show.
#[derive(Clone, Debug, Default)]
pub struct Show {
    pub title: String,
    /// The names it goes by, searched in order until one answers.
    pub queries: Vec<String>,
    /// Its episode count, 0 when not known.
    pub total: u32,
    pub airing: bool,
    /// The library's cube row (`library::cards::cubes`).
    pub cubes: String,
    /// The episodes with a file here (`SeriesCard::episodes_here`). The cubes mark an
    /// episode watched elsewhere as watched with no file here; with this set, only what is
    /// in it counts as had. None trusts the cubes alone.
    pub here: Option<Vec<u32>>,
    /// The folder downloads go into.
    pub folder: String,
    /// An AniList entry. AniList keeps each season apart, as an entry of its own, so one
    /// whose names state no season is its first (`another_season`). False for a TVmaze
    /// show, numbered within its seasons, and for one made from a torrent's name.
    pub anilist: bool,
    /// The show's own names (romaji, English, title, native), without the synonyms a search
    /// hit adds to its queries: what its season is read from, so a show reads the same
    /// opened from the library or from a search. Empty reads the queries and the title.
    pub names: Vec<String>,
}

/// One row of the grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: String,
    pub group: String,
    pub resolution: String,
    pub batch: bool,
    /// Episode number to the index of the release that carries it.
    pub eps: BTreeMap<u32, usize>,
    pub count: usize,
    pub seeds: i64,
    pub size: u64,
    /// For a batch, the episodes it holds as runs: `1-12, 14`.
    pub label: String,
}

fn stop_word(w: &str) -> bool {
    matches!(w, "the" | "and" | "season" | "part" | "movie")
}

/// One word list per name, its words of three letters or more but the stop words.
fn words_of<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<Vec<String>> {
    names
        .into_iter()
        .map(|q| {
            q.to_lowercase()
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|w| w.len() >= 3 && !stop_word(w))
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .filter(|ws| !ws.is_empty())
        .collect()
}

/// One word list per name the show goes by.
fn show_words(show: &Show) -> Vec<Vec<String>> {
    if show.queries.is_empty() {
        words_of([show.title.as_str()])
    } else {
        words_of(show.queries.iter().map(String::as_str))
    }
}

// The season reading below keeps its word boundaries ASCII and its digits 0 to 9, as
// JavaScript's are, so `GetShow.qml` reads a name the same way.
/// A year, never a season: `Fruits Basket (2019)`.
static YEAR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)(?:19|20)[0-9]{2}(?-u:\b)").expect("year compiles"));
static NUMBER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[0-9]").expect("number compiles"));
/// A roman numeral of two letters or more: `Overlord III`. A lone `I`, `V` or `X` is as
/// often a word (`That Time I Got Reincarnated as a Slime`, `Hunter X Hunter`) and counts
/// only ending a name (`LETTER_END_RE`).
static ROMAN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\b)(?:II|III|IV|VI|VII|VIII|IX|XI|XII)(?-u:\b)").expect("roman compiles")
});
/// One capital letter ending a name: `Toaru Kagaku no Railgun S`, `Dragon Ball Z`.
static LETTER_END_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s[A-Z][^A-Za-z0-9]*$").expect("letter end compiles"));
/// A sequel's marks on a word: `Gintama'`, `Gintama°`, `Gochuumon wa Usagi Desu ka??`,
/// `Hataraku Saibou!!`, one `?` or `!` with more of the name after it, `Kaguya-sama wa
/// Kokurasetai? Tensai-tachi no Renai Zunousen`, or a full stop ending the name,
/// `Gintama.`. A possessive (`Journey's End`) is no mark, nor one `?` or `!` ending a name:
/// first seasons end in one (`Is the Order a Rabbit?`, `Cells at Work!`).
static MARKS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"[A-Za-z0-9](?:[!?]{2,}|['’′″°]+)(?:[^A-Za-z0-9]|$)|[A-Za-z0-9][!?]\s+[A-Za-z0-9]|[A-Za-z0-9]\.\s*$",
    )
    .expect("marks compile")
});
/// A subtitle after a name's first `: ` or ` - `: `Kaguya-sama wa Kokurasetai: Ultra
/// Romantic`. A colon inside a word (`Re:Zero`) or a dash on a word (`-Starting Life in
/// Another World-`) leads none in.
static SUBTITLE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^.*?(?::\s+|\s-\s+)(\S.*)$").expect("subtitle compiles"));
static SEASON_WORD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\b)(?:season|part|cour|final|zoku|second|third|fourth|fifth|sequel)(?-u:\b)",
    )
    .expect("season word compiles")
});
/// Non-Latin season marks: 第 and 期 or 季 (kanji), 기 (Korean), ภาค and ซีซั่น (Thai), сезон.
static SEASON_SCRIPT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[第期季기]|ภาค|ซีซั่น|сезон").expect("season script compiles"));

/// The longest run AniList keeps as one entry: a year of weekly episodes. A longer one (One
/// Piece, Naruto Shippuuden) is a run its releases cut into seasons of their own.
pub const ONE_SEASON: u32 = 52;

/// The show's own names (`Show::names`), or its queries and title when it has none.
fn own_names(show: &Show) -> Vec<&str> {
    if show.names.is_empty() {
        show.queries
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(show.title.as_str()))
            .collect()
    } else {
        show.names.iter().map(String::as_str).collect()
    }
}

/// Whether one of the show's names carries a subtitle that may name a later season by its
/// arc (`Kimetsu no Yaiba: Yuukaku-hen`, `Kaguya-sama: Love is War -Ultra Romantic-`): a
/// subtitle (`SUBTITLE_RE`) whose words no name without one carries. A subtitle that only
/// repeats another name (`Demon Slayer: Kimetsu no Yaiba` beside `Kimetsu no Yaiba`) is the
/// same show in two languages, and names nothing.
fn names_a_part(names: &[&str]) -> bool {
    let plain = words_of(names.iter().copied().filter(|n| !SUBTITLE_RE.is_match(n)));
    names
        .iter()
        .filter_map(|n| SUBTITLE_RE.captures(n))
        .any(|c| {
            words_of([&c[1]])
                .first()
                .is_some_and(|sub| !plain.iter().any(|ws| sub.iter().all(|w| ws.contains(w))))
        })
}

/// The season one of the show's own names states: "2nd Season", "Season 4", "S2".
pub fn stated_season(show: &Show) -> Option<u32> {
    own_names(show).into_iter().find_map(facts::season_word)
}

/// Whether a name hints at a season `stated_season` cannot read: a number that is not a
/// year, a roman numeral, a capital letter or a sequel's marks on its last word, a word
/// such as Part or Final, or a non-Latin season mark.
fn season_hint(name: &str) -> bool {
    let bare = YEAR_RE.replace_all(name, " ");
    NUMBER_RE.is_match(&bare)
        || ROMAN_RE.is_match(name)
        || LETTER_END_RE.is_match(name)
        || MARKS_RE.is_match(name)
        || SEASON_WORD_RE.is_match(name)
        || SEASON_SCRIPT_RE.is_match(name)
}

/// A sequel's roman numeral as a word of its own, upper case: `Clevatess II`. A lone `I`,
/// `V` or `X` is as often a word, and never counts here.
fn numeral(word: &str) -> Option<u32> {
    match word {
        "II" => Some(2),
        "III" => Some(3),
        "IV" => Some(4),
        "VI" => Some(6),
        "VII" => Some(7),
        "VIII" => Some(8),
        "IX" => Some(9),
        "XI" => Some(11),
        "XII" => Some(12),
        _ => None,
    }
}

/// A name's words as written, letters and digits only.
fn raw_words(name: &str) -> Vec<&str> {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}

/// The season a name's numeral states (`Clevatess II: Majuu no Ou to ...` is the second),
/// and the words before it, which name the show itself. A name with none gives all its
/// words and no season.
fn numeral_of(name: &str) -> (Vec<&str>, Option<u32>) {
    let words = raw_words(name);
    match words.iter().skip(1).position(|w| numeral(w).is_some()) {
        Some(i) => (words[..=i].to_vec(), numeral(words[i + 1])),
        None => (words, None),
    }
}

/// The season the show's own names state, in words (`stated_season`) or by a numeral
/// (`numeral_of`).
pub fn own_season(show: &Show) -> Option<u32> {
    stated_season(show).or_else(|| own_names(show).into_iter().find_map(|n| numeral_of(n).1))
}

/// The names a sequel's numeral may follow, as words: each of the show's own names cut
/// before its numeral (`Clevatess` from `Clevatess II: Majuu no Ou to ...`), and each cut
/// before its subtitle (`Mushoku Tensei` from `Mushoku Tensei: Isekai Ittara Honki Dasu`),
/// for a show whose names all carry one.
fn numeral_names(show: &Show) -> Vec<Vec<&str>> {
    let mut out: Vec<Vec<&str>> = Vec::new();
    for name in own_names(show) {
        let cut = SUBTITLE_RE
            .captures(name)
            .and_then(|c| c.get(1))
            .map(|sub| &name[..sub.start()]);
        for n in [Some(name), cut].into_iter().flatten() {
            let (words, _) = numeral_of(n);
            if !words.is_empty() && !out.contains(&words) {
                out.push(words);
            }
        }
    }
    out
}

/// The season a release states by a numeral right after one of the show's names
/// (`numeral_names`), outside its leading `[group]`: `[Grp] Clevatess II - 01` is the
/// second season of the show named `Clevatess`. Only the name's first place counts, so a
/// pack of both seasons (`Clevatess + Clevatess II`) states none.
fn release_numeral(names: &[Vec<&str>], title: &str) -> Option<u32> {
    let body = match title.trim_start().strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or(title, |(_, r)| r),
        None => title,
    };
    let words = raw_words(body);
    names.iter().find_map(|name| {
        let at = words
            .windows(name.len())
            .position(|w| w.iter().zip(name).all(|(a, b)| a.eq_ignore_ascii_case(b)))?;
        words.get(at + name.len()).and_then(|w| numeral(w))
    })
}

/// The names to search a show by: its queries, then each name cut before a subtitle that
/// follows a numeral (`Clevatess II` from `Clevatess II: Majuu no Ou to ...`), as release
/// groups write a sequel. `DownloadsPage.qml` `queriesOf` adds the same.
pub fn search_names(queries: Vec<String>) -> Vec<String> {
    static CUT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(.*?\S\s(?:II|III|IV|VI|VII|VIII|IX|XI|XII))(?::\s|\s-\s)")
            .expect("cut compiles")
    });
    let mut out = queries.clone();
    for q in &queries {
        if let Some(c) = CUT.captures(q) {
            let short = c[1].trim().to_string();
            if !out.iter().any(|o| o.eq_ignore_ascii_case(&short)) {
                out.push(short);
            }
        }
    }
    out
}

/// Whether the release `title`, whose facts read season `theirs`, is another season of the
/// show; `in_words` when the title writes that season out (`facts::season_in_words`).
///
/// Against a season the show's own names state, a release writing another out in words
/// is: release groups number those as AniList's names do. A code (`S03E01`) follows the
/// TV listings, which number some seasons otherwise (Yuukaku-hen is the listings' third
/// season, `Fate/Zero 2nd Season` goes on from `S01E14`), so it stays.
///
/// A show whose names state none is taken for its first season only when nothing says
/// otherwise: it is an AniList entry, short enough to be one season, none of its names
/// hints at a season or carries a subtitle that may name one (`names_a_part`), and the
/// release carries every word of one of its names. A later season known by its arc's
/// name ("Yuukaku-hen", "Ultra Romantic") keeps its releases, which carry that name and
/// say "Season 3" besides.
pub fn another_season(show: &Show, title: &str, theirs: u32, in_words: bool) -> bool {
    if let Some(ours) = stated_season(show) {
        return in_words && theirs != ours;
    }
    theirs != 1
        && show.anilist
        && (1..=ONE_SEASON).contains(&show.total)
        && !may_be_later(show)
        && carries_a_name(&words_of(own_names(show)), title)
}

/// Whether the show's names leave open that it is a later season, by an arc's name or a
/// mark of a season `own_season` cannot number: `The Final Season`.
pub fn may_be_later(show: &Show) -> bool {
    let names = own_names(show);
    names.iter().any(|n| season_hint(n)) || names_a_part(&names)
}

/// A release title's words: lower case, without the leading `[group]`, one space between
/// them and one at either end.
fn title_words(title: &str) -> String {
    let lower = title.to_lowercase();
    let body = match lower
        .trim_start()
        .strip_prefix('[')
        .and_then(|r| r.split_once(']'))
    {
        Some((_, rest)) => rest.to_string(),
        None => lower.clone(),
    };
    format!(
        " {} ",
        body.split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    )
}

/// Whether a release carries every word of one of the names `words` lists.
fn carries_a_name(words: &[Vec<String>], title: &str) -> bool {
    let t = title_words(title);
    words
        .iter()
        .any(|ws| ws.iter().all(|w| t.contains(&format!(" {w}"))))
}

/// Whether a release names the show: at least half of one of its names' words, outside the
/// leading `[group]` (a search matches the group too: "Naruto" finds Naruto-Kun.Hu's One
/// Piece).
pub fn names_show(show: &Show, title: &str) -> bool {
    let words = show_words(show);
    if words.is_empty() {
        return true;
    }
    let t = title_words(title);
    words.iter().any(|ws| {
        let hit = ws.iter().filter(|w| t.contains(&format!(" {w}"))).count();
        hit >= ws.len().div_ceil(2)
    })
}

/// The releases that name the show and no other season of it (`another_season`, by the
/// season their facts read, else the one their title writes out), with their facts; and
/// how many were dropped.
pub fn of_show(
    show: &Show,
    items: &[Release],
    facts: &[ReleaseFacts],
) -> (Vec<Release>, Vec<ReleaseFacts>, usize) {
    let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
    let mut out_items = Vec::new();
    let mut out_facts = Vec::new();
    for i in kept(show, &titles, facts) {
        out_items.push(items[i].clone());
        if let Some(f) = facts.get(i) {
            out_facts.push(f.clone());
        }
    }
    let dropped = items.len() - out_items.len();
    (out_items, out_facts, dropped)
}

/// `of_show` by the releases' titles alone: the indexes of those it keeps, in order. The
/// desktop's show view reads its grid's releases through this.
pub fn kept(show: &Show, titles: &[&str], facts: &[ReleaseFacts]) -> Vec<usize> {
    let names = numeral_names(show);
    let ours = own_season(show).unwrap_or(1);
    (0..titles.len())
        .filter(|&i| {
            let title = titles[i];
            let season = facts
                .get(i)
                .and_then(|f| f.season)
                .or_else(|| facts::season_word(title));
            // A numeral right after the show's name is AniList's own way of naming a
            // sequel, which keeps it an entry of its own: the first season, naming none,
            // is season 1
            let numbered =
                show.anilist && release_numeral(&names, title).is_some_and(|n| n != ours);
            names_show(show, title)
                && !numbered
                && !season
                    .is_some_and(|s| another_season(show, title, s, facts::season_in_words(title)))
        })
        .collect()
}

fn whole(n: f64) -> Option<u32> {
    (n >= 0.0 && n.fract() == 0.0).then_some(n as u32)
}

/// Episode number to how far its torrent is, for every episode a torrent of this show
/// carries and has not finished; a batch is read file by file.
pub fn in_flight(torrents: &[Torrent]) -> BTreeMap<u32, f64> {
    let mut out = BTreeMap::new();
    for t in torrents.iter().filter(|t| t.progress < 1.0) {
        if !t.files.is_empty() {
            for f in t.files.iter().filter(|f| f.priority != 0) {
                if let Some(n) = f.episode.and_then(whole) {
                    out.insert(n, f.progress);
                }
            }
        } else if let Some(n) = t.episode.and_then(whole) {
            out.insert(n, t.progress);
        }
    }
    out
}

/// How many episodes the grid runs to.
pub fn total(show: &Show, facts: &[ReleaseFacts], flight: &BTreeMap<u32, f64>) -> u32 {
    let lib = show.cubes.chars().count() as u32;
    let mut t = if show.total > 0 { show.total } else { lib };
    // A finished show's own count is the count: a stray number in a release name must not
    // stretch the grid past its last episode.
    if show.total > 0 && !show.airing {
        let fixed = flight.keys().copied().fold(show.total, u32::max);
        return fixed.min(MAX_EPISODES);
    }
    for f in facts {
        if !f.batch
            && let Some(n) = f.episode.and_then(whole)
        {
            t = t.max(n);
        }
        if f.batch
            && let Some(last) = f.last_episode
        {
            t = t.max(last);
        }
    }
    t = flight.keys().copied().fold(t, u32::max);
    t.min(MAX_EPISODES)
}

/// The library's row: its cube codes, with episodes a torrent carries shown on the way.
pub fn library(show: &Show, total: u32, flight: &BTreeMap<u32, f64>) -> Vec<char> {
    let codes: Vec<char> = show.cubes.chars().collect();
    let last_here = show
        .here
        .as_ref()
        .and_then(|h| h.iter().max().copied())
        .unwrap_or(0);
    (1..=total)
        .map(|n| {
            let mut c = codes.get(n as usize - 1).copied().unwrap_or('g');
            // Watched, but the file is not here: as far as getting it goes, it is not had.
            if matches!(c, 'w' | 'l')
                && let Some(here) = &show.here
                && !here.contains(&n)
            {
                c = if n < last_here { 'm' } else { 'g' };
            }
            if let Some(p) = flight.get(&n)
                && c != 'w'
                && c != 'l'
            {
                c = if *p >= 1.0 { 'd' } else { 't' };
            }
            c
        })
        .collect()
}

/// On disk, or on its way.
pub fn have(library: &[char], n: u32) -> bool {
    matches!(library.get(n as usize - 1), Some('d' | 'l' | 'w' | 't'))
}

fn seeds(item: &Release) -> i64 {
    item.seeders.unwrap_or(-1)
}

/// Episode numbers as short runs: `1-12, 14, 20-24`.
pub fn runs(list: &[u32]) -> String {
    let mut out = Vec::new();
    let mut i = 0;
    while i < list.len() {
        let mut j = i;
        while j + 1 < list.len() && list[j + 1] == list[j] + 1 {
            j += 1;
        }
        out.push(if j > i {
            format!("{}-{}", list[i], list[j])
        } else {
            list[i].to_string()
        });
        i = j + 1;
    }
    out.join(", ")
}

/// A provider's releases as rows: group and quality with the best-seeded release per
/// episode, and each batch a row of its own that lights every episode it names (all of
/// them when it names none). Most episodes first, then episode rows before batches, then
/// the better seeded.
pub fn rows(items: &[Release], facts: &[ReleaseFacts], total: u32, provider: &str) -> Vec<Row> {
    let mut order: Vec<Row> = Vec::new();
    let mut packs: Vec<Row> = Vec::new();
    for (i, (item, f)) in items.iter().zip(facts).enumerate() {
        let group = if f.group.is_empty() {
            provider.to_string()
        } else {
            f.group.clone()
        };
        if f.batch {
            let list: Vec<u32> = match f.first_episode {
                Some(first) => (first..=f.last_episode.unwrap_or(total).min(total)).collect(),
                None => (1..=total).collect(),
            };
            let mut eps = BTreeMap::new();
            for n in &list {
                eps.insert(*n, i);
            }
            packs.push(Row {
                key: format!("batch|{i}"),
                group,
                resolution: f.resolution.clone(),
                batch: true,
                count: eps.len(),
                eps,
                seeds: seeds(item).max(0),
                size: f.size_bytes.unwrap_or(0),
                label: runs(&list),
            });
            continue;
        }
        let Some(n) = f.episode.and_then(whole) else {
            continue;
        };
        let key = format!("{group}|{}", f.resolution);
        let row = match order.iter_mut().position(|r| r.key == key) {
            Some(at) => &mut order[at],
            None => {
                order.push(Row {
                    key,
                    group,
                    resolution: f.resolution.clone(),
                    batch: false,
                    eps: BTreeMap::new(),
                    count: 0,
                    seeds: 0,
                    size: 0,
                    label: String::new(),
                });
                order.last_mut().unwrap()
            }
        };
        match row.eps.get(&n) {
            Some(&prev) if seeds(item) <= seeds(&items[prev]) => {}
            _ => {
                row.eps.insert(n, i);
            }
        }
    }
    for row in &mut order {
        row.count = row.eps.len();
        row.seeds = row.eps.values().map(|&i| seeds(&items[i]).max(0)).sum();
        row.size = row
            .eps
            .values()
            .map(|&i| facts[i].size_bytes.unwrap_or(0))
            .sum();
    }
    // A batch of another season (29-38 under a 28-episode show) holds nothing here.
    order.extend(packs.into_iter().filter(|p| p.count > 0));
    // A stable sort, as the desktop's JavaScript sort is.
    order.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then((a.batch as u8).cmp(&(b.batch as u8)))
            .then(b.seeds.cmp(&a.seeds))
    });
    order
}

/// The episodes a row would fill that the library lacks.
pub fn wanted(row: &Row, library: &[char], total: u32) -> Vec<u32> {
    (1..=total)
        .filter(|n| !have(library, *n) && row.eps.contains_key(n))
        .collect()
}

/// The row that fills the most gaps, the larger on a tie.
pub fn best_row(rows: &[Row], library: &[char], total: u32) -> Option<usize> {
    let mut best = None;
    let mut score = -1i64;
    for (i, r) in rows.iter().enumerate() {
        let s = wanted(r, library, total).len() as i64 * 1000 + r.count as i64;
        if s > score {
            score = s;
            best = Some(i);
        }
    }
    best
}

/// The picks: episode number to the release index, and the row they came from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picks {
    pub map: BTreeMap<u32, usize>,
    pub chosen: String,
}

/// Picks a row: its releases for every episode the library lacks. `explicit` is a tap on
/// the row: with nothing missing it takes everything the row covers, to replace it. The
/// automatic pick never does.
pub fn pick_row(row: &Row, library: &[char], total: u32, explicit: bool) -> Picks {
    let mut w = wanted(row, library, total);
    if w.is_empty() && explicit {
        w = (1..=total).filter(|n| row.eps.contains_key(n)).collect();
    }
    Picks {
        map: w.iter().map(|n| (*n, row.eps[n])).collect(),
        chosen: row.key.clone(),
    }
}

/// A tap on one cube. A batch comes whole, so a tap on a gap takes or drops every gap it
/// fills; a tap on an episode the library has picks just that one, to replace it.
pub fn toggle_cube(picks: &mut Picks, row: &Row, n: u32, library: &[char], total: u32) {
    let Some(&item) = row.eps.get(&n) else { return };
    if row.batch && !have(library, n) {
        let on = picks.map.get(&n) == Some(&item);
        for w in wanted(row, library, total) {
            if on {
                if picks.map.get(&w) == Some(&row.eps[&w]) {
                    picks.map.remove(&w);
                }
            } else {
                picks.map.insert(w, row.eps[&w]);
            }
        }
    } else if picks.map.get(&n) == Some(&item) {
        picks.map.remove(&n);
    } else {
        picks.map.insert(n, item);
    }
    picks.chosen = row.key.clone();
}

/// A row's cubes: `n` none, `p` picked, `o` the library has it, `t` on its way, `a` there
/// to take.
pub fn codes_of(row: &Row, picks: &Picks, library: &[char], total: u32) -> Vec<char> {
    (1..=total)
        .map(|n| match row.eps.get(&n) {
            None => 'n',
            Some(i) if picks.map.get(&n) == Some(i) => 'p',
            Some(_) if have(library, n) => {
                if library.get(n as usize - 1) == Some(&'t') {
                    't'
                } else {
                    'o'
                }
            }
            Some(_) => 'a',
        })
        .collect()
}

/// What Get and Follow will do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// The episodes Get fetches.
    pub episodes: Vec<u32>,
    /// The torrents behind them: a batch once however many episodes it covers.
    pub items: Vec<Release>,
    pub bytes: u64,
    /// The groups they come from: "Lumen", "Kumo-Subs's batch".
    pub groups: Vec<String>,
    /// Follow's search and the releases it is made from; empty when there is no row to
    /// follow.
    pub follow_query: String,
    pub follow_items: Vec<Release>,
    pub name: String,
}

/// The feed a pick follows: a batch row follows its group's episode row, when there is one.
fn follow_of<'a>(rows: &'a [Row], chosen: &str) -> Option<&'a Row> {
    let row = rows.iter().find(|r| r.key == chosen)?;
    if !row.batch {
        return Some(row);
    }
    let key = format!("{}|{}", row.group, row.resolution);
    rows.iter().find(|r| !r.batch && r.key == key)
}

/// The plan for the picks: with `replace` off, episodes the library has are left out.
#[allow(clippy::too_many_arguments)]
pub fn plan(
    show: &Show,
    query: &str,
    items: &[Release],
    facts: &[ReleaseFacts],
    rows: &[Row],
    picks: &Picks,
    library: &[char],
    replace: bool,
    provider: &str,
) -> Plan {
    let list: Vec<(u32, usize)> = picks
        .map
        .iter()
        .map(|(n, i)| (*n, *i))
        .filter(|(n, _)| replace || !have(library, *n))
        .collect();
    let mut seen = Vec::new();
    for (_, i) in &list {
        if !seen.contains(i) {
            seen.push(*i);
        }
    }
    let mut groups = Vec::new();
    for i in &seen {
        let f = &facts[*i];
        let group = if f.group.is_empty() {
            provider
        } else {
            f.group.as_str()
        };
        let g = if f.batch {
            anibeam_contract::i18n::tr("core-releases-group-batch", &[("group", group.into())])
        } else {
            group.to_string()
        };
        if !groups.contains(&g) {
            groups.push(g);
        }
    }
    let follow = follow_of(rows, &picks.chosen);
    Plan {
        episodes: list.iter().map(|(n, _)| *n).collect(),
        bytes: seen.iter().map(|i| facts[*i].size_bytes.unwrap_or(0)).sum(),
        items: seen.iter().map(|i| items[*i].clone()).collect(),
        groups,
        follow_query: follow
            .map(|r| {
                format!(
                    "{query} {}{}",
                    r.group,
                    if r.resolution.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", r.resolution)
                    }
                )
            })
            .map(|q| q.trim().to_string())
            .unwrap_or_default(),
        follow_items: follow
            .map(|r| r.eps.values().map(|i| items[*i].clone()).collect())
            .unwrap_or_default(),
        name: if show.folder.is_empty() {
            show.title.clone()
        } else {
            show.folder.clone()
        },
    }
}

/// "Episodes 1 to 4, 7" for a plan.
pub fn episodes_phrase(ns: &[u32]) -> String {
    if ns.is_empty() {
        return String::new();
    }
    let mut parts = Vec::new();
    let (mut a, mut b) = (ns[0], ns[0]);
    for &n in &ns[1..] {
        if n == b + 1 {
            b = n;
            continue;
        }
        parts.push(if a == b { a.to_string() } else { range(a, b) });
        a = n;
        b = n;
    }
    parts.push(if a == b { a.to_string() } else { range(a, b) });
    anibeam_contract::i18n::tr(
        "core-releases-episodes-phrase",
        &[
            ("count", ns.len().into()),
            ("list", parts.join(", ").into()),
        ],
    )
}

/// "3 to 5": a run of episode numbers.
fn range(a: u32, b: u32) -> String {
    anibeam_contract::i18n::tr(
        "core-releases-episode-range",
        &[("from", a.to_string().into()), ("to", b.to_string().into())],
    )
}

/// One source's grid, as the automatic Get reads it (#1743).
#[derive(Clone, Debug)]
pub struct SourceGrid<'a> {
    pub rows: &'a [Row],
    pub library: &'a [char],
    pub total: u32,
    /// The source's own name: a row named for it has no release group of its own.
    pub source: &'a str,
}

/// What the automatic Get makes of every source's grid.
#[derive(Clone, Debug, PartialEq)]
pub enum AutoPick {
    /// The library has every episode, or a torrent is already bringing it.
    HaveAll,
    /// One row, from one trusted group at the best quality any source has, fills every
    /// episode the library lacks: `rows[row]` of `sources[source]`.
    Get { source: usize, row: usize },
    /// Nothing fits that rule: the person, or the agent asking, picks.
    Choose,
    /// No source has anything for the show.
    Nothing,
}

/// The vertical resolution a row names: 1080 for `1080p`, 0 when it names none.
pub fn resolution_number(resolution: &str) -> u32 {
    let digits: String = resolution
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    match digits.parse::<u32>() {
        // 4K and 2K as some groups write them
        Ok(4) => 2160,
        Ok(2) => 1440,
        Ok(n) => n,
        Err(_) => 0,
    }
}

/// Whether a row's group is one the installed source lists trust. With no list trusting
/// anyone, any named group counts; a row named for its source has no group to trust.
pub fn trusted(row: &Row, source: &str, groups: &[String]) -> bool {
    if row.group.is_empty() || row.group == source {
        return false;
    }
    groups.is_empty() || groups.iter().any(|g| g.eq_ignore_ascii_case(&row.group))
}

/// A batch that lights every episode of a show still airing: one whose name gives no
/// episodes covers them all, aired or not, so it says nothing of what is out, and it is
/// never a plain pick.
fn whole_unaired(r: &Row, total: u32, airing: bool) -> bool {
    airing && r.batch && total > 0 && r.eps.keys().next_back().is_some_and(|l| *l >= total)
}

/// The latest episode out: the highest any row offers, leaving out a batch that lights
/// every episode of a show still airing.
pub fn latest_out(sources: &[SourceGrid], airing: bool) -> u32 {
    sources
        .iter()
        .flat_map(|g| {
            g.rows
                .iter()
                .filter(|r| !whole_unaired(r, g.total, airing))
                .filter_map(|r| r.eps.keys().next_back().copied())
        })
        .max()
        .unwrap_or(0)
}

/// The episodes that count as out: every one of a finished show, by the largest count any
/// source knows, and an airing show's up to the latest episode out. A row fills the need
/// only when it has all the missing ones in that range, whatever its own source counts.
pub fn episodes_out(sources: &[SourceGrid], airing: bool) -> u32 {
    let total = sources.iter().map(|g| g.total).max().unwrap_or(0);
    if airing {
        total.min(latest_out(sources, airing))
    } else {
        total
    }
}

/// The automatic Get (#1743): it acts alone only when the choice is plain. That is a row
/// from a trusted group that fills every current episode the library lacks, at the best
/// resolution any source offers for any of them. A finished show's current episodes are all
/// of them; an airing show's run up to the latest episode any source has, never one the
/// cubes mark as still to air. Of several such rows,
/// a finished show takes a batch first (one torrent), then the better seeded, then the
/// earlier source. Anything less plain is `Choose`.
pub fn auto_pick(sources: &[SourceGrid], groups: &[String], airing: bool) -> AutoPick {
    let latest = latest_out(sources, airing);
    let out = episodes_out(sources, airing);
    let need = |g: &SourceGrid| -> Vec<u32> {
        (1..=out)
            .filter(|n| !have(g.library, *n) && g.library.get(*n as usize - 1) != Some(&'f'))
            .collect()
    };
    let wants = |g: &SourceGrid, r: &Row| -> Vec<u32> {
        let need = need(g);
        wanted(r, g.library, g.total)
            .into_iter()
            .filter(|n| need.contains(n))
            .collect()
    };
    if latest == 0 {
        return AutoPick::Nothing;
    }
    let with_rows = || sources.iter().filter(|g| !g.rows.is_empty());
    if with_rows().all(|g| need(g).is_empty()) {
        return AutoPick::HaveAll;
    }
    let best_res = with_rows()
        .flat_map(|g| {
            g.rows
                .iter()
                .filter(|r| !whole_unaired(r, g.total, airing) && !wants(g, r).is_empty())
                .map(|r| resolution_number(&r.resolution))
        })
        .max()
        .unwrap_or(0);
    // No row fills any episode the library lacks
    if best_res == 0 {
        return AutoPick::Nothing;
    }
    let mut best: Option<(usize, usize, (bool, i64))> = None;
    for (s, g) in sources.iter().enumerate() {
        let need = need(g);
        if need.is_empty() {
            continue;
        }
        for (i, r) in g.rows.iter().enumerate() {
            if whole_unaired(r, g.total, airing)
                || wants(g, r) != need
                || resolution_number(&r.resolution) != best_res
                || !trusted(r, g.source, groups)
            {
                continue;
            }
            let rank = (r.batch && !airing, r.seeds);
            if best.as_ref().is_none_or(|(_, _, b)| rank > *b) {
                best = Some((s, i, rank));
            }
        }
    }
    match best {
        Some((source, row, _)) => AutoPick::Get { source, row },
        None => AutoPick::Choose,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts;

    fn rel(title: &str, seeders: i64) -> Release {
        Release {
            title: title.into(),
            link: format!("magnet:?xt=urn:btih:{title}"),
            seeders: Some(seeders),
            leechers: None,
            downloads: None,
            size: "1.4 GiB".into(),
            category: String::new(),
            page: String::new(),
            source: String::new(),
            resolution: String::new(),
            infomkv: String::new(),
            linktype: String::new(),
        }
    }

    fn show(cubes: &str) -> Show {
        Show {
            title: "Sousou no Frieren".into(),
            queries: vec!["Sousou no Frieren".into()],
            total: 4,
            airing: false,
            cubes: cubes.into(),
            here: None,
            folder: "Sousou no Frieren".into(),
            anilist: true,
            names: Vec::new(),
        }
    }

    #[test]
    fn an_episode_watched_elsewhere_is_not_had_here() {
        let mut s = show("wwwg");
        s.total = 4;
        s.here = Some(vec![1]);
        let row = library(&s, 4, &BTreeMap::new());
        assert_eq!(row, vec!['w', 'g', 'g', 'g']);
        assert!(have(&row, 1));
        assert!(!have(&row, 2) && !have(&row, 3));
        // Without the set, the cubes alone decide, as before.
        s.here = None;
        assert!(have(&library(&s, 4, &BTreeMap::new()), 2));
    }

    #[test]
    fn a_release_must_name_the_show_outside_its_group() {
        let s = Show {
            title: "Naruto".into(),
            ..Default::default()
        };
        assert!(names_show(&s, "[Lumen] Naruto - 01 (1080p)"));
        assert!(!names_show(&s, "[Naruto-Kun.Hu] One Piece - 1100"));
    }

    #[test]
    fn the_group_that_fills_the_most_gaps_is_picked_and_the_plan_follows_it() {
        let items = vec![
            rel("[Lumen] Sousou no Frieren - 01 (1080p)", 50),
            rel("[Lumen] Sousou no Frieren - 02 (1080p)", 50),
            rel("[Lumen] Sousou no Frieren - 03 (1080p)", 50),
            rel("[Kumo-Subs] Sousou no Frieren - 03 [1080p]", 90),
            rel("[Kumo-Subs] Sousou no Frieren - 04 [1080p]", 90),
        ];
        let f: Vec<ReleaseFacts> = items.iter().map(facts::read).collect();
        let s = show("dd"); // 1 and 2 on disk
        let flight = BTreeMap::new();
        let t = total(&s, &f, &flight);
        assert_eq!(t, 4);
        let lib = library(&s, t, &flight);
        let rs = rows(&items, &f, t, "tracker");
        assert_eq!(rs.len(), 2);
        let best = best_row(&rs, &lib, t).unwrap();
        assert_eq!(rs[best].group, "Kumo-Subs", "fills 3 and 4");
        let picks = pick_row(&rs[best], &lib, t, false);
        assert_eq!(picks.map.keys().copied().collect::<Vec<_>>(), vec![3, 4]);
        let codes: String = codes_of(&rs[best], &picks, &lib, t).into_iter().collect();
        assert_eq!(codes, "nnpp");
        let p = plan(
            &s,
            "Sousou no Frieren",
            &items,
            &f,
            &rs,
            &picks,
            &lib,
            false,
            "tracker",
        );
        assert_eq!(p.episodes, vec![3, 4]);
        assert_eq!(p.items.len(), 2);
        assert_eq!(p.follow_query, "Sousou no Frieren Kumo-Subs 1080p");
        assert_eq!(episodes_phrase(&p.episodes), "Episodes 3 to 4");
    }

    /// An AniList entry by these names, `total` episodes long.
    fn entry(title: &str, queries: &[&str], total: u32) -> Show {
        Show {
            title: title.into(),
            queries: queries.iter().map(|q| q.to_string()).collect(),
            total,
            anilist: true,
            ..Default::default()
        }
    }

    /// Whether `of_show` keeps the release `title` for the show.
    fn keeps(show: &Show, title: &str) -> bool {
        let item = rel(title, 1);
        let f = facts::read(&item);
        of_show(show, &[item], &[f]).0.len() == 1
    }

    /// Re:Zero's first season and its fourth, by the names AniList gives them.
    fn rezero() -> (Show, Show) {
        let first = entry(
            "Re Zero",
            &[
                "Re:Zero kara Hajimeru Isekai Seikatsu",
                "Re:ZERO -Starting Life in Another World-",
                "Re Zero",
                "ReZero",
            ],
            25,
        );
        let fourth = entry(
            "Re:ZERO -Starting Life in Another World- Season 4",
            &[
                "Re:Zero kara Hajimeru Isekai Seikatsu 4th Season",
                "Re:ZERO -Starting Life in Another World- Season 4",
            ],
            19,
        );
        (first, fourth)
    }

    const FOURTH_BATCH: &str = "[Judas] Re:Zero kara Hajimeru Isekai Seikatsu (Re:Zero - Starting Life in Another World) (Season 04) [1080p][HEVC x265 10bit][Dual-Audio][Multi-Subs] (Batch)";

    #[test]
    fn a_release_of_another_season_is_not_the_shows() {
        let (first, fourth) = rezero();
        assert!(!keeps(&first, FOURTH_BATCH));
        assert!(keeps(&fourth, FOURTH_BATCH));
        // A release that names no season, or the show's own, stays
        let plain = "[Lumen] Re Zero kara Hajimeru Isekai Seikatsu - 05 (1080p)";
        assert!(keeps(&first, plain) && keeps(&fourth, plain));
        // A season code follows the TV listings, so only a first season, which names no
        // season, leaves out another's; a stated one keeps it
        let s1 = "[Lumen] Re Zero kara Hajimeru Isekai Seikatsu - S01E05 (1080p)";
        assert!(keeps(&first, s1) && keeps(&fourth, s1));
        assert!(!keeps(
            &fourth,
            "[Judas] Re:Zero kara Hajimeru Isekai Seikatsu (Season 01) [1080p][Batch]"
        ));
        assert!(!keeps(
            &first,
            "[Lumen] Re Zero kara Hajimeru Isekai Seikatsu - S02E05 (1080p)"
        ));
        // A real first season whose names state none, Kimetsu no Yaiba's
        let kny = entry(
            "Kimetsu no Yaiba",
            &["Kimetsu no Yaiba", "Demon Slayer: Kimetsu no Yaiba", "KnY"],
            26,
        );
        assert!(!keeps(
            &kny,
            "[Judas] Kimetsu no Yaiba (Season 2) [1080p][Batch]"
        ));
    }

    #[test]
    fn a_show_naming_no_season_keeps_what_it_cannot_rule_out() {
        // A later season known by its arc's name: "Season 2" may well be it
        let arc = entry(
            "Kimetsu no Yaiba: Yuukaku-hen",
            &[
                "Kimetsu no Yaiba: Yuukaku-hen",
                "Demon Slayer: Kimetsu no Yaiba Entertainment District Arc",
            ],
            11,
        );
        assert!(keeps(
            &arc,
            "[Judas] Kimetsu no Yaiba (Season 2) [1080p][Batch]"
        ));
        // A long run whose releases cut seasons of their own, its count known or not
        let shippuuden = entry("NARUTO: Shippuuden", &["NARUTO: Shippuuden"], 500);
        assert!(keeps(
            &shippuuden,
            "[Judas] Naruto Shippuuden (Season 02) [1080p][Batch]"
        ));
        let one_piece = entry("ONE PIECE", &["ONE PIECE"], 0);
        assert!(keeps(
            &one_piece,
            "[Judas] One Piece (Season 21) [1080p][Batch]"
        ));
        // Names that hint at a season this cannot read: a roman numeral, a number
        let overlord = entry("Overlord III", &["Overlord III", "Over Lord 3"], 13);
        assert!(keeps(&overlord, "[Grp] Overlord III S03E05 [1080p]"));
        let mob = entry("Mob Psycho 100", &["Mob Psycho 100"], 12);
        assert!(keeps(&mob, "Mob Psycho 100 S02E01 1080p WEB h264-GRP"));
        // A year is no hint: the 2019 first season leaves its second out
        let fruits = entry("Fruits Basket (2019)", &["Fruits Basket (2019)"], 25);
        assert!(!keeps(
            &fruits,
            "Fruits Basket (2019) S02E01 1080p WEB h264-GRP"
        ));
        // Not an AniList entry: a TVmaze show numbered within its seasons
        let tv = Show {
            anilist: false,
            ..entry("Breaking Bad", &["Breaking Bad"], 13)
        };
        assert!(keeps(&tv, "Breaking Bad S05E01 1080p WEB h264-GRP"));
    }

    #[test]
    fn a_sequel_named_by_its_subtitle_keeps_its_releases() {
        // Kaguya-sama's third season, known by its arc; its releases spell the arc out and
        // say "Season 3" besides
        let ultra = entry(
            "Kaguya-sama wa Kokurasetai: Ultra Romantic",
            &[
                "Kaguya-sama wa Kokurasetai: Ultra Romantic",
                "Kaguya-sama: Love is War -Ultra Romantic-",
            ],
            13,
        );
        for title in [
            "Kaguya-sama Love Is War Ultra Romantic S03E05 1080p WEB h264-GRP",
            "[Judas] Kaguya-sama wa Kokurasetai - Ultra Romantic (Season 3) [Batch]",
        ] {
            assert!(keeps(&ultra, title), "{title}");
        }
        // Its second, marked by one "?" in each name
        let second = entry(
            "Kaguya-sama wa Kokurasetai? Tensai-tachi no Renai Zunousen",
            &[
                "Kaguya-sama wa Kokurasetai? Tensai-tachi no Renai Zunousen",
                "Kaguya-sama: Love is War?",
            ],
            12,
        );
        assert!(keeps(
            &second,
            "Kaguya-sama Love is War S02E01 1080p WEB h264-GRP"
        ));
        // Either mark alone is enough
        let english = entry(
            "Kaguya-sama: Love is War?",
            &["Kaguya-sama: Love is War?"],
            12,
        );
        assert!(keeps(
            &english,
            "Kaguya-sama Love is War S02E01 1080p WEB h264-GRP"
        ));
        assert!(season_hint(
            "Kaguya-sama wa Kokurasetai? Tensai-tachi no Renai Zunousen"
        ));
        assert!(!season_hint("Is the Order a Rabbit?"));
        assert!(!season_hint("Cells at Work!"));
        // Its first, whose English name is a subtitle too, cannot rule the others out
        let first = entry(
            "Kaguya-sama wa Kokurasetai: Tensai-tachi no Renai Zunousen",
            &[
                "Kaguya-sama wa Kokurasetai: Tensai-tachi no Renai Zunousen",
                "Kaguya-sama: Love is War",
            ],
            12,
        );
        assert!(keeps(
            &first,
            "Kaguya-sama Love is War S02E01 1080p WEB h264-GRP"
        ));
        // Demon Slayer's arc, by its subtitle alone, keeps "Season 2" and "Season 3"
        let arc = Show {
            names: vec![
                "Kimetsu no Yaiba: Yuukaku-hen".into(),
                "Demon Slayer: Kimetsu no Yaiba Entertainment District Arc".into(),
            ],
            ..entry("Kimetsu no Yaiba: Yuukaku-hen", &["Kimetsu no Yaiba 2"], 11)
        };
        assert!(keeps(&arc, &judas("Kimetsu no Yaiba", 2)));
        assert!(keeps(&arc, "Kimetsu no Yaiba Season 2 - 05 [1080p]"));
        // A colon inside a word or a dash on one is no subtitle: Re:Zero's first season
        // still leaves its fourth out, by the season its title writes out
        let (rezero, _) = rezero();
        assert!(!names_a_part(&own_names(&rezero)));
        assert!(!keeps(&rezero, FOURTH_BATCH));
        assert!(!keeps(
            &rezero,
            "[Judas] Re:Zero kara Hajimeru Isekai Seikatsu (Season 04) [1080p][Batch]"
        ));
        // A subtitle that repeats another name is the same show: Demon Slayer's first
        // season still leaves "Season 2" out, written as a batch or with an episode
        let kny = entry(
            "Kimetsu no Yaiba",
            &["Kimetsu no Yaiba", "Demon Slayer: Kimetsu no Yaiba"],
            26,
        );
        assert!(!keeps(&kny, &judas("Kimetsu no Yaiba", 2)));
        assert!(!keeps(&kny, "Kimetsu no Yaiba Season 2 - 05 [1080p]"));
        assert!(!keeps(
            &kny,
            "[Grp] Kimetsu no Yaiba Complete Season 2 [1080p]"
        ));
    }

    /// Clevatess's two seasons, by the names AniList gives them.
    fn clevatess() -> (Show, Show) {
        let first = entry(
            "Clevatess: Majuu no Ou to Akago to Kabane no Yuusha",
            &[
                "Clevatess: Majuu no Ou to Akago to Kabane no Yuusha",
                "Clevatess",
                "Clevatess: The King of Devil Beasts",
            ],
            12,
        );
        let second = entry(
            "Clevatess II: Majuu no Ou to Itsuwari no Yuusha Denshou",
            &[
                "Clevatess II: Majuu no Ou to Itsuwari no Yuusha Denshou",
                "Clevatess Season 2",
            ],
            12,
        );
        (first, second)
    }

    #[test]
    fn a_numeral_after_the_name_is_a_sequel() {
        let (first, second) = clevatess();
        let sequel = "[Grp] Clevatess II - 01 [1080p CR WEBRip HEVC AAC][MultiSub][8AF4D055]";
        let own = "[Grp] Clevatess - 01 [1080p CR WEBRip HEVC AAC][MultiSub][0A1B2C3D]";
        assert!(!keeps(&first, sequel));
        assert!(keeps(&first, own));
        assert!(keeps(&second, sequel));
        assert!(!keeps(&second, "[Grp] Clevatess III - 01 [1080p]"));
        // A numeral the show's own name carries is the show
        let mob = entry("Mob Psycho 100 II", &["Mob Psycho 100 II"], 13);
        assert!(keeps(&mob, "[Grp] Mob Psycho 100 II - 05 [1080p]"));
        assert!(!keeps(&mob, "[Grp] Mob Psycho 100 III - 05 [1080p]"));
        // A lone I or V is a word, a lower case numeral too, and a TVmaze show keeps all
        let slime = entry(
            "That Time I Got Reincarnated as a Slime",
            &["That Time I Got Reincarnated as a Slime"],
            24,
        );
        assert!(keeps(
            &slime,
            "[Grp] That Time I Got Reincarnated as a Slime - 05 [1080p]"
        ));
        let tv = Show {
            anilist: false,
            ..entry("Clevatess", &["Clevatess"], 12)
        };
        assert!(keeps(&tv, sequel));
        // A group named like the show is no sequel's name
        assert!(release_numeral(&numeral_names(&first), "[Clevatess II] Clevatess - 01").is_none());
        // A pack of both seasons holds the first's episodes too
        assert!(keeps(&first, "[Grp] Clevatess + Clevatess II [Batch]"));
        // A show whose names all carry a subtitle reads the numeral after the part before it
        let mushoku = entry(
            "Mushoku Tensei: Isekai Ittara Honki Dasu",
            &[
                "Mushoku Tensei: Isekai Ittara Honki Dasu",
                "Mushoku Tensei: Jobless Reincarnation",
            ],
            11,
        );
        assert!(!keeps(&mushoku, "[Grp] Mushoku Tensei II - 01 [1080p]"));
        assert!(keeps(&mushoku, "[Grp] Mushoku Tensei - 01 [1080p]"));
    }

    #[test]
    fn a_sequel_is_searched_by_its_name_before_the_subtitle() {
        let (_, second) = clevatess();
        assert_eq!(
            search_names(second.queries.clone()),
            vec![
                "Clevatess II: Majuu no Ou to Itsuwari no Yuusha Denshou".to_string(),
                "Clevatess Season 2".to_string(),
                "Clevatess II".to_string(),
            ]
        );
        // A subtitle with no numeral before it cuts nothing: an arc's name is the show's
        let arc = vec!["Kimetsu no Yaiba: Yuukaku-hen".to_string()];
        assert_eq!(search_names(arc.clone()), arc);
    }

    /// The batch `[Judas] <name> (Season <n>) [1080p][Batch]`.
    fn judas(name: &str, n: u32) -> String {
        format!("[Judas] {name} (Season {n}) [1080p][Batch]")
    }

    #[test]
    fn a_sequel_named_by_its_marks_keeps_its_batches() {
        // Each is a second season whose names state none, and differ from the first's only
        // by a letter or a mark the word lists drop
        for (name, english, base) in [
            (
                "Toaru Kagaku no Railgun S",
                "A Certain Scientific Railgun S",
                "Toaru Kagaku no Railgun",
            ),
            ("Gintama'", "Gintama'", "Gintama"),
            ("Gintama.", "Gintama.", "Gintama"),
            ("Gintama°", "Gintama°", "Gintama"),
            (
                "Gochuumon wa Usagi Desu ka??",
                "Is the Order a Rabbit??",
                "Gochuumon wa Usagi Desu ka",
            ),
            ("Hataraku Saibou!!", "Cells at Work!!", "Hataraku Saibou"),
        ] {
            let sequel = entry(name, &[name, english], 12);
            assert!(keeps(&sequel, &judas(base, 2)), "{name}");
        }
        // Their first seasons still leave the second's batch out
        for (name, english) in [
            ("Gochuumon wa Usagi Desu ka", "Is the Order a Rabbit?"),
            ("Hataraku Saibou", "Cells at Work!"),
            ("Toaru Kagaku no Railgun", "A Certain Scientific Railgun"),
        ] {
            let first = entry(name, &[name, english], 24);
            assert!(!keeps(&first, &judas(name, 2)), "{name}");
        }
    }

    #[test]
    fn a_show_reads_the_same_from_the_library_and_from_a_search() {
        // A search hit's queries add AniList's synonyms; a library card's do not. Only the
        // show's own names say its season, so both leave out the same releases.
        let own = [
            "Kimetsu no Yaiba: Yuukaku-hen",
            "Demon Slayer: Kimetsu no Yaiba Entertainment District Arc",
        ];
        let card = Show {
            names: own.iter().map(|n| n.to_string()).collect(),
            ..entry(own[0], &own, 11)
        };
        let hit = Show {
            names: own.iter().map(|n| n.to_string()).collect(),
            ..entry(
                own[0],
                &[
                    own[0],
                    own[1],
                    "Demon Slayer Season 2",
                    "Kimetsu no Yaiba 2",
                ],
                11,
            )
        };
        for title in [
            "Demon Slayer Kimetsu no Yaiba S03E01 1080p WEB h264-GRP",
            "[Judas] Kimetsu no Yaiba (Season 2) [1080p][Batch]",
            "[Judas] Kimetsu no Yaiba (Season 3) [1080p][Batch]",
            "[Grp] Kimetsu no Yaiba - Yuukaku-hen - 05 [1080p]",
        ] {
            assert!(keeps(&card, title), "{title}");
            assert_eq!(keeps(&card, title), keeps(&hit, title), "{title}");
        }
        // A first season, by its own names on both paths
        let own = ["Kimetsu no Yaiba", "Demon Slayer: Kimetsu no Yaiba"];
        let card = Show {
            names: own.iter().map(|n| n.to_string()).collect(),
            ..entry(own[0], &own, 26)
        };
        let hit = Show {
            names: own.iter().map(|n| n.to_string()).collect(),
            ..entry(
                own[0],
                &[own[0], own[1], "Demon Slayer Season 1", "KnY"],
                26,
            )
        };
        for title in [
            "[Judas] Kimetsu no Yaiba (Season 2) [1080p][Batch]",
            "[Judas] Kimetsu no Yaiba (Season 1) [1080p][Batch]",
            "Demon Slayer Kimetsu no Yaiba S01E05 1080p WEB h264-GRP",
        ] {
            assert_eq!(keeps(&card, title), keeps(&hit, title), "{title}");
        }
        assert!(!keeps(
            &card,
            "[Judas] Kimetsu no Yaiba (Season 2) [1080p][Batch]"
        ));
    }

    #[test]
    fn a_span_of_seasons_stays_with_every_season_in_it() {
        let third = entry("Black Clover Season 3", &["Black Clover Season 3"], 51);
        for title in [
            "[Judas] Black Clover (Season 1-4) [1080p][Batch]",
            "[Grp] Black Clover S01 - S04 [1080p][Batch]",
            "[Grp] Black Clover (Season 1 - 4) [1080p][Batch]",
            "[Grp] Black Clover Season 1 ~ 3 [1080p][Batch]",
            "[Grp] Black Clover S1+S2+S3 [1080p][Batch]",
            "[Grp] Black Clover Season 3 & 4 [1080p][Batch]",
        ] {
            assert!(keeps(&third, title), "{title}");
        }
        assert!(!keeps(&third, &judas("Black Clover", 1)));
    }

    #[test]
    fn a_batch_lights_its_range_and_comes_whole() {
        let items = vec![rel("[Judas] Sousou no Frieren (01-04) [1080p][Batch]", 20)];
        let f: Vec<ReleaseFacts> = items.iter().map(facts::read).collect();
        let s = show("");
        let t = total(&s, &f, &BTreeMap::new());
        let lib = library(&s, t, &BTreeMap::new());
        let rs = rows(&items, &f, t, "tracker");
        assert!(rs[0].batch);
        assert_eq!(rs[0].label, "1-4");
        let mut picks = Picks::default();
        toggle_cube(&mut picks, &rs[0], 2, &lib, t);
        assert_eq!(picks.map.len(), 4);
        toggle_cube(&mut picks, &rs[0], 3, &lib, t);
        assert!(picks.map.is_empty());
        assert_eq!(runs(&[1, 2, 3, 5, 7, 8]), "1-3, 5, 7-8");
    }

    fn grid_of(items: &[Release], s: &Show) -> (Vec<Row>, Vec<char>, u32) {
        let f: Vec<ReleaseFacts> = items.iter().map(facts::read).collect();
        let t = total(s, &f, &BTreeMap::new());
        let lib = library(s, t, &BTreeMap::new());
        (rows(items, &f, t, "tracker"), lib, t)
    }

    #[test]
    fn the_automatic_get_takes_a_trusted_batch_at_the_best_quality() {
        let items = vec![
            rel("[Judas] Sousou no Frieren (01-04) [1080p][Batch]", 20),
            rel("[Lumen] Sousou no Frieren - 01 [720p].mkv", 90),
            rel("[Lumen] Sousou no Frieren - 02 [720p].mkv", 90),
        ];
        let s = show("");
        let (rs, lib, t) = grid_of(&items, &s);
        let g = [SourceGrid {
            rows: &rs,
            library: &lib,
            total: t,
            source: "tracker",
        }];
        let AutoPick::Get { source: 0, row } = auto_pick(&g, &[], false) else {
            panic!("{:?}", auto_pick(&g, &[], false));
        };
        assert!(rs[row].batch);
        // The batch's group is not one the lists trust: the choice is not plain
        assert_eq!(auto_pick(&g, &["Lumen".into()], false), AutoPick::Choose);
        assert!(matches!(
            auto_pick(&g, &["judas".into()], false),
            AutoPick::Get { .. }
        ));
    }

    #[test]
    fn a_partial_or_lower_quality_row_leaves_the_choice_to_the_asker() {
        // Every episode at 720p, only two at 1080p: no plain pick
        let items = vec![
            rel("[Lumen] Sousou no Frieren - 01 [720p].mkv", 90),
            rel("[Lumen] Sousou no Frieren - 02 [720p].mkv", 90),
            rel("[Lumen] Sousou no Frieren - 03 [720p].mkv", 90),
            rel("[Lumen] Sousou no Frieren - 04 [720p].mkv", 90),
            rel("[Kumo] Sousou no Frieren - 01 [1080p].mkv", 10),
            rel("[Kumo] Sousou no Frieren - 02 [1080p].mkv", 10),
        ];
        let s = show("");
        let (rs, lib, t) = grid_of(&items, &s);
        let g = [SourceGrid {
            rows: &rs,
            library: &lib,
            total: t,
            source: "tracker",
        }];
        assert_eq!(auto_pick(&g, &[], false), AutoPick::Choose);
        // With the 1080p row gone, the full 720p row is the best there is
        let (rs, lib, t) = grid_of(&items[..4], &s);
        let g = [SourceGrid {
            rows: &rs,
            library: &lib,
            total: t,
            source: "tracker",
        }];
        assert!(matches!(auto_pick(&g, &[], false), AutoPick::Get { .. }));
    }

    #[test]
    fn what_the_library_has_needs_nothing_and_no_releases_is_nothing() {
        let items = vec![rel("[Judas] Sousou no Frieren (01-04) [1080p][Batch]", 20)];
        let full = show("dddd");
        let (rs, lib, t) = grid_of(&items, &full);
        let g = [SourceGrid {
            rows: &rs,
            library: &lib,
            total: t,
            source: "tracker",
        }];
        assert_eq!(auto_pick(&g, &[], false), AutoPick::HaveAll);
        let empty = show("");
        let lib = library(&empty, 4, &BTreeMap::new());
        let none = [SourceGrid {
            rows: &[],
            library: &lib,
            total: 4,
            source: "tracker",
        }];
        assert_eq!(auto_pick(&none, &[], false), AutoPick::Nothing);
        // A finished show needs every episode: two of four is not a plain choice
        let finished = show("");
        let two = vec![
            rel("[Lumen] Sousou no Frieren - 01 [1080p].mkv", 90),
            rel("[Lumen] Sousou no Frieren - 02 [1080p].mkv", 90),
        ];
        let (rs, lib, t) = grid_of(&two, &finished);
        let g = [SourceGrid {
            rows: &rs,
            library: &lib,
            total: t,
            source: "tracker",
        }];
        assert_eq!(auto_pick(&g, &[], false), AutoPick::Choose);
        // A show still airing needs only what is out: two of its four episodes
        let mut airing = show("");
        airing.airing = true;
        let out = vec![
            rel("[Lumen] Sousou no Frieren - 01 [1080p].mkv", 90),
            rel("[Lumen] Sousou no Frieren - 02 [1080p].mkv", 90),
        ];
        let (rs, lib, t) = grid_of(&out, &airing);
        let g = [SourceGrid {
            rows: &rs,
            library: &lib,
            total: t,
            source: "tracker",
        }];
        assert_eq!(
            auto_pick(&g, &[], true),
            AutoPick::Get { source: 0, row: 0 }
        );
        // A batch whose name gives no episodes lights all four of a show still airing:
        // it says nothing of what is out and is never the plain pick
        let unnumbered = vec![
            rel("[Judas] Sousou no Frieren [1080p][Batch]", 500),
            rel("[Lumen] Sousou no Frieren - 01 [1080p].mkv", 90),
            rel("[Lumen] Sousou no Frieren - 02 [1080p].mkv", 90),
        ];
        let (rs, lib, t) = grid_of(&unnumbered, &airing);
        let g = [SourceGrid {
            rows: &rs,
            library: &lib,
            total: t,
            source: "tracker",
        }];
        assert_eq!(latest_out(&g, true), 2);
        let AutoPick::Get { source: 0, row } = auto_pick(&g, &[], true) else {
            panic!("{:?}", auto_pick(&g, &[], true));
        };
        assert!(!rs[row].batch);
        let (rs, lib, t) = grid_of(&unnumbered[..1], &airing);
        let g = [SourceGrid {
            rows: &rs,
            library: &lib,
            total: t,
            source: "tracker",
        }];
        assert_eq!(auto_pick(&g, &[], true), AutoPick::Nothing);
        // An airing show with no count: one source's 1-4 is not every episode out when
        // another has 1-6, however well seeded
        let mut unknown = show("");
        unknown.airing = true;
        unknown.total = 0;
        let four: Vec<Release> = (1..=4)
            .map(|n| {
                rel(
                    &format!("[Lumen] Sousou no Frieren - {n:02} [1080p].mkv"),
                    900,
                )
            })
            .collect();
        let six: Vec<Release> = (1..=6)
            .map(|n| rel(&format!("[Kumo] Sousou no Frieren - {n:02} [1080p].mkv"), 5))
            .collect();
        let (ra, la, ta) = grid_of(&four, &unknown);
        let (rb, lb, tb) = grid_of(&six, &unknown);
        let g = [
            SourceGrid {
                rows: &ra,
                library: &la,
                total: ta,
                source: "a",
            },
            SourceGrid {
                rows: &rb,
                library: &lb,
                total: tb,
                source: "b",
            },
        ];
        assert_eq!(episodes_out(&g, true), 6);
        assert_eq!(
            auto_pick(&g, &[], true),
            AutoPick::Get { source: 1, row: 0 }
        );
        // The library lacks only episodes no source has: nothing to get, not a choice
        let mut most = show("ddd");
        most.total = 4;
        let (rs, lib, t) = grid_of(&four[..3], &most);
        let g = [SourceGrid {
            rows: &rs,
            library: &lib,
            total: t,
            source: "tracker",
        }];
        assert_eq!(auto_pick(&g, &[], false), AutoPick::Nothing);
        assert_eq!(resolution_number("1080p"), 1080);
        assert_eq!(resolution_number("4K"), 2160);
        assert_eq!(resolution_number(""), 0);
    }
}
