//! Which file of a torrent is an episode's new one (#2199). The old file goes to the trash
//! once that one is in the library here, so a file is taken only when its path and the old
//! one's give the same name of a show and the same part of it. Whatever else a name says
//! leaves it in doubt, and then no file is taken: a second download costs less than another
//! season's file.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::replace::{Replacement, episode_of};
use anibeam_contract::{ExtraKind, TorrentFile};
use anibeam_foundation::names::is_video;
use anibeam_library::classifier::{classify, strip_brackets_and_ext};
use anibeam_library::walk::{
    Part, clean_movie_title, is_part_folder, is_sample_dir, is_sample_video, part_named,
};
use anibeam_releases::facts;

/// How a name says its season. A code (`S02`) counts as the TV listings do and words
/// (`Season 2`) as AniList's names do, and past the first season the two can differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Code,
    Words,
    /// A folder that is only `Season 2`, which goes with both.
    Folder,
}

/// What a path says it is.
#[derive(Clone, Debug, PartialEq)]
struct Label {
    /// The show's name as `key` has it. None when the path gives none, or two.
    show: Option<String>,
    year: Option<u32>,
    season: Option<(u32, How)>,
    /// An OVA or a special.
    side: Option<Part>,
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

static YEAR: LazyLock<Regex> =
    LazyLock::new(|| re(r"[(\[]((?:19|20)\d\d)[)\]]|\S[ ._]((?:19|20)\d\d)$"));
static PARENS: LazyLock<Regex> = LazyLock::new(|| re(r"\(([^()]*)\)"));
/// What can stand in parentheses, beside a year and the tags of a release, without being a
/// part of the show's name.
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(?:tv|ona|bd|dvd|web|cr|nf|batch|complete|uncensored|(?:dual|multi)[ -]?(?:audio|subs?)|(?:dub|sub)(?:bed)?)$",
    )
});
static RANGE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)\bE?\d{2,4}\s*[-~\x{2013}]\s*E?\d{2,4}\b|\b\d{1,4}[-~\x{2013}]\d{1,4}\b")
});
static SEASON: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\bseasons?\s*\d{1,2}(?:\s*[-~+&]\s*(?:S|season\s*)?\d{1,2})?\b|\b\d{1,2}(?:st|nd|rd|th)\s+season\b|\bS\d{1,2}(?:\s*[-~+&]\s*S?\d{1,2})?\b|\b(?:batch|complete|END)\b",
    )
});
static SIDE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\b(?:OVA|OAD|OAV)s?\d*\b|\b(?:SPs?\d*|Specials?)\b"));
/// Specials that come with the episodes of a batch: `01-12+OVA`, `Show + Specials`.
static BESIDE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(?:[+&,]|\b(?:and|with|plus)\b|\bw/)\s*(?:\d+\s*)?(?:(?:OVA|OAD|OAV)s?|SPs?|Specials?)\b",
    )
});
/// A disc or a volume, which a release can have its episodes in.
static VOLUME: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)^(?:vol(?:ume)?|dis[ck]|cd|dvd|bd)[ .]*\d*$"));
static CODE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\bS\d{1,2}\s?E\d"));
/// The episode a folder of its own is named for: `Show - 12`.
static OWN_EPISODE: LazyLock<Regex> = LazyLock::new(|| re(r"\s-\s\d{2,4}(?:v\d)?$"));

/// A name's characters that tell one show from another: letters and digits, and marks such
/// as `Show!!` and `Show'` have for a sequel.
fn key(name: &str) -> String {
    let chars: Vec<char> = name.to_lowercase().chars().collect();
    let within = |i: usize| chars.get(i + 1).is_some_and(|c| c.is_alphanumeric());
    let says = |i: usize, c: char| match c {
        '\'' | '\u{2019}' => !within(i),
        c => !c.is_whitespace() && !"-_.,:;~\"()&/\\\u{2013}".contains(c),
    };
    let kept = chars.iter().enumerate().filter(|(i, c)| says(*i, **c));
    kept.map(|(_, c)| *c).collect()
}

/// Where the episode `n` stands in a file's name.
fn episode_at(name: &str, n: u32) -> Option<usize> {
    let last = |pattern: String| Some(re(&pattern).find_iter(name).last()?.start());
    CODE.find(name)
        .map(|m| m.start())
        .or_else(|| last(format!(r"\s-\s0*{n}(?:v\d)?\b")))
        .or_else(|| last(format!(r"(?i)\b(?:episode|ep|e)\s?0*{n}(?:v\d)?\b")))
        .or_else(|| last(format!(r"\b0*{n}(?:v\d)?\b")))
}

/// The show's name and its year in what a file or a folder is called, without the episode,
/// the season, the tags of a release and, for a `side` one, the word that says so. A word
/// this does not know stays in the name, which then is no other file's. `episode` is a file's.
fn show_in(name: &str, file: bool, side: bool, episode: Option<u32>) -> (String, Option<u32>) {
    // A folder's name has no extension
    let name = if file {
        name.to_string()
    } else {
        format!("{name}.x")
    };
    let year_in = |s: &str, group| YEAR.captures(s)?.get(group)?.as_str().parse::<u32>().ok();
    let year = year_in(&name, 1);
    let bare = strip_brackets_and_ext(&name);
    let text = PARENS.replace_all(&bare, |c: &regex::Captures| {
        let said = c[1].trim();
        let tag = TAG.is_match(said)
            || RANGE.is_match(said)
            || YEAR.is_match(&c[0])
            || clean_movie_title(&format!("x {said}.x")) == "x";
        if tag { " ".into() } else { format!(" {said} ") }
    });
    let text = text.replace(['_', '.'], " ");
    let at = episode.filter(|_| file);
    let at = at.and_then(|n| episode_at(&text, n));
    let at = at.or_else(|| Some(CODE.find(&text)?.start()));
    let head = text[..at.unwrap_or(text.len())].trim();
    if head.is_empty() {
        return (String::new(), year);
    }
    let text = clean_movie_title(&format!("{head}.x"));
    let text = if file {
        text
    } else {
        BESIDE.replace_all(&text, " ").into_owned()
    };
    let text = if at.is_none() {
        RANGE.replace_all(&text, " ")
    } else {
        text.as_str().into()
    };
    let text = SEASON.replace_all(&text, " ");
    let text = if side {
        SIDE.replace_all(&text, " ")
    } else {
        text
    };
    let mut text = text.trim();
    if !file && let Some(m) = OWN_EPISODE.find(text) {
        text = &text[..m.start()];
    }
    // `Show.2019.S01E02`
    if let Some(of) = year_in(text, 2) {
        return (key(&text[..text.len() - 4]), year.or(Some(of)));
    }
    (key(text), year)
}

fn how(name: &str) -> How {
    if facts::season_in_words(name) {
        How::Words
    } else {
        How::Code
    }
}

/// The part a folder says all in it is, when it says one.
fn side_of(folder: &str) -> Option<Part> {
    let said = SIDE.find(folder).filter(|_| !BESIDE.is_match(folder))?;
    let ova = said.as_str().to_lowercase().starts_with('o');
    Some(if ova { Part::Ova } else { Part::Special })
}

/// What a path says it is, by its name and the folders over it, which are the torrent's own
/// or the library's. `episode` is the one it has. None for a video the library takes for no
/// episode at all.
fn label(path: &str, episode: Option<u32>) -> Option<Label> {
    let mut levels = path.rsplit(['/', '\\']);
    let name = levels.next().unwrap_or_default();
    let folders: Vec<&str> = levels.filter(|f| !f.is_empty()).collect();
    let extras = |f: &&str| is_sample_dir(f) || (is_part_folder(f, "") && part_named(f).is_none());
    if is_sample_video(name) || folders.iter().any(extras) {
        return None;
    }
    let read = classify(name);
    let own_side = match read.extra {
        None => None,
        Some(ExtraKind::Sp) => {
            let said = read.raw_label.unwrap_or_default().to_lowercase();
            let ova = ["ova", "oad", "oav"].iter().any(|o| said.starts_with(o));
            Some(if ova { Part::Ova } else { Part::Special })
        }
        Some(_) => return None,
    };

    let own = facts::read_name(name)
        .season
        .or_else(|| facts::season_word(name));
    let above = folders.iter().find_map(|f| {
        let only = is_part_folder(f, "");
        let how = if only { How::Folder } else { how(f) };
        Some((facts::season_word(f)?, how))
    });
    let special = own == Some(0) || above.is_some_and(|(n, _)| n == 0);
    let side = own_side
        .or_else(|| folders.iter().find_map(|f| side_of(f)))
        .or(special.then_some(Part::Special));
    let own = own.filter(|n| *n > 0).map(|n| (n, how(name)));
    let above = above.filter(|(n, _)| *n > 0);

    let (in_name, mut year) = show_in(name, true, own_side.is_some(), episode);
    let bare = |f: &&&str| !is_part_folder(f, "") && !VOLUME.is_match(f.trim());
    let mut over = folders.iter().filter(bare).map(|f| {
        let (show, y) = show_in(f, false, side_of(f).is_some(), None);
        year = year.or(y);
        show
    });
    let over = over.find(|s| !s.is_empty()).unwrap_or_default();
    // `Show II/Show S01E02.mkv`, and `Show Season 2/Show S01E02.mkv`
    let two_shows = over != in_name && over.contains(&in_name) && !in_name.is_empty();
    let two_seasons = matches!((own, above), (Some((a, _)), Some((b, _))) if a != b);
    let show = if in_name.is_empty() { over } else { in_name };
    Some(Label {
        show: Some(show).filter(|s| !s.is_empty() && !two_shows && !two_seasons),
        year,
        season: own.or(above),
        side,
    })
}

/// Whether the two are surely the same part of the same show. `seasons` is whether the
/// torrent has more than one of them: a name that says none is of the first otherwise.
fn same(old: &Label, new: &Label, seasons: bool) -> bool {
    let shows = old.show.is_some() && old.show == new.show && old.side == new.side;
    let years = old.year.is_none() || new.year.is_none() || old.year == new.year;
    let first = (1, How::Folder);
    let seasons = match (old.season, new.season) {
        (None, None) => !seasons,
        (Some((a, by_a)), Some((b, by_b))) => {
            let alike = by_a == by_b || by_a == How::Folder || by_b == How::Folder;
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

/// The one file of a torrent that is the entry's episode, done or not. None when that is in
/// doubt. `sources` are the library's.
pub(crate) fn file_of<'a>(
    entry: &Replacement,
    sources: &[String],
    torrent: &str,
    files: &'a [TorrentFile],
) -> Option<&'a TorrentFile> {
    if let [one] = files {
        return Some(one);
    }
    let videos: Vec<(Label, &TorrentFile)> = files
        .iter()
        .filter(|f| is_video(&f.name))
        .filter_map(|f| {
            let path = format!("{torrent}/{}", f.name);
            Some((label(&path, episode_of(&f.name))?, f))
        })
        .collect();
    // One episode, with its subtitles or a sample beside it
    if let [(_, one)] = videos.as_slice() {
        let said = episode_of(&one.name);
        return said.is_none_or(|n| n == entry.episode).then_some(*one);
    }
    let old = entry.old.iter().map(|p| {
        // The library reads a number where a release's name has none: `02.mkv`
        let episode = episode_of(p).unwrap_or(entry.episode);
        label(&in_source(p, sources)?, Some(episode))
    });
    let old: Vec<Label> = old.collect::<Option<_>>()?;
    let side = old.first()?.side;
    // A film or an opening beside the episodes is no season of its own
    let numbered = videos.iter().filter(|(_, f)| episode_of(&f.name).is_some());
    let alike = numbered.filter(|(l, _)| l.side == side);
    let seasons: BTreeSet<Option<u32>> = alike.map(|(l, _)| l.season.map(|s| s.0)).collect();
    let mut mine = videos.iter().filter(|(l, f)| {
        f.priority > 0
            && episode_of(&f.name) == Some(entry.episode)
            && old.iter().all(|o| same(o, l, seasons.len() > 1))
    });
    match (mine.next(), mine.next()) {
        (Some((_, one)), None) => Some(one),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of_named(torrent: &str, old: &[&str], names: &[&str]) -> Option<String> {
        let file = |n: &&str| TorrentFile {
            name: n.to_string(),
            size: 100,
            progress: 1.0,
            priority: 1,
            episode: None,
        };
        let files: Vec<TorrentFile> = names.iter().map(file).collect();
        let entry = Replacement {
            episode: 2,
            old: old.iter().map(|p| format!("/lib/{p}")).collect(),
            ..Default::default()
        };
        let sources = ["/lib".to_string(), "/lib/Disk 2".to_string()];
        file_of(&entry, &sources, torrent, &files).map(|f| f.name.clone())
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
            "Show II/Show.II.2023.S01E02.1080p.WEB-DL.mkv",
        ] {
            let got = of_named("Show II", &[old], &sequel);
            assert_eq!(got.as_deref(), Some(sequel[0]), "{old}");
        }
        let old = ["Show (2003)/Show - 02.mkv"];
        let names = ["Show - 02.mkv", "Show - 03.mkv"];
        assert_eq!(of_named("[Kumo] Show (2019)", &old, &names), None);
        assert!(of_named("[Kumo] Show (2003)", &old, &names).is_some());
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
}
