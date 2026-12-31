//! What a batch is made of. One torrent can hold several seasons, their
//! specials, OVAs and films, and a second show beside them, each counting its
//! episodes from 1. Its files are sorted here into those parts, from their
//! names and folders alone, so a shell can draw each on its own.

use std::sync::LazyLock;

use regex::Regex;

use anibeam_contract::*;
use anibeam_foundation::names::{is_video, title_key};
use anibeam_library::classifier;
use anibeam_releases::facts;

use crate::rolling::natural_cmp;

/// A folder that says which season its files are of, and nothing else.
static SEASON_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:season|series|s)[\s._]*(\d{1,2})$|^(\d{1,2})(?:st|nd|rd|th)[\s._]+season$")
        .unwrap()
});
/// A season at the end of a show's name: `Show S2`, `Show Season 2`, `Show 2nd Season`.
static SEASON_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)[\s._-]+(?:(?:season[\s._]*|s)(\d{1,2})|(\d{1,2})(?:st|nd|rd|th)[\s._]+season)$",
    )
    .unwrap()
});
/// A folder that says what kind of file it holds, and nothing else.
static KIND_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?:the\s+)?(?:movies?|films?)|ovas?|oavs?|oads?|sps?|specials?|extras?|bonus|nc|nco?p(?:\s*[&+]\s*nced)?|nced|creditless|menus?|pvs?|trailers?)$",
    )
    .unwrap()
});
/// A kind at the end of a show's name: `Show OVA`, `Show Specials`.
static KIND_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)[\s._-]+(?:the\s+)?(?:movies?|films?|ovas?|oavs?|oads?|sps?|specials?|extras?)$",
    )
    .unwrap()
});
/// Where a name stops being the show's: `S01E02`, ` - 02`, `Episode 2`.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)[\s._-]*(?:\bS\d{1,2}[\s._]?E\d{1,4}(?:\.\d)?(?:v\d)?\b|\s-\s+\d{1,4}(?:\.\d)?(?:v\d)?(?:\s|$)|\b(?:episode|ep)[\s._]*\d{1,4}(?:v\d)?\b)",
    )
    .unwrap()
});
/// A name that starts with its number: `02 - Title`, `02 Title`.
static LEADING_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:\d{1,4}(?:v\d)?\s*(?:-|$)|0\d{1,2}(?:v\d)?\s)").unwrap());
/// A code a group puts before a special's name: `S01S02`, `S02M01`.
static SPECIAL_CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^S\d{1,2}[A-Z]{1,2}\d{1,3}[\s._-]+").unwrap());
static BRACKET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\s-]*\[([^\]]+)\]").unwrap());
/// Release tags in brackets, which name nothing.
static TAGS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:\d{3,4}[pi]|audio|subs?|subtitles?|subbed|dubbed|x26[45]|h\.?26[45]|hevc|avc|av1|flac|aac|opus|e?ac3|10-?bit|8-?bit|web|webrip|web-?dl|blu-?ray|bd|bdrip|dvd|[0-9a-f]{8})\b")
        .unwrap()
});

/// One video as its path reads.
struct Read {
    file: u32,
    /// The folder it sits in, below the torrent's own.
    dir: String,
    show: String,
    kind: TorrentPartKind,
    season: Option<u32>,
    number: Option<f64>,
    title: String,
}

/// The parts of a batch, a show at a time: its seasons in order, then its
/// specials, OVAs, films and extras. None when the files are all one part.
pub fn parts_of(files: &[TorrentFile]) -> Vec<TorrentPart> {
    let mut videos: Vec<(usize, &str)> = files
        .iter()
        .enumerate()
        .filter(|(_, f)| is_video(&f.name))
        .map(|(i, f)| (i, f.name.as_str()))
        .collect();
    if videos.len() < 2 {
        return Vec::new();
    }
    videos.sort_by(|a, b| natural_cmp(a.1, b.1));
    // The folder they all share is the torrent's own. The phones' engine leaves it out
    let top = |n: &str| segments(n).first().map(|s| s.to_string());
    let root = videos
        .iter()
        .all(|(_, n)| segments(n).len() > 1 && top(n) == top(videos[0].1));
    let mut reads: Vec<Read> = videos
        .iter()
        .map(|(i, n)| read(*i, n, usize::from(root)))
        .collect();
    settle_shows(&mut reads);
    settle_seasons(&mut reads);

    let mut groups: Vec<Vec<Read>> = Vec::new();
    for r in reads {
        let same = |g: &&mut Vec<Read>| {
            title_key(&g[0].show) == title_key(&r.show)
                && g[0].kind == r.kind
                && g[0].season == r.season
        };
        match groups.iter_mut().find(same) {
            Some(g) => g.push(r),
            None => groups.push(vec![r]),
        }
    }
    let mut groups: Vec<(String, Vec<Read>)> = groups.into_iter().flat_map(by_folder).collect();
    if groups.len() < 2 {
        return Vec::new();
    }
    let mut shows: Vec<String> = Vec::new();
    for (_, g) in &groups {
        let key = title_key(&g[0].show);
        if !shows.contains(&key) {
            shows.push(key);
        }
    }
    groups.sort_by_key(|(_, g)| {
        let key = title_key(&g[0].show);
        let show = shows.iter().position(|s| *s == key);
        (show, g[0].kind as u8, g[0].season)
    });
    let several = shows.len() > 1;
    groups
        .into_iter()
        .map(|(folder, g)| TorrentPart {
            show: if several {
                g[0].show.clone()
            } else {
                String::new()
            },
            kind: g[0].kind,
            season: g[0].season,
            folder,
            own: false,
            files: g
                .into_iter()
                .map(|r| TorrentPartFile {
                    file: r.file,
                    number: r.number,
                    title: r.title,
                })
                .collect(),
        })
        .collect()
}

/// Marks the part that is the show `title` names, the season its name states or
/// its first. A batch of several shows is read for the one the title starts
/// with, else its first; an empty title is a show made from the torrent.
/// Seasons lying loose in one folder are one show in the library, so there
/// they are all its own.
pub fn mark_own(parts: &mut [TorrentPart], files: &[TorrentFile], title: &str) {
    let season = facts::season_word(title);
    let show = parts
        .iter()
        .filter(|p| starts_with(title, &p.show))
        .max_by_key(|p| title_key(&p.show).len())
        .or(parts.first())
        .map(|p| p.show.clone())
        .unwrap_or_default();
    let of_show = |kind: TorrentPartKind| {
        let show = show.as_str();
        parts
            .iter()
            .enumerate()
            .filter(move |(_, p)| p.kind == kind && p.show == show)
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    };
    let own = match of_show(TorrentPartKind::Episodes)[..] {
        // Its files may say no season, or another than its name does
        [one] => Some(one),
        [] => of_show(TorrentPartKind::Ova).first().copied(),
        ref many => many
            .iter()
            .copied()
            .find(|&i| season.is_none() || parts[i].season.unwrap_or(1) == season.unwrap_or(1)),
    };
    let folder = |p: &TorrentPart| {
        p.files
            .first()
            .and_then(|f| files.get(f.file as usize))
            .map(|f| f.name.rsplit_once(['/', '\\']).map_or("", |(dir, _)| dir))
    };
    let home = own.and_then(|i| folder(&parts[i]));
    for (i, p) in parts.iter_mut().enumerate() {
        p.own = Some(i) == own
            || (home.is_some()
                && p.kind == TorrentPartKind::Episodes
                && p.show == show
                && folder(p) == home);
    }
}

/// Whether a file of a torrent holds an episode of the torrent's show: any
/// does when the torrent is no batch of several parts.
pub fn is_own(parts: &[TorrentPart], file: usize) -> bool {
    parts.is_empty()
        || parts
            .iter()
            .any(|p| p.own && p.files.iter().any(|f| f.file as usize == file))
}

/// A group whose folders each count from the same number is a part a folder;
/// one whose folders only cut a run in two stays whole. Each comes with the
/// folder's name, and its parent's where two are called the same.
fn by_folder(group: Vec<Read>) -> Vec<(String, Vec<Read>)> {
    let clash = group.iter().enumerate().any(|(i, a)| {
        a.number.is_some()
            && group[..i]
                .iter()
                .any(|b| b.number == a.number && b.dir != a.dir)
    });
    if !clash {
        return vec![(String::new(), group)];
    }
    let mut out: Vec<Vec<Read>> = Vec::new();
    for r in group {
        match out.iter_mut().find(|g| g[0].dir == r.dir) {
            Some(g) => g.push(r),
            None => out.push(vec![r]),
        }
    }
    let named = |dir: &str, last: usize| {
        let segs = segments(dir);
        let from = segs.len().saturating_sub(last);
        let names: Vec<String> = segs[from..].iter().map(|s| clean(s)).collect();
        names.join(" / ")
    };
    let deepest = out.iter().map(|g| segments(&g[0].dir).len()).max();
    let last = (1..deepest.unwrap_or(1))
        .find(|&n| {
            let names: Vec<String> = out.iter().map(|g| named(&g[0].dir, n)).collect();
            (1..names.len()).all(|i| !names[..i].contains(&names[i]))
        })
        .or(deepest)
        .unwrap_or(1);
    out.into_iter()
        .map(|g| (named(&g[0].dir, last), g))
        .collect()
}

fn segments(path: &str) -> Vec<&str> {
    path.split(['/', '\\']).filter(|s| !s.is_empty()).collect()
}

/// Reads a video from its path, less its first `skip` folders.
fn read(file: usize, path: &str, skip: usize) -> Read {
    let segs = segments(path);
    let base = segs.last().copied().unwrap_or(path);
    let dirs = segs
        .get(skip..segs.len().saturating_sub(1))
        .unwrap_or_default();
    let folders: Vec<String> = dirs.iter().map(|d| clean(d)).collect();

    let facts = facts::read_name(base);
    let class = classifier::classify(base);
    let stem = clean(anibeam_foundation::names::without_video_extension(base));
    let number_at = NUMBER.find(&stem);
    let named = number_at.map_or(stem.as_str(), |m| &stem[..m.start()]);
    let after = number_at.map_or("", |m| &stem[m.end()..]);
    let title = title_of(base, &stem, after, number_at.is_some());

    let season = facts
        .season
        .or_else(|| season_in(&SEASON_TAIL, named))
        .or_else(|| {
            let of =
                |f: &String| season_in(&SEASON_FOLDER, f).or_else(|| season_in(&SEASON_TAIL, f));
            folders.iter().rev().find_map(of)
        });
    // What the file says it is, before what its folder does: `Specials` holds films too
    let said = if number_at.is_some() {
        title.as_str()
    } else {
        stem.as_str()
    };
    let kind = match class.extra {
        Some(ExtraKind::Sp) if kind_in(&stem) == Some(TorrentPartKind::Ova) => TorrentPartKind::Ova,
        Some(ExtraKind::Sp) => TorrentPartKind::Specials,
        Some(_) => TorrentPartKind::Extras,
        None => {
            let of_folder = folders.iter().rev().find_map(|f| {
                (KIND_FOLDER.is_match(f) || KIND_TAIL.is_match(f))
                    .then(|| kind_in(f).unwrap_or(TorrentPartKind::Extras))
            });
            let regular = facts.season != Some(0) && of_folder.is_none();
            // An episode's title may say `movie`; only a special's, or a file with no
            // number, is one for it
            let numbered = facts.episode.is_some() || LEADING_NUMBER.is_match(&stem);
            let own = (!regular || !numbered)
                .then(|| kind_in(said).filter(|k| *k == TorrentPartKind::Movie || regular))
                .flatten()
                .or_else(|| KIND_TAIL.find(named).and_then(|m| kind_in(m.as_str())));
            own.or(of_folder).unwrap_or(if facts.season == Some(0) {
                TorrentPartKind::Specials
            } else {
                TorrentPartKind::Episodes
            })
        }
    };
    let by_name = if number_at.is_some() {
        show_in(named)
    } else {
        String::new()
    };
    let by_folder = folders
        .iter()
        .find(|f| !SEASON_FOLDER.is_match(f) && !KIND_FOLDER.is_match(f))
        .map(|f| show_in(f))
        .unwrap_or_default();
    // A folder that only cuts a season up (`Part 1`) is no show, which the file's name tells
    let show = if by_name.is_empty() || starts_with(&by_name, &by_folder) {
        by_folder
    } else {
        by_name
    };
    // `Show/01.mkv` is no release title, so the library's reader has it
    let plain =
        || (class.extra.is_none() && classifier::names_a_number(base)).then_some(class.number);
    let number = facts
        .episode
        .or(class.extra_index.map(f64::from))
        .or_else(plain)
        .filter(|n| n.is_finite());
    // `Movie` is what its part is called already
    let title = if kind == TorrentPartKind::Episodes || KIND_FOLDER.is_match(&title) {
        String::new()
    } else {
        title
    };
    Read {
        file: file as u32,
        dir: dirs.join("/"),
        show,
        kind,
        season: (kind == TorrentPartKind::Episodes)
            .then_some(season)
            .flatten(),
        number,
        title,
    }
}

/// A name without its leading `[group]` and trailing tags, spaced as words.
fn clean(name: &str) -> String {
    let spaced = if name.contains(' ') {
        name.to_string()
    } else {
        name.replace(['.', '_'], " ")
    };
    let mut s = spaced.trim();
    if let Some((_, after)) = s.strip_prefix('[').and_then(|r| r.split_once(']'))
        && !after.trim().is_empty()
    {
        s = after.trim();
    }
    while let Some(open) = match s.chars().last() {
        Some(']') => s.rfind('['),
        Some(')') => s.rfind('('),
        _ => None,
    } {
        // A tag, or the name of a special in brackets, which `title_of` reads
        if s[..open].trim().is_empty() {
            break;
        }
        s = s[..open].trim_end();
    }
    s.trim_end_matches([' ', '-']).to_string()
}

/// Whether a name starts with a show's, in any spelling.
fn starts_with(name: &str, show: &str) -> bool {
    let show = title_key(show);
    !show.is_empty() && title_key(name).starts_with(&show)
}

/// A show's name without the season or the kind at its end.
fn show_in(name: &str) -> String {
    let mut s = name.trim();
    while let Some(m) = SEASON_TAIL.find(s).or_else(|| KIND_TAIL.find(s)) {
        s = s[..m.start()].trim_end();
    }
    s.trim_matches([' ', '-']).to_string()
}

fn season_in(re: &Regex, text: &str) -> Option<u32> {
    let c = re.captures(text)?;
    c.get(1).or(c.get(2))?.as_str().parse().ok()
}

fn kind_in(text: &str) -> Option<TorrentPartKind> {
    let of = |tag: &str| match tag {
        "movie" | "movies" => Some(TorrentPartKind::Movie),
        "ova" | "ovas" => Some(TorrentPartKind::Ova),
        "specials" => Some(TorrentPartKind::Specials),
        "extras" => Some(TorrentPartKind::Extras),
        _ => None,
    };
    let tags = facts::extra_markers(text);
    // Two more spellings, which the release reader leaves alone
    static OAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:oads?|oavs?)\b").unwrap());
    static SP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bsps?\b").unwrap());
    tags.iter()
        .find_map(|t| of(t).filter(|k| *k == TorrentPartKind::Movie))
        .or_else(|| tags.iter().find_map(|t| of(t)))
        .or_else(|| OAD.is_match(text).then_some(TorrentPartKind::Ova))
        .or_else(|| SP.is_match(text).then_some(TorrentPartKind::Specials))
}

/// What a special, a film or an extra is called: the words after its number,
/// in brackets or not, else its whole name.
fn title_of(base: &str, stem: &str, after: &str, numbered: bool) -> String {
    if !numbered {
        return stem.to_string();
    }
    let raw = anibeam_foundation::names::without_video_extension(base);
    let tail = NUMBER.find(raw).map_or("", |m| &raw[m.end()..]);
    let title = BRACKET
        .captures(tail)
        .map(|c| c[1].to_string())
        .filter(|t| !TAGS.is_match(t))
        .or_else(|| classifier::file_episode_title(base))
        .unwrap_or_else(|| {
            if TAGS.is_match(after) {
                String::new()
            } else {
                after.to_string()
            }
        });
    let title = title.trim_matches([' ', '-', '[', ']']);
    SPECIAL_CODE.replace(title, "").trim().to_string()
}

/// The shows a batch holds are the ones with regular episodes. A special or a
/// film goes under the one its name starts with, and a title that only its
/// own name carries is no show of its own.
fn settle_shows(reads: &mut [Read]) {
    let mut shows: Vec<(String, String)> = Vec::new();
    for r in reads.iter().filter(|r| r.kind == TorrentPartKind::Episodes) {
        let key = title_key(&r.show);
        if !key.is_empty() && !shows.iter().any(|(k, _)| *k == key) {
            shows.push((key, r.show.clone()));
        }
    }
    let Some(lead) = shows.first().map(|(_, s)| s.clone()) else {
        // Films or specials alone: one show, whatever each is called
        reads.iter_mut().for_each(|r| r.show.clear());
        return;
    };
    for r in reads.iter_mut() {
        let own = [title_key(&r.show), title_key(&r.title)];
        let of = own.iter().filter(|k| !k.is_empty()).find_map(|k| {
            shows
                .iter()
                .filter(|(s, _)| k.starts_with(s.as_str()))
                .max_by_key(|(s, _)| s.len())
        });
        let (key, name) = match of {
            Some((k, n)) => (k.as_str(), n.clone()),
            None => ("", lead.clone()),
        };
        if r.kind != TorrentPartKind::Episodes || r.show.is_empty() {
            r.show = name;
        }
        // `Show Movie - A Trip` is `A Trip` under the show
        if !key.is_empty() && title_key(&r.title).starts_with(key) {
            r.title = without_show(&r.title, key);
            if KIND_FOLDER.is_match(&r.title) {
                r.title.clear();
            }
        }
    }
}

/// A title less the show it starts with and the kind it says next.
fn without_show(title: &str, key: &str) -> String {
    let want = key.chars().count();
    let mut seen = 0;
    let mut cut = title.len();
    for (i, c) in title.char_indices() {
        if seen >= want {
            cut = i;
            break;
        }
        seen += c.to_lowercase().filter(|c| c.is_alphanumeric()).count();
    }
    // `Emberfall` is no title of the show `Ember`
    if title[cut..].starts_with(char::is_alphanumeric) {
        return title.to_string();
    }
    let rest = title[cut..].trim_matches([' ', '-', '_', ':']);
    static KIND_LEAD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:the\s+)?(?:movie|film|ova|oad|special)\b[\s:_-]*").unwrap()
    });
    let named = KIND_LEAD.replace(rest, "");
    // `Movie 2` keeps its words, a bare `2` says nothing
    if named.chars().any(char::is_alphabetic) {
        named.into_owned()
    } else {
        rest.to_string()
    }
}

/// A show whose later seasons are numbered has its first in the files that
/// name none.
fn settle_seasons(reads: &mut [Read]) {
    let numbered: Vec<(String, u32)> = reads
        .iter()
        .filter_map(|r| r.season.map(|s| (title_key(&r.show), s)))
        .collect();
    for r in reads.iter_mut() {
        if r.kind == TorrentPartKind::Episodes && r.season.is_none() {
            let key = title_key(&r.show);
            let mut of = numbered.iter().filter(|(k, _)| *k == key).peekable();
            if of.peek().is_some() && of.all(|(_, s)| *s != 1) {
                r.season = Some(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TorrentPartKind::*;
    use super::*;

    fn files(names: &[String]) -> Vec<TorrentFile> {
        let one = |name: &String| TorrentFile {
            name: name.clone(),
            size: 1,
            progress: 0.0,
            priority: 1,
            episode: None,
        };
        names.iter().map(one).collect()
    }

    fn run(names: &[&str]) -> Vec<TorrentPart> {
        parts_of(&listed(names))
    }

    fn listed(names: &[&str]) -> Vec<TorrentFile> {
        files(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>())
    }

    /// Each part as (show, kind, season, folder, how many files).
    fn shape(parts: &[TorrentPart]) -> Vec<(&str, TorrentPartKind, Option<u32>, &str, usize)> {
        parts
            .iter()
            .map(|p| {
                (
                    p.show.as_str(),
                    p.kind,
                    p.season,
                    p.folder.as_str(),
                    p.files.len(),
                )
            })
            .collect()
    }

    #[test]
    fn seasons_specials_a_film_and_a_second_show_come_apart() {
        let root = "[Lumen] [v2] Harbor Lights  + Pier Lights [BD 1080p x265] [Dual Audio]";
        let mut names = Vec::new();
        // The client lists them in no useful order
        for (show, season, n) in [
            ("Pier Lights", 1, 12),
            ("Harbor Lights", 3, 12),
            ("Harbor Lights", 2, 13),
            ("Harbor Lights", 1, 12),
        ] {
            for e in 1..=n {
                names.push(format!(
                    "{root}/{show}/Season {season}/{show} - S{season:02}E{e:02}.mkv"
                ));
            }
        }
        for (n, t) in [
            (1, "S01S01 Pier Lights Episode 0"),
            (2, "S01S02 Low Tide"),
            (4, "S02M01 The Movie"),
            (18, "S02S01 Fog"),
        ] {
            names.push(format!(
                "{root}/Harbor Lights/Specials/Harbor Lights - S00E{n:02} - [{t}].mkv"
            ));
        }
        names.push(format!(
            "{root}/Pier Lights/Specials/Pier Lights - S00E01 - [S01S01 Nets and Rope].mkv"
        ));
        names.push(format!("{root}/cover.jpg"));
        let parts = parts_of(&files(&names));
        assert_eq!(
            shape(&parts),
            [
                ("Harbor Lights", Episodes, Some(1), "", 12),
                ("Harbor Lights", Episodes, Some(2), "", 13),
                ("Harbor Lights", Episodes, Some(3), "", 12),
                ("Harbor Lights", Specials, None, "", 3),
                ("Harbor Lights", Movie, None, "", 1),
                ("Pier Lights", Episodes, Some(1), "", 12),
                ("Pier Lights", Specials, None, "", 1),
            ]
        );
        let titles: Vec<&str> = parts[3].files.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, ["Pier Lights Episode 0", "Low Tide", "Fog"]);
        assert_eq!(parts[4].files[0].title, "");
        assert_eq!(parts[6].files[0].title, "Nets and Rope");
        // Every file keeps its place in the client's list
        assert_eq!(parts[0].files[0].file, 37);
        assert_eq!(parts[0].files[0].number, Some(1.0));
    }

    #[test]
    fn one_season_is_no_parts() {
        let names: Vec<String> = (1..=12)
            .map(|n| format!("[Lumen] Harbor Lights (01-12) [1080p]/[Lumen] Harbor Lights - {n:02} [1080p].mkv"))
            .collect();
        assert!(parts_of(&files(&names)).is_empty());
        // Nor is one a folder cuts in two
        assert!(
            run(&[
                "Show/Part 1/Show - 01.mkv",
                "Show/Part 1/Show - 02.mkv",
                "Show/Part 2/Show - 03.mkv"
            ])
            .is_empty()
        );
        assert!(run(&["Show - 01.mkv"]).is_empty());
        assert!(run(&["Show/01.mkv", "Show/02.mkv"]).is_empty());
    }

    #[test]
    fn a_show_with_its_ova_film_and_openings() {
        let parts = run(&[
            "[Lumen] Show [BD]/[Lumen] Show - 01 [1080p].mkv",
            "[Lumen] Show [BD]/[Lumen] Show - 02 [1080p].mkv",
            "[Lumen] Show [BD]/[Lumen] Show Movie - A Trip [1080p].mkv",
            "[Lumen] Show [BD]/[Lumen] Show OVA - 01 [1080p].mkv",
            "[Lumen] Show [BD]/[Lumen] Show OVA - 02 [1080p].mkv",
            "[Lumen] Show [BD]/NC/[Lumen] Show - NCOP1 [1080p].mkv",
            "[Lumen] Show [BD]/NC/[Lumen] Show - NCED1 [1080p].mkv",
        ]);
        let mut got = shape(&parts);
        got.sort_by_key(|p| p.1 as u8);
        assert_eq!(
            got,
            [
                ("", Episodes, None, "", 2),
                ("", Ova, None, "", 2),
                ("", Movie, None, "", 1),
                ("", Extras, None, "", 2),
            ]
        );
        let film = parts.iter().find(|p| p.kind == Movie).unwrap();
        assert_eq!(film.files[0].title, "A Trip");
        let bare = run(&[
            "Show/Show - 01.mkv",
            "Show/Show - 02.mkv",
            "Show/Show The Movie [1080p].mkv",
        ]);
        assert_eq!((bare[1].kind, bare[1].files[0].title.as_str()), (Movie, ""));
        let nc = parts.iter().find(|p| p.kind == Extras).unwrap();
        assert_eq!(nc.files[0].title, "NCED1");
    }

    #[test]
    fn a_season_named_only_in_the_show_or_its_folder() {
        assert_eq!(
            shape(&run(&[
                "Pack/Show/Show - 01.mkv",
                "Pack/Show S2/Show S2 - 01.mkv",
                "Pack/Show Season 3/Show - 01.mkv"
            ])),
            [
                ("", Episodes, Some(1), "", 1),
                ("", Episodes, Some(2), "", 1),
                ("", Episodes, Some(3), "", 1),
            ]
        );
    }

    #[test]
    fn a_shows_own_part_is_the_season_its_name_states() {
        let files = listed(&[
            "Pack/Harbor Lights/Season 1/Harbor Lights - S01E01.mkv",
            "Pack/Harbor Lights/Season 2/Harbor Lights - S02E01.mkv",
            "Pack/Harbor Lights/Specials/Harbor Lights - S00E01.mkv",
            "Pack/Pier Lights/Season 1/Pier Lights - S01E01.mkv",
        ]);
        let mut parts = parts_of(&files);
        let mut own = |title: &str| {
            mark_own(&mut parts, &files, title);
            parts.iter().map(|p| p.own).collect::<Vec<_>>()
        };
        assert_eq!(own("Harbor Lights"), [true, false, false, false]);
        assert_eq!(own("Harbor Lights Season 2"), [false, true, false, false]);
        assert_eq!(own("Harbor Lights Season 4"), [false; 4]);
        assert_eq!(own("Pier Lights"), [false, false, false, true]);
        // A show known by another name, or made from the torrent, is its first season
        assert_eq!(own("Minato no Akari"), [true, false, false, false]);
        assert_eq!(own(""), [true, false, false, false]);
    }

    #[test]
    fn seasons_loose_in_one_folder_are_all_the_shows_own() {
        let files = listed(&[
            "Harbor Lights/Harbor Lights - S01E01.mkv",
            "Harbor Lights/Harbor Lights - S02E01.mkv",
            "Harbor Lights/Harbor Lights - S00E01.mkv",
        ]);
        let mut parts = parts_of(&files);
        mark_own(&mut parts, &files, "Harbor Lights");
        assert_eq!(
            parts.iter().map(|p| p.own).collect::<Vec<_>>(),
            [true, true, false]
        );
    }

    #[test]
    fn folders_that_each_count_from_one_are_told_apart_by_name() {
        assert_eq!(
            shape(&run(&[
                "Pack/Show/Dawn/Show - 01.mkv",
                "Pack/Show/Dusk/Show - 01.mkv"
            ])),
            [
                ("", Episodes, None, "Dawn", 1),
                ("", Episodes, None, "Dusk", 1),
            ]
        );
    }

    #[test]
    fn files_named_by_number_alone_keep_their_numbers() {
        let parts = run(&[
            "Show/Season 1/01.mkv",
            "Show/Season 1/02.mkv",
            "Show/Season 2/01.mkv",
        ]);
        assert_eq!(
            shape(&parts),
            [
                ("", Episodes, Some(1), "", 2),
                ("", Episodes, Some(2), "", 1),
            ]
        );
        assert_eq!(parts[0].files[1].number, Some(2.0));
    }

    #[test]
    fn a_word_in_an_episodes_title_moves_nothing() {
        assert!(
            run(&[
                "Show/Show - S01E01 - The Movie Club.mkv",
                "Show/Show - S01E02 - A Special Day.mkv"
            ])
            .is_empty()
        );
        assert!(run(&["Show/01 - Pilot.mkv", "Show/02 - The Movie Club.mkv"]).is_empty());
    }

    #[test]
    fn a_lone_season_is_the_shows_own_whatever_its_files_say() {
        let own = |title: &str, names: &[&str]| {
            let files = listed(names);
            let mut parts = parts_of(&files);
            mark_own(&mut parts, &files, title);
            parts
                .iter()
                .filter(|p| p.own)
                .map(|p| (p.kind, p.files.len()))
                .collect::<Vec<_>>()
        };
        let names = [
            "[Lumen] Show S2 [BD]/[Lumen] Show - 01.mkv",
            "[Lumen] Show S2 [BD]/[Lumen] Show - 02.mkv",
            "[Lumen] Show S2 [BD]/NC/[Lumen] Show - NCOP1.mkv",
        ];
        assert_eq!(own("Show Season 2", &names), [(Episodes, 2)]);
        let ovas = [
            "Show OVA/Show OVA - 01.mkv",
            "Show OVA/Show OVA - 02.mkv",
            "Show OVA/NC/Show - NCOP1.mkv",
        ];
        assert_eq!(own("Show OVA", &ovas), [(Ova, 2)]);
    }

    #[test]
    fn a_torrent_named_without_its_own_folder_keeps_its_seasons() {
        assert_eq!(
            shape(&run(&[
                "Season 1/01.mkv",
                "Season 1/02.mkv",
                "Season 2/01.mkv"
            ])),
            [
                ("", Episodes, Some(1), "", 2),
                ("", Episodes, Some(2), "", 1),
            ]
        );
    }

    #[test]
    fn a_title_that_only_begins_like_the_show_stays_whole() {
        let parts = run(&[
            "Ember/Ember - S01E01.mkv",
            "Ember/Specials/Ember - S00E01 - Emberfall.mkv",
        ]);
        assert_eq!(parts[1].files[0].title, "Emberfall");
    }

    #[test]
    fn every_spelling_of_specials_and_ovas_is_read() {
        for (extra, kind) in [
            ("SPs/Show - 01.mkv", Specials),
            ("SP/Show - 01.mkv", Specials),
            ("OAD/Show - 01.mkv", Ova),
            ("OAV/Show - 01.mkv", Ova),
            ("Show OAD - 01.mkv", Ova),
        ] {
            let extra = format!("Pack/Show/{extra}");
            let parts = run(&["Pack/Show/Show - 01.mkv", &extra]);
            let kinds: Vec<_> = parts.iter().map(|p| p.kind).collect();
            assert_eq!(kinds, [Episodes, kind], "{extra}");
        }
    }

    #[test]
    fn folders_of_one_name_carry_their_parents() {
        let parts = run(&[
            "Show/Season 1/Show - S01E01.mkv",
            "Show/Season 1/NC/Show - NCOP1.mkv",
            "Show/Season 2/Show - S02E01.mkv",
            "Show/Season 2/NC/Show - NCOP1.mkv",
        ]);
        let folders: Vec<&str> = parts.iter().map(|p| p.folder.as_str()).collect();
        assert_eq!(folders, ["", "", "Season 1 / NC", "Season 2 / NC"]);
    }
}
